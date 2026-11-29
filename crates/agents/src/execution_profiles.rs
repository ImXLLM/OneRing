//! Artemis-inspired, deterministic profile and plan primitives.
//! No LLM, graph runtime, sandbox, evidence collector, or authentication is implemented here.
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

const MAX_PLAN_BYTES: usize = 256 * 1024;
const MAX_ITEMS: usize = 1024;

/// Checker schedule for Pro.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerificationLevel {
    Off,
    Final,
    Checkpoints,
    Strict,
}
/// Execution path selected by the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecutionProfile {
    Flash,
    Pro {
        verification_level: VerificationLevel,
    },
}
/// User-selected Explorer grounding tier, separate from execution profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExplorerGroundingTier {
    Flash,
    Pro,
    Ultra,
}
/// Immutable run configuration. Only a trusted host may construct a new configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UserLockedProfileConfig {
    profile: ExecutionProfile,
    tier: ExplorerGroundingTier,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfileError {
    TierLocked,
    WrongProfile,
}
/// Routing selection, not proof that a runtime actually executed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecutionRoute {
    ReactiveObserveThinkAct,
    PlannerOperator { verification: VerificationLevel },
}
impl UserLockedProfileConfig {
    /// Construct from authenticated user settings, outside any agent tool schema.
    #[must_use]
    pub const fn new(profile: ExecutionProfile, tier: ExplorerGroundingTier) -> Self {
        Self { profile, tier }
    }
    #[must_use]
    pub const fn profile(&self) -> ExecutionProfile {
        self.profile
    }
    #[must_use]
    pub const fn tier(&self) -> ExplorerGroundingTier {
        self.tier
    }
    /// An agent cannot choose another tier, including a downgrade; only the exact lock is accepted.
    ///
    /// # Errors
    /// Any proposed tier different from the user-selected tier is denied.
    pub fn agent_request_tier(
        &self,
        requested: ExplorerGroundingTier,
    ) -> Result<ExplorerGroundingTier, ProfileError> {
        if self.tier == requested {
            Ok(self.tier)
        } else {
            Err(ProfileError::TierLocked)
        }
    }
    #[must_use]
    pub const fn route(&self) -> ExecutionRoute {
        match self.profile {
            ExecutionProfile::Flash => ExecutionRoute::ReactiveObserveThinkAct,
            ExecutionProfile::Pro { verification_level } => ExecutionRoute::PlannerOperator {
                verification: verification_level,
            },
        }
    }
}

/// Host-provided Flash step. Actual safety, time limits, history and billing remain host duties.
pub trait FlashPort {
    type Observation;
    type Thought;
    type Outcome;
    type Error;
    /// Observe the host environment.
    ///
    /// # Errors
    /// Returns the host observation failure.
    fn observe(&mut self) -> Result<Self::Observation, Self::Error>;
    /// Select an action with the locked tier.
    ///
    /// # Errors
    /// Returns the host reasoning failure.
    fn think(
        &mut self,
        observation: &Self::Observation,
        tier: ExplorerGroundingTier,
    ) -> Result<Self::Thought, Self::Error>;
    /// Execute the chosen host action.
    ///
    /// # Errors
    /// Returns the host execution failure.
    fn act(&mut self, thought: &Self::Thought) -> Result<Self::Outcome, Self::Error>;
}
/// Profile/port errors for one reactive turn.
#[derive(Debug, PartialEq, Eq)]
pub enum FlashStepError<E> {
    Profile(ProfileError),
    Port(E),
}
/// Perform exactly one Observe -> Think -> Act turn, never a hidden graph or tier upgrade.
///
/// # Errors
/// Wrong profile or a host-provided operation failure.
pub fn run_flash_step<P: FlashPort>(
    config: &UserLockedProfileConfig,
    port: &mut P,
) -> Result<P::Outcome, FlashStepError<P::Error>> {
    if config.profile != ExecutionProfile::Flash {
        return Err(FlashStepError::Profile(ProfileError::WrongProfile));
    }
    let observation = port.observe().map_err(FlashStepError::Port)?;
    let thought = port
        .think(&observation, config.tier)
        .map_err(FlashStepError::Port)?;
    port.act(&thought).map_err(FlashStepError::Port)
}

/// Checkbox state from Artemis's machine grammar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MilestoneStatus {
    Pending,
    Active,
    Done,
    Blocked,
}
impl MilestoneStatus {
    const fn as_char(self) -> char {
        match self {
            Self::Pending => ' ',
            Self::Active => '/',
            Self::Done => 'x',
            Self::Blocked => '!',
        }
    }
    const fn parse(c: u8) -> Option<Self> {
        match c {
            b' ' => Some(Self::Pending),
            b'/' => Some(Self::Active),
            b'x' | b'X' => Some(Self::Done),
            b'!' => Some(Self::Blocked),
            _ => None,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CheckKind {
    Verify,
    Assert,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CheckTiming {
    OnComplete,
    AtEnd,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Milestone {
    pub text: String,
    pub status: MilestoneStatus,
    pub line: usize,
    status_byte: usize,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckItem {
    pub id: usize,
    pub parent: Option<usize>,
    pub kind: CheckKind,
    pub timing: CheckTiming,
    pub text: String,
}
/// Exact content fingerprint plus monotonic generation within this plan object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlanStamp {
    pub digest: [u8; 32],
    pub generation: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlanError {
    Size,
    NoMilestones,
    InvalidCheck,
    DuplicateMilestone,
    UnclosedFence,
    MissingMilestone,
    ContinuousLoopLocked,
    RevisionOverflow,
    InvalidEvidence,
    WrongScope,
}
/// A living plan retains original Markdown; only the designated checkbox byte changes on status edits.
#[derive(Clone)]
pub struct LivingMarkdownPlan {
    markdown: String,
    milestones: Vec<Milestone>,
    checks: Vec<CheckItem>,
    generation: u64,
}

fn fence(line: &str) -> Option<(u8, usize, &str)> {
    let trim = line.trim_start_matches(' ');
    if line.len() - trim.len() > 3 {
        return None;
    }
    let first = *trim.as_bytes().first()?;
    if first != b'`' && first != b'~' {
        return None;
    }
    let n = trim.as_bytes().iter().take_while(|&&b| b == first).count();
    (n >= 3).then_some((first, n, &trim[n..]))
}
fn checkbox(s: &str) -> Option<(MilestoneStatus, &str, usize)> {
    let b = s.as_bytes();
    if b.len() < 5 || b[0] != b'-' || b[1] != b' ' || b[2] != b'[' || b[4] != b']' {
        return None;
    }
    let status = MilestoneStatus::parse(b[3])?;
    if b.len() > 5 && b[5] != b' ' && b[5] != b'\t' {
        return None;
    }
    Some((status, s[5..].trim(), 3))
}
fn parse_check(s: &str) -> Option<(CheckKind, CheckTiming, &str)> {
    for (prefix, kind, timing) in [
        ("[verify@end]", CheckKind::Verify, CheckTiming::AtEnd),
        ("[assert@end]", CheckKind::Assert, CheckTiming::AtEnd),
        ("[verify]", CheckKind::Verify, CheckTiming::OnComplete),
        ("[assert]", CheckKind::Assert, CheckTiming::OnComplete),
        ("verify@end:", CheckKind::Verify, CheckTiming::AtEnd),
        ("assert@end:", CheckKind::Assert, CheckTiming::AtEnd),
        ("verify:", CheckKind::Verify, CheckTiming::OnComplete),
        ("assert:", CheckKind::Assert, CheckTiming::OnComplete),
    ] {
        if let Some(text) = s.strip_prefix(prefix) {
            return Some((kind, timing, text.trim()));
        }
    }
    None
}
impl LivingMarkdownPlan {
    /// Parse supported checklist/check syntax, ignoring free text and fenced code examples.
    ///
    /// # Errors
    /// Oversize, missing/duplicate milestones, ambiguous check anchoring or unclosed fences.
    pub fn parse(markdown: &str) -> Result<Self, PlanError> {
        Self::parse_generation(markdown, 0)
    }
    fn parse_generation(markdown: &str, generation: u64) -> Result<Self, PlanError> {
        if markdown.len() > MAX_PLAN_BYTES {
            return Err(PlanError::Size);
        }
        let mut milestones = Vec::new();
        let mut checks = Vec::new();
        let mut current = None;
        let mut names = BTreeSet::new();
        let mut open_fence = None;
        let mut offset = 0usize;
        for (line_no, raw) in markdown.split_inclusive('\n').enumerate() {
            let line = raw.trim_end_matches(['\n', '\r']);
            if let Some((ch, n, tail)) = fence(line) {
                if let Some((open_ch, open_n)) = open_fence {
                    if ch == open_ch && n >= open_n && tail.trim().is_empty() {
                        open_fence = None;
                    }
                } else {
                    open_fence = Some((ch, n));
                }
                offset += raw.len();
                continue;
            }
            if open_fence.is_some() {
                offset += raw.len();
                continue;
            }
            let trimmed = line.trim_start_matches(' ');
            let indent = line.len() - trimmed.len();
            let item = checkbox(trimmed);
            let candidate = if let Some((_, text, _)) = item {
                Some(text)
            } else {
                trimmed.strip_prefix("- ").map(str::trim)
            };
            if let Some((kind, timing, text)) = candidate.and_then(parse_check) {
                if text.is_empty()
                    || (indent > 0 && current.is_none())
                    || (indent == 0 && timing != CheckTiming::AtEnd)
                {
                    return Err(PlanError::InvalidCheck);
                }
                checks.push(CheckItem {
                    id: checks.len(),
                    parent: if indent == 0 { None } else { current },
                    kind,
                    timing,
                    text: text.into(),
                });
            } else if let Some((status, text, pos)) = item
                && indent == 0
            {
                if text.is_empty() || !names.insert(text.to_owned()) {
                    return Err(PlanError::DuplicateMilestone);
                }
                if text.contains("[Loop:continuous]") && status == MilestoneStatus::Done {
                    return Err(PlanError::ContinuousLoopLocked);
                }
                current = Some(milestones.len());
                milestones.push(Milestone {
                    text: text.into(),
                    status,
                    line: line_no,
                    status_byte: offset + indent + pos,
                });
            }
            if checks.len() > MAX_ITEMS || milestones.len() > MAX_ITEMS {
                return Err(PlanError::Size);
            }
            offset += raw.len();
        }
        if open_fence.is_some() {
            return Err(PlanError::UnclosedFence);
        }
        if milestones.is_empty() {
            return Err(PlanError::NoMilestones);
        }
        Ok(Self {
            markdown: markdown.into(),
            milestones,
            checks,
            generation,
        })
    }
    #[must_use]
    pub fn markdown(&self) -> &str {
        &self.markdown
    }
    #[must_use]
    pub fn milestones(&self) -> &[Milestone] {
        &self.milestones
    }
    #[must_use]
    pub fn checks(&self) -> &[CheckItem] {
        &self.checks
    }
    /// A stamp binds evidence to exact plan contents and this instance's edit generation.
    #[must_use]
    pub fn stamp(&self) -> PlanStamp {
        PlanStamp {
            digest: Sha256::digest(self.markdown.as_bytes()).into(),
            generation: self.generation,
        }
    }
    /// Change a top-level checkbox, retaining other Markdown exactly.
    /// Continuous loops are locked; only a separate trusted host stop path may end them.
    ///
    /// # Errors
    /// Missing milestone, forbidden continuous completion, or revision overflow.
    pub fn set_status(&mut self, index: usize, status: MilestoneStatus) -> Result<(), PlanError> {
        let m = self
            .milestones
            .get(index)
            .ok_or(PlanError::MissingMilestone)?;
        if m.text.contains("[Loop:continuous]") && status == MilestoneStatus::Done {
            return Err(PlanError::ContinuousLoopLocked);
        }
        if m.status == status {
            return Ok(());
        }
        let generation = self
            .generation
            .checked_add(1)
            .ok_or(PlanError::RevisionOverflow)?;
        let mut revised = self.markdown.clone();
        revised.replace_range(m.status_byte..=m.status_byte, &status.as_char().to_string());
        *self = Self::parse_generation(&revised, generation)?;
        Ok(())
    }
    /// Apply a full Markdown edit and return advisory drift information. The edit stays applied.
    ///
    /// # Errors
    /// Invalid replacement, removal/rewriting/completion of a protected continuous loop, overflow.
    pub fn replace_markdown(&mut self, markdown: &str) -> Result<PlanEditReview, PlanError> {
        let generation = self
            .generation
            .checked_add(1)
            .ok_or(PlanError::RevisionOverflow)?;
        let next = Self::parse_generation(markdown, generation)?;
        for prior in self
            .milestones
            .iter()
            .filter(|m| m.text.contains("[Loop:continuous]"))
        {
            if !next
                .milestones
                .iter()
                .any(|m| m.text == prior.text && m.status != MilestoneStatus::Done)
            {
                return Err(PlanError::ContinuousLoopLocked);
            }
        }
        let before: Vec<_> = self.milestones.iter().map(|m| m.text.as_str()).collect();
        let after: Vec<_> = next.milestones.iter().map(|m| m.text.as_str()).collect();
        let changed = before != after;
        let mut remaining: BTreeMap<(Option<String>, CheckKind, CheckTiming, String), usize> =
            BTreeMap::new();
        for check in &next.checks {
            *remaining.entry(check_key(&next, check)).or_default() += 1;
        }
        let mut removed = 0;
        for check in &self.checks {
            let key = check_key(self, check);
            if let Some(n) = remaining.get_mut(&key)
                && *n > 0
            {
                *n -= 1;
            } else {
                removed += 1;
            }
        }
        *self = next;
        Ok(PlanEditReview {
            milestone_texts_changed: changed,
            removed_or_changed_checks: removed,
            advisory_review_recommended: changed || removed > 0,
        })
    }
}
fn check_key(
    plan: &LivingMarkdownPlan,
    check: &CheckItem,
) -> (Option<String>, CheckKind, CheckTiming, String) {
    (
        check.parent.map(|i| plan.milestones[i].text.clone()),
        check.kind,
        check.timing,
        check.text.clone(),
    )
}
/// Advisory only; host may choose a stronger policy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanEditReview {
    pub milestone_texts_changed: bool,
    pub removed_or_changed_checks: usize,
    pub advisory_review_recommended: bool,
}

/// Check observations must come from a trusted, read-only, evidence-producing checker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckVerdict {
    Passed,
    Failed,
    Inconclusive,
    Unchecked,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckEvidence {
    pub stamp: PlanStamp,
    pub check_id: usize,
    pub verdict: CheckVerdict,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckScope {
    Checkpoint(usize),
    Final,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportDisposition {
    Skipped,
    Proceed,
    ProceedWithFailedAssertions,
    Repair,
    Halt,
    Incomplete,
    GoalNotMet,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckFinding {
    pub item: CheckItem,
    pub verdict: CheckVerdict,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckerReport {
    pub stamp: PlanStamp,
    pub scope: CheckScope,
    pub findings: Vec<CheckFinding>,
    pub goal_verdict: Option<CheckVerdict>,
    pub disposition: ReportDisposition,
}
impl VerificationLevel {
    #[must_use]
    pub const fn checkpoints_enabled(self) -> bool {
        matches!(self, Self::Checkpoints | Self::Strict)
    }
    #[must_use]
    pub const fn final_enabled(self) -> bool {
        !matches!(self, Self::Off)
    }
}
/// Pure, read-only report assembly; it never performs probes or changes the plan.
/// Unprovided evidence is unchecked, not passed. Final goal judgment is supplied separately.
///
/// # Errors
/// Wrong checkpoint, stale/duplicate/out-of-scope evidence, or goal evidence at a checkpoint.
pub fn checker_report(
    plan: &LivingMarkdownPlan,
    level: VerificationLevel,
    scope: CheckScope,
    evidence: &[CheckEvidence],
    goal: Option<CheckVerdict>,
) -> Result<CheckerReport, PlanError> {
    let enabled = match scope {
        CheckScope::Checkpoint(i) => {
            if plan
                .milestones
                .get(i)
                .is_none_or(|m| m.status != MilestoneStatus::Done)
            {
                return Err(PlanError::WrongScope);
            }
            if goal.is_some() {
                return Err(PlanError::WrongScope);
            }
            level.checkpoints_enabled()
        }
        CheckScope::Final => level.final_enabled(),
    };
    let stamp = plan.stamp();
    if !enabled {
        if !evidence.is_empty() || goal.is_some() {
            return Err(PlanError::InvalidEvidence);
        }
        return Ok(CheckerReport {
            stamp,
            scope,
            findings: vec![],
            goal_verdict: None,
            disposition: ReportDisposition::Skipped,
        });
    }
    let selected: Vec<_> = plan
        .checks
        .iter()
        .filter(|c| match scope {
            CheckScope::Checkpoint(i) => c.parent == Some(i) && c.timing == CheckTiming::OnComplete,
            CheckScope::Final => true,
        })
        .collect();
    if matches!(scope, CheckScope::Checkpoint(_)) && selected.is_empty() {
        if !evidence.is_empty() {
            return Err(PlanError::InvalidEvidence);
        }
        return Ok(CheckerReport {
            stamp,
            scope,
            findings: vec![],
            goal_verdict: None,
            disposition: ReportDisposition::Skipped,
        });
    }
    let mut observed = BTreeMap::new();
    for ev in evidence {
        if ev.stamp != stamp
            || !selected.iter().any(|c| c.id == ev.check_id)
            || observed.insert(ev.check_id, ev.verdict).is_some()
        {
            return Err(PlanError::InvalidEvidence);
        }
    }
    let findings: Vec<_> = selected
        .into_iter()
        .map(|c| CheckFinding {
            item: c.clone(),
            verdict: observed
                .get(&c.id)
                .copied()
                .unwrap_or(CheckVerdict::Unchecked),
        })
        .collect();
    let goal_verdict = if scope == CheckScope::Final {
        Some(goal.unwrap_or(CheckVerdict::Unchecked))
    } else {
        None
    };
    let disposition = report_disposition(plan, level, scope, &findings, goal_verdict);
    Ok(CheckerReport {
        stamp,
        scope,
        findings,
        goal_verdict,
        disposition,
    })
}

fn report_disposition(
    plan: &LivingMarkdownPlan,
    level: VerificationLevel,
    scope: CheckScope,
    findings: &[CheckFinding],
    goal_verdict: Option<CheckVerdict>,
) -> ReportDisposition {
    let assert_failed = findings
        .iter()
        .any(|f| f.item.kind == CheckKind::Assert && f.verdict == CheckVerdict::Failed);
    let verify_failed = findings
        .iter()
        .any(|f| f.item.kind == CheckKind::Verify && f.verdict == CheckVerdict::Failed);
    let incomplete = findings.iter().any(|f| {
        matches!(
            f.verdict,
            CheckVerdict::Inconclusive | CheckVerdict::Unchecked
        )
    }) || goal_verdict
        .is_some_and(|v| matches!(v, CheckVerdict::Inconclusive | CheckVerdict::Unchecked))
        || (scope == CheckScope::Final
            && plan
                .milestones
                .iter()
                .any(|m| m.status != MilestoneStatus::Done));
    if assert_failed && level == VerificationLevel::Strict {
        ReportDisposition::Halt
    } else if goal_verdict == Some(CheckVerdict::Failed) {
        ReportDisposition::GoalNotMet
    } else if verify_failed {
        ReportDisposition::Repair
    } else if incomplete {
        ReportDisposition::Incomplete
    } else if assert_failed {
        ReportDisposition::ProceedWithFailedAssertions
    } else {
        ReportDisposition::Proceed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn plan() -> LivingMarkdownPlan {
        LivingMarkdownPlan::parse("# Work\n- [ ] Setup\n  - verify: ready\n  - assert: matches\n- [ ] Publish\n  - [ ] [verify] posted\n- assert@end: final state\n").unwrap()
    }
    fn done() -> LivingMarkdownPlan {
        let mut p = plan();
        p.set_status(0, MilestoneStatus::Done).unwrap();
        p
    }
    fn ev(p: &LivingMarkdownPlan, id: usize, v: CheckVerdict) -> CheckEvidence {
        CheckEvidence {
            stamp: p.stamp(),
            check_id: id,
            verdict: v,
        }
    }
    #[test]
    fn routing_is_explicit() {
        assert_eq!(
            UserLockedProfileConfig::new(ExecutionProfile::Flash, ExplorerGroundingTier::Ultra)
                .route(),
            ExecutionRoute::ReactiveObserveThinkAct
        );
        assert_eq!(
            UserLockedProfileConfig::new(
                ExecutionProfile::Pro {
                    verification_level: VerificationLevel::Strict
                },
                ExplorerGroundingTier::Flash
            )
            .route(),
            ExecutionRoute::PlannerOperator {
                verification: VerificationLevel::Strict
            }
        );
    }
    #[test]
    fn tier_is_immutable_for_agent() {
        let cfg =
            UserLockedProfileConfig::new(ExecutionProfile::Flash, ExplorerGroundingTier::Flash);
        assert_eq!(
            cfg.agent_request_tier(ExplorerGroundingTier::Pro),
            Err(ProfileError::TierLocked)
        );
        assert_eq!(
            cfg.agent_request_tier(ExplorerGroundingTier::Ultra),
            Err(ProfileError::TierLocked)
        );
        assert_eq!(
            cfg.agent_request_tier(ExplorerGroundingTier::Flash),
            Ok(ExplorerGroundingTier::Flash)
        );
        assert_eq!(cfg.tier(), ExplorerGroundingTier::Flash);
    }
    struct Port(Vec<&'static str>);
    impl FlashPort for Port {
        type Observation = u32;
        type Thought = u32;
        type Outcome = u32;
        type Error = ();
        fn observe(&mut self) -> Result<u32, ()> {
            self.0.push("observe");
            Ok(2)
        }
        fn think(&mut self, o: &u32, t: ExplorerGroundingTier) -> Result<u32, ()> {
            assert_eq!(t, ExplorerGroundingTier::Pro);
            self.0.push("think");
            Ok(*o + 1)
        }
        fn act(&mut self, t: &u32) -> Result<u32, ()> {
            self.0.push("act");
            Ok(*t)
        }
    }
    #[test]
    fn flash_step_is_ordered_and_pro_cannot_enter() {
        let mut port = Port(vec![]);
        let p = UserLockedProfileConfig::new(ExecutionProfile::Flash, ExplorerGroundingTier::Pro);
        assert_eq!(run_flash_step(&p, &mut port), Ok(3));
        assert_eq!(port.0, vec!["observe", "think", "act"]);
        let p = UserLockedProfileConfig::new(
            ExecutionProfile::Pro {
                verification_level: VerificationLevel::Final,
            },
            ExplorerGroundingTier::Pro,
        );
        assert_eq!(
            run_flash_step(&p, &mut port),
            Err(FlashStepError::Profile(ProfileError::WrongProfile))
        );
        assert_eq!(port.0.len(), 3);
    }
    #[test]
    fn parses_upstream_and_bracket_predicates() {
        let p = plan();
        assert_eq!(p.milestones().len(), 2);
        assert_eq!(p.checks().len(), 4);
        assert_eq!(p.checks()[0].parent, Some(0));
        assert_eq!(p.checks()[1].kind, CheckKind::Assert);
        assert_eq!(p.checks()[2].parent, Some(1));
        assert_eq!(p.checks()[3].timing, CheckTiming::AtEnd);
        assert_eq!(p.checks()[3].parent, None);
    }
    #[test]
    fn mutation_preserves_crlf_and_non_machine_content() {
        let mut p =
            LivingMarkdownPlan::parse("# عنوان\r\n- [ ] café\r\n  - verify: ok\r\n").unwrap();
        let old = p.stamp();
        p.set_status(0, MilestoneStatus::Done).unwrap();
        assert_eq!(p.markdown(), "# عنوان\r\n- [x] café\r\n  - verify: ok\r\n");
        assert_ne!(p.stamp(), old);
    }
    #[test]
    fn ignores_fenced_examples_and_rejects_unclosed() {
        let p =
            LivingMarkdownPlan::parse("```md\n- [ ] decoy\n  - verify: nope\n```\n- [ ] real\n")
                .unwrap();
        assert_eq!(p.milestones().len(), 1);
        assert_eq!(p.checks(), &[]);
        assert!(matches!(
            LivingMarkdownPlan::parse("- [ ] real\n```\n"),
            Err(PlanError::UnclosedFence)
        ));
    }
    #[test]
    fn rejects_orphan_empty_and_duplicate_milestones() {
        for s in [
            "  - verify: thing\n- [ ] A\n",
            "- [ ] A\n  - verify:\n",
            "- [ ] A\n- [ ] A\n",
        ] {
            assert!(LivingMarkdownPlan::parse(s).is_err());
        }
    }
    #[test]
    fn checkpoint_pass_requires_evidence_not_checkbox() {
        let p = done();
        let before = p.markdown().to_owned();
        let r = checker_report(
            &p,
            VerificationLevel::Checkpoints,
            CheckScope::Checkpoint(0),
            &[ev(&p, 0, CheckVerdict::Passed)],
            None,
        )
        .unwrap();
        assert_eq!(r.disposition, ReportDisposition::Incomplete);
        assert_eq!(r.findings[1].verdict, CheckVerdict::Unchecked);
        assert_eq!(p.markdown(), before);
        let r = checker_report(
            &p,
            VerificationLevel::Checkpoints,
            CheckScope::Checkpoint(0),
            &[
                ev(&p, 0, CheckVerdict::Passed),
                ev(&p, 1, CheckVerdict::Passed),
            ],
            None,
        )
        .unwrap();
        assert_eq!(r.disposition, ReportDisposition::Proceed);
    }
    #[test]
    fn failed_verify_and_assert_have_distinct_policy() {
        let p = done();
        let e = [
            ev(&p, 0, CheckVerdict::Failed),
            ev(&p, 1, CheckVerdict::Passed),
        ];
        assert_eq!(
            checker_report(
                &p,
                VerificationLevel::Checkpoints,
                CheckScope::Checkpoint(0),
                &e,
                None
            )
            .unwrap()
            .disposition,
            ReportDisposition::Repair
        );
        let e = [
            ev(&p, 0, CheckVerdict::Passed),
            ev(&p, 1, CheckVerdict::Failed),
        ];
        assert_eq!(
            checker_report(
                &p,
                VerificationLevel::Checkpoints,
                CheckScope::Checkpoint(0),
                &e,
                None
            )
            .unwrap()
            .disposition,
            ReportDisposition::ProceedWithFailedAssertions
        );
        assert_eq!(
            checker_report(
                &p,
                VerificationLevel::Strict,
                CheckScope::Checkpoint(0),
                &e,
                None
            )
            .unwrap()
            .disposition,
            ReportDisposition::Halt
        );
    }
    #[test]
    fn levels_choose_checkpoint_and_final() {
        let p = done();
        for level in [VerificationLevel::Off, VerificationLevel::Final] {
            assert_eq!(
                checker_report(&p, level, CheckScope::Checkpoint(0), &[], None)
                    .unwrap()
                    .disposition,
                ReportDisposition::Skipped
            );
        }
        assert_eq!(
            checker_report(&p, VerificationLevel::Off, CheckScope::Final, &[], None)
                .unwrap()
                .disposition,
            ReportDisposition::Skipped
        );
        assert_eq!(
            checker_report(&p, VerificationLevel::Final, CheckScope::Final, &[], None)
                .unwrap()
                .disposition,
            ReportDisposition::Incomplete
        );
    }
    #[test]
    fn final_goal_and_unfinished_plan_are_not_falsely_passed() {
        let p = LivingMarkdownPlan::parse("- [ ] a\n").unwrap();
        assert_eq!(
            checker_report(
                &p,
                VerificationLevel::Final,
                CheckScope::Final,
                &[],
                Some(CheckVerdict::Passed)
            )
            .unwrap()
            .disposition,
            ReportDisposition::Incomplete
        );
        assert_eq!(
            checker_report(
                &p,
                VerificationLevel::Final,
                CheckScope::Final,
                &[],
                Some(CheckVerdict::Failed)
            )
            .unwrap()
            .disposition,
            ReportDisposition::GoalNotMet
        );
    }
    #[test]
    fn stale_duplicate_and_out_of_scope_evidence_rejected() {
        let mut p = done();
        let old = ev(&p, 0, CheckVerdict::Passed);
        p.set_status(1, MilestoneStatus::Active).unwrap();
        assert_eq!(
            checker_report(
                &p,
                VerificationLevel::Strict,
                CheckScope::Checkpoint(0),
                &[old],
                None
            ),
            Err(PlanError::InvalidEvidence)
        );
        let e = ev(&p, 0, CheckVerdict::Passed);
        assert_eq!(
            checker_report(
                &p,
                VerificationLevel::Strict,
                CheckScope::Checkpoint(0),
                &[e.clone(), e],
                None
            ),
            Err(PlanError::InvalidEvidence)
        );
        assert_eq!(
            checker_report(
                &p,
                VerificationLevel::Strict,
                CheckScope::Checkpoint(0),
                &[ev(&p, 3, CheckVerdict::Passed)],
                None
            ),
            Err(PlanError::InvalidEvidence)
        );
    }
    #[test]
    fn edit_review_is_advisory_but_tracks_drift() {
        let mut p = plan();
        let review=p.replace_markdown("- [ ] Renamed\n  - assert: matches\n- [ ] Publish\n  - [verify] posted\n- assert@end: final state\n").unwrap();
        assert!(review.advisory_review_recommended);
        assert!(review.removed_or_changed_checks > 0);
        assert!(p.markdown().contains("Renamed"));
    }
    #[test]
    fn status_only_edit_does_not_trigger_milestone_review() {
        let mut p = plan();
        let updated = p.markdown().replacen("- [ ] Setup", "- [x] Setup", 1);
        let r = p.replace_markdown(&updated).unwrap();
        assert!(!r.advisory_review_recommended);
    }
    #[test]
    fn continuous_loop_cannot_be_finished_or_deleted() {
        let mut p = LivingMarkdownPlan::parse("- [/] Monitor [Loop:continuous]\n").unwrap();
        assert_eq!(
            p.set_status(0, MilestoneStatus::Done),
            Err(PlanError::ContinuousLoopLocked)
        );
        assert_eq!(
            p.replace_markdown("- [ ] Other\n"),
            Err(PlanError::ContinuousLoopLocked)
        );
        assert!(matches!(
            LivingMarkdownPlan::parse("- [x] Monitor [Loop:continuous]\n"),
            Err(PlanError::ContinuousLoopLocked)
        ));
    }
    #[test]
    fn empty_checkpoint_is_skipped_not_verified() {
        let p = LivingMarkdownPlan::parse("- [x] done\n").unwrap();
        assert_eq!(
            checker_report(
                &p,
                VerificationLevel::Strict,
                CheckScope::Checkpoint(0),
                &[],
                None
            )
            .unwrap()
            .disposition,
            ReportDisposition::Skipped
        );
    }
    #[test]
    fn task_final_verdict_evidence_is_mandatory() {
        let mut p = plan();
        p.set_status(0, MilestoneStatus::Done).unwrap();
        p.set_status(1, MilestoneStatus::Done).unwrap();
        let evs: Vec<_> = p
            .checks()
            .iter()
            .map(|c| ev(&p, c.id, CheckVerdict::Passed))
            .collect();
        assert_eq!(
            checker_report(&p, VerificationLevel::Strict, CheckScope::Final, &evs, None)
                .unwrap()
                .disposition,
            ReportDisposition::Incomplete
        );
        assert_eq!(
            checker_report(
                &p,
                VerificationLevel::Strict,
                CheckScope::Final,
                &evs,
                Some(CheckVerdict::Passed)
            )
            .unwrap()
            .disposition,
            ReportDisposition::Proceed
        );
    }
}
