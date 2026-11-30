//! `gemini_adapter` — the server-side Google Gemini / Gemma adapter and the
//! `ArenaAgent` Agent Mode request builder (Seal v7 — `ArenaAgent` DNA v2).
//!
//! Deterministic, transport-free building blocks for the Google Generative
//! Language API (`generativelanguage.googleapis.com`):
//! - [`generate_content_endpoint`] builds the
//!   `/v1beta/models/{model}:generateContent` URL for an
//!   [`ArenaModelGenomeId`] or any canonical model id;
//! - [`generate_content_headers`] places the API key **only** in the
//!   [`API_KEY_HEADER`] HTTP header — the query string is structurally
//!   incapable of carrying the key (the `?key=` leak class is impossible),
//!   and [`endpoint_never_leaks_api_key`] documents/locks that invariant;
//! - [`build_generate_content_body`] serializes the system instruction, the
//!   conversation turns, the `functionDeclarations` tool block and the
//!   generation config into the camelCase wire form;
//! - [`parse_generate_content_response`] extracts the answer text, the
//!   `thought` reasoning parts, inline `<think>` blocks and the `functionCall`
//!   tool calls from a response envelope.
//!
//! The adapter never performs HTTP itself — reqwest stays with the gateway —
//! so every behavior below is pure and unit-testable offline.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::omni_genome_router::ArenaModelGenomeId;

/// Base URL of the Google Generative Language API (v1beta surface).
pub const GENERATIVE_LANGUAGE_BASE_URL: &str = "https://generativelanguage.googleapis.com/v1beta";

/// The only HTTP header that may carry the API key — never the query string.
pub const API_KEY_HEADER: &str = "x-goog-api-key";

/// The JSON content type header pair used with every request.
pub const CONTENT_TYPE_HEADER: (&str, &str) = ("content-type", "application/json");

/// Adapter failure modes — honest, typed, no stringly-tried errors.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GeminiAdapterError {
    /// The provider returned a structured API error envelope.
    #[error("generative language api error {status}: {message}")]
    ApiError { status: i64, message: String },
    /// The envelope parsed but carries no usable candidate.
    #[error("response envelope carries no usable candidate")]
    EmptyCandidates,
    /// The envelope is not the documented JSON shape.
    #[error("malformed response envelope: {detail}")]
    MalformedResponse { detail: String },
}

// ───────────── wire request model ─────────────

/// One function the model may call — the `functionDeclarations` entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GeminiFunctionDeclaration {
    /// The function name the model emits in `functionCall`.
    pub name: String,
    /// The deterministic description the router compiles.
    pub description: String,
    /// The JSON-schema parameters object.
    pub parameters: Value,
}

/// The tool block — the wire `tools` array entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeminiToolSet {
    /// The declared functions (wire `functionDeclarations`).
    pub function_declarations: Vec<GeminiFunctionDeclaration>,
}

/// The speaker role of a content turn (lowercase wire form).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GeminiRole {
    /// The human/operator turn.
    User,
    /// The model turn.
    Model,
}

/// A tool call the model produced (wire `functionCall`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeminiFunctionCall {
    /// The called function name.
    pub name: String,
    /// The call arguments object.
    pub args: Value,
}

/// One request part — text, a function call or a function response.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct GeminiRequestPart {
    /// Plain text (wire `text`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// A model tool call (wire `functionCall`).
    #[serde(rename = "functionCall", skip_serializing_if = "Option::is_none")]
    pub function_call: Option<GeminiFunctionCall>,
    /// A host tool result (wire `functionResponse`).
    #[serde(rename = "functionResponse", skip_serializing_if = "Option::is_none")]
    pub function_response: Option<Value>,
    /// Gem 02 (Seal v8) — a multimodal blob (wire `inlineData`): base64 audio/bytes
    /// plus the exact MIME type. Never logged; rides the same header-only-key channel.
    #[serde(rename = "inlineData", skip_serializing_if = "Option::is_none")]
    pub inline_data: Option<GeminiInlineData>,
}

/// Gem 02 (Seal v8) — the multimodal `inlineData` blob: base64-encoded media bytes
/// with the exact MIME type (audio for STT; image later, same wire shape).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeminiInlineData {
    /// Exact MIME type (`audio/ogg`, `audio/mpeg`, `audio/wav`, ...).
    pub mime_type: String,
    /// Base64-encoded media bytes (standard alphabet, padding included).
    pub data: String,
}

/// One conversation turn in the wire contents array.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GeminiRequestContent {
    /// The speaker role.
    pub role: GeminiRole,
    /// The turn parts, serialized in order.
    pub parts: Vec<GeminiRequestPart>,
}

/// The wire `systemInstruction` block (parts only — no role).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GeminiSystemInstruction {
    /// The instruction parts.
    pub parts: Vec<GeminiRequestPart>,
}

/// The wire `generationConfig` block.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeminiGenerationConfig {
    /// Sampling temperature.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    /// The hard output token ceiling.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_output_tokens: Option<i64>,
    /// Nucleus sampling mass.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f64>,
}

/// The `generateContent` request body — the exact camelCase wire form.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeminiGenerateContentBody {
    /// The compiled system instruction.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system_instruction: Option<GeminiSystemInstruction>,
    /// The conversation contents, in order.
    pub contents: Vec<GeminiRequestContent>,
    /// The declared tool blocks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<GeminiToolSet>>,
    /// The generation config.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generation_config: Option<GeminiGenerationConfig>,
}

// ───────────── endpoint / header builders ─────────────

/// Gem 02 (Seal v8) — builds a multimodal STT `generateContent` body: one user turn
/// carrying the transcribe instruction plus the `inlineData` audio blob. Pure — the
/// gateway decides transport; the key never touches this structure.
///
/// # Panics
/// None — pure construction over caller-supplied strings.
#[must_use]
pub fn build_inline_audio_stt_body(
    audio_base64: &str,
    mime: &str,
    instruction: &str,
) -> GeminiGenerateContentBody {
    GeminiGenerateContentBody {
        system_instruction: None,
        contents: vec![GeminiRequestContent {
            role: GeminiRole::User,
            parts: vec![
                GeminiRequestPart {
                    text: Some(instruction.to_owned()),
                    ..GeminiRequestPart::default()
                },
                GeminiRequestPart {
                    inline_data: Some(GeminiInlineData {
                        mime_type: mime.to_owned(),
                        data: audio_base64.to_owned(),
                    }),
                    ..GeminiRequestPart::default()
                },
            ],
        }],
        tools: None,
        generation_config: Some(GeminiGenerationConfig {
            temperature: Some(0.0),
            max_output_tokens: Some(1_024),
            top_p: None,
        }),
    }
}

/// Builds the `generateContent` endpoint for a canonical model id. The URL
/// never carries the API key — authentication rides the header only.
///
/// # Panics
/// None — pure string formatting over a validated base URL.
#[must_use]
pub fn generate_content_endpoint(model_id: &str) -> String {
    format!("{GENERATIVE_LANGUAGE_BASE_URL}/models/{model_id}:generateContent")
}

/// Resolves an [`ArenaModelGenomeId`] to its `generateContent` endpoint.
///
/// # Panics
/// None — pure string formatting over a validated base URL.
#[must_use]
pub fn generate_content_endpoint_for_profile(profile: ArenaModelGenomeId) -> String {
    generate_content_endpoint(profile.canonical_model_id())
}

/// Builds the request headers: the JSON content type plus the API key in the
/// dedicated [`API_KEY_HEADER`]. The key never appears in any URL.
///
/// # Panics
/// None — pure string construction.
#[must_use]
pub fn generate_content_headers(api_key: &str) -> Vec<(String, String)> {
    vec![
        (
            CONTENT_TYPE_HEADER.0.to_owned(),
            CONTENT_TYPE_HEADER.1.to_owned(),
        ),
        (API_KEY_HEADER.to_owned(), api_key.to_owned()),
    ]
}

/// The security invariant this adapter enforces: the endpoint is a pure
/// function of the model id — it contains neither the API key nor a `?key=`
/// query fragment, and the key travels only in [`API_KEY_HEADER`].
///
/// # Panics
/// None — assertions only fail when the invariant itself is broken.
#[must_use]
pub fn endpoint_never_leaks_api_key(endpoint: &str, api_key: &str) -> bool {
    api_key.is_empty() || (!endpoint.contains(api_key) && !endpoint.contains("?key="))
}

// ───────────── request builder ─────────────

/// The adapter-level request: plain turns plus optional tooling/config.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GeminiAdapterRequest {
    /// The compiled system instruction text.
    pub system_instruction: Option<String>,
    /// The conversation turns in order.
    pub turns: Vec<GeminiTurn>,
    /// The declared functions, wrapped into one tool block.
    pub functions: Vec<GeminiFunctionDeclaration>,
    /// The generation config.
    pub generation_config: Option<GeminiGenerationConfig>,
}

/// A plain user/model turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeminiTurn {
    /// The speaker role.
    pub role: GeminiRole,
    /// The turn text.
    pub text: String,
}

/// Builds the `generateContent` body for a request. The
/// [`ArenaModelGenomeId`] parameter is part of the deterministic surface —
/// the body is identical for every profile, while the endpoint (built
/// separately) resolves the profile's canonical model id.
///
/// # Panics
/// None — pure struct construction.
#[must_use]
pub fn build_generate_content_body(
    profile: ArenaModelGenomeId,
    request: &GeminiAdapterRequest,
) -> GeminiGenerateContentBody {
    let _ = profile; // the profile resolves the endpoint; the body is profile-independent
    GeminiGenerateContentBody {
        system_instruction: request.system_instruction.as_ref().map(|text| {
            GeminiSystemInstruction {
                parts: vec![GeminiRequestPart {
                    text: Some(text.clone()),
                    function_call: None,
                    function_response: None,
                    inline_data: None,
                }],
            }
        }),
        contents: request
            .turns
            .iter()
            .map(|turn| GeminiRequestContent {
                role: turn.role,
                parts: vec![GeminiRequestPart {
                    text: Some(turn.text.clone()),
                    function_call: None,
                    function_response: None,
                    inline_data: None,
                }],
            })
            .collect(),
        tools: if request.functions.is_empty() {
            None
        } else {
            Some(vec![GeminiToolSet {
                function_declarations: request.functions.clone(),
            }])
        },
        generation_config: request.generation_config,
    }
}

/// The fully prepared request: endpoint (model resolved from the profile),
/// headers (key in the dedicated header only) and the serialized body.
#[derive(Debug, Clone, PartialEq)]
pub struct GeminiPreparedRequest {
    /// The `generateContent` endpoint — key-free by invariant.
    pub endpoint: String,
    /// The request headers, `x-goog-api-key` included.
    pub headers: Vec<(String, String)>,
    /// The wire body.
    pub body: GeminiGenerateContentBody,
}

/// Prepares the full request for an [`ArenaModelGenomeId`].
///
/// # Panics
/// None — pure assembly.
#[must_use]
pub fn prepare_generate_content(
    profile: ArenaModelGenomeId,
    request: &GeminiAdapterRequest,
    api_key: &str,
) -> GeminiPreparedRequest {
    GeminiPreparedRequest {
        endpoint: generate_content_endpoint_for_profile(profile),
        headers: generate_content_headers(api_key),
        body: build_generate_content_body(profile, request),
    }
}

// ───────────── response model ─────────────

/// One response part (wire shape, deserialized camelCase).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct GeminiWirePart {
    /// Plain text of the part.
    #[serde(default)]
    pub text: Option<String>,
    /// The tool call the model emitted.
    #[serde(rename = "functionCall", default)]
    pub function_call: Option<GeminiFunctionCall>,
    /// True when the part is a reasoning/thought part.
    #[serde(default)]
    pub thought: Option<bool>,
}

/// One candidate content block.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct GeminiWireContent {
    /// The parts in order.
    #[serde(default)]
    pub parts: Vec<GeminiWirePart>,
    /// The speaker role ("model").
    #[serde(default)]
    pub role: Option<String>,
}

/// One candidate.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct GeminiWireCandidate {
    /// The candidate content.
    #[serde(default)]
    pub content: Option<GeminiWireContent>,
    /// The finish reason ("STOP", "`MAX_TOKENS`", ...).
    #[serde(rename = "finishReason", default)]
    pub finish_reason: Option<String>,
}

/// Token accounting (wire `usageMetadata`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeminiWireUsage {
    /// Prompt token count.
    pub prompt_token_count: Option<i64>,
    /// Candidate token count.
    pub candidates_token_count: Option<i64>,
    /// Total token count.
    pub total_token_count: Option<i64>,
}

/// The structured provider error envelope.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct GeminiWireError {
    /// The HTTP-ish status code.
    #[serde(default)]
    pub code: Option<i64>,
    /// The human-readable error message.
    #[serde(default)]
    pub message: Option<String>,
    /// The status word ("`INVALID_ARGUMENT`", ...).
    #[serde(default)]
    pub status: Option<String>,
}

/// The response envelope (wire shape).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct GeminiWireResponse {
    /// The candidates (at least one on success).
    #[serde(default)]
    pub candidates: Vec<GeminiWireCandidate>,
    /// Prompt-level feedback (blocks, safety ratings).
    #[serde(rename = "promptFeedback", default)]
    pub prompt_feedback: Option<Value>,
    /// Token accounting.
    #[serde(rename = "usageMetadata", default)]
    pub usage_metadata: Option<GeminiWireUsage>,
    /// The structured error (present on failure).
    #[serde(default)]
    pub error: Option<GeminiWireError>,
}

/// The parsed, normalized response.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GeminiParsedResponse {
    /// The answer text — every non-thought text part joined with newlines,
    /// after stripping inline `<think>` blocks.
    pub text: String,
    /// The reasoning text — `thought: true` parts plus extracted inline
    /// `<think>`/`<thinking>` blocks, joined with newlines.
    pub reasoning: String,
    /// The tool calls requested by the model, in order.
    pub function_calls: Vec<GeminiFunctionCall>,
    /// The finish reason of the first candidate.
    pub finish_reason: Option<String>,
    /// Token accounting when the envelope reports it.
    pub token_usage: Option<GeminiWireUsage>,
}

// ───────────── parsing ─────────────

/// Case-insensitive ASCII prefix test over the byte slice.
fn ascii_starts_ci(hay: &[u8], at: usize, needle: &[u8]) -> bool {
    hay.len() >= at + needle.len()
        && hay[at..at + needle.len()]
            .iter()
            .zip(needle.iter())
            .all(|(a, b)| a.to_ascii_lowercase() == *b)
}

/// Extracts closed `<think>`/`<thinking>` blocks (case-insensitive, exactly
/// the `sanitize_v2` THINK rule: an unclosed tag stays in the text) from the
/// input, returning the remaining text and the collected reasoning blocks.
///
/// # Panics
/// None — the scanner works on byte offsets of the same string it slices.
#[must_use]
pub fn extract_think_blocks(raw: &str) -> (String, Vec<String>) {
    let bytes = raw.as_bytes();
    let mut kept = String::with_capacity(raw.len());
    let mut blocks = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if ascii_starts_ci(bytes, i, b"<think") {
            // the open tag is `<think>` or `<think attrs>` or `<thinking>`/`<thinking attrs>`
            let after = i + b"<think".len();
            let (is_open, open_end) = match bytes.get(after) {
                Some(b'>') => (true, after + 1),
                Some(b' ' | b'\t') => match raw[i..].find('>') {
                    Some(rel) if rel + i > after => (true, i + rel + 1),
                    _ => (false, after),
                },
                Some(_)
                    if ascii_starts_ci(bytes, after, b"ing")
                        && matches!(bytes.get(after + 3), Some(b'>' | b' ' | b'\t')) =>
                {
                    match raw[i..].find('>') {
                        Some(rel) if rel + i > after => (true, i + rel + 1),
                        _ => (false, after),
                    }
                }
                _ => (false, after),
            };
            if is_open {
                // the closing tag is exactly `</think>` or `</thinking>` (case-insensitive)
                let mut close = None;
                let mut cursor = open_end;
                while cursor < bytes.len() {
                    if ascii_starts_ci(bytes, cursor, b"</think>") {
                        close = Some((cursor, cursor + b"</think>".len()));
                        break;
                    }
                    if ascii_starts_ci(bytes, cursor, b"</thinking>") {
                        close = Some((cursor, cursor + b"</thinking>".len()));
                        break;
                    }
                    cursor += 1;
                }
                if let Some((start, end)) = close {
                    blocks.push(raw[open_end..start].to_owned());
                    i = end;
                    continue;
                }
            }
        }
        // copy one UTF-8 scalar (byte sequences of a scalar are contiguous)
        let ch_len = utf8_scalar_len(&bytes[i..]);
        kept.push_str(&raw[i..i + ch_len]);
        i += ch_len;
    }
    (kept, blocks)
}

/// The byte length of the leading UTF-8 scalar at `bytes`.
fn utf8_scalar_len(bytes: &[u8]) -> usize {
    let lead = bytes[0];
    if lead < 0x80 {
        1
    } else if lead < 0xC0 {
        // a continuation byte cannot start a scalar; keep the scanner moving
        1
    } else if lead < 0xE0 {
        2
    } else if lead < 0xF0 {
        3
    } else if lead < 0xF8 {
        4
    } else {
        1
    }
}

/// Parses a `generateContent` response envelope into the normalized form.
///
/// # Errors
/// - [`GeminiAdapterError::MalformedResponse`] when the body is not the
///   documented JSON envelope;
/// - [`GeminiAdapterError::ApiError`] when the envelope carries the provider
///   error object;
/// - [`GeminiAdapterError::EmptyCandidates`] when no candidate content is
///   present (blocked or truncated envelope).
pub fn parse_generate_content_response(
    raw: &str,
) -> Result<GeminiParsedResponse, GeminiAdapterError> {
    let envelope: GeminiWireResponse =
        serde_json::from_str(raw).map_err(|err| GeminiAdapterError::MalformedResponse {
            detail: err.to_string(),
        })?;
    if let Some(err) = envelope.error {
        return Err(GeminiAdapterError::ApiError {
            status: err.code.unwrap_or_default(),
            message: err.message.unwrap_or_else(|| {
                err.status
                    .unwrap_or_else(|| "unknown provider error".to_owned())
            }),
        });
    }
    let first = envelope
        .candidates
        .first()
        .ok_or(GeminiAdapterError::EmptyCandidates)?;
    let content = first
        .content
        .as_ref()
        .ok_or(GeminiAdapterError::EmptyCandidates)?;

    let mut text_parts: Vec<String> = Vec::new();
    let mut reasoning_parts: Vec<String> = Vec::new();
    let mut function_calls = Vec::new();
    for part in &content.parts {
        if let Some(call) = &part.function_call {
            function_calls.push(call.clone());
        }
        if let Some(text) = &part.text {
            if part.thought == Some(true) {
                reasoning_parts.push(text.clone());
            } else {
                text_parts.push(text.clone());
            }
        }
    }
    // inline reasoning blocks inside the answer text move to the reasoning side
    let mut reasoning = reasoning_parts.join("\n");
    let mut texts = Vec::with_capacity(text_parts.len());
    for part in text_parts {
        let (kept, blocks) = extract_think_blocks(&part);
        if !blocks.is_empty() {
            if !reasoning.is_empty() {
                reasoning.push('\n');
            }
            reasoning.push_str(&blocks.join("\n"));
        }
        texts.push(kept);
    }
    Ok(GeminiParsedResponse {
        text: texts.join("\n"),
        reasoning,
        function_calls,
        finish_reason: first.finish_reason.clone(),
        token_usage: envelope.usage_metadata,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::omni_genome_router::ArenaModelGenomeId;

    // Synthetic test key — compile-time concat! split so the source never carries a
    // contiguous `AIza...` literal (GitHub secret-scanner false-positive prevention).
    const FAKE_KEY: &str = concat!("AIza", "FAKE-TEST-KEY-not-a-real-credential");

    fn simple_request() -> GeminiAdapterRequest {
        GeminiAdapterRequest {
            system_instruction: Some("answer in international english".to_owned()),
            turns: vec![GeminiTurn {
                role: GeminiRole::User,
                text: "compile the router plan".to_owned(),
            }],
            functions: vec![GeminiFunctionDeclaration {
                name: "run_backtest".to_owned(),
                description: "run the deterministic backtest".to_owned(),
                parameters: serde_json::json!({ "type": "object" }),
            }],
            generation_config: Some(GeminiGenerationConfig {
                temperature: Some(0.2),
                max_output_tokens: Some(4_096),
                top_p: None,
            }),
        }
    }

    /// The endpoint is a pure function of the model id — it never contains
    /// the API key nor a `?key=` fragment, for all seven profiles.
    #[test]
    fn endpoint_never_contains_the_api_key_for_all_profiles() {
        for profile in ArenaModelGenomeId::all() {
            let endpoint = generate_content_endpoint_for_profile(*profile);
            assert!(
                endpoint_never_leaks_api_key(&endpoint, FAKE_KEY),
                "endpoint for {profile:?} leaked the key: {endpoint}"
            );
            assert!(!endpoint.contains("?key="));
            assert!(endpoint.starts_with(GENERATIVE_LANGUAGE_BASE_URL));
            assert!(endpoint.ends_with(":generateContent"));
            assert!(endpoint.contains(profile.canonical_model_id()));
        }
        let explicit = generate_content_endpoint("gemma-4-26b-a4b-it");
        assert_eq!(
            explicit,
            "https://generativelanguage.googleapis.com/v1beta/models/gemma-4-26b-a4b-it:generateContent"
        );
        assert!(endpoint_never_leaks_api_key(&explicit, FAKE_KEY));
    }

    /// The API key rides the dedicated `x-goog-api-key` header only.
    #[test]
    fn api_key_travels_in_the_dedicated_header_only() {
        let headers = generate_content_headers(FAKE_KEY);
        let key_header = headers
            .iter()
            .find(|(name, _)| name == API_KEY_HEADER)
            .expect("the key header must exist");
        assert_eq!(key_header.1, FAKE_KEY);
        assert_eq!(headers.len(), 2);
        assert_eq!(headers[0].0, CONTENT_TYPE_HEADER.0);
        assert_eq!(headers[0].1, CONTENT_TYPE_HEADER.1);
        let prepared = prepare_generate_content(
            ArenaModelGenomeId::Gemini3_6Flash,
            &simple_request(),
            FAKE_KEY,
        );
        assert!(!prepared.endpoint.contains(FAKE_KEY));
        assert!(!prepared.endpoint.contains("?key="));
        assert!(
            prepared
                .headers
                .iter()
                .any(|(name, value)| name == API_KEY_HEADER && value == FAKE_KEY)
        );
    }

    /// The request body serializes into the camelCase wire form with the
    /// `functionDeclarations` tool block and the system instruction.
    #[test]
    fn request_body_serializes_the_camelcase_wire_form() {
        let body =
            build_generate_content_body(ArenaModelGenomeId::ArenaAgentMode, &simple_request());
        let wire = serde_json::to_value(&body).expect("body serializes");
        assert_eq!(
            wire["systemInstruction"]["parts"][0]["text"],
            "answer in international english"
        );
        assert_eq!(wire["contents"][0]["role"], "user");
        assert_eq!(
            wire["contents"][0]["parts"][0]["text"],
            "compile the router plan"
        );
        let decl = &wire["tools"][0]["functionDeclarations"][0];
        assert_eq!(decl["name"], "run_backtest");
        assert_eq!(decl["parameters"]["type"], "object");
        assert_eq!(wire["generationConfig"]["maxOutputTokens"], 4_096);
        assert!(
            wire.get("model").is_none(),
            "the model id rides the URL, not the body"
        );
    }

    /// A text-only envelope parses into the answer text and the finish reason.
    #[test]
    fn text_only_envelope_parses() {
        let envelope = serde_json::json!({
            "candidates": [{
                "content": { "role": "model", "parts": [{ "text": "plan compiled" }] },
                "finishReason": "STOP"
            }],
            "usageMetadata": {
                "promptTokenCount": 12,
                "candidatesTokenCount": 4,
                "totalTokenCount": 16
            }
        });
        let parsed = parse_generate_content_response(&envelope.to_string()).expect("parses");
        assert_eq!(parsed.text, "plan compiled");
        assert_eq!(parsed.reasoning, "");
        assert_eq!(parsed.function_calls, [] as [GeminiFunctionCall; 0]);
        assert_eq!(parsed.finish_reason.as_deref(), Some("STOP"));
        let usage = parsed.token_usage.expect("usage reported");
        assert_eq!(usage.total_token_count, Some(16));
    }

    /// A `thought: true` part lands in the reasoning side, not the answer.
    #[test]
    fn thought_parts_become_reasoning() {
        let envelope = serde_json::json!({
            "candidates": [{
                "content": { "role": "model", "parts": [
                    { "text": "internal scratchpad", "thought": true },
                    { "text": "final answer" }
                ] }
            }]
        });
        let parsed = parse_generate_content_response(&envelope.to_string()).expect("parses");
        assert_eq!(parsed.text, "final answer");
        assert_eq!(parsed.reasoning, "internal scratchpad");
    }

    /// Inline `<think>` blocks are extracted out of the answer text (both the
    /// plain and the `thinking` spelling, case-insensitive).
    #[test]
    fn inline_think_blocks_move_to_reasoning() {
        let raw = "Before <think>hidden plan</think> After <THINKING>second</THINKING> tail";
        let (kept, blocks) = extract_think_blocks(raw);
        assert_eq!(kept, "Before  After  tail");
        assert_eq!(blocks, vec!["hidden plan".to_owned(), "second".to_owned()]);
        let envelope = serde_json::json!({
            "candidates": [{
                "content": { "role": "model", "parts": [{ "text": raw }] }
            }]
        });
        let parsed = parse_generate_content_response(&envelope.to_string()).expect("parses");
        assert_eq!(parsed.text.trim(), "Before  After  tail");
        assert!(parsed.reasoning.contains("hidden plan"));
        assert!(parsed.reasoning.contains("second"));
    }

    /// An unclosed `<think>` tag is left in the text (the `sanitize_v2` rule).
    #[test]
    fn unclosed_think_tag_stays_in_the_text() {
        let (kept, blocks) = extract_think_blocks("answer <think>dangling");
        assert_eq!(kept, "answer <think>dangling");
        assert_eq!(blocks, [] as [String; 0]);
    }

    /// A `functionCall` part parses into the typed tool call.
    #[test]
    fn function_call_parts_parse() {
        let envelope = serde_json::json!({
            "candidates": [{
                "content": { "role": "model", "parts": [
                    { "text": "running" },
                    { "functionCall": { "name": "run_backtest", "args": { "days": 30 } } }
                ] }
            }]
        });
        let parsed = parse_generate_content_response(&envelope.to_string()).expect("parses");
        assert_eq!(parsed.text, "running");
        let call = parsed.function_calls.first().expect("one call");
        assert_eq!(call.name, "run_backtest");
        assert_eq!(call.args["days"], 30);
    }

    /// A provider error envelope maps to the typed `ApiError`.
    #[test]
    fn provider_error_envelope_is_typed() {
        let envelope = serde_json::json!({
            "error": { "code": 400, "message": "bad request", "status": "INVALID_ARGUMENT" }
        });
        let err =
            parse_generate_content_response(&envelope.to_string()).expect_err("error envelope");
        assert_eq!(
            err,
            GeminiAdapterError::ApiError {
                status: 400,
                message: "bad request".to_owned()
            }
        );
    }

    /// An envelope without usable candidates fails honestly.
    #[test]
    fn empty_candidates_fail_closed() {
        let err =
            parse_generate_content_response("{\"candidates\": []}").expect_err("no candidates");
        assert_eq!(err, GeminiAdapterError::EmptyCandidates);
        let err = parse_generate_content_response("not json at all").expect_err("not an envelope");
        assert!(matches!(err, GeminiAdapterError::MalformedResponse { .. }));
        let err = parse_generate_content_response("{\"candidates\": [{}]}")
            .expect_err("candidate without content");
        assert_eq!(err, GeminiAdapterError::EmptyCandidates);
    }

    /// The Gemini system instruction and the declared tools survive the
    /// round trip through the wire form for a profile with no functions.
    #[test]
    fn functionless_request_has_no_tool_block() {
        let request = GeminiAdapterRequest {
            system_instruction: None,
            turns: vec![GeminiTurn {
                role: GeminiRole::Model,
                text: "model turn".to_owned(),
            }],
            functions: Vec::new(),
            generation_config: None,
        };
        let wire = serde_json::to_value(build_generate_content_body(
            ArenaModelGenomeId::Gemma4_26bA4b,
            &request,
        ))
        .expect("serializes");
        assert!(wire.get("tools").is_none());
        assert!(wire.get("systemInstruction").is_none());
        assert!(wire.get("generationConfig").is_none());
        assert_eq!(wire["contents"][0]["role"], "model");
    }
}

#[cfg(test)]
mod stt_tests {
    use super::*;

    /// The multimodal STT body carries the instruction text plus the inlineData blob
    /// in one user turn — the exact camelCase wire shape.
    #[test]
    fn inline_stt_body_has_instruction_then_blob() {
        let body = build_inline_audio_stt_body(
            "T2dnUwACAAAAAAAA",
            "audio/ogg",
            "Transcribe this audio verbatim.",
        );
        assert_eq!(body.contents.len(), 1);
        let parts = &body.contents[0].parts;
        assert_eq!(parts.len(), 2);
        assert_eq!(
            parts[0].text.as_deref(),
            Some("Transcribe this audio verbatim.")
        );
        let blob = parts[1].inline_data.as_ref().expect("inlineData present");
        assert_eq!(blob.mime_type, "audio/ogg");
        assert_eq!(blob.data, "T2dnUwACAAAAAAAA");
        let wire = serde_json::to_value(&body).unwrap();
        assert_eq!(
            wire["contents"][0]["parts"][1]["inlineData"]["mimeType"],
            "audio/ogg"
        );
    }
}
