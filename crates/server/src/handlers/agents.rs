//! A2A/MCP fleet handlers (M4) — discovery card, fleet, A2A messages, MCP tools.
//!
//! Security: the card, fleet and tool list are public (transparency — no keys appear
//! in a response); A2A send/inbox and MCP tool invoke are **admin** via `X-KIAN-Key` —
//! agents are trusted infrastructure, not citizens.
//!
//! Boot: [`seed_agents`] — 7 roles from `kian_agents::ROLES`; the seed writes only on first run
//! and never overwrites admin status.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use std::sync::Arc;

use kian_agents::mcp::{TOOLS, tool_def, validate_args};
use kian_agents::roles::{role_of, seed_agents as role_seed};
use kian_contracts::{
    A2aInboxResponse, A2aMessageView, A2aSendRequest, AgentCardProvider, AgentCardResponse,
    AgentCardSkill, AgentView, FleetResponse, HttpFailure, McpInvokeRequest, McpInvokeResponse,
    McpToolView,
};
use kian_db::A2aRow;

use crate::error::{ApiFailure, ApiResult};
use crate::handlers::safe_wire_id;
use crate::middleware::require_admin;
use crate::state::AppState;

/// Fleet seeding — from boot (`main`); missing rows only.
///
/// # Errors
/// SQL error.
pub async fn seed_agents(store: &kian_db::V3Store) -> Result<(), kian_db::DbError> {
    for (id, name, role, status, description) in role_seed() {
        store
            .seed_agent(&kian_db::AgentRow {
                id: id.to_owned(),
                name: name.to_owned(),
                role: role.to_owned(),
                status: status.to_owned(),
                description: description.to_owned(),
            })
            .await?;
    }
    Ok(())
}

/// `GET /.well-known/agent-card.json` — public A2A discovery; skills come from Hermes.
///
/// # Errors
/// 500 db error — reading active skills.
pub async fn agent_card(State(state): State<Arc<AppState>>) -> ApiResult<Json<AgentCardResponse>> {
    let skills = state
        .store
        .list_skills(true)
        .await
        .map_err(ApiFailure::from)?
        .into_iter()
        .map(|s| AgentCardSkill {
            id: s.id,
            name: s.title,
            description: s.description,
            tags: vec![s.kind],
        })
        .collect();
    // Seal v5 — honor KIAN_PUBLIC_URL/PUBLIC_BASE_URL when set; the bind-host
    // fallback never advertises 0.0.0.0 (unreachable) — it falls back to 127.0.0.1.
    let base = if state.config.public_url.is_empty() {
        let display_host = if state.config.host.is_empty() || state.config.host == "0.0.0.0" {
            "127.0.0.1"
        } else {
            state.config.host.as_str()
        };
        format!("http://{display_host}:{}/api/v1", state.config.port)
    } else {
        format!("{}/api/v1", state.config.public_url.trim_end_matches('/'))
    };
    Ok(Json(AgentCardResponse {
        name: "KIAN Kernel".into(),
        description: "Money kernel + Hermes brain — the KIAN ecosystem brain".into(),
        url: base.clone(),
        version: crate::VERSION.to_owned(),
        // honest protocol version — Kian’s own implementation of the A2A concept
        protocol_version: kian_agents::card::PROTOCOL_VERSION.to_owned(),
        provider: AgentCardProvider {
            organization: "KiaAgentX".into(),
            url: base,
        },
        skills,
    }))
}

/// Ensure the fleet exists — the main boot seeds it; idempotent for fresh databases too.
async fn ensure_fleet(state: &AppState) -> Result<(), ApiFailure> {
    seed_agents(&state.store).await.map_err(ApiFailure::from)
}

/// `GET /agents/fleet` — public; 7 agents + MCP tools, honest status.
///
/// # Errors
/// 500 db error — `ensure_fleet` or the fleet read.
pub async fn fleet(State(state): State<Arc<AppState>>) -> ApiResult<Json<FleetResponse>> {
    ensure_fleet(&state).await?;
    let rows = state.store.list_agents().await.map_err(ApiFailure::from)?;
    Ok(Json(FleetResponse {
        agents: rows
            .into_iter()
            .map(|a| AgentView {
                id: a.id,
                name: a.name,
                role: a.role,
                status: a.status,
                description: a.description,
            })
            .collect(),
        a2a_enabled: state.config.admin_key.is_some(),
        mcp_tools: TOOLS
            .iter()
            .map(|t| McpToolView {
                name: t.name.to_owned(),
                description: t.description.to_owned(),
                args: t.args.iter().map(|s| (*s).to_owned()).collect(),
                admin_only: t.admin_only,
            })
            .collect(),
    }))
}

/// `POST /a2a/messages` — admin; sender/recipient must be registered agents.
///
/// # Errors
/// 401/503 admin, 404 unknown agent, 422 invalid message type.
///
/// # Panics
/// Never on user input — `expect` only on wire-safe database ids.
pub async fn a2a_send(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    bytes: axum::body::Bytes,
) -> ApiResult<Json<A2aMessageView>> {
    require_admin(&headers, state.config.admin_key.as_deref())?;
    let req: A2aSendRequest = crate::handlers::parse_body(&bytes)?;
    if role_of(req.from.get()).is_none() {
        return Err(HttpFailure::agent_not_found(req.from.get()).into());
    }
    if role_of(req.to.get()).is_none() {
        return Err(HttpFailure::agent_not_found(req.to.get()).into());
    }
    if !matches!(req.kind.as_str(), "handoff" | "query" | "result") {
        return Err(HttpFailure::invalid_request(1).into());
    }
    if req.body.trim().is_empty() || req.body.len() > 2_000 {
        return Err(HttpFailure::invalid_request(1).into());
    }
    let row = A2aRow {
        id: format!("a2a:{}", uuid::Uuid::now_v7()),
        from_agent: req.from.get().to_owned(),
        to_agent: req.to.get().to_owned(),
        kind: req.kind,
        body: req.body,
        created_at: None,
    };
    state
        .store
        .insert_a2a_message(&row)
        .await
        .map_err(ApiFailure::from)?;
    Ok(Json(A2aMessageView {
        id: safe_wire_id(row.id.clone(), "a2a"),
        from_agent: row.from_agent,
        to_agent: row.to_agent,
        kind: row.kind,
        body: row.body,
        at: kian_db::now_iso(),
    }))
}

/// `GET /a2a/messages/{agent}` — admin; agent inbox.
///
/// # Errors
/// 401/503 admin, 404 unknown agent.
///
/// # Panics
/// Never on user input — `expect` only on wire-safe database ids.
pub async fn a2a_inbox(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(agent): Path<String>,
) -> ApiResult<Json<A2aInboxResponse>> {
    require_admin(&headers, state.config.admin_key.as_deref())?;
    let agent_id = format!("agent:{agent}");
    if role_of(&agent_id).is_none() {
        return Err(HttpFailure::agent_not_found(&agent_id).into());
    }
    let rows = state
        .store
        .list_a2a_inbox(&agent_id, 50)
        .await
        .map_err(ApiFailure::from)?;
    Ok(Json(A2aInboxResponse {
        items: rows
            .into_iter()
            .map(|r| A2aMessageView {
                id: safe_wire_id(r.id, "a2a"),
                from_agent: r.from_agent,
                to_agent: r.to_agent,
                kind: r.kind,
                body: r.body,
                at: r.created_at.unwrap_or_default(),
            })
            .collect(),
    }))
}

/// `GET /mcp/tools` — public; transparent allowlist.
///
/// # Errors
/// None — always 200 (code-fixed allowlist).
pub async fn mcp_tools(State(state): State<Arc<AppState>>) -> ApiResult<Json<Vec<McpToolView>>> {
    let _ = &state;
    Ok(Json(
        TOOLS
            .iter()
            .map(|t| McpToolView {
                name: t.name.to_owned(),
                description: t.description.to_owned(),
                args: t.args.iter().map(|s| (*s).to_owned()).collect(),
                admin_only: t.admin_only,
            })
            .collect(),
    ))
}

/// `POST /mcp/invoke` — admin; allowlisted tools only, with full arguments.
///
/// # Errors
/// 401/503 admin, 404 unknown tool, 422 defective argument, 500 db.
// Seal v5: the MCP invoke handler is one fail-closed sequence (admin gate, tool
// allowlist, argument validation, dispatch, audit) kept in a single auditable unit.
#[allow(clippy::too_many_lines)]
pub async fn mcp_invoke(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    bytes: axum::body::Bytes,
) -> ApiResult<Json<McpInvokeResponse>> {
    require_admin(&headers, state.config.admin_key.as_deref())?;
    let req: McpInvokeRequest = crate::handlers::parse_body(&bytes)?;
    let tool =
        tool_def(req.tool.get()).ok_or_else(|| HttpFailure::mcp_tool_not_found(req.tool.get()))?;
    if let Some(detail) = validate_args(tool, &req.arguments) {
        return Err(HttpFailure::mcp_invalid_args(tool.name, detail).into());
    }
    let arg = |k: &str| {
        req.arguments
            .get(k)
            .and_then(|v| v.as_str())
            .map(str::to_owned)
    };
    let limit_arg = |k: &str| {
        req.arguments
            .get(k)
            .and_then(serde_json::Value::as_i64)
            .or_else(|| {
                req.arguments
                    .get(k)
                    .and_then(|v| v.as_str())
                    .and_then(|s| s.parse().ok())
            })
            .unwrap_or(20)
            .clamp(1, 100)
    };

    let result = match tool.name {
        "kernel.economy" => {
            let s = state
                .store
                .economy_summary()
                .await
                .map_err(ApiFailure::from)?;
            serde_json::json!({
                "circulatingSupply": s.circulating_supply,
                "treasuryBalance": s.treasury_balance,
                "escrowLocked": s.escrow_locked,
                "usersSum": s.users_sum,
            })
        }
        "kernel.health" => {
            // does the ledger answer? — the same deep liveness as health
            state
                .store
                .economy_summary()
                .await
                .map_err(ApiFailure::from)?;
            serde_json::json!({ "status": "ok", "service": "kian-server" })
        }
        "market.products" => {
            let rows = state
                .store
                .list_products(&kian_db::ProductFilter {
                    active_only: true,
                    limit: limit_arg("limit"),
                    offset: 0,
                    q: None,
                })
                .await
                .map_err(ApiFailure::from)?;
            serde_json::json!(rows
                .iter()
                .map(|p| serde_json::json!({"id": p.id, "title": p.title, "priceDin": p.price_din}))
                .collect::<Vec<_>>())
        }
        "escrow.get" => {
            let id = arg("id").unwrap_or_default();
            let e = state
                .store
                .get_escrow(&id)
                .await
                .map_err(ApiFailure::from)?;
            match e {
                Some(e) => serde_json::json!({
                    "id": e.id,
                    "status": format!("{:?}", e.status),
                    "amountDin": e.amount.as_i64(),
                    "buyerId": e.buyer_id,
                    "sellerId": e.seller_id,
                }),
                None => serde_json::json!(null),
            }
        }
        "kb.search" => {
            let q = arg("q").unwrap_or_default();
            let rows = state
                .store
                .search_kb(&q, 5)
                .await
                .map_err(ApiFailure::from)?;
            serde_json::json!(rows
                .into_iter()
                .map(|(id, title, body)| serde_json::json!({"id": id, "title": title, "body": body}))
                .collect::<Vec<_>>())
        }
        "audit.tail" => {
            let rows = state
                .store
                .list_audit(limit_arg("limit"))
                .await
                .map_err(ApiFailure::from)?;
            serde_json::json!(rows
                .into_iter()
                .map(|r| serde_json::json!({"id": r.id, "actor": r.actor, "action": r.action, "at": r.at}))
                .collect::<Vec<_>>())
        }
        "wallet.balance_of" => {
            let account = arg("account_id").unwrap_or_default();
            let b = state
                .store
                .balance_of(&account)
                .await
                .map_err(ApiFailure::from)?;
            serde_json::json!({ "account": account, "balanceDin": b.unwrap_or(0) })
        }
        "deposits.list" => {
            let status = arg("status");
            let rows = state
                .store
                .list_ton_deposits_all(status.as_deref(), 50)
                .await
                .map_err(ApiFailure::from)?;
            serde_json::json!(rows
                .iter()
                .map(|d| serde_json::json!({"id": d.id, "status": d.status, "amountTon": d.amount_ton}))
                .collect::<Vec<_>>())
        }
        other => return Err(HttpFailure::mcp_tool_not_found(other).into()),
    };
    Ok(Json(McpInvokeResponse {
        tool: tool.name.to_owned(),
        result,
    }))
}

#[cfg(test)]
mod tests {
    use super::seed_agents;
    use std::sync::Arc;

    use axum::body::Body;
    use http_body_util::BodyExt;
    use kian_ai::client::UnavailableClient;
    use kian_db::V3Store;
    use tower::ServiceExt;

    const ADMIN: &str = "test-admin-key-0123456789";

    async fn app() -> axum::Router {
        let store = V3Store::connect_in_memory().await.unwrap();
        store.migrate().await.unwrap();
        store.ensure_system_accounts().await.unwrap();
        seed_agents(&store).await.unwrap();
        let mut cfg = crate::config::ServerConfig::base();
        cfg.admin_key = Some(ADMIN.to_owned());
        crate::routes::build_router(
            crate::state::AppState::with_gateway(store, cfg, Arc::new(UnavailableClient)).shared(),
        )
    }

    async fn body_json(res: axum::response::Response) -> serde_json::Value {
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        serde_json::from_slice(&bytes).unwrap()
    }

    /// Public fleet — 7 agents with honest status + 8 MCP tools.
    #[tokio::test]
    async fn fleet_is_public_and_honest() {
        let app = app().await;
        let res = app
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/v1/agents/fleet")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), 200);
        let body = body_json(res).await;
        let agents = body["agents"].as_array().unwrap();
        assert_eq!(agents.len(), 7);
        assert_eq!(body["mcpTools"].as_array().unwrap().len(), 8);
        // fleet 7/7 active (strategic-5repos treasury): brain + five specialists + the
        // verification handler — database ordering is alphabetical
        let orch = agents
            .iter()
            .find(|a| a["role"] == "orchestrator")
            .expect("orchestrator");
        assert_eq!(orch["status"], "active");
        let merchant = agents
            .iter()
            .find(|a| a["role"] == "merchant")
            .expect("merchant");
        assert_eq!(merchant["status"], "active");
        let guardian = agents
            .iter()
            .find(|a| a["role"] == "guardian")
            .expect("guardian");
        assert_eq!(
            guardian["status"], "active",
            "guardian active with the security handler"
        );
        let active_count = agents.iter().filter(|a| a["status"] == "active").count();
        assert_eq!(active_count, 7, "fleet 7/7 active");
        let wire = body.to_string().to_lowercase();
        assert!(
            !wire.contains("test-admin-key"),
            "fleet must never leak the admin key"
        );
    }

    /// A2A card at the standard well-known path — public, no key.
    #[tokio::test]
    async fn agent_card_is_public() {
        let app = app().await;
        let res = app
            .oneshot(
                axum::http::Request::builder()
                    .uri("/.well-known/agent-card.json")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), 200);
        let body = body_json(res).await;
        assert_eq!(body["protocolVersion"], "a2a/1.0-kian");
        assert_eq!(body["provider"]["organization"], "KiaAgentX");
    }

    /// Agent gateway is admin-only — 401 without a key; unknown agent 404.
    #[tokio::test]
    async fn a2a_is_admin_only_with_agent_guard() {
        let app = app().await;
        let payload =
            r#"{"from":"agent:orchestrator","to":"agent:support","kind":"handoff","body":"Hello"}"#;

        // without a key
        let res = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/v1/a2a/messages")
                    .body(Body::from(payload))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), 401);

        // with a key — healthy send
        let res = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/v1/a2a/messages")
                    .header("x-kian-key", ADMIN)
                    .body(Body::from(payload))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), 200);
        let body = body_json(res).await;
        assert!(body["id"].as_str().unwrap().starts_with("a2a:"));

        // recipient inbox
        let res = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/v1/a2a/messages/support")
                    .header("x-kian-key", ADMIN)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let body = body_json(res).await;
        assert_eq!(body["items"].as_array().unwrap().len(), 1);

        // unknown agent → 404
        let res = app
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/v1/a2a/messages/nope")
                    .header("x-kian-key", ADMIN)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), 404);
    }

    /// MCP — unknown tool 404; defective argument 422; economy with a key 200.
    #[tokio::test]
    async fn mcp_invoke_is_guarded_and_validated() {
        let app = app().await;

        // without a key
        let res = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/v1/mcp/invoke")
                    .body(Body::from(r#"{"tool":"kernel.economy","arguments":{}}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), 401);

        // unknown tool
        let res = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/v1/mcp/invoke")
                    .header("x-kian-key", ADMIN)
                    .body(Body::from(r#"{"tool":"drop.tables","arguments":{}}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), 404);
        assert_eq!(body_json(res).await["error"]["code"], "MCP_TOOL_NOT_FOUND");

        // defective argument
        let res = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/v1/mcp/invoke")
                    .header("x-kian-key", ADMIN)
                    .body(Body::from(r#"{"tool":"escrow.get","arguments":{}}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), 422);
        assert_eq!(
            body_json(res).await["error"]["code"],
            "MCP_INVALID_ARGUMENTS"
        );

        // public read with a key
        let res = app
            .clone()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri("/api/v1/mcp/invoke")
                    .header("x-kian-key", ADMIN)
                    .body(Body::from(r#"{"tool":"kernel.economy","arguments":{}}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), 200);
        let body = body_json(res).await;
        assert_eq!(body["tool"], "kernel.economy");
        assert!(body["result"]["circulatingSupply"].is_number());
    }
}
