//! Deterministic recipe and proactive-admission primitives inspired by Goose
//! recipes and scheduled memory work. No scheduler, budget ledger, consent
//! service, delivery channel or security boundary is implemented here.
use chrono::{DateTime, Duration, Utc};
use cron::Schedule;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, str::FromStr};

const BPS: u32 = 10_000;
const MAX_PARAMS: usize = 64;
const MAX_STEPS: usize = 32;
const MAX_TEMPLATE: usize = 8192;
const MAX_PARAM_VALUE: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecipeParameter {
    pub required: bool,
    pub default: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecipeStep {
    pub tool: String,
    pub instruction: String,
}
/// A MAIRON schema, not wire-compatible with Goose recipe YAML.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaironRecipe {
    pub id: String,
    pub title: String,
    pub version: String,
    pub schedule_cron: String,
    pub parameters: BTreeMap<String, RecipeParameter>,
    pub steps: Vec<RecipeStep>,
    pub max_budget_micro_usd: u64,
    pub require_approval: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecipeError {
    InvalidRecipe,
    InvalidParameter,
    UnknownParameter,
    MissingParameter,
    MalformedTemplate,
    InvalidCron,
    InvalidTime,
    InvalidPolicy,
    InvalidScore,
}
/// Immutable prepared recipe; substituted text is untrusted data, never a shell command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreparedRecipe {
    recipe: MaironRecipe,
    steps: Vec<RecipeStep>,
}
impl PreparedRecipe {
    #[must_use]
    pub const fn recipe(&self) -> &MaironRecipe {
        &self.recipe
    }
    #[must_use]
    pub fn steps(&self) -> &[RecipeStep] {
        &self.steps
    }
    /// Evaluate exactly one UTC second. Five-field cron implies second zero.
    ///
    /// # Errors
    /// Invalid cron or a timestamp not aligned to a whole second.
    pub fn is_due_utc(&self, now: DateTime<Utc>) -> Result<bool, RecipeError> {
        if now.timestamp_subsec_nanos() != 0 {
            return Err(RecipeError::InvalidTime);
        }
        let previous = now
            .checked_sub_signed(Duration::seconds(1))
            .ok_or(RecipeError::InvalidTime)?;
        Ok(parse_cron(&self.recipe.schedule_cron)?
            .after(&previous)
            .next()
            == Some(now))
    }
}
fn valid_key(key: &str) -> bool {
    let mut bytes = key.bytes();
    matches!(bytes.next(),Some(b) if b.is_ascii_alphabetic()||b==b'_')
        && key.len() <= 64
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}
fn valid_label(s: &str, max: usize) -> bool {
    !s.trim().is_empty() && s.len() <= max && !s.chars().any(char::is_control)
}
fn parse_cron(input: &str) -> Result<Schedule, RecipeError> {
    if input.len() > 128 {
        return Err(RecipeError::InvalidCron);
    }
    let fields: Vec<_> = input.split_whitespace().collect();
    let normalized = match fields.len() {
        5 => format!("0 {}", fields.join(" ")),
        6 => fields.join(" "),
        _ => return Err(RecipeError::InvalidCron),
    };
    Schedule::from_str(&normalized).map_err(|_| RecipeError::InvalidCron)
}
fn interpolate(template: &str, values: &BTreeMap<String, String>) -> Result<String, RecipeError> {
    let mut output = String::new();
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        if rest[..start].contains("}}") {
            return Err(RecipeError::MalformedTemplate);
        }
        output.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let end = after.find("}}").ok_or(RecipeError::MalformedTemplate)?;
        let key = after[..end].trim();
        if !valid_key(key) {
            return Err(RecipeError::MalformedTemplate);
        }
        output.push_str(values.get(key).ok_or(RecipeError::MissingParameter)?);
        if output.len() > MAX_TEMPLATE {
            return Err(RecipeError::InvalidRecipe);
        }
        rest = &after[end + 2..];
    }
    if rest.contains("}}") {
        return Err(RecipeError::MalformedTemplate);
    }
    output.push_str(rest);
    if output.len() > MAX_TEMPLATE {
        return Err(RecipeError::InvalidRecipe);
    }
    Ok(output)
}
impl MaironRecipe {
    /// Validate the recipe and substitute declared parameters once (no recursive expansion).
    ///
    /// # Errors
    /// Invalid schema, cron, unknown/missing parameter or malformed template.
    pub fn prepare(
        &self,
        supplied: &BTreeMap<String, String>,
    ) -> Result<PreparedRecipe, RecipeError> {
        if !valid_label(&self.id, 128)
            || !valid_label(&self.title, 256)
            || !valid_label(&self.version, 64)
            || self.parameters.len() > MAX_PARAMS
            || self.steps.is_empty()
            || self.steps.len() > MAX_STEPS
        {
            return Err(RecipeError::InvalidRecipe);
        }
        parse_cron(&self.schedule_cron)?;
        if supplied.keys().any(|k| !self.parameters.contains_key(k)) {
            return Err(RecipeError::UnknownParameter);
        }
        let mut values = BTreeMap::new();
        for (key, param) in &self.parameters {
            if !valid_key(key) {
                return Err(RecipeError::InvalidParameter);
            }
            let value = supplied.get(key).or(param.default.as_ref());
            if let Some(value) = value {
                if value.len() > MAX_PARAM_VALUE {
                    return Err(RecipeError::InvalidParameter);
                }
                values.insert(key.clone(), value.clone());
            } else if param.required {
                return Err(RecipeError::MissingParameter);
            }
        }
        let mut steps = Vec::new();
        for step in &self.steps {
            if !valid_key(&step.tool) || step.instruction.len() > MAX_TEMPLATE {
                return Err(RecipeError::InvalidRecipe);
            }
            steps.push(RecipeStep {
                tool: step.tool.clone(),
                instruction: interpolate(&step.instruction, &values)?,
            });
        }
        Ok(PreparedRecipe {
            recipe: self.clone(),
            steps,
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InformationValueScore {
    pub urgency_bps: u16,
    pub capital_impact_bps: u16,
    pub novelty_bps: u16,
    pub cooldown_penalty_bps: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScoreWeights {
    pub urgency_bps: u16,
    pub capital_impact_bps: u16,
    pub novelty_bps: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuietHours {
    pub start_minute: u16,
    pub end_minute: u16,
}
impl QuietHours {
    fn contains(self, minute: u16) -> Result<bool, RecipeError> {
        if self.start_minute >= 1440
            || self.end_minute >= 1440
            || self.start_minute == self.end_minute
            || minute >= 1440
        {
            return Err(RecipeError::InvalidPolicy);
        }
        Ok(if self.start_minute < self.end_minute {
            minute >= self.start_minute && minute < self.end_minute
        } else {
            minute >= self.start_minute || minute < self.end_minute
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeartbeatPolicy {
    pub weights: ScoreWeights,
    pub threshold_bps: u16,
    pub quiet_hours: Option<QuietHours>,
    pub cooldown_seconds: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Consent {
    Granted,
    Denied,
    Unknown,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Approval {
    Approved,
    NotApproved,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CooldownState {
    Never,
    LastAction(i64),
    Unknown,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProactiveIntent {
    Notify,
    ExecuteRecipe,
}
/// Trusted ledger snapshot; no funds are reserved by this struct.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BudgetSnapshot {
    pub spent_micro_usd: u64,
    pub reserved_micro_usd: u64,
    pub proposed_micro_usd: u64,
}
impl BudgetSnapshot {
    #[must_use]
    pub fn within_ceiling(self, limit: u64) -> bool {
        self.spent_micro_usd
            .checked_add(self.reserved_micro_usd)
            .and_then(|n| n.checked_add(self.proposed_micro_usd))
            .is_some_and(|n| n <= limit)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeartbeatContext {
    pub now_utc: DateTime<Utc>,
    pub local_minute: u16,
    pub consent: Consent,
    pub approval: Approval,
    pub cooldown: CooldownState,
    pub budget: BudgetSnapshot,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SuppressionReason {
    ConsentNotGranted,
    NotScheduled,
    QuietHours,
    Cooldown,
    UnknownCooldown,
    ClockWentBackwards,
    BelowThreshold,
    BudgetExceeded,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeartbeatDecision {
    Suppressed {
        reason: SuppressionReason,
        net_score_bps: u16,
    },
    AwaitingApproval {
        net_score_bps: u16,
    },
    Eligible {
        intent: ProactiveIntent,
        net_score_bps: u16,
    },
}
pub struct ProactiveHeartbeatEvaluator {
    policy: HeartbeatPolicy,
}
impl ProactiveHeartbeatEvaluator {
    /// Validate weights, threshold and optional quiet interval.
    ///
    /// # Errors
    /// Out-of-range bps, weights not summing to 10000 or malformed quiet hours.
    pub fn new(policy: HeartbeatPolicy) -> Result<Self, RecipeError> {
        let w = policy.weights;
        if u32::from(w.urgency_bps) + u32::from(w.capital_impact_bps) + u32::from(w.novelty_bps)
            != BPS
            || u32::from(policy.threshold_bps) > BPS
        {
            return Err(RecipeError::InvalidPolicy);
        }
        if let Some(quiet) = policy.quiet_hours {
            quiet.contains(0)?;
        }
        Ok(Self { policy })
    }
    /// Weighted average of three bps signals minus cooldown penalty, clamped at zero.
    ///
    /// # Errors
    /// One or more signals exceed 10000 basis points.
    pub fn net_score(&self, score: InformationValueScore) -> Result<u16, RecipeError> {
        if [
            score.urgency_bps,
            score.capital_impact_bps,
            score.novelty_bps,
            score.cooldown_penalty_bps,
        ]
        .iter()
        .any(|v| u32::from(*v) > BPS)
        {
            return Err(RecipeError::InvalidScore);
        }
        let w = self.policy.weights;
        let sum = u32::from(score.urgency_bps) * u32::from(w.urgency_bps)
            + u32::from(score.capital_impact_bps) * u32::from(w.capital_impact_bps)
            + u32::from(score.novelty_bps) * u32::from(w.novelty_bps);
        let net = (sum / BPS).saturating_sub(u32::from(score.cooldown_penalty_bps));
        u16::try_from(net).map_err(|_| RecipeError::InvalidScore)
    }
    /// Pure decision. Eligible means "may attempt admission", not an execution,
    /// reservation, delivery or authenticated approval.
    ///
    /// # Errors
    /// Invalid score or time (including unknown local minute).
    pub fn evaluate(
        &self,
        recipe: &PreparedRecipe,
        score: InformationValueScore,
        ctx: HeartbeatContext,
        intent: ProactiveIntent,
    ) -> Result<HeartbeatDecision, RecipeError> {
        let net = self.net_score(score)?;
        if ctx.local_minute >= 1440 {
            return Err(RecipeError::InvalidTime);
        }
        let suppress = |reason| HeartbeatDecision::Suppressed {
            reason,
            net_score_bps: net,
        };
        if ctx.consent != Consent::Granted {
            return Ok(suppress(SuppressionReason::ConsentNotGranted));
        }
        if !recipe.is_due_utc(ctx.now_utc)? {
            return Ok(suppress(SuppressionReason::NotScheduled));
        }
        if let Some(quiet) = self.policy.quiet_hours
            && quiet.contains(ctx.local_minute)?
        {
            return Ok(suppress(SuppressionReason::QuietHours));
        }
        match ctx.cooldown {
            CooldownState::Unknown => return Ok(suppress(SuppressionReason::UnknownCooldown)),
            CooldownState::LastAction(last) => {
                let Some(elapsed) = ctx
                    .now_utc
                    .timestamp()
                    .checked_sub(last)
                    .and_then(|x| u64::try_from(x).ok())
                else {
                    return Ok(suppress(SuppressionReason::ClockWentBackwards));
                };
                if elapsed < self.policy.cooldown_seconds {
                    return Ok(suppress(SuppressionReason::Cooldown));
                }
            }
            CooldownState::Never => {}
        }
        if net < self.policy.threshold_bps {
            return Ok(suppress(SuppressionReason::BelowThreshold));
        }
        if !ctx
            .budget
            .within_ceiling(recipe.recipe.max_budget_micro_usd)
        {
            return Ok(suppress(SuppressionReason::BudgetExceeded));
        }
        if recipe.recipe.require_approval && ctx.approval != Approval::Approved {
            return Ok(HeartbeatDecision::AwaitingApproval { net_score_bps: net });
        }
        Ok(HeartbeatDecision::Eligible {
            intent,
            net_score_bps: net,
        })
    }
    /// Calls a host only for an eligible decision; host must atomically revalidate
    /// consent, schedule, score freshness, cooldown, approvals and budget at effect time.
    ///
    /// # Errors
    /// Invalid evaluation input or an atomic host rejection/failure.
    pub fn dispatch_if_eligible<H: ProactiveHost>(
        &self,
        host: &mut H,
        recipe: &PreparedRecipe,
        score: InformationValueScore,
        ctx: HeartbeatContext,
        intent: ProactiveIntent,
    ) -> Result<DispatchOutcome, DispatchError> {
        let decision = self
            .evaluate(recipe, score, ctx, intent)
            .map_err(DispatchError::Evaluation)?;
        if matches!(decision, HeartbeatDecision::Eligible { .. }) {
            host.try_admit_and_fire(recipe, score, ctx, intent)
                .map_err(|_| DispatchError::HostRejected)?;
            Ok(DispatchOutcome::Admitted(decision))
        } else {
            Ok(DispatchOutcome::NotAdmitted(decision))
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostError;
/// Trusted host contract, not implemented by this module.
pub trait ProactiveHost {
    /// Atomically revalidate all gates, reserve cost and cooldown, then enqueue an
    /// idempotent effect. Implement cancellation/reconciliation outside this trait.
    ///
    /// # Errors
    /// Any stale state, failed authorization, reservation or enqueue.
    fn try_admit_and_fire(
        &mut self,
        recipe: &PreparedRecipe,
        score: InformationValueScore,
        ctx: HeartbeatContext,
        intent: ProactiveIntent,
    ) -> Result<(), HostError>;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DispatchError {
    Evaluation(RecipeError),
    HostRejected,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DispatchOutcome {
    Admitted(HeartbeatDecision),
    NotAdmitted(HeartbeatDecision),
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    fn recipe() -> MaironRecipe {
        MaironRecipe {
            id: "capital_alert".into(),
            title: "Capital alert".into(),
            version: "1.0.0".into(),
            schedule_cron: "0 10 * * *".into(),
            parameters: BTreeMap::from([
                (
                    "symbol".into(),
                    RecipeParameter {
                        required: true,
                        default: None,
                    },
                ),
                (
                    "region".into(),
                    RecipeParameter {
                        required: false,
                        default: Some("NL".into()),
                    },
                ),
            ]),
            steps: vec![RecipeStep {
                tool: "monitor".into(),
                instruction: "Check {{symbol}} in {{ region }}".into(),
            }],
            max_budget_micro_usd: 10_000,
            require_approval: false,
        }
    }
    fn prepared() -> PreparedRecipe {
        recipe()
            .prepare(&BTreeMap::from([("symbol".into(), "XYZ".into())]))
            .unwrap()
    }
    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 29, 10, 0, 0)
            .single()
            .unwrap()
    }
    fn ctx() -> HeartbeatContext {
        HeartbeatContext {
            now_utc: now(),
            local_minute: 600,
            consent: Consent::Granted,
            approval: Approval::NotApproved,
            cooldown: CooldownState::Never,
            budget: BudgetSnapshot {
                spent_micro_usd: 0,
                reserved_micro_usd: 0,
                proposed_micro_usd: 500,
            },
        }
    }
    fn policy() -> HeartbeatPolicy {
        HeartbeatPolicy {
            weights: ScoreWeights {
                urgency_bps: 6000,
                capital_impact_bps: 3000,
                novelty_bps: 1000,
            },
            threshold_bps: 7000,
            quiet_hours: Some(QuietHours {
                start_minute: 1320,
                end_minute: 420,
            }),
            cooldown_seconds: 900,
        }
    }
    fn score() -> InformationValueScore {
        InformationValueScore {
            urgency_bps: 10000,
            capital_impact_bps: 9000,
            novelty_bps: 8000,
            cooldown_penalty_bps: 0,
        }
    }
    fn evaluator() -> ProactiveHeartbeatEvaluator {
        ProactiveHeartbeatEvaluator::new(policy()).unwrap()
    }
    #[test]
    fn recipe_interpolation_defaults_and_no_recursive_expansion() {
        let p = prepared();
        assert_eq!(p.steps()[0].instruction, "Check XYZ in NL");
        let p = recipe()
            .prepare(&BTreeMap::from([("symbol".into(), "{{region}}".into())]))
            .unwrap();
        assert_eq!(p.steps()[0].instruction, "Check {{region}} in NL");
    }
    #[test]
    fn missing_unknown_and_malformed_parameters_fail() {
        assert_eq!(
            recipe().prepare(&BTreeMap::new()),
            Err(RecipeError::MissingParameter)
        );
        assert_eq!(
            recipe().prepare(&BTreeMap::from([("unknown".into(), "x".into())])),
            Err(RecipeError::UnknownParameter)
        );
        let mut r = recipe();
        r.steps[0].instruction = "Bad }} {{symbol}}".into();
        assert_eq!(
            r.prepare(&BTreeMap::from([("symbol".into(), "x".into())])),
            Err(RecipeError::MalformedTemplate)
        );
        r.steps[0].instruction = "Bad {{symbol".into();
        assert_eq!(
            r.prepare(&BTreeMap::from([("symbol".into(), "x".into())])),
            Err(RecipeError::MalformedTemplate)
        );
    }
    #[test]
    fn cron_due_five_six_fields_and_alignment() {
        assert_eq!(prepared().is_due_utc(now()), Ok(true));
        assert_eq!(
            prepared().is_due_utc(now() + Duration::seconds(1)),
            Ok(false)
        );
        let mut r = recipe();
        r.schedule_cron = "30 0 10 * * *".into();
        let p = r
            .prepare(&BTreeMap::from([("symbol".into(), "X".into())]))
            .unwrap();
        assert_eq!(p.is_due_utc(now() + Duration::seconds(30)), Ok(true));
        r.schedule_cron = "not cron".into();
        assert_eq!(
            r.prepare(&BTreeMap::from([("symbol".into(), "X".into())])),
            Err(RecipeError::InvalidCron)
        );
        assert_eq!(
            prepared().is_due_utc(now() + Duration::milliseconds(1)),
            Err(RecipeError::InvalidTime)
        );
    }
    #[test]
    fn score_math_is_weighted_and_penalty_saturates() {
        let e = evaluator();
        assert_eq!(e.net_score(score()), Ok(9500));
        let mut s = score();
        s.cooldown_penalty_bps = 10000;
        assert_eq!(e.net_score(s), Ok(0));
        s.novelty_bps = 10001;
        assert_eq!(e.net_score(s), Err(RecipeError::InvalidScore));
    }
    #[test]
    fn high_urgency_capital_alert_is_eligible() {
        let d = evaluator()
            .evaluate(&prepared(), score(), ctx(), ProactiveIntent::Notify)
            .unwrap();
        assert_eq!(
            d,
            HeartbeatDecision::Eligible {
                intent: ProactiveIntent::Notify,
                net_score_bps: 9500
            }
        );
    }
    #[test]
    fn quiet_hours_suppress_even_high_urgency_including_midnight() {
        let e = evaluator();
        let mut c = ctx();
        for m in [1320, 1439, 0, 419] {
            c.local_minute = m;
            assert_eq!(
                e.evaluate(&prepared(), score(), c, ProactiveIntent::Notify)
                    .unwrap(),
                HeartbeatDecision::Suppressed {
                    reason: SuppressionReason::QuietHours,
                    net_score_bps: 9500
                }
            );
        }
        c.local_minute = 420;
        assert!(matches!(
            e.evaluate(&prepared(), score(), c, ProactiveIntent::Notify)
                .unwrap(),
            HeartbeatDecision::Eligible { .. }
        ));
    }
    #[test]
    fn cooldown_is_hard_gate_and_future_or_unknown_fail_closed() {
        let e = evaluator();
        let mut c = ctx();
        c.cooldown = CooldownState::LastAction(now().timestamp() - 899);
        assert!(matches!(
            e.evaluate(&prepared(), score(), c, ProactiveIntent::ExecuteRecipe),
            Ok(HeartbeatDecision::Suppressed {
                reason: SuppressionReason::Cooldown,
                ..
            })
        ));
        c.cooldown = CooldownState::LastAction(now().timestamp() - 900);
        assert!(matches!(
            e.evaluate(&prepared(), score(), c, ProactiveIntent::ExecuteRecipe),
            Ok(HeartbeatDecision::Eligible { .. })
        ));
        c.cooldown = CooldownState::Unknown;
        assert!(matches!(
            e.evaluate(&prepared(), score(), c, ProactiveIntent::Notify),
            Ok(HeartbeatDecision::Suppressed {
                reason: SuppressionReason::UnknownCooldown,
                ..
            })
        ));
        c.cooldown = CooldownState::LastAction(now().timestamp() + 1);
        assert!(matches!(
            e.evaluate(&prepared(), score(), c, ProactiveIntent::Notify),
            Ok(HeartbeatDecision::Suppressed {
                reason: SuppressionReason::ClockWentBackwards,
                ..
            })
        ));
    }
    #[test]
    fn budget_includes_spent_reserved_and_proposed_and_overflow() {
        let e = evaluator();
        let mut c = ctx();
        c.budget = BudgetSnapshot {
            spent_micro_usd: 6000,
            reserved_micro_usd: 3000,
            proposed_micro_usd: 1000,
        };
        assert!(matches!(
            e.evaluate(&prepared(), score(), c, ProactiveIntent::ExecuteRecipe),
            Ok(HeartbeatDecision::Eligible { .. })
        ));
        c.budget.proposed_micro_usd = 1001;
        assert!(matches!(
            e.evaluate(&prepared(), score(), c, ProactiveIntent::ExecuteRecipe),
            Ok(HeartbeatDecision::Suppressed {
                reason: SuppressionReason::BudgetExceeded,
                ..
            })
        ));
        c.budget.spent_micro_usd = u64::MAX;
        assert!(!c.budget.within_ceiling(u64::MAX));
    }
    #[test]
    fn no_opt_in_or_low_score_or_off_schedule_suppresses() {
        let e = evaluator();
        let mut c = ctx();
        c.consent = Consent::Unknown;
        assert!(matches!(
            e.evaluate(&prepared(), score(), c, ProactiveIntent::Notify),
            Ok(HeartbeatDecision::Suppressed {
                reason: SuppressionReason::ConsentNotGranted,
                ..
            })
        ));
        c.consent = Consent::Granted;
        c.now_utc += Duration::minutes(1);
        assert!(matches!(
            e.evaluate(&prepared(), score(), c, ProactiveIntent::Notify),
            Ok(HeartbeatDecision::Suppressed {
                reason: SuppressionReason::NotScheduled,
                ..
            })
        ));
        c.now_utc = now();
        let mut s = score();
        s.cooldown_penalty_bps = 5000;
        assert!(matches!(
            e.evaluate(&prepared(), s, c, ProactiveIntent::Notify),
            Ok(HeartbeatDecision::Suppressed {
                reason: SuppressionReason::BelowThreshold,
                ..
            })
        ));
    }
    #[test]
    fn exact_threshold_is_allowed() {
        let mut cfg = policy();
        cfg.threshold_bps = 9500;
        let e = ProactiveHeartbeatEvaluator::new(cfg).unwrap();
        assert!(matches!(
            e.evaluate(&prepared(), score(), ctx(), ProactiveIntent::Notify),
            Ok(HeartbeatDecision::Eligible { .. })
        ));
    }
    #[test]
    fn approval_gate_never_runs_before_verification() {
        let mut r = recipe();
        r.require_approval = true;
        let p = r
            .prepare(&BTreeMap::from([("symbol".into(), "X".into())]))
            .unwrap();
        let e = evaluator();
        let mut c = ctx();
        assert!(matches!(
            e.evaluate(&p, score(), c, ProactiveIntent::ExecuteRecipe),
            Ok(HeartbeatDecision::AwaitingApproval { .. })
        ));
        c.approval = Approval::Approved;
        assert!(matches!(
            e.evaluate(&p, score(), c, ProactiveIntent::ExecuteRecipe),
            Ok(HeartbeatDecision::Eligible { .. })
        ));
    }
    struct Host {
        calls: usize,
        reject: bool,
    }
    impl ProactiveHost for Host {
        fn try_admit_and_fire(
            &mut self,
            _: &PreparedRecipe,
            _: InformationValueScore,
            _: HeartbeatContext,
            _: ProactiveIntent,
        ) -> Result<(), HostError> {
            self.calls += 1;
            if self.reject { Err(HostError) } else { Ok(()) }
        }
    }
    #[test]
    fn dispatcher_never_calls_host_for_suppressed_and_propagates_rejection() {
        let e = evaluator();
        let mut h = Host {
            calls: 0,
            reject: false,
        };
        let mut c = ctx();
        c.local_minute = 1380;
        assert!(matches!(
            e.dispatch_if_eligible(&mut h, &prepared(), score(), c, ProactiveIntent::Notify),
            Ok(DispatchOutcome::NotAdmitted(_))
        ));
        assert_eq!(h.calls, 0);
        c.local_minute = 600;
        h.reject = true;
        assert_eq!(
            e.dispatch_if_eligible(&mut h, &prepared(), score(), c, ProactiveIntent::Notify),
            Err(DispatchError::HostRejected)
        );
        assert_eq!(h.calls, 1);
        h.reject = false;
        assert!(matches!(
            e.dispatch_if_eligible(&mut h, &prepared(), score(), c, ProactiveIntent::Notify),
            Ok(DispatchOutcome::Admitted(_))
        ));
        assert_eq!(h.calls, 2);
    }
    #[test]
    fn invalid_policy_and_clock_inputs_are_rejected() {
        let mut p = policy();
        p.weights.urgency_bps = 1;
        assert!(matches!(
            ProactiveHeartbeatEvaluator::new(p),
            Err(RecipeError::InvalidPolicy)
        ));
        p = policy();
        p.quiet_hours = Some(QuietHours {
            start_minute: 10,
            end_minute: 10,
        });
        assert!(matches!(
            ProactiveHeartbeatEvaluator::new(p),
            Err(RecipeError::InvalidPolicy)
        ));
        let mut c = ctx();
        c.local_minute = 1440;
        assert_eq!(
            evaluator().evaluate(&prepared(), score(), c, ProactiveIntent::Notify),
            Err(RecipeError::InvalidTime)
        );
    }
    #[test]
    fn json_roundtrip_and_unknown_fields_fail_closed() {
        let r = recipe();
        let s = serde_json::to_string(&r).unwrap();
        assert_eq!(serde_json::from_str::<MaironRecipe>(&s).unwrap(), r);
        let mut json = serde_json::to_value(r).unwrap();
        json["surprise"] = true.into();
        assert!(serde_json::from_value::<MaironRecipe>(json).is_err());
    }
}
