//! Gem 07 (Seal v8) — the 11 authenticated gem endpoints: every surgical gem of the
//! runtime becomes a typed, session-gated route over its pure domain engine.
//!
//! Contract of every handler here:
//! - `require_session` first — no gem mutates state without an authenticated citizen;
//! - one pure domain call (the gems ARE the domain — no re-implementations);
//! - an honest typed response (`kian_contracts::gems`) — a routing decision or a gate
//!   outcome is never dressed up as an execution promise.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::HeaderMap;
use base64::Engine as _;
use chrono::{DateTime, Utc};
use kian_agents::action_burst::{ActionBurstSequence, BurstAction, BurstStep, StateFingerprint};
use kian_agents::execution_profiles::{
    ExecutionProfile, ExplorerGroundingTier, UserLockedProfileConfig, VerificationLevel,
};
use kian_agents::plan_act_checkpoints::{AgentOperatingMode, KernelGuard, ToolEffect, plan_hash};
use kian_agents::proactive_recipes::MaironRecipe;
use kian_agents::safety_net::{
    ActionKind, BlockReason, EvidencePath, FinancialExposure, GateDecision, PreExecutionSafetyNet,
    ProposedAction, RiskAssessment, SafetyPolicy, StateSnapshot, TargetEvidence,
};
use kian_agents::swarm_canvas::{SwarmCanvasDag, SwarmError, SwarmTaskNode, SwarmWorker};
use kian_contracts::HttpFailure;
use kian_contracts::gems::{
    ActionBurstResponse, EpisodicNote, EpisodicRecallResponse, ExecutionProfileResponse,
    McpSessionResponse, MemoryFsExecResponse, PlanActVerifyResponse, RecipeEvaluateResponse,
    RecipeStepView, SafetyCheckResponse, SkillDistillerResponse, SwarmScheduleResponse,
    VoiceDispatchResponse,
};
use kian_hermes::skill_distiller::{
    DistillError, ProceduralSkillDistiller, TrajectoryStep, trajectory_rea_score,
};
use serde::Deserialize;

use crate::error::{ApiFailure, ApiResult};
use crate::handlers::parse_body;
use crate::middleware::require_session;
use crate::state::AppState;

fn invalid(message: &'static str) -> ApiFailure {
    let mut failure = HttpFailure::invalid_request(1);
    failure.message = message.to_string();
    ApiFailure::Http(failure)
}

// ── 1) agents/swarm-canvas/schedule ─────────────────────────────────────────────

/// Wire body — the domain types are already serde camelCase; the dag admission rules
/// (roles, capabilities, dependency closure) stay in the pure engine.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SwarmScheduleRequest {
    /// Canvas id (`sw:{...}` or any valid id).
    pub canvas_id: String,
    /// Minimum trusted REA score a worker needs to be dispatch-eligible.
    pub minimum_rea_score: u8,
    /// All tasks in `Pending` with no assignment.
    pub tasks: Vec<SwarmTaskNode>,
    /// The fleet with trusted REA scores.
    pub workers: Vec<SwarmWorker>,
}

fn map_swarm(err: SwarmError) -> ApiFailure {
    let message = match err {
        SwarmError::InvalidGraph | SwarmError::InvalidCapability => "invalid swarm graph",
        SwarmError::ScoreOutOfRange => "REA score out of range",
        SwarmError::DuplicateId => "duplicate worker or task id",
        SwarmError::UnknownDependency => "unknown dependency",
        SwarmError::CapacityExceeded => "handoff capacity exceeded",
        _ => "swarm scheduling refused",
    };
    invalid(message)
}

/// `POST /agents/swarm-canvas/schedule` — build the DAG, prove acyclicity, return the
/// structural waves and the ready dispatch set. Pure: nothing is executed here.
///
/// # Errors
/// 400 on any admission-rule violation (invalid graph, duplicate ids, unknown deps).
pub async fn swarm_canvas_schedule(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> ApiResult<Json<SwarmScheduleResponse>> {
    let _user = require_session(&state, &headers).await?;
    let req: SwarmScheduleRequest = parse_body(&body)?;
    let mut dag = SwarmCanvasDag::new(
        req.canvas_id.clone(),
        req.minimum_rea_score,
        req.tasks,
        req.workers,
    )
    .map_err(map_swarm)?;
    let waves = dag.topological_waves().map_err(map_swarm)?;
    let ready = dag.dispatch_ready();
    Ok(Json(SwarmScheduleResponse {
        canvas_id: req.canvas_id,
        ready_dispatches: ready
            .into_iter()
            .map(|d| kian_contracts::gems::ReadyDispatch {
                task_id: d.task_id,
                worker_id: d.worker_id,
            })
            .collect(),
        waves,
    }))
}

// ── 2) agents/execution-profile/evaluate ────────────────────────────────────────

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExecutionProfileRequest {
    /// `flash` or `{ "pro": { "verificationLevel": "off|final|checkpoints|strict" } }`.
    pub profile: ProfileWire,
    /// The tier the agent asks to run at (`flash|pro|ultra`).
    pub requested_tier: TierWire,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProfileWire {
    Flash,
    Pro {
        #[serde(rename = "verificationLevel")]
        verification_level: VerificationWire,
    },
}

#[derive(Debug, Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub enum VerificationWire {
    Off,
    Final,
    Checkpoints,
    Strict,
}

#[derive(Debug, Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub enum TierWire {
    Flash,
    Pro,
    Ultra,
}

/// `POST /agents/execution-profile/evaluate` — the user-locked profile → route +
/// grounding tier. An agent may never request a different tier than the user's lock.
///
/// # Errors
/// 400 on an unknown profile shape.
pub async fn execution_profile_evaluate(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> ApiResult<Json<ExecutionProfileResponse>> {
    let _user = require_session(&state, &headers).await?;
    let req: ExecutionProfileRequest = parse_body(&body)?;
    let (profile, _verification) = match req.profile {
        ProfileWire::Flash => (ExecutionProfile::Flash, None),
        ProfileWire::Pro { verification_level } => {
            let level = match verification_level {
                VerificationWire::Off => VerificationLevel::Off,
                VerificationWire::Final => VerificationLevel::Final,
                VerificationWire::Checkpoints => VerificationLevel::Checkpoints,
                VerificationWire::Strict => VerificationLevel::Strict,
            };
            (
                ExecutionProfile::Pro {
                    verification_level: level,
                },
                Some(level),
            )
        }
    };
    let requested = match req.requested_tier {
        TierWire::Flash => ExplorerGroundingTier::Flash,
        TierWire::Pro => ExplorerGroundingTier::Pro,
        TierWire::Ultra => ExplorerGroundingTier::Ultra,
    };
    let lock = UserLockedProfileConfig::new(profile, requested);
    let accepted = lock.agent_request_tier(requested).map_err(|_| {
        // the exact lock is the only accepted tier — a mismatch here is a wire bug, not policy
        invalid("grounding tier must equal the user lock")
    })?;
    let tier_name = |t: ExplorerGroundingTier| match t {
        ExplorerGroundingTier::Flash => "flash",
        ExplorerGroundingTier::Pro => "pro",
        ExplorerGroundingTier::Ultra => "ultra",
    };
    let (route, level_name) = match lock.route() {
        kian_agents::execution_profiles::ExecutionRoute::ReactiveObserveThinkAct => {
            ("reactive_observe_think_act", None)
        }
        kian_agents::execution_profiles::ExecutionRoute::PlannerOperator { verification } => {
            let name = match verification {
                VerificationLevel::Off => "off",
                VerificationLevel::Final => "final",
                VerificationLevel::Checkpoints => "checkpoints",
                VerificationLevel::Strict => "strict",
            };
            ("planner_operator", Some(name.to_owned()))
        }
    };
    Ok(Json(ExecutionProfileResponse {
        route: route.to_owned(),
        verification_level: level_name,
        accepted_tier: tier_name(accepted).to_owned(),
        requested_tier: tier_name(requested).to_owned(),
        tier_locked: true,
    }))
}

// ── 3) agents/safety-net/check ──────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SafetyCheckRequest {
    /// The proposed action (payload rides base64 — never logged).
    pub action: ProposedActionWire,
    /// The host-supplied evidence snapshot.
    pub snapshot: SnapshotWire,
    /// The fail-closed policy.
    pub policy: PolicyWire,
    /// The current host step counter.
    pub current_step: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProposedActionWire {
    pub action_id: String,
    /// `ui|tool|financial`.
    pub kind: String,
    pub target: String,
    pub expected_revision: u64,
    /// Base64 payload bytes.
    pub payload_base64: String,
    pub safe_description: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SnapshotWire {
    pub target: String,
    pub revision: u64,
    pub observed_at_step: u64,
    /// `found|missing|ambiguous|unavailable`.
    pub structural: String,
    pub fallback: String,
    pub risk: Option<RiskWire>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RiskWire {
    pub score: u32,
    pub financial: Option<FinancialWire>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FinancialWire {
    pub currency: String,
    pub total_minor_units: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PolicyWire {
    pub max_observation_age_steps: u64,
    pub max_risk_score: u32,
    pub financial_limit: Option<FinancialWire>,
}

fn evidence(s: &str) -> Option<TargetEvidence> {
    match s {
        "found" => Some(TargetEvidence::Found),
        "missing" => Some(TargetEvidence::Missing),
        "ambiguous" => Some(TargetEvidence::Ambiguous),
        "unavailable" => Some(TargetEvidence::Unavailable),
        _ => None,
    }
}

/// `POST /agents/safety-net/check` — pure fail-closed gate evaluation over the supplied
/// evidence. The decision is advisory to the host shell: the host executes or refuses.
///
/// # Errors
/// 400 on malformed evidence enums or payload base64.
pub async fn safety_net_check(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> ApiResult<Json<SafetyCheckResponse>> {
    let _user = require_session(&state, &headers).await?;
    let req: SafetyCheckRequest = parse_body(&body)?;
    let payload = base64::engine::general_purpose::STANDARD
        .decode(req.action.payload_base64.as_bytes())
        .map_err(|_| invalid("payloadBase64 is not valid base64"))?;
    let kind = match req.action.kind.as_str() {
        "ui" => ActionKind::Ui,
        "tool" => ActionKind::Tool,
        "financial" => ActionKind::Financial,
        _ => return Err(invalid("kind must be ui|tool|financial")),
    };
    let structural = evidence(&req.snapshot.structural).ok_or_else(|| {
        invalid("structural evidence must be found|missing|ambiguous|unavailable")
    })?;
    let fallback = evidence(&req.snapshot.fallback)
        .ok_or_else(|| invalid("fallback evidence must be found|missing|ambiguous|unavailable"))?;
    let financial = |w: &Option<FinancialWire>| {
        w.as_ref().map(|f| FinancialExposure {
            currency: f.currency.clone(),
            total_minor_units: f.total_minor_units,
        })
    };
    let state = StateSnapshot {
        target: req.snapshot.target.clone(),
        revision: req.snapshot.revision,
        observed_at_step: req.snapshot.observed_at_step,
        structural,
        fallback,
        risk: req.snapshot.risk.as_ref().map(|r| RiskAssessment {
            score: r.score,
            financial: financial(&r.financial),
        }),
    };
    let policy = SafetyPolicy {
        max_observation_age_steps: req.policy.max_observation_age_steps,
        max_risk_score: req.policy.max_risk_score,
        financial_limit: financial(&req.policy.financial_limit),
    };
    let action = ProposedAction {
        action_id: req.action.action_id.clone(),
        kind,
        target: req.action.target.clone(),
        expected_revision: req.action.expected_revision,
        payload,
        safe_description: req.action.safe_description.clone(),
    };
    let decision = PreExecutionSafetyNet::new(policy).evaluate(&action, &state, req.current_step);
    let response = match decision {
        GateDecision::Allow(path) => {
            let (path_name, detail) = match path {
                EvidencePath::Structural => ("structural", "allowed on structural evidence"),
                EvidencePath::Fallback => ("fallback", "allowed on fallback evidence"),
            };
            SafetyCheckResponse {
                decision: "allow".to_owned(),
                detail: detail.to_owned(),
                evidence_path: Some(path_name.to_owned()),
            }
        }
        GateDecision::Block(reason) => {
            let name = match reason {
                BlockReason::InvalidAction => "invalid_action",
                BlockReason::InspectionUnavailable => "inspection_unavailable",
                BlockReason::TargetMismatch => "target_mismatch",
                BlockReason::RevisionMismatch => "revision_mismatch",
                BlockReason::StaleObservation => "stale_observation",
                BlockReason::TargetMissing => "target_missing",
                BlockReason::TargetAmbiguous => "target_ambiguous",
                BlockReason::TargetUnavailable => "target_unavailable",
                BlockReason::RiskUnavailable => "risk_unavailable",
                BlockReason::RiskExceeded => "risk_exceeded",
                BlockReason::FinancialRiskMissing => "financial_risk_missing",
                BlockReason::FinancialCurrencyMismatch => "financial_currency_mismatch",
                BlockReason::FinancialLimitExceeded => "financial_limit_exceeded",
                BlockReason::UnexpectedFinancialRisk => "unexpected_financial_risk",
            };
            SafetyCheckResponse {
                decision: "block".to_owned(),
                detail: name.to_owned(),
                evidence_path: None,
            }
        }
    };
    Ok(Json(response))
}

// ── 4) agents/action-burst/validate ─────────────────────────────────────────────

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ActionBurstRequest {
    /// Hex SHA-256 of the state the burst starts from.
    pub initial_state_sha256: String,
    /// The ordered steps (first step must be zero-delay).
    pub steps: Vec<BurstStepWire>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BurstStepWire {
    pub action: BurstActionWire,
    pub delay_before_ms: u64,
    /// Hex SHA-256 of the expected post-state.
    pub expected_post_state_sha256: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BurstActionWire {
    pub action_id: String,
    pub name: String,
    pub payload_base64: String,
}

fn hex32(s: &str) -> Option<[u8; 32]> {
    let bytes = hex::decode(s).ok()?;
    bytes.try_into().ok()
}

/// `POST /agents/action-burst/validate` — build (and therefore fully validate) the
/// locked burst sequence without executing it. Fingerprint pinning stays host-side.
///
/// # Errors
/// 400 on any burst admission rule (empty, delays, duplicates, invalid hex).
pub async fn action_burst_validate(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> ApiResult<Json<ActionBurstResponse>> {
    let _user = require_session(&state, &headers).await?;
    let req: ActionBurstRequest = parse_body(&body)?;
    let initial = hex32(&req.initial_state_sha256)
        .ok_or_else(|| invalid("initialStateSha256 must be 64 hex chars"))?;
    let mut steps = Vec::with_capacity(req.steps.len());
    for step in &req.steps {
        let payload = base64::engine::general_purpose::STANDARD
            .decode(step.action.payload_base64.as_bytes())
            .map_err(|_| invalid("action payloadBase64 is not valid base64"))?;
        let expected = hex32(&step.expected_post_state_sha256)
            .ok_or_else(|| invalid("expectedPostStateSha256 must be 64 hex chars"))?;
        steps.push(BurstStep {
            action: BurstAction {
                action_id: step.action.action_id.clone(),
                name: step.action.name.clone(),
                payload,
            },
            delay_before_ms: step.delay_before_ms,
            expected_post_state: StateFingerprint(expected),
        });
    }
    let sequence = ActionBurstSequence::new(StateFingerprint(initial), steps)
        .map_err(|_| invalid("burst refused: empty, delayed head, duplicate ids, or size caps"))?;
    let first = sequence
        .steps()
        .first()
        .map_or_else(String::new, |s| s.action.action_id.clone());
    let final_state = sequence
        .steps()
        .last()
        .map_or_else(String::new, |s| hex::encode(s.expected_post_state.0));
    Ok(Json(ActionBurstResponse {
        accepted: true,
        step_count: sequence.steps().len(),
        first_action_id: first,
        final_state_sha256: final_state,
    }))
}

// ── 5) agents/plan-act/verify ───────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlanActVerifyRequest {
    /// `plan` (read-only mode) or `act` (authorized mode with a plan hash).
    pub mode: String,
    /// The active plan bytes (base64).
    pub plan_base64: String,
    /// The approved plan hash for act mode (hex).
    pub approved_plan_hash: Option<String>,
    /// `read_only|mutating|unknown` — the host's honest tool classification.
    pub tool_effect: String,
}

/// `POST /agents/plan-act/verify` — the kernel guard decision for one classified tool
/// call under the current operating mode, plus the canonical plan hash.
///
/// # Errors
/// 400 on malformed base64/hex.
pub async fn plan_act_verify(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> ApiResult<Json<PlanActVerifyResponse>> {
    let _user = require_session(&state, &headers).await?;
    let req: PlanActVerifyRequest = parse_body(&body)?;
    let plan = base64::engine::general_purpose::STANDARD
        .decode(req.plan_base64.as_bytes())
        .map_err(|_| invalid("planBase64 is not valid base64"))?;
    let canonical = plan_hash(&plan);
    let effect = match req.tool_effect.as_str() {
        "read_only" => ToolEffect::ReadOnly,
        "mutating" => ToolEffect::Mutating,
        _ => ToolEffect::Unknown,
    };
    let mode = match req.mode.as_str() {
        "plan" => AgentOperatingMode::PlanReadOnly,
        "act" => {
            let hash = req.approved_plan_hash.clone().unwrap_or_default();
            AgentOperatingMode::ActAuthorized {
                approved_plan_hash: hash,
            }
        }
        _ => return Err(invalid("mode must be plan|act")),
    };
    match KernelGuard::authorize(&mode, &plan, effect) {
        Ok(()) => Ok(Json(PlanActVerifyResponse {
            authorized: true,
            plan_hash: Some(canonical),
            reason: None,
        })),
        Err(err) => {
            let reason = match err {
                kian_agents::plan_act_checkpoints::GuardError::UnknownEffect => {
                    "the tool effect is honestly unknown — refuse"
                }
                kian_agents::plan_act_checkpoints::GuardError::MutationInPlanMode => {
                    "mutations are refused in plan mode"
                }
                kian_agents::plan_act_checkpoints::GuardError::InvalidPlan => {
                    "the active plan is empty or oversized"
                }
                kian_agents::plan_act_checkpoints::GuardError::PlanHashDrift => {
                    "the approved hash drifted from the active plan"
                }
            };
            Ok(Json(PlanActVerifyResponse {
                authorized: false,
                plan_hash: Some(canonical),
                reason: Some(reason.to_owned()),
            }))
        }
    }
}

// ── 6) agents/proactive-recipes/evaluate ────────────────────────────────────────

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecipeEvaluateRequest {
    /// The MAIRON recipe schema (`snake_case` domain field names).
    pub recipe: MaironRecipe,
    /// The caller-supplied parameter values.
    pub supplied: BTreeMap<String, String>,
    /// ISO-8601 instant to evaluate due-ness at (defaults to server now).
    pub now_iso: Option<String>,
}

/// `POST /agents/proactive-recipes/evaluate` — prepare the recipe (cron + parameters)
/// and evaluate due-ness at one whole second. Nothing is scheduled or executed here.
///
/// # Errors
/// 400 on invalid recipes, unknown parameters, or an unaligned timestamp.
pub async fn proactive_recipes_evaluate(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> ApiResult<Json<RecipeEvaluateResponse>> {
    let _user = require_session(&state, &headers).await?;
    let req: RecipeEvaluateRequest = parse_body(&body)?;
    let prepared = req.recipe.prepare(&req.supplied).map_err(|_| {
        invalid("recipe refused: invalid schema, unknown/missing parameters, or bad cron")
    })?;
    let now = match &req.now_iso {
        Some(iso) => DateTime::parse_from_rfc3339(iso)
            .map_err(|_| invalid("nowIso is not RFC-3339"))?
            .with_timezone(&Utc),
        None => Utc::now(),
    };
    let due = prepared
        .is_due_utc(now)
        .map_err(|_| invalid("cron evaluation failed"))?;
    Ok(Json(RecipeEvaluateResponse {
        recipe_id: prepared.recipe().id.clone(),
        steps: prepared
            .steps()
            .iter()
            .map(|s| RecipeStepView {
                tool: s.tool.clone(),
                instruction: s.instruction.clone(),
            })
            .collect(),
        due_utc: due,
        require_approval: prepared.recipe().require_approval,
    }))
}

// ── 7) agents/mcp-session/validate ──────────────────────────────────────────────

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpSessionRequest {
    /// The JSON tool schema to sanitize.
    pub schema: serde_json::Value,
}

/// `POST /agents/mcp-session/validate` — sanitize a tool schema through the session
/// registry's sanitizer (depth/size/regex caps). The sanitized form is what a session
/// would be admitted against.
///
/// # Errors
/// 400 on a non-object body.
pub async fn mcp_session_validate(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> ApiResult<Json<McpSessionResponse>> {
    let _user = require_session(&state, &headers).await?;
    let req: McpSessionRequest = parse_body(&body)?;
    match kian_agents::mcp_session_registry::sanitize_schema(&req.schema) {
        Ok(sanitized) => Ok(Json(McpSessionResponse {
            valid: true,
            sanitized,
            reason: None,
        })),
        Err(err) => Ok(Json(McpSessionResponse {
            valid: false,
            sanitized: serde_json::Value::Null,
            reason: Some(format!("schema refused: {err:?}")),
        })),
    }
}

// ── 8) hermes/skill-distiller/evaluate ──────────────────────────────────────────

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SkillDistillerRequest {
    /// The trajectory steps (`user`/`assistant`/`tool_call`/`tool_result`).
    pub steps: Vec<TrajectoryStep>,
    /// The REA gate (default 85, hard-capped at 100).
    pub min_rea_score: Option<u32>,
}

/// `POST /hermes/skill-distiller/evaluate` — the trajectory REA gate + distillation
/// outcome. Acceptance forges a skill; a low score is an honest rejection.
///
/// # Errors
/// 400 on empty trajectories, a missing user intent, or no action steps.
pub async fn skill_distiller_evaluate(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> ApiResult<Json<SkillDistillerResponse>> {
    let _user = require_session(&state, &headers).await?;
    let req: SkillDistillerRequest = parse_body(&body)?;
    let score = trajectory_rea_score(&req.steps);
    let gate = req.min_rea_score.unwrap_or(85);
    match ProceduralSkillDistiller::distill_from_trajectory(&req.steps, gate) {
        Ok(Some(skill)) => Ok(Json(SkillDistillerResponse {
            rea_score: score,
            accepted: true,
            skill_slug: Some(skill.slug),
            skill_version: Some(skill.version.to_string()),
        })),
        Ok(None) => Ok(Json(SkillDistillerResponse {
            rea_score: score,
            accepted: false,
            skill_slug: None,
            skill_version: None,
        })),
        Err(DistillError::EmptyTrajectory) => Err(invalid("trajectory is empty")),
        Err(DistillError::NoUserIntent) => Err(invalid("trajectory has no user intent turn")),
        Err(_) => Err(invalid("trajectory has no action steps to distill")),
    }
}

// ── 9) hermes/episodic-recall/query ─────────────────────────────────────────────

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EpisodicRecallRequest {
    /// Layer to query (`episodic` only in this surface).
    pub layer: Option<String>,
    /// Result cap (1..=100).
    pub limit: Option<i64>,
}

/// `POST /hermes/episodic-recall/query` — the session caller's episodic memory notes.
/// The scope is forced to the caller — no citizen reads another citizen's memory.
///
/// # Errors
/// 500 SQL.
pub async fn episodic_recall_query(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> ApiResult<Json<EpisodicRecallResponse>> {
    let user = require_session(&state, &headers).await?;
    let req: EpisodicRecallRequest = parse_body(&body)?;
    let layer = match req.layer.as_deref() {
        None | Some("episodic") => Some("episodic"),
        Some(_) => return Err(invalid("only the episodic layer is served here")),
    };
    let limit = req.limit.unwrap_or(20).clamp(1, 100);
    let notes: Vec<(String, String, String)> = state
        .store
        .list_memory_notes(&user.id, layer, limit)
        .await
        .map_err(ApiFailure::from)?;
    Ok(Json(EpisodicRecallResponse {
        scope: user.id.clone(),
        layer: "episodic".to_owned(),
        items: notes
            .into_iter()
            .map(|(id, layer, content)| EpisodicNote { id, layer, content })
            .collect(),
    }))
}

// ── 10) hermes/memory-fs/exec ───────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MemoryFsExecRequest {
    /// `read|create|ls|history`.
    pub op: String,
    /// The memory path (for read/create/history).
    pub path: Option<String>,
    /// The content (for create).
    pub content: Option<String>,
    /// The prefix (for ls).
    pub prefix: Option<String>,
}

/// `POST /hermes/memory-fs/exec` — one scoped virtual-memory operation. The scope is
/// the session caller; traversal/alias paths are rejected by the engine itself.
///
/// # Errors
/// 400 unknown op / missing path; 422 engine refusals; 500 SQL.
pub async fn memory_fs_exec(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> ApiResult<Json<MemoryFsExecResponse>> {
    let user = require_session(&state, &headers).await?;
    let req: MemoryFsExecRequest = parse_body(&body)?;
    let fs =
        kian_db::virtual_memory_fs::VirtualMemoryFs::open(state.store.pool_ref().clone(), &user.id)
            .await
            .map_err(|_: kian_db::virtual_memory_fs::MemoryFsError| {
                invalid("memory-fs operation refused")
            })?;
    match req.op.as_str() {
        "read" => {
            let path = req
                .path
                .as_deref()
                .ok_or_else(|| invalid("path is required"))?;
            let record =
                fs.read(path)
                    .await
                    .map_err(|_: kian_db::virtual_memory_fs::MemoryFsError| {
                        invalid("memory-fs read refused")
                    })?;
            Ok(Json(MemoryFsExecResponse {
                op: "read".to_owned(),
                path: record.path,
                content: Some(record.content),
                tree: None,
                revision: Some(u64::try_from(record.revision_id).unwrap_or(0)),
            }))
        }
        "create" => {
            let path = req
                .path
                .as_deref()
                .ok_or_else(|| invalid("path is required"))?;
            let content = req
                .content
                .as_deref()
                .ok_or_else(|| invalid("content is required"))?;
            let record = fs.create(path, content).await.map_err(
                |_: kian_db::virtual_memory_fs::MemoryFsError| invalid("memory-fs create refused"),
            )?;
            Ok(Json(MemoryFsExecResponse {
                op: "create".to_owned(),
                path: record.path,
                content: Some(record.content),
                tree: None,
                revision: Some(u64::try_from(record.revision_id).unwrap_or(0)),
            }))
        }
        "ls" => {
            let prefix = req.prefix.as_deref().unwrap_or("");
            let tree = fs.memory_tree_ls(prefix).await.map_err(
                |_: kian_db::virtual_memory_fs::MemoryFsError| invalid("memory-fs ls refused"),
            )?;
            Ok(Json(MemoryFsExecResponse {
                op: "ls".to_owned(),
                path: prefix.to_owned(),
                content: None,
                tree: Some(tree),
                revision: None,
            }))
        }
        "history" => {
            let path = req
                .path
                .as_deref()
                .ok_or_else(|| invalid("path is required"))?;
            let revisions = fs.history(path).await.map_err(
                |_: kian_db::virtual_memory_fs::MemoryFsError| invalid("memory-fs history refused"),
            )?;
            Ok(Json(MemoryFsExecResponse {
                op: "history".to_owned(),
                path: path.to_owned(),
                content: None,
                tree: None,
                revision: Some(revisions.len() as u64),
            }))
        }
        _ => Err(invalid("op must be read|create|ls|history")),
    }
}

// ── 11) hermes/voice-dispatch ───────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceDispatchRequest {
    /// Platform channel (`telegram`, `discord`, ...).
    pub channel: String,
    pub sender_id: String,
    pub chat_id: String,
    pub media_id: String,
    /// Optional declared mime/filename/caption (never trusted for content typing).
    pub mime: Option<String>,
    pub filename: Option<String>,
    pub caption: Option<String>,
    /// Base64 audio bytes when the caller inlines the media.
    pub audio_base64: Option<String>,
}

/// `POST /hermes/voice-dispatch` — route one voice turn through the real pipeline
/// (multimodal `inlineData` STT → trinity reply → honest text fallback). A Gemini slot
/// (`...generativelanguage.googleapis.com` URL base) is required; absent one, the
/// endpoint is honestly disabled.
///
/// # Errors
/// 400 missing/invalid media; 503 `VOICE_BACKEND_DISABLED` without a Gemini slot.
#[allow(clippy::too_many_lines)] // the pipeline decision matrix is one coherent read
pub async fn voice_dispatch(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> ApiResult<Json<VoiceDispatchResponse>> {
    let _user = require_session(&state, &headers).await?;
    let req: VoiceDispatchRequest = parse_body(&body)?;
    let audio_b64 = req.audio_base64.clone().ok_or_else(|| {
        invalid("audioBase64 is required — the pipeline never fetches media by reference")
    })?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(audio_b64.as_bytes())
        .map_err(|_| invalid("audioBase64 is not valid base64"))?;
    let update = kian_bot::voice_dispatch::VoiceUpdate::multi_im(
        &req.channel,
        &req.sender_id,
        &req.chat_id,
        &req.media_id,
    )
    .ok_or_else(|| invalid("channel/sender/chat/media ids must be non-empty"))?;
    let mut update = update;
    update.mime = req.mime.clone();
    update.filename = req.filename.clone();
    update.caption = req.caption.clone();

    // the Gemini credential: a configured slot whose URL base IS the Gemini endpoint
    let slot = state
        .config
        .ai
        .slots
        .iter()
        .find(|s| s.url.contains("generativelanguage.googleapis.com"));
    let Some(slot) = slot else {
        let mut failure = HttpFailure::db_down();
        failure.status = 503;
        failure.code = "VOICE_BACKEND_DISABLED".to_string();
        failure.message =
            "no Gemini slot is configured — voice dispatch is honestly disabled".to_string();
        return Err(ApiFailure::Http(failure));
    };
    let backend = kian_bot::voice_backend::GeminiVoiceBackend::new(
        ReqwestGeminiPort,
        kian_bot::voice_backend::DEFAULT_GEMINI_VOICE_MODEL,
        slot.key.clone(),
    );
    let mut budget = kian_ai::media_loop::VoiceBudget::new(64, 0)
        .map_err(|_| invalid("voice budget is unavailable"))?;
    let costs = kian_ai::media_loop::VoiceCosts {
        stt: 2,
        trinity: 2,
        tts: 2,
    };
    let action = kian_bot::voice_dispatch::dispatch_voice(
        &backend,
        &update,
        bytes,
        &mut budget,
        costs,
        kian_ai::media_loop::VoiceProfile::Ara,
        false,
    )
    .await;
    let response = match action {
        Ok(kian_bot::voice_dispatch::VoiceDispatchAction::Voice { text, .. }) => {
            VoiceDispatchResponse {
                action: "voice".to_owned(),
                text: Some(text),
                fallback_reason: None,
                caption: None,
            }
        }
        Ok(kian_bot::voice_dispatch::VoiceDispatchAction::Text { text, reason }) => {
            let reason = match reason {
                kian_ai::media_loop::TextFallback::Bandwidth => "bandwidth",
                kian_ai::media_loop::TextFallback::TtsBudget => "tts_budget",
                kian_ai::media_loop::TextFallback::TtsUnavailable => "tts_unavailable",
            };
            VoiceDispatchResponse {
                action: "text".to_owned(),
                text: Some(text),
                fallback_reason: Some(reason.to_owned()),
                caption: None,
            }
        }
        Ok(kian_bot::voice_dispatch::VoiceDispatchAction::UseTextInput { caption }) => {
            VoiceDispatchResponse {
                action: "use_text_input".to_owned(),
                text: None,
                fallback_reason: None,
                caption,
            }
        }
        Err(
            kian_ai::media_loop::MediaError::Budget
            | kian_ai::media_loop::MediaError::Stt
            | kian_ai::media_loop::MediaError::Trinity
            | kian_ai::media_loop::MediaError::EmptyText,
        ) => VoiceDispatchResponse {
            action: "use_text_input".to_owned(),
            text: None,
            fallback_reason: None,
            caption: update.caption.clone(),
        },
        Err(_) => return Err(invalid("voice payload refused by the pipeline")),
    };
    Ok(Json(response))
}

/// The server-shell Gemini transport port — reqwest with the header-only key contract.
struct ReqwestGeminiPort;

impl kian_bot::voice_backend::GeminiMediaPort for ReqwestGeminiPort {
    async fn generate_content(
        &self,
        model: &str,
        api_key: &str,
        body: &kian_ai::gemini_adapter::GeminiGenerateContentBody,
    ) -> Result<String, String> {
        let endpoint = kian_ai::gemini_adapter::generate_content_endpoint(model);
        let client = reqwest::Client::new();
        let res = client
            .post(endpoint)
            .header(kian_ai::gemini_adapter::API_KEY_HEADER, api_key)
            .header(
                kian_ai::gemini_adapter::CONTENT_TYPE_HEADER.0,
                kian_ai::gemini_adapter::CONTENT_TYPE_HEADER.1,
            )
            .json(body)
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let status = res.status();
        let text = res.text().await.map_err(|e| e.to_string())?;
        if !status.is_success() {
            return Err(format!("gemini status {status}"));
        }
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::Router;
    use axum::body::Body;
    use axum::http::Request;
    use kian_contracts::make_test_init_data;
    use kian_db::V3Store;
    use serde_json::json;
    use tower::ServiceExt;

    const BOT: &str = "123456:TEST-BOT-TOKEN-M4";

    async fn app() -> Router {
        let store = V3Store::connect_in_memory().await.unwrap();
        store.migrate().await.unwrap();
        store.ensure_system_accounts().await.unwrap();
        let mut cfg = crate::config::ServerConfig::base();
        cfg.bot_token = Some(BOT.to_owned());
        crate::routes::build_router(crate::state::AppState::new(store, cfg).shared())
    }

    async fn token(app: &Router) -> String {
        let init_data = make_test_init_data(BOT, "777", Some("gemuser"));
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/telegram")
                    .body(Body::from(json!({ "initData": init_data }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status().as_u16(), 201, "gem session must mint");
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        serde_json::from_slice::<serde_json::Value>(&bytes).unwrap()["token"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    async fn post_json(
        app: &Router,
        path: &str,
        token: Option<&str>,
        body: &str,
    ) -> axum::response::Response {
        let mut builder = Request::builder()
            .method("POST")
            .uri(path)
            .header("content-type", "application/json");
        if let Some(t) = token {
            builder = builder.header("authorization", format!("Bearer {t}"));
        }
        app.clone()
            .oneshot(builder.body(Body::from(body.to_owned())).unwrap())
            .await
            .unwrap()
    }

    async fn body_json(res: axum::response::Response) -> serde_json::Value {
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    #[tokio::test]
    async fn swarm_schedule_builds_waves_and_ready_dispatches() {
        let app = app().await;
        let tok = token(&app).await;
        let body = json!({
            "canvasId": "sw-test",
            "minimumReaScore": 85,
            "workers": [
                {"id": "w1", "role": "architectCoder", "reaScore": 92},
                {"id": "w2", "role": "researchSynthesizer", "reaScore": 88}
            ],
            "tasks": [
                {"id": "t1", "title": "Root task", "role": "architectCoder", "capability": "codeSynthesis", "dependencies": [], "status": "pending", "assignedWorkerId": null},
                {"id": "t2", "title": "Dependent task", "role": "researchSynthesizer", "capability": "documentSynthesis", "dependencies": ["t1"], "status": "pending", "assignedWorkerId": null}
            ]
        })
        .to_string();
        let res = post_json(
            &app,
            "/api/v1/agents/swarm-canvas/schedule",
            Some(&tok),
            &body,
        )
        .await;
        assert_eq!(res.status().as_u16(), 200);
        let v = body_json(res).await;
        assert_eq!(
            v["waves"].as_array().unwrap().len(),
            2,
            "two topological waves"
        );
        assert_eq!(
            v["readyDispatches"].as_array().unwrap().len(),
            1,
            "only the root dispatches first"
        );
    }

    #[tokio::test]
    async fn swarm_schedule_rejects_duplicate_worker_id() {
        let app = app().await;
        let tok = token(&app).await;
        let body = json!({
            "canvasId": "sw-dup",
            "minimumReaScore": 85,
            "workers": [
                {"id": "w1", "role": "architectCoder", "reaScore": 92},
                {"id": "w1", "role": "limbOperator", "reaScore": 90}
            ],
            "tasks": [
                {"id": "t1", "title": "Solo", "role": "architectCoder", "capability": "codeSynthesis", "dependencies": [], "status": "pending", "assignedWorkerId": null}
            ]
        })
        .to_string();
        let res = post_json(
            &app,
            "/api/v1/agents/swarm-canvas/schedule",
            Some(&tok),
            &body,
        )
        .await;
        assert_eq!(
            res.status().as_u16(),
            400,
            "duplicate ids must refuse admission"
        );
    }

    #[tokio::test]
    async fn execution_profile_flash_routes_reactive() {
        let app = app().await;
        let tok = token(&app).await;
        let body = json!({"profile": "flash", "requestedTier": "pro"}).to_string();
        let res = post_json(
            &app,
            "/api/v1/agents/execution-profile/evaluate",
            Some(&tok),
            &body,
        )
        .await;
        assert_eq!(res.status().as_u16(), 200);
        let v = body_json(res).await;
        assert_eq!(v["route"], "reactive_observe_think_act");
        assert_eq!(v["acceptedTier"], "pro");
        assert_eq!(v["tierLocked"], true);
    }

    #[tokio::test]
    async fn execution_profile_pro_planner_carries_verification() {
        let app = app().await;
        let tok = token(&app).await;
        let body = json!({
            "profile": {"pro": {"verificationLevel": "strict"}},
            "requestedTier": "ultra"
        })
        .to_string();
        let res = post_json(
            &app,
            "/api/v1/agents/execution-profile/evaluate",
            Some(&tok),
            &body,
        )
        .await;
        assert_eq!(res.status().as_u16(), 200);
        let v = body_json(res).await;
        assert_eq!(v["route"], "planner_operator");
        assert_eq!(v["verificationLevel"], "strict");
        assert_eq!(v["acceptedTier"], "ultra");
    }

    #[tokio::test]
    async fn safety_check_allows_structural_evidence() {
        let app = app().await;
        let tok = token(&app).await;
        let body = json!({
            "action": {
                "actionId": "act:1", "kind": "tool", "target": "dom#price",
                "expectedRevision": 7, "payloadBase64": "aGVsbG8=", "safeDescription": "read price"
            },
            "snapshot": {
                "target": "dom#price", "revision": 7, "observedAtStep": 5,
                "structural": "found", "fallback": "missing",
                "risk": {"score": 10, "financial": null}
            },
            "policy": {"maxObservationAgeSteps": 10, "maxRiskScore": 50, "financialLimit": null},
            "currentStep": 8
        })
        .to_string();
        let res = post_json(&app, "/api/v1/agents/safety-net/check", Some(&tok), &body).await;
        assert_eq!(res.status().as_u16(), 200);
        let v = body_json(res).await;
        assert_eq!(v["decision"], "allow");
        assert_eq!(v["evidencePath"], "structural");
    }

    #[tokio::test]
    async fn safety_check_blocks_revision_mismatch() {
        let app = app().await;
        let tok = token(&app).await;
        let body = json!({
            "action": {
                "actionId": "act:2", "kind": "tool", "target": "dom#price",
                "expectedRevision": 9, "payloadBase64": "aGVsbG8=", "safeDescription": "stale write"
            },
            "snapshot": {
                "target": "dom#price", "revision": 7, "observedAtStep": 5,
                "structural": "found", "fallback": "missing",
                "risk": {"score": 10, "financial": null}
            },
            "policy": {"maxObservationAgeSteps": 10, "maxRiskScore": 50, "financialLimit": null},
            "currentStep": 8
        })
        .to_string();
        let res = post_json(&app, "/api/v1/agents/safety-net/check", Some(&tok), &body).await;
        assert_eq!(res.status().as_u16(), 200);
        let v = body_json(res).await;
        assert_eq!(v["decision"], "block");
        assert_eq!(v["detail"], "revision_mismatch");
    }

    #[tokio::test]
    async fn action_burst_validates_and_locks_steps() {
        let app = app().await;
        let tok = token(&app).await;
        let s1 = "aa".repeat(32);
        let s2 = "bb".repeat(32);
        let body = json!({
            "initialStateSha256": s1,
            "steps": [
                {"action": {"actionId": "a1", "name": "open", "payloadBase64": ""}, "delayBeforeMs": 0, "expectedPostStateSha256": s2},
                {"action": {"actionId": "a2", "name": "close", "payloadBase64": ""}, "delayBeforeMs": 50, "expectedPostStateSha256": s1}
            ]
        })
        .to_string();
        let res = post_json(
            &app,
            "/api/v1/agents/action-burst/validate",
            Some(&tok),
            &body,
        )
        .await;
        assert_eq!(res.status().as_u16(), 200);
        let v = body_json(res).await;
        assert_eq!(v["accepted"], true);
        assert_eq!(v["stepCount"], 2);
        assert_eq!(v["firstActionId"], "a1");
        assert_eq!(v["finalStateSha256"], s1);
    }

    #[tokio::test]
    async fn action_burst_rejects_delayed_head() {
        let app = app().await;
        let tok = token(&app).await;
        let s1 = "aa".repeat(32);
        let body = json!({
            "initialStateSha256": s1,
            "steps": [
                {"action": {"actionId": "a1", "name": "late", "payloadBase64": ""}, "delayBeforeMs": 40, "expectedPostStateSha256": s1}
            ]
        })
        .to_string();
        let res = post_json(
            &app,
            "/api/v1/agents/action-burst/validate",
            Some(&tok),
            &body,
        )
        .await;
        assert_eq!(
            res.status().as_u16(),
            400,
            "the head step must be zero-delay"
        );
    }

    #[tokio::test]
    async fn plan_act_read_only_always_authorizes() {
        let app = app().await;
        let tok = token(&app).await;
        let plan_base64 = base64::engine::general_purpose::STANDARD.encode(b"plan bytes");
        let body = json!({"mode": "plan", "planBase64": plan_base64, "toolEffect": "read_only"})
            .to_string();
        let res = post_json(&app, "/api/v1/agents/plan-act/verify", Some(&tok), &body).await;
        assert_eq!(res.status().as_u16(), 200);
        let v = body_json(res).await;
        assert_eq!(v["authorized"], true);
        assert_eq!(v["planHash"].as_str().unwrap().len(), 64);
    }

    #[tokio::test]
    async fn plan_act_hash_drift_is_refused() {
        let app = app().await;
        let tok = token(&app).await;
        let plan_base64 = base64::engine::general_purpose::STANDARD.encode(b"plan bytes");
        let drift = "cd".repeat(32);
        let body = json!({
            "mode": "act", "planBase64": plan_base64,
            "approvedPlanHash": drift, "toolEffect": "mutating"
        })
        .to_string();
        let res = post_json(&app, "/api/v1/agents/plan-act/verify", Some(&tok), &body).await;
        assert_eq!(res.status().as_u16(), 200);
        let v = body_json(res).await;
        assert_eq!(v["authorized"], false, "hash drift must refuse");
        assert!(v["reason"].as_str().unwrap().contains("drift"));
    }

    #[tokio::test]
    async fn recipe_prepares_steps_and_evaluates_due() {
        let app = app().await;
        let tok = token(&app).await;
        let body = json!({
            "recipe": {
                "id": "daily-brief", "title": "Morning brief", "version": "1",
                "schedule_cron": "0 7 * * *",
                "parameters": {"topic": {"required": true, "default": null}},
                "steps": [{"tool": "hermes_chat", "instruction": "Summarize {{topic}} for today"}],
                "max_budget_micro_usd": 1000, "require_approval": true
            },
            "supplied": {"topic": "the ledger"},
            "nowIso": "2026-11-30T07:00:00Z"
        })
        .to_string();
        let res = post_json(
            &app,
            "/api/v1/agents/proactive-recipes/evaluate",
            Some(&tok),
            &body,
        )
        .await;
        assert_eq!(res.status().as_u16(), 200);
        let v = body_json(res).await;
        assert_eq!(v["dueUtc"], true);
        assert_eq!(
            v["steps"][0]["instruction"],
            "Summarize the ledger for today"
        );
        assert_eq!(v["requireApproval"], true);
    }

    #[tokio::test]
    async fn recipe_rejects_unknown_parameter() {
        let app = app().await;
        let tok = token(&app).await;
        let body = json!({
            "recipe": {
                "id": "daily-brief", "title": "Morning brief", "version": "1",
                "schedule_cron": "0 7 * * *",
                "parameters": {"topic": {"required": true, "default": null}},
                "steps": [{"tool": "hermes_chat", "instruction": "Summarize {topic}"}],
                "max_budget_micro_usd": 1000, "require_approval": false
            },
            "supplied": {"mystery": "x"}
        })
        .to_string();
        let res = post_json(
            &app,
            "/api/v1/agents/proactive-recipes/evaluate",
            Some(&tok),
            &body,
        )
        .await;
        assert_eq!(res.status().as_u16(), 400, "unknown parameters must refuse");
    }

    #[tokio::test]
    async fn mcp_schema_validates_clean_schema() {
        let app = app().await;
        let tok = token(&app).await;
        let body = json!({
            "schema": {"type": "object", "properties": {"name": {"type": "string"}}, "required": ["name"]}
        })
        .to_string();
        let res = post_json(
            &app,
            "/api/v1/agents/mcp-session/validate",
            Some(&tok),
            &body,
        )
        .await;
        assert_eq!(res.status().as_u16(), 200);
        let v = body_json(res).await;
        assert_eq!(
            v["valid"], true,
            "a clean schema survives sanitization unchanged"
        );
        assert_eq!(v["sanitized"]["type"], "object");
    }

    #[tokio::test]
    async fn skill_distiller_accepts_passing_trajectory() {
        let app = app().await;
        let tok = token(&app).await;
        let body = json!({
            "minReaScore": 10,
            "steps": [
                {"role": "user", "content": "check the wallet balance for the citizen", "toolName": null, "ok": true},
                {"role": "tool_call", "content": "invoke", "toolName": "wallet.balance", "ok": true},
                {"role": "tool_result", "content": "1000 Din", "toolName": "wallet.balance", "ok": true},
                {"role": "assistant", "content": "balance is 1000 Din, verified against the ledger", "toolName": null, "ok": true}
            ]
        })
        .to_string();
        let res = post_json(
            &app,
            "/api/v1/hermes/skill-distiller/evaluate",
            Some(&tok),
            &body,
        )
        .await;
        assert_eq!(res.status().as_u16(), 200);
        let v = body_json(res).await;
        assert_eq!(v["accepted"], true);
        assert!(v["skillSlug"].as_str().unwrap().contains("wallet"));
        assert!(v["reaScore"].as_u64().unwrap() >= 10);
    }

    #[tokio::test]
    async fn skill_distiller_rejects_empty_trajectory() {
        let app = app().await;
        let tok = token(&app).await;
        let res = post_json(
            &app,
            "/api/v1/hermes/skill-distiller/evaluate",
            Some(&tok),
            r#"{"steps":[]}"#,
        )
        .await;
        assert_eq!(res.status().as_u16(), 400);
    }

    #[tokio::test]
    async fn episodic_recall_scopes_to_session_caller() {
        let app = app().await;
        let tok = token(&app).await;
        let res = post_json(
            &app,
            "/api/v1/hermes/episodic-recall/query",
            Some(&tok),
            r#"{"limit": 5}"#,
        )
        .await;
        assert_eq!(res.status().as_u16(), 200);
        let v = body_json(res).await;
        assert_eq!(
            v["scope"], "citizen:777",
            "the scope is forced to the caller"
        );
        assert_eq!(v["layer"], "episodic");
        assert!(v["items"].as_array().unwrap().len() <= 5);
    }

    #[tokio::test]
    async fn memory_fs_create_read_ls_cycle() {
        let app = app().await;
        let tok = token(&app).await;
        let create =
            json!({"op": "create", "path": "/user/gems.md", "content": "Seal v8 gem notes"})
                .to_string();
        let res = post_json(&app, "/api/v1/hermes/memory-fs/exec", Some(&tok), &create).await;
        assert_eq!(res.status().as_u16(), 200);
        let v = body_json(res).await;
        assert_eq!(v["content"], "Seal v8 gem notes");
        let read = json!({"op": "read", "path": "/user/gems.md"}).to_string();
        let res = post_json(&app, "/api/v1/hermes/memory-fs/exec", Some(&tok), &read).await;
        assert_eq!(res.status().as_u16(), 200);
        let v = body_json(res).await;
        assert_eq!(v["content"], "Seal v8 gem notes");
        let ls = json!({"op": "ls", "prefix": "/user"}).to_string();
        let res = post_json(&app, "/api/v1/hermes/memory-fs/exec", Some(&tok), &ls).await;
        assert_eq!(res.status().as_u16(), 200);
        let v = body_json(res).await;
        assert!(
            v["tree"].as_str().unwrap().contains("gems.md"),
            "ls must show the created file"
        );
    }

    /// The shared session guard (all 11 gems) + the inline-media contract of voice dispatch.
    #[tokio::test]
    async fn voice_dispatch_requires_session_and_inline_audio() {
        let app = app().await;
        // no session → 401 (the shared gem guard)
        let res = post_json(
            &app,
            "/api/v1/hermes/voice-dispatch",
            None,
            r#"{"channel":"telegram","senderId":"1","chatId":"2","mediaId":"m"}"#,
        )
        .await;
        assert_eq!(res.status().as_u16(), 401);
        let tok = token(&app).await;
        // session but no audio → 400 (the pipeline never fetches media by reference)
        let res = post_json(
            &app,
            "/api/v1/hermes/voice-dispatch",
            Some(&tok),
            r#"{"channel":"telegram","senderId":"1","chatId":"2","mediaId":"m"}"#,
        )
        .await;
        assert_eq!(res.status().as_u16(), 400);
        // invalid base64 → 400
        let res = post_json(&app, "/api/v1/hermes/voice-dispatch", Some(&tok), r#"{"channel":"telegram","senderId":"1","chatId":"2","mediaId":"m","audioBase64":"!!!"}"#).await;
        assert_eq!(res.status().as_u16(), 400);
    }
}
