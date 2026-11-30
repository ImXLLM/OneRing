//! Grok Lab handlers — the `/api/v1/grok-lab/*` telemetry surface.
//!
//! Three additive routes on the persistent `UserLabTelemetryLog` store:
//! - `POST /grok-lab/telemetry` — one 10-DNA lab telemetry row (session-gated;
//!   the deterministic client event id is the idempotency key);
//! - `GET /grok-lab/export-sft-dpo` — the combined SFT+DPO JSONL training
//!   export (admin-gated, the same engine as the admin dataset endpoint);
//! - `GET /grok-lab/summary` — cohort-health aggregate (session-gated).
//!
//! Every number and persona string comes from the store or the wire body —
//! no handler fabricates telemetry on its own (single source of truth).

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};

use kian_contracts::HttpFailure;
use kian_contracts::grok_lab::{GrokLabSummaryResponse, GrokLabTelemetryRequest};
use kian_hermes::eigen_bench_and_corpus::scrub_trajectory_secrets;

use crate::error::{ApiFailure, ApiResult};
use crate::handlers::hermes::load_lab_telemetry_entries;
use crate::handlers::parse_body;
use crate::middleware::{require_admin, require_session};
use crate::state::AppState;

/// The lab summary wire signature.
pub const GROK_LAB_SUMMARY_SIGNATURE: &str = "MAIRON-GROK-LAB";

/// The export REA floor — identical to the admin dataset export default.
const EXPORT_MIN_REA_SCORE: u8 = 85;

/// The hard thinking-trace ceiling — a larger trace is invalid for training.
const MAX_THINKING_TRACE_BYTES: usize = 65_536;

/// `POST /grok-lab/telemetry` — persist one 10-DNA telemetry row (session-gated).
///
/// # Errors
/// 401 missing/expired session; 400 malformed body or out-of-range fields; 500 db.
pub async fn insert_telemetry(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    bytes: axum::body::Bytes,
) -> ApiResult<StatusCode> {
    let _user = require_session(&state, &headers).await?;
    let body: GrokLabTelemetryRequest = parse_body(&bytes)?;
    validate_telemetry(&body)?;
    // Seal v5 — only a caller holding the admin key may flag a row as
    // usable_for_training; a citizen session always stores false (fail-closed).
    let admin_header = headers
        .get("x-kian-key")
        .or_else(|| headers.get("x-admin-key"))
        .and_then(|v| v.to_str().ok());
    let is_admin = kian_contracts::verify_kian_key(admin_header, state.config.admin_key.as_deref());
    let row = harden_telemetry_row(&body, is_admin, kian_db::now_iso());
    state
        .store
        .insert_lab_telemetry_log(&row)
        .await
        .map_err(ApiFailure::from)?;
    Ok(StatusCode::CREATED)
}

/// `GET /grok-lab/export-sft-dpo` — the combined SFT+DPO JSONL export (admin-gated).
///
/// # Errors
/// 401 missing admin key; 500 db.
pub async fn export_sft_dpo(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<String> {
    require_admin(&headers, state.config.admin_key.as_deref())?;
    let entries = load_lab_telemetry_entries(&state)
        .await
        .map_err(ApiFailure::from)?;
    let export = kian_hermes::grok_ux_and_lab_engine::export_rlhf_training_dataset_jsonl(
        &entries,
        EXPORT_MIN_REA_SCORE,
    );
    let mut combined = export.sft_jsonl;
    if !combined.is_empty() && !combined.ends_with('\n') {
        combined.push('\n');
    }
    combined.push_str(&export.dpo_jsonl);
    // Seal v8 — zero raw secrets cross the export boundary, same dual scrub as persist.
    Ok(scrub_jsonl_export(&combined))
}

/// `GET /grok-lab/summary` — cohort-health aggregate (session-gated).
///
/// # Errors
/// 401 missing/expired session; 500 db.
pub async fn summary(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> ApiResult<Json<GrokLabSummaryResponse>> {
    let _user = require_session(&state, &headers).await?;
    let entries = load_lab_telemetry_entries(&state)
        .await
        .map_err(ApiFailure::from)?;
    let total = entries.len();
    let avg = if total == 0 {
        0.0
    } else {
        let sum: u64 = entries.iter().map(|e| u64::from(e.rea_score)).sum();
        // the cast is safe here: rea_score <= 100 and the row cap keeps both far below 2^52
        #[allow(clippy::cast_precision_loss)]
        {
            sum as f64 / total as f64
        }
    };
    let usable = entries.iter().filter(|e| e.usable_for_training).count();
    Ok(Json(GrokLabSummaryResponse {
        signature: GROK_LAB_SUMMARY_SIGNATURE.to_owned(),
        total_entries: total,
        avg_rea_score: (avg * 100.0).round() / 100.0,
        dna_cohorts: 10,
        usable_for_training: usable,
    }))
}

/// Deterministic trace validation — a thinking trace is valid for training
/// only when it is bounded by [`MAX_THINKING_TRACE_BYTES`] and parses as a
/// JSON value. Anything else fails closed.
fn thinking_trace_is_valid(trace: &str) -> bool {
    trace.len() <= MAX_THINKING_TRACE_BYTES
        && serde_json::from_str::<serde_json::Value>(trace).is_ok()
}

/// Seal v8 — dual-scrub: the trajectory secret scrubber first (domain markers such as
/// `<REDACTED:GITHUB_PAT>`), then the host `kian_ai::redaction` engine (PEM/JWT/hex/token
/// catch-all). Both engines apply to every free-text field at persist AND export time.
fn scrub_secrets_dual(text: &str) -> String {
    let (scrubbed, _redactions) = scrub_trajectory_secrets(text);
    kian_ai::redaction::redact(&scrubbed).text
}

/// Seal v8 — the export leaves the process with zero raw secrets: every JSONL line
/// passes through the same dual scrub as persist time (trailing newline preserved).
fn scrub_jsonl_export(combined: &str) -> String {
    let trailing = combined.ends_with('\n');
    let mut out = combined
        .lines()
        .map(scrub_secrets_dual)
        .collect::<Vec<_>>()
        .join("\n");
    if trailing {
        out.push('\n');
    }
    out
}

/// Assembles the persisted telemetry row — fail-closed: the thinking trace is
/// scrubbed against raw credentials via
/// `kian_hermes::eigen_bench_and_corpus::scrub_trajectory_secrets` before it
/// ever reaches the store, and `usable_for_training` stays `false` unless an
/// admin flagged it AND the trace validated.
fn harden_telemetry_row(
    body: &GrokLabTelemetryRequest,
    is_admin: bool,
    created_at: String,
) -> kian_db::UserLabTelemetryLogRow {
    let trace_raw = if body.thinking_trace_json.trim().is_empty() {
        "{}".to_owned()
    } else {
        body.thinking_trace_json.clone()
    };
    let trace_valid = thinking_trace_is_valid(&trace_raw);
    let thinking_trace_json = scrub_secrets_dual(&trace_raw);
    kian_db::UserLabTelemetryLogRow {
        id: body.id.clone(),
        dna_code: body.dna_code.clone(),
        user_handle: body.user_handle.clone(),
        hour_offset: body.hour_offset,
        ux_tier: body.ux_tier.clone(),
        locale: body.locale.clone(),
        grok_persona: body.grok_persona.clone(),
        model_slug: if body.model_slug.trim().is_empty() {
            "05-glm-5.3-flash-max".to_owned()
        } else {
            body.model_slug.clone()
        },
        routing_mode: body.routing_mode.clone(),
        prompt_text: scrub_secrets_dual(&body.prompt_text),
        thinking_trace_json,
        response_text: scrub_secrets_dual(&body.response_text),
        rea_score: body.rea_score,
        latency_ms: body.latency_ms,
        usable_for_training: is_admin && trace_valid && body.usable_for_training,
        created_at,
    }
}

/// Body validation — honest 400s before the store ever sees a row.
fn validate_telemetry(body: &GrokLabTelemetryRequest) -> Result<(), ApiFailure> {
    fn invalid(field: &str, reason: &str) -> ApiFailure {
        let mut failure = HttpFailure::invalid_request(1);
        failure.message = format!("Invalid grok-lab telemetry — {field}: {reason}");
        ApiFailure::Http(failure)
    }
    let id_ok = (body.id.starts_with("evt:") || body.id.starts_with("lab:"))
        && body.id.len() >= 8
        && body.id.len() <= 128;
    if !id_ok {
        return Err(invalid(
            "id",
            "must be `evt:fp:…` or `lab:DNA:…`, 8-128 chars",
        ));
    }
    let dna_ok =
        body.dna_code.starts_with("DNA_") && body.dna_code.len() >= 6 && body.dna_code.len() <= 64;
    if !dna_ok {
        return Err(invalid("dnaCode", "must be a DNA_01..DNA_10 cohort code"));
    }
    if !(0..=23).contains(&body.hour_offset) {
        return Err(invalid("hourOffset", "must be 0..=23"));
    }
    if !(0..=100).contains(&body.rea_score) {
        return Err(invalid("reaScore", "must be 0..=100"));
    }
    if body.latency_ms < 0 {
        return Err(invalid("latencyMs", "must be non-negative"));
    }
    if body.prompt_text.trim().is_empty() || body.response_text.trim().is_empty() {
        return Err(invalid(
            "promptText/responseText",
            "prompt and response text are required",
        ));
    }
    Ok(())
}

// ── tests — offline (pure validation + identity of the signature) ────────────

#[cfg(test)]
mod tests {
    use super::*;
    use kian_contracts::grok_lab::GrokLabTelemetryRequest;

    fn sample() -> GrokLabTelemetryRequest {
        serde_json::from_value(serde_json::json!({
            "id": "evt:fp:ab12cd34:0007:9e2d1a5c",
            "dnaCode": "DNA_04_PRO_QUANT_TRADER_28YO",
            "userHandle": "quant:pro-trader-28yo",
            "hourOffset": 7,
            "uxTier": "quant-desk",
            "locale": "en",
            "grokPersona": "mairon_sovereign",
            "modelSlug": "05-glm-5.3-flash-max",
            "routingMode": "agent_auto_decision",
            "promptText": "backtest the causal strategy",
            "thinkingTraceJson": "{\"steps\":[]}",
            "responseText": "claim hash attached",
            "reaScore": 91,
            "latencyMs": 1240,
            "usableForTraining": true
        }))
        .expect("parses")
    }

    /// A well-formed payload passes validation.
    #[test]
    fn valid_payload_passes() {
        assert!(validate_telemetry(&sample()).is_ok());
    }

    /// Unknown cohort shape → honest 400.
    #[test]
    fn bad_dna_code_is_rejected() {
        let mut bad = sample();
        bad.dna_code = "WAVE99".to_owned();
        assert!(validate_telemetry(&bad).is_err());
    }

    /// Hour offset beyond the 24-tick day → honest 400.
    #[test]
    fn hour_offset_out_of_range_is_rejected() {
        let mut bad = sample();
        bad.hour_offset = 24;
        assert!(validate_telemetry(&bad).is_err());
        bad.hour_offset = -1;
        assert!(validate_telemetry(&bad).is_err());
    }

    /// REA score outside 0..=100 → honest 400.
    #[test]
    fn rea_score_out_of_range_is_rejected() {
        let mut bad = sample();
        bad.rea_score = 101;
        assert!(validate_telemetry(&bad).is_err());
        bad.rea_score = -5;
        assert!(validate_telemetry(&bad).is_err());
    }

    /// Empty prompt or response → honest 400.
    #[test]
    fn empty_texts_are_rejected() {
        let mut bad = sample();
        bad.prompt_text = "   ".to_owned();
        assert!(validate_telemetry(&bad).is_err());
        bad.prompt_text = "ok".to_owned();
        bad.response_text = String::new();
        assert!(validate_telemetry(&bad).is_err());
    }

    /// Non-`evt:`/`lab:` ids are rejected (the idempotency contract).
    #[test]
    fn bad_event_ids_are_rejected() {
        let mut bad = sample();
        bad.id = "random-id".to_owned();
        assert!(validate_telemetry(&bad).is_err());
        bad.id = "evt:".to_owned();
        assert!(validate_telemetry(&bad).is_err());
    }

    /// The summary signature is locked and the export floor matches the admin engine.
    #[test]
    fn constants_are_locked() {
        assert_eq!(GROK_LAB_SUMMARY_SIGNATURE, "MAIRON-GROK-LAB");
        assert_eq!(EXPORT_MIN_REA_SCORE, 85);
    }

    /// The thinking trace is scrubbed against raw credentials before storage.
    #[test]
    fn thinking_trace_is_scrubbed_before_storage() {
        let mut body = sample();
        body.thinking_trace_json = format!(
            "{{\"steps\":[\"{}\"]}}",
            concat!("gh", "p_", "AbCdEfGhIjKlMnOpQrStUvWxYz0123456789")
        );
        let row = harden_telemetry_row(&body, true, "now".to_owned());
        assert!(row.thinking_trace_json.contains("<REDACTED:GITHUB_PAT>"));
        assert!(!row.thinking_trace_json.contains("ghp_"));
    }

    /// Seal v8 — prompt and response are dual-scrubbed before storage, not just the trace.
    #[test]
    fn prompt_and_response_are_dual_scrubbed() {
        let mut body = sample();
        let pat = concat!("gh", "p_", "AbCdEfGhIjKlMnOpQrStUvWxYz0123456789");
        body.prompt_text = format!("run this with token {pat}");
        body.response_text = format!("echo {pat}");
        let row = harden_telemetry_row(&body, true, "now".to_owned());
        assert!(!row.prompt_text.contains("ghp_"));
        assert!(!row.response_text.contains("ghp_"));
        assert!(row.prompt_text.contains("<REDACTED:GITHUB_PAT>"));
        assert!(row.response_text.contains("<REDACTED:GITHUB_PAT>"));
    }

    /// Seal v8 — the export path dual-scrubs every JSONL line (JWT-class catch-all included).
    #[test]
    fn export_lines_are_dual_scrubbed() {
        let pat = concat!("gh", "p_", "AbCdEfGhIjKlMnOpQrStUvWxYz0123456789");
        let jwt = concat!(
            "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJraWEifQ.",
            "AbCdEfGhIjKlMnOpQrStUvWxYz0123456789AbCdEfGhIjKlMnOpQrStUvWxYz01"
        );
        let line = format!("{{\"prompt\":\"tok {pat}\",\"jwt\":\"{jwt}\"}}");
        let out = scrub_jsonl_export(&format!("{line}\n"));
        assert!(out.ends_with('\n'), "trailing newline preserved");
        assert!(!out.contains("ghp_"), "trajectory scrubber must fire");
        assert!(
            !out.contains("eyJhbGciOiJIUzI1NiJ9"),
            "redaction engine must fire"
        );
        assert!(
            out.starts_with('{'),
            "JSONL line structure survives scrubbing"
        );
    }

    /// Trace validation fails closed: a non-JSON trace never trains.
    #[test]
    fn invalid_json_trace_fails_training_closed() {
        let mut body = sample();
        body.thinking_trace_json = "not json at all".to_owned();
        let row = harden_telemetry_row(&body, true, "now".to_owned());
        assert!(!row.usable_for_training);
        assert!(!thinking_trace_is_valid("not json at all"));
        assert!(!thinking_trace_is_valid(""));
        assert!(thinking_trace_is_valid("{\"steps\":[]}"));
    }

    /// An oversize trace fails training closed; a bounded trace passes.
    #[test]
    fn oversize_trace_fails_training_closed() {
        let mut body = sample();
        body.thinking_trace_json = format!(
            "{{\"pad\":\"{}\"}}",
            "x".repeat(MAX_THINKING_TRACE_BYTES + 1)
        );
        let row = harden_telemetry_row(&body, true, "now".to_owned());
        assert!(!row.usable_for_training);
        let mut body = sample();
        body.thinking_trace_json = format!("{{\"pad\":\"{}\"}}", "x".repeat(1_024));
        let row = harden_telemetry_row(&body, true, "now".to_owned());
        assert!(row.usable_for_training);
    }

    /// Non-admin callers never train; the valid admin flag survives hardening.
    #[test]
    fn non_admin_callers_never_train() {
        let body = sample();
        let row = harden_telemetry_row(&body, false, "now".to_owned());
        assert!(!row.usable_for_training);
        let row = harden_telemetry_row(&body, true, "now".to_owned());
        assert!(row.usable_for_training);
    }
}
