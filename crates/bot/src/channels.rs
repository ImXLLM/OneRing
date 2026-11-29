//! Multi-channel ingress primitives. No network or filesystem access.
//! Signature functions operate on the exact HTTP body bytes, before JSON parsing.
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

/// Supported transport names; email is represented by a trusted webhook bridge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MaironChannelKind {
    Telegram,
    Discord,
    Slack,
    Lark,
    WhatsApp,
    Webhook,
}

impl MaironChannelKind {
    /// Conservative limits measured in UTF-16 units, not bytes.
    #[must_use]
    pub const fn limit(self) -> usize {
        match self {
            Self::Telegram | Self::WhatsApp | Self::Webhook => 4096,
            Self::Discord => 2000,
            Self::Slack => 3000,
            Self::Lark => 4000,
        }
    }
}

/// Attachment references are provider-controlled opaque IDs or URLs; never fetch them blindly.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaironInboundEnvelope {
    pub channel: MaironChannelKind,
    pub external_user_id: String,
    pub thread_id: Option<String>,
    pub text: String,
    pub attachments: Vec<String>,
    pub verified_signature: bool,
    pub received_at_ms: i64,
}

/// One transport-sized message; no code block spans messages.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaironOutboundChunk {
    pub channel: MaironChannelKind,
    pub text: String,
}

/// Chunking can fail because preserving an oversized or unclosed fence is impossible.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ChunkError {
    #[error("unclosed triple-backtick fence")]
    UnclosedFence,
    #[error("a fenced block exceeds the platform limit")]
    OversizedFence,
}

impl MaironOutboundChunk {
    /// Split without modifying text or splitting any triple-backtick pair.
    ///
    /// # Errors
    /// An unclosed or oversized fenced block cannot satisfy both invariants.
    pub fn split(channel: MaironChannelKind, text: &str) -> Result<Vec<Self>, ChunkError> {
        let limit = channel.limit();
        let mut chunks = Vec::new();
        let mut current = String::new();
        let mut units = 0;
        let mut rest = text;
        while !rest.is_empty() {
            if rest.starts_with("```") {
                let end = rest[3..].find("```").ok_or(ChunkError::UnclosedFence)? + 6;
                let block = &rest[..end];
                let size = block.encode_utf16().count();
                if size > limit {
                    return Err(ChunkError::OversizedFence);
                }
                if units + size > limit {
                    chunks.push(Self {
                        channel,
                        text: std::mem::take(&mut current),
                    });
                    units = 0;
                }
                current.push_str(block);
                units += size;
                rest = &rest[end..];
            } else {
                let end = rest.find("```").unwrap_or(rest.len());
                for ch in rest[..end].chars() {
                    let size = ch.len_utf16();
                    if units + size > limit {
                        chunks.push(Self {
                            channel,
                            text: std::mem::take(&mut current),
                        });
                        units = 0;
                    }
                    current.push(ch);
                    units += size;
                }
                rest = &rest[end..];
            }
        }
        if !current.is_empty() {
            chunks.push(Self {
                channel,
                text: current,
            });
        }
        Ok(chunks)
    }
}

fn verify_hmac(secret: &[u8], message: &[u8], supplied_hex: &str) -> bool {
    if secret.is_empty() {
        return false;
    }
    let Ok(signature) = hex::decode(supplied_hex) else {
        return false;
    };
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(secret) else {
        return false;
    };
    mac.update(message);
    mac.verify_slice(&signature).is_ok()
}

/// Slack v0 signing, with a five-minute freshness window (seconds).
#[must_use]
pub fn verify_slack(
    secret: &[u8],
    timestamp: &str,
    signature: &str,
    body: &[u8],
    now: i64,
) -> bool {
    let Ok(ts) = timestamp.parse::<i64>() else {
        return false;
    };
    if now.abs_diff(ts) > 300 {
        return false;
    }
    let Some(sig) = signature.strip_prefix("v0=") else {
        return false;
    };
    let mut input = format!("v0:{timestamp}:").into_bytes();
    input.extend_from_slice(body);
    verify_hmac(secret, &input, sig)
}

/// Meta's `X-Hub-Signature-256`, also used by the explicitly configured webhook bridge.
#[must_use]
pub fn verify_sha256_hmac(secret: &[u8], signature: &str, body: &[u8]) -> bool {
    signature
        .strip_prefix("sha256=")
        .is_some_and(|s| verify_hmac(secret, body, s))
}

/// Lark's SHA-256(timestamp || nonce || encrypt key || raw body), not HMAC.
#[must_use]
pub fn verify_lark(
    key: &[u8],
    timestamp: &str,
    nonce: &str,
    signature: &str,
    body: &[u8],
    now: i64,
) -> bool {
    let Ok(ts) = timestamp.parse::<i64>() else {
        return false;
    };
    if key.is_empty() || nonce.is_empty() || now.abs_diff(ts) > 300 {
        return false;
    }
    let Ok(sig) = hex::decode(signature) else {
        return false;
    };
    let mut hash = Sha256::new();
    hash.update(timestamp.as_bytes());
    hash.update(nonce.as_bytes());
    hash.update(key);
    hash.update(body);
    let expected = hash.finalize();
    sig.len() == expected.len() && bool::from(sig.as_slice().ct_eq(expected.as_slice()))
}

/// Discord Ed25519 over the timestamp followed by the unmodified body.
#[must_use]
pub fn verify_discord(
    public_key_hex: &str,
    timestamp: &str,
    signature: &str,
    body: &[u8],
    now: i64,
) -> bool {
    let Ok(ts) = timestamp.parse::<i64>() else {
        return false;
    };
    if now.abs_diff(ts) > 300 {
        return false;
    }
    let Ok(key) = hex::decode(public_key_hex) else {
        return false;
    };
    let Ok(key): Result<[u8; 32], _> = key.try_into() else {
        return false;
    };
    let Ok(key) = ed25519_dalek::VerifyingKey::from_bytes(&key) else {
        return false;
    };
    let Ok(sig) = hex::decode(signature) else {
        return false;
    };
    let Ok(sig) = ed25519_dalek::Signature::from_slice(&sig) else {
        return false;
    };
    let mut message = timestamp.as_bytes().to_vec();
    message.extend_from_slice(body);
    key.verify_strict(&message, &sig).is_ok()
}

/// Compare configured Telegram webhook secret without revealing its content.
#[must_use]
pub fn verify_token(expected: &str, received: &str) -> bool {
    !expected.is_empty()
        && expected.len() == received.len()
        && bool::from(expected.as_bytes().ct_eq(received.as_bytes()))
}

fn s(v: &Value, pointer: &str) -> Option<String> {
    v.pointer(pointer).and_then(|x| {
        x.as_str()
            .map(str::to_owned)
            .or_else(|| x.as_i64().map(|n| n.to_string()))
    })
}
fn refs(v: &Value, pointer: &str, field: &str) -> Vec<String> {
    v.pointer(pointer)
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |a| a.iter().filter_map(|x| s(x, field)).collect())
}
fn env(
    channel: MaironChannelKind,
    user: Option<String>,
    thread: Option<String>,
    text: Option<String>,
    attachments: Vec<String>,
    now: i64,
) -> Option<MaironInboundEnvelope> {
    let external_user_id = user.filter(|x| !x.is_empty())?;
    Some(MaironInboundEnvelope {
        channel,
        external_user_id,
        thread_id: thread,
        text: text.unwrap_or_default(),
        attachments,
        verified_signature: true,
        received_at_ms: now,
    })
}

/// Normalize supported message shapes after authentication. Empty means unsupported/non-message.
/// This function does not authenticate: only call it after successful verification.
#[must_use]
#[allow(clippy::too_many_lines, clippy::if_not_else, clippy::collapsible_if)]
pub fn normalize_verified(
    channel: MaironChannelKind,
    payload: &Value,
    now: i64,
) -> Vec<MaironInboundEnvelope> {
    let mut result = Vec::new();
    let one = match channel {
        MaironChannelKind::Slack => {
            let e = &payload["event"];
            if e["type"] != "message"
                || e.get("bot_id").is_some()
                || e.get("subtype")
                    .and_then(Value::as_str)
                    .is_some_and(|x| x != "file_share")
            {
                None
            } else {
                env(
                    channel,
                    s(e, "/user"),
                    s(e, "/thread_ts").or_else(|| s(e, "/channel")),
                    s(e, "/text"),
                    refs(e, "/files", "/id"),
                    now,
                )
            }
        }
        MaironChannelKind::Discord => {
            // HTTP interactions, not Discord Gateway MESSAGE_CREATE.
            if payload["type"] != 2 {
                None
            } else {
                let text = s(payload, "/data/options/0/value").or_else(|| s(payload, "/data/name"));
                env(
                    channel,
                    s(payload, "/member/user/id").or_else(|| s(payload, "/user/id")),
                    s(payload, "/channel_id"),
                    text,
                    Vec::new(),
                    now,
                )
            }
        }
        MaironChannelKind::Lark => {
            let e = &payload["event"];
            if payload
                .pointer("/header/event_type")
                .and_then(Value::as_str)
                != Some("im.message.receive_v1")
            {
                None
            } else {
                let content = s(e, "/message/content")
                    .and_then(|x| serde_json::from_str::<Value>(&x).ok())
                    .unwrap_or(Value::Null);
                env(
                    channel,
                    s(e, "/sender/sender_id/open_id"),
                    s(e, "/message/root_id").or_else(|| s(e, "/message/chat_id")),
                    s(&content, "/text"),
                    s(&content, "/file_key")
                        .or_else(|| s(&content, "/image_key"))
                        .into_iter()
                        .collect(),
                    now,
                )
            }
        }
        MaironChannelKind::Telegram => {
            let m = &payload["message"];
            env(
                channel,
                s(m, "/from/id"),
                s(m, "/message_thread_id").or_else(|| s(m, "/chat/id")),
                s(m, "/text").or_else(|| s(m, "/caption")),
                s(m, "/document/file_id").into_iter().collect(),
                now,
            )
        }
        MaironChannelKind::Webhook => env(
            channel,
            s(payload, "/external_user_id"),
            s(payload, "/thread_id"),
            s(payload, "/text"),
            payload["attachments"]
                .as_array()
                .map_or_else(Vec::new, |a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                }),
            now,
        ),
        MaironChannelKind::WhatsApp => None,
    };
    if let Some(envelope) = one {
        result.push(envelope);
    }
    if channel == MaironChannelKind::WhatsApp && payload["object"] == "whatsapp_business_account" {
        if let Some(entries) = payload["entry"].as_array() {
            for entry in entries {
                if let Some(changes) = entry["changes"].as_array() {
                    for change in changes {
                        if let Some(messages) =
                            change.pointer("/value/messages").and_then(Value::as_array)
                        {
                            for m in messages {
                                let kind = m["type"].as_str().unwrap_or("");
                                let att =
                                    m.get(kind).and_then(|v| s(v, "/id")).into_iter().collect();
                                let text = s(m, "/text/body")
                                    .or_else(|| m.get(kind).and_then(|v| s(v, "/caption")));
                                if let Some(e) =
                                    env(channel, s(m, "/from"), s(m, "/from"), text, att, now)
                                {
                                    result.push(e);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    use serde_json::json;
    #[test]
    fn hmac_valid_and_tamper() {
        let sig = "sha256=f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8";
        assert!(verify_sha256_hmac(
            b"key",
            sig,
            b"The quick brown fox jumps over the lazy dog"
        ));
        assert!(!verify_sha256_hmac(b"key", sig, b"changed"));
    }
    #[test]
    fn slack_signed_and_expired() {
        let mut mac = Hmac::<Sha256>::new_from_slice(b"secret").unwrap();
        mac.update(b"v0:1000:{}");
        let sig = format!("v0={}", hex::encode(mac.finalize().into_bytes()));
        assert!(verify_slack(b"secret", "1000", &sig, b"{}", 1001));
        assert!(!verify_slack(b"secret", "1000", &sig, b"{}", 1301));
    }
    #[test]
    fn lark_signed_and_changed() {
        let sig = hex::encode(Sha256::digest(b"1000noncekey{}"));
        assert!(verify_lark(b"key", "1000", "nonce", &sig, b"{}", 1000));
        assert!(!verify_lark(b"key", "1000", "nonce", &sig, b"[]", 1000));
    }
    #[test]
    fn discord_signed_and_changed() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let sig = hex::encode(key.sign(b"1000{}").to_bytes());
        let pk = hex::encode(key.verifying_key().to_bytes());
        assert!(verify_discord(&pk, "1000", &sig, b"{}", 1000));
        assert!(!verify_discord(&pk, "1000", &sig, b"[]", 1000));
    }
    #[test]
    fn chunks_preserve_fence_and_text() {
        let input = format!(
            "{} ```rust\nhello\n``` {}",
            "a".repeat(1990),
            "z".repeat(2001)
        );
        let chunks = MaironOutboundChunk::split(MaironChannelKind::Discord, &input).unwrap();
        assert_eq!(
            chunks.iter().map(|x| x.text.as_str()).collect::<String>(),
            input
        );
        assert!(chunks.iter().all(
            |c| c.text.encode_utf16().count() <= 2000 && c.text.matches("```").count() % 2 == 0
        ));
    }
    #[test]
    fn chunks_reject_impossible() {
        assert_eq!(
            MaironOutboundChunk::split(MaironChannelKind::Discord, "```unclosed"),
            Err(ChunkError::UnclosedFence)
        );
        assert_eq!(
            MaironOutboundChunk::split(
                MaironChannelKind::Discord,
                &format!("```{}```", "x".repeat(2000))
            ),
            Err(ChunkError::OversizedFence)
        );
    }
    #[test]
    fn unicode_is_not_split() {
        let text = "😀".repeat(2001);
        let chunks = MaironOutboundChunk::split(MaironChannelKind::Telegram, &text).unwrap();
        assert!(chunks.iter().all(|c| c.text.encode_utf16().count() <= 4096));
        assert_eq!(
            chunks.iter().map(|x| x.text.as_str()).collect::<String>(),
            text
        );
    }
    #[test]
    fn slack_normalization() {
        let value = json!({"event":{"type":"message","user":"U1","channel":"C1","thread_ts":"1.0","text":"Hi","files":[{"id":"F1"}]}});
        let e = normalize_verified(MaironChannelKind::Slack, &value, 42);
        assert_eq!(e[0].external_user_id, "U1");
        assert_eq!(e[0].thread_id.as_deref(), Some("1.0"));
        assert_eq!(e[0].attachments, vec!["F1"]);
        assert!(e[0].verified_signature);
    }
    #[test]
    fn whatsapp_batch_normalization() {
        let value = json!({"object":"whatsapp_business_account","entry":[{"changes":[{"value":{"messages":[{"from":"1","type":"text","text":{"body":"hello"}},{"from":"2","type":"image","image":{"id":"I"}}]}}]}]});
        let e = normalize_verified(MaironChannelKind::WhatsApp, &value, 42);
        assert_eq!(e.len(), 2);
        assert_eq!(e[0].text, "hello");
        assert_eq!(e[1].attachments, vec!["I"]);
    }
    #[test]
    fn lark_normalization() {
        let value = json!({"header":{"event_type":"im.message.receive_v1"},"event":{"sender":{"sender_id":{"open_id":"ou_1"}},"message":{"chat_id":"c1","content":"{\"text\":\"hi\"}"}}});
        let e = normalize_verified(MaironChannelKind::Lark, &value, 123);
        assert_eq!(e[0].text, "hi");
        assert_eq!(e[0].received_at_ms, 123);
    }
    #[test]
    fn telegram_and_bridge_normalization() {
        let e = normalize_verified(
            MaironChannelKind::Telegram,
            &json!({"message":{"from":{"id":7},"chat":{"id":9},"text":"hi"}}),
            0,
        );
        assert_eq!(e[0].external_user_id, "7");
        let e = normalize_verified(
            MaironChannelKind::Webhook,
            &json!({"external_user_id":"mail@example.test","text":"hello"}),
            0,
        );
        assert_eq!(e[0].text, "hello");
    }
}
