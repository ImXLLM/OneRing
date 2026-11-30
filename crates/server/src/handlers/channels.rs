//! Authenticated webhook edge. Message deliveries deliberately return 503 until a durable
//! consumer is installed; this prevents providers from treating dropped messages as delivered.
use axum::{
    Json,
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use kian_bot::channels::{self, MaironChannelKind};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

fn header<'a>(headers: &'a HeaderMap, name: &str) -> &'a str {
    headers
        .get(name)
        .and_then(|h| h.to_str().ok())
        .unwrap_or("")
}
/// Gem 01 (Seal v8) — channel secrets are locked in `ServerConfig` at boot; the env is
/// never re-read per request. `keyname` is the same `MAIRON_*` contract name, resolved
/// against the immutable config.
fn configured(config: &crate::config::ServerConfig, keyname: &str) -> Option<String> {
    match keyname {
        "MAIRON_TELEGRAM_WEBHOOK_SECRET" => config.mairon_telegram_webhook_secret.clone(),
        "MAIRON_DISCORD_PUBLIC_KEY" => config.mairon_discord_public_key.clone(),
        "MAIRON_SLACK_SIGNING_SECRET" => config.mairon_slack_signing_secret.clone(),
        "MAIRON_LARK_ENCRYPT_KEY" => config.mairon_lark_encrypt_key.clone(),
        "MAIRON_WHATSAPP_APP_SECRET" => config.mairon_whatsapp_app_secret.clone(),
        "MAIRON_WHATSAPP_VERIFY_TOKEN" => config.mairon_whatsapp_verify_token.clone(),
        "MAIRON_WEBHOOK_SECRET" => config.mairon_webhook_secret.clone(),
        _ => None,
    }
    .filter(|s| !s.is_empty())
}
fn fail(status: StatusCode, code: &str) -> Response {
    (status, Json(json!({"error":{"code":code}}))).into_response()
}
fn clock() -> Option<i64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
}

/// Catalog of protocols implemented by this edge. Not a claim of enabled delivery.
pub async fn catalog() -> Json<Value> {
    Json(
        json!({"channels":["telegram","discord","slack","lark","whatsapp","webhook"],"message_delivery":"not_configured"}),
    )
}

/// Meta subscription challenge; no event is dispatched from this GET.
pub async fn verify_subscription(
    State(state): State<Arc<crate::state::AppState>>,
    Path(provider): Path<String>,
    Query(query): Query<BTreeMap<String, String>>,
) -> Response {
    if provider != "whatsapp" {
        return fail(StatusCode::NOT_FOUND, "UNKNOWN_PROVIDER");
    }
    let Some(token) = configured(&state.config, "MAIRON_WHATSAPP_VERIFY_TOKEN") else {
        return fail(StatusCode::SERVICE_UNAVAILABLE, "CHANNEL_DISABLED");
    };
    if query.get("hub.mode").map(String::as_str) != Some("subscribe")
        || !channels::verify_token(
            &token,
            query.get("hub.verify_token").map_or("", String::as_str),
        )
    {
        return fail(StatusCode::FORBIDDEN, "INVALID_VERIFY_TOKEN");
    }
    match query.get("hub.challenge") {
        Some(challenge) if !challenge.is_empty() => {
            (StatusCode::OK, challenge.clone()).into_response()
        }
        _ => fail(StatusCode::BAD_REQUEST, "MISSING_CHALLENGE"),
    }
}

/// Verify raw body before parsing. Does not authenticate users for MAIRON money/session APIs.
#[allow(clippy::too_many_lines)] // the signature matrix + dispatch is one coherent read
pub async fn webhook(
    State(state): State<Arc<crate::state::AppState>>,
    Path(provider): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let Some(now) = clock() else {
        return fail(StatusCode::SERVICE_UNAVAILABLE, "CLOCK_UNAVAILABLE");
    };
    let (kind, keyname) = match provider.as_str() {
        "telegram" => (
            MaironChannelKind::Telegram,
            "MAIRON_TELEGRAM_WEBHOOK_SECRET",
        ),
        "discord" => (MaironChannelKind::Discord, "MAIRON_DISCORD_PUBLIC_KEY"),
        "slack" => (MaironChannelKind::Slack, "MAIRON_SLACK_SIGNING_SECRET"),
        "lark" => (MaironChannelKind::Lark, "MAIRON_LARK_ENCRYPT_KEY"),
        "whatsapp" => (MaironChannelKind::WhatsApp, "MAIRON_WHATSAPP_APP_SECRET"),
        "webhook" => (MaironChannelKind::Webhook, "MAIRON_WEBHOOK_SECRET"),
        _ => return fail(StatusCode::NOT_FOUND, "UNKNOWN_PROVIDER"),
    };
    let Some(key) = configured(&state.config, keyname) else {
        return fail(StatusCode::SERVICE_UNAVAILABLE, "CHANNEL_DISABLED");
    };
    let verified = match kind {
        MaironChannelKind::Telegram => {
            channels::verify_token(&key, header(&headers, "x-telegram-bot-api-secret-token"))
        }
        MaironChannelKind::Discord => channels::verify_discord(
            &key,
            header(&headers, "x-signature-timestamp"),
            header(&headers, "x-signature-ed25519"),
            &body,
            now,
        ),
        MaironChannelKind::Slack => channels::verify_slack(
            key.as_bytes(),
            header(&headers, "x-slack-request-timestamp"),
            header(&headers, "x-slack-signature"),
            &body,
            now,
        ),
        MaironChannelKind::Lark => channels::verify_lark(
            key.as_bytes(),
            header(&headers, "x-lark-request-timestamp"),
            header(&headers, "x-lark-request-nonce"),
            header(&headers, "x-lark-signature"),
            &body,
            now,
        ),
        MaironChannelKind::WhatsApp | MaironChannelKind::Webhook => channels::verify_sha256_hmac(
            key.as_bytes(),
            header(&headers, "x-hub-signature-256"),
            &body,
        ),
    };
    if !verified {
        return fail(StatusCode::UNAUTHORIZED, "INVALID_SIGNATURE");
    }
    let Ok(value) = serde_json::from_slice::<Value>(&body) else {
        return fail(StatusCode::BAD_REQUEST, "INVALID_JSON");
    };
    // Encrypted Lark requests need authenticated decryption, which is not included in this gem.
    if kind == MaironChannelKind::Lark && value.get("encrypt").is_some() {
        return fail(
            StatusCode::NOT_IMPLEMENTED,
            "LARK_DECRYPTION_NOT_IMPLEMENTED",
        );
    }
    if kind == MaironChannelKind::Discord && value["type"] == 1 {
        return Json(json!({"type":1})).into_response();
    }
    if kind == MaironChannelKind::Slack && value["type"] == "url_verification" {
        return match value["challenge"].as_str() {
            Some(challenge) => Json(json!({"challenge":challenge})).into_response(),
            None => fail(StatusCode::BAD_REQUEST, "MISSING_CHALLENGE"),
        };
    }
    let Some(now_ms) = now.checked_mul(1000) else {
        return fail(StatusCode::SERVICE_UNAVAILABLE, "CLOCK_UNAVAILABLE");
    };
    let envelopes = channels::normalize_verified(kind, &value, now_ms);
    if envelopes.is_empty() {
        return fail(StatusCode::UNPROCESSABLE_ENTITY, "UNSUPPORTED_EVENT");
    }
    // Gem 01 (Seal v8) — live dispatch: a verified Telegram update goes straight through
    // the pure `BotCore::handle` kernel on the shared runtime (the same InProcessPort the
    // Telegram webhook uses). Other providers still need a durable consumer.
    if kind == MaironChannelKind::Telegram
        && let Some(runtime) = state.bot.as_ref()
        && let Some(update) = kian_bot::update::BotUpdate::from_json(&value)
    {
        let actions = {
            let mut core = runtime.core.lock().await;
            core.handle(
                &update,
                u64::try_from(now_ms).unwrap_or(u64::MAX),
                &runtime.port,
            )
            .await
        };
        let dispatched = actions.len();
        tracing::info!(dispatched, "channel webhook dispatched through BotCore");
        return Json(json!({"ok": true, "dispatched": dispatched})).into_response();
    }
    // Integration point: atomically enqueue ALL envelopes with provider event IDs and acknowledge
    // only after durable acceptance. Never log the contents or treat sender IDs as sessions.
    fail(
        StatusCode::SERVICE_UNAVAILABLE,
        "CHANNEL_CONSUMER_NOT_CONFIGURED",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::AppState;
    use axum::{Router, body::Body, http::Request, routing::get};
    use tower::ServiceExt;

    async fn app() -> Router {
        let store = kian_db::V3Store::connect_in_memory().await.unwrap();
        store.migrate().await.unwrap();
        store.ensure_system_accounts().await.unwrap();
        let mut cfg = crate::config::ServerConfig::base();
        cfg.mairon_telegram_webhook_secret = Some("test-channel-secret-0123456789".to_owned());
        cfg.bot_token = Some("123456:TEST-BOT-TOKEN-CHANNELS".to_owned());
        // offline-deterministic runtime: the recording sender captures the BotCore replies.
        let runtime = crate::handlers::bot::BotRuntime {
            core: tokio::sync::Mutex::new(kian_bot::orchestrator::BotCore::new(
                kian_bot::orchestrator::BotPolicy::default(),
            )),
            sender: Arc::new(crate::handlers::bot::RecordingSender::default()),
            port: crate::handlers::bot::InProcessPort::new(
                store.clone(),
                cfg.bot_token.as_deref().unwrap_or_default(),
                cfg.session_ttl_hours,
            ),
        };
        Router::new()
            .route("/api/v1/channels/catalog", get(catalog))
            .route(
                "/api/v1/channels/{provider}/webhook",
                axum::routing::post(webhook).get(verify_subscription),
            )
            .with_state(
                AppState::with_parts(
                    store,
                    cfg,
                    Arc::new(kian_ai::client::UnavailableClient),
                    Some(runtime),
                )
                .shared(),
            )
    }

    #[tokio::test]
    async fn catalog_route_reports_no_consumer() {
        let app = app().await;
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/v1/channels/catalog")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap();
        let data: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(data["message_delivery"], "not_configured");
    }

    #[tokio::test]
    async fn unknown_provider_is_rejected() {
        let app = app().await;
        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/channels/not-a-provider/webhook")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    /// Gem 01 (Seal v8) — a signed Telegram webhook update dispatches live through
    /// `BotCore::handle` on the shared runtime; an unsigned call is refused.
    #[tokio::test]
    async fn telegram_webhook_dispatches_through_botcore() {
        let app = app().await;
        let secret = "test-channel-secret-0123456789";
        let payload = serde_json::json!({
            "update_id": 1,
            "message": {
                "message_id": 7,
                "date": 1,
                "chat": {"id": 42, "type": "private", "first_name": "kia"},
                "from": {"id": 42, "is_bot": false, "first_name": "kia"},
                "text": "/start"
            }
        })
        .to_string();

        // unsigned → 401 first (fail-closed signature verification)
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/channels/telegram/webhook")
                    .header("content-type", "application/json")
                    .body(Body::from(payload.clone()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(
            response.status(),
            StatusCode::UNAUTHORIZED,
            "unsigned must fail"
        );

        // the Telegram channel compares the secret token in constant time — the header
        // carries the configured secret itself.
        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/channels/telegram/webhook")
                    .header("content-type", "application/json")
                    .header("x-telegram-bot-api-secret-token", secret)
                    .body(Body::from(payload))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK, "signed must dispatch");
        let body = axum::body::to_bytes(response.into_body(), 8192)
            .await
            .unwrap();
        let data: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(data["ok"], true);
        let dispatched = data["dispatched"].as_u64().expect("dispatched count");
        assert!(dispatched >= 1, "the /start welcome action must dispatch");
    }
}
