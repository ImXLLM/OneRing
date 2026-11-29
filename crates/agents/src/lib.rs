//! `kian-agents` — Kian's agent fleet — roles, A2A, and MCP (M4).
//!
//! Pure parts (no database — the server executes; this is contracts only):
//! - [`roles`] — the fleet's 7 roles (all active — a 7/7 fleet) + seed rows
//! - [`agent_reach`] — the scout's zero-cost web reader + the guardian security handler
//!   (port of `Agent-Reach` + `starnet`)
//! - [`kya`] — the Know-Your-Agent identity registry (ERC-8004/ES256) + the x402 v2 gateway
//! - [`card`] — the A2A discovery card (`/.well-known/agent-card.json`)
//! - [`mcp`] — the closed tool allowlist + argument validation
//! - [`mcp_session_registry`] — the per-session hot-reloadable outgoing MCP client registry
//! - [`execution_profiles`] — the dual Flash/Pro execution profiles with user-locked tiering
//! - [`safety_net`] — the pre-execution safety net + the `ExecutionIncident` loop
//! - [`action_burst`] — deterministic action bursts with state-fingerprint verification
//! - [`proactive_recipes`] — the proactive heartbeat evaluator + the cron recipe engine
//! - [`plan_act_checkpoints`] — the Plan/Act gate + atomic Merkle state checkpoints
//! - [`swarm_canvas`] — the 4-specialist multi-agent swarm canvas (plan/build/review/operate)
//!
//! The honesty principle: no role calls itself "active" unless the kernel actually
//! uses it — the guardian is wired with the real verification handler
//! [`agent_reach::GuardianSecurityHandler`], and the full fleet is
//! now 7/7 active.
#![forbid(unsafe_code)]

pub mod action_burst;
pub mod agent_reach;
pub mod card;
pub mod execution_profiles;
pub mod kya;
pub mod mcp;
pub mod mcp_session_registry;
pub mod plan_act_checkpoints;
pub mod proactive_recipes;
pub mod roles;
pub mod safety_net;
pub mod swarm_canvas;

/// Crate ID — for the smoke test and logs.
pub const NAME: &str = "kian-agents";

/// Crate version — read from `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub use agent_reach::{
    ANTIBOT_SCAN_BYTES, EXA_MAX_FETCH_CHARS, EXA_MCP_URL, GuardianSecurityHandler,
    JINA_MAX_RESPONSE_BYTES, JINA_READER_PREFIX, StallDecision, SubagentStallWatchdog,
    SurfaceVerdict, attenuate_capabilities, exa_fetch_payload, exa_search_payload,
    is_antibot_challenge_page, jina_reader_url,
};
pub use card::build_agent_card;
pub use kya::{KYA_SUPPORTED_JWA, KyaMetadata, X402_NETWORK, X402_VERSION, X402Pricing};
pub use mcp::{McpToolDef, tool_def, validate_args};
pub use roles::{AgentRole, ROLES, active_roles, role_of, seed_agents};
