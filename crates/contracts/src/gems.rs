//! Gem 07 (Seal v8) — the typed wire contracts for the 11 authenticated gem endpoints:
//!
//! - `POST /api/v1/agents/swarm-canvas/schedule`   — swarm DAG waves + ready dispatches
//! - `POST /api/v1/agents/execution-profile/evaluate` — user-locked profile routing
//! - `POST /api/v1/agents/safety-net/check`        — pre-execution gate decision
//! - `POST /api/v1/agents/action-burst/validate`   — burst sequence validation
//! - `POST /api/v1/agents/plan-act/verify`         — kernel guard authorization
//! - `POST /api/v1/agents/proactive-recipes/evaluate` — recipe prepare + due check
//! - `POST /api/v1/agents/mcp-session/validate`    — MCP schema sanitization
//! - `POST /api/v1/hermes/skill-distiller/evaluate` — trajectory REA gate + distill
//! - `POST /api/v1/hermes/episodic-recall/query`   — the caller's episodic memory notes
//! - `POST /api/v1/hermes/memory-fs/exec`          — scoped virtual memory operations
//! - `POST /api/v1/hermes/voice-dispatch`          — voice pipeline routing decision
//!
//! Every route is session-gated in `handlers::gems` (`require_session`); request types
//! live beside their handlers, response types ride this module (wire-out shapes only).

use serde::Serialize;

/// `agents/swarm-canvas/schedule` — topological waves and the ready dispatch set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SwarmScheduleResponse {
    /// The canvas id (echoed).
    pub canvas_id: String,
    /// Structural topological layers of task ids (cycle-free proof).
    pub waves: Vec<Vec<String>>,
    /// Workers currently dispatch-ready for the first wave.
    pub ready_dispatches: Vec<ReadyDispatch>,
}

/// One ready dispatch — task → worker assignment at the current frontier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadyDispatch {
    /// The pending task id.
    pub task_id: String,
    /// The eligible worker id (trusted REA score at or above the canvas bar).
    pub worker_id: String,
}

/// `agents/execution-profile/evaluate` — the route the locked profile selects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionProfileResponse {
    /// `reactive_observe_think_act` or `planner_operator`.
    pub route: String,
    /// The verification level for planner routes (`null` for reactive).
    pub verification_level: Option<String>,
    /// The accepted grounding tier — always the user's own lock.
    pub accepted_tier: String,
    /// The requested tier, echoed verbatim.
    pub requested_tier: String,
    /// Tier lock honored — a downgrade attempt is a hard error, never a silent swap.
    pub tier_locked: bool,
}

/// `agents/safety-net/check` — the pre-execution gate outcome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SafetyCheckResponse {
    /// `allow` or `block`.
    pub decision: String,
    /// `structural` / `fallback` on allow; the exact block reason on block.
    pub detail: String,
    /// The evidence path used on allow.
    pub evidence_path: Option<String>,
}

/// `agents/action-burst/validate` — burst sequence validation outcome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionBurstResponse {
    /// The sequence built and locked (state fingerprints pinned).
    pub accepted: bool,
    /// Number of locked steps.
    pub step_count: usize,
    /// The first action id (must be zero-delay).
    pub first_action_id: String,
    /// The terminal state fingerprint (hex) after the last step.
    pub final_state_sha256: String,
}

/// `agents/plan-act/verify` — kernel guard authorization outcome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanActVerifyResponse {
    /// Whether the guard admitted the tool call under the mode.
    pub authorized: bool,
    /// The canonical plan hash (hex) when a plan is supplied.
    pub plan_hash: Option<String>,
    /// The guard's honest reason on refusal.
    pub reason: Option<String>,
}

/// `agents/proactive-recipes/evaluate` — recipe preparation and due-ness.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipeEvaluateResponse {
    /// The recipe id (echoed).
    pub recipe_id: String,
    /// Steps after parameter interpolation.
    pub steps: Vec<RecipeStepView>,
    /// Whether the schedule fires at the evaluated instant.
    pub due_utc: bool,
    /// The creator's consent gate, echoed.
    pub require_approval: bool,
}

/// One interpolated recipe step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipeStepView {
    /// The tool the step calls.
    pub tool: String,
    /// The interpolated instruction.
    pub instruction: String,
}

/// `agents/mcp-session/validate` — schema sanitization outcome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpSessionResponse {
    /// Whether the schema survived sanitization unchanged.
    pub valid: bool,
    /// The sanitized schema (potentially rewritten).
    pub sanitized: serde_json::Value,
    /// An honest rejection reason when invalid.
    pub reason: Option<String>,
}

/// `hermes/skill-distiller/evaluate` — trajectory gate and distillation outcome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillDistillerResponse {
    /// The trajectory's REA score (`0..=100`).
    pub rea_score: u32,
    /// Whether the trajectory passed the gate and forged a skill.
    pub accepted: bool,
    /// The distilled skill slug when accepted.
    pub skill_slug: Option<String>,
    /// The skill version when accepted.
    pub skill_version: Option<String>,
}

/// `hermes/episodic-recall/query` — the caller's episodic memory notes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EpisodicRecallResponse {
    /// The memory scope owner (always the session caller).
    pub scope: String,
    /// The queried layer (`episodic`).
    pub layer: String,
    /// `(id, layer, content)` notes, newest first.
    pub items: Vec<EpisodicNote>,
}

/// One episodic memory note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EpisodicNote {
    /// The note id.
    pub id: String,
    /// The layer (`episodic`).
    pub layer: String,
    /// The note content.
    pub content: String,
}

/// `hermes/memory-fs/exec` — one scoped virtual-memory operation outcome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryFsExecResponse {
    /// `read` / `create` / `ls` / `history` (echoed).
    pub op: String,
    /// The memory path (echoed; empty for `ls`).
    pub path: String,
    /// The file content after `read`/`create`.
    pub content: Option<String>,
    /// The directory tree after `ls`.
    pub tree: Option<String>,
    /// The revision count after `create`.
    pub revision: Option<u64>,
}

/// `hermes/voice-dispatch` — the pipeline's honest routing decision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceDispatchResponse {
    /// `voice` / `text` / `use_text_input`.
    pub action: String,
    /// The reply text (voice and text outcomes).
    pub text: Option<String>,
    /// The fallback reason for text outcomes.
    pub fallback_reason: Option<String>,
    /// The caption routed back to the text path when the pipeline defers.
    pub caption: Option<String>,
}
