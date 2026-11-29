//! Pure voice update dispatch. Call only after transport authentication and access checks.
//! This module does not download files or send replies; host shells must wire those ports.
use kian_ai::media_loop::{
    MediaError, MultimodalPayload, TextFallback, TtsSynthesisFrame, VoiceBackend, VoiceBudget,
    VoiceCosts, VoiceProfile, VoiceTurnPipeline,
};
use serde_json::Value;

/// An already-authenticated platform event; media references are opaque and never fetched here.
pub struct VoiceUpdate {
    pub channel: String,
    pub sender_id: String,
    pub chat_id: String,
    pub media_id: String,
    pub mime: Option<String>,
    pub filename: Option<String>,
    pub caption: Option<String>,
}
impl VoiceUpdate {
    /// Parse a Telegram `message.voice` or `message.audio` after webhook verification.
    #[must_use]
    pub fn telegram(v: &Value) -> Option<Self> {
        let m = v.get("message")?;
        if m.pointer("/from/is_bot")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            return None;
        }
        let user = m.pointer("/from/id")?.as_i64()?;
        if user <= 0 {
            return None;
        }
        let chat = m.pointer("/chat/id")?.as_i64()?;
        let media = m.get("voice").or_else(|| m.get("audio"))?;
        let id = media.get("file_id")?.as_str()?.to_owned();
        if id.is_empty() {
            return None;
        }
        Some(Self {
            channel: "telegram".into(),
            sender_id: user.to_string(),
            chat_id: chat.to_string(),
            media_id: id,
            mime: media
                .get("mime_type")
                .and_then(Value::as_str)
                .map(str::to_owned),
            filename: media
                .get("file_name")
                .and_then(Value::as_str)
                .map(str::to_owned),
            caption: m.get("caption").and_then(Value::as_str).map(str::to_owned),
        })
    }
    /// Build a Multi-IM event from trusted adapter fields (never raw unauthenticated input).
    #[must_use]
    pub fn multi_im(channel: &str, sender_id: &str, chat_id: &str, media_id: &str) -> Option<Self> {
        if [channel, sender_id, chat_id, media_id]
            .iter()
            .any(|s| s.trim().is_empty())
        {
            return None;
        }
        Some(Self {
            channel: channel.into(),
            sender_id: sender_id.into(),
            chat_id: chat_id.into(),
            media_id: media_id.into(),
            mime: None,
            filename: None,
            caption: None,
        })
    }
}

/// Result is a routing decision, not proof that a provider delivered anything.
pub enum VoiceDispatchAction {
    Voice {
        text: String,
        frame: TtsSynthesisFrame,
    },
    Text {
        text: String,
        reason: TextFallback,
    },
    /// No reply was generated. Re-submit this user caption to the existing text path if present;
    /// otherwise ask the user to type. Text path must perform its own budget/identity checks.
    UseTextInput {
        caption: Option<String>,
    },
}

/// Dispatch one downloaded voice or audio attachment. `prefer_voice` is the user's bandwidth
/// preference. `bytes` must have been fetched using a bounded, allowlisted platform client.
///
/// # Errors
/// Invalid/spoofed bytes or declarations are rejected before any backend call.
pub async fn dispatch_voice<B: VoiceBackend>(
    backend: &B,
    update: &VoiceUpdate,
    bytes: Vec<u8>,
    budget: &mut VoiceBudget,
    costs: VoiceCosts,
    profile: VoiceProfile,
    prefer_voice: bool,
) -> Result<VoiceDispatchAction, MediaError> {
    let payload =
        MultimodalPayload::validate(bytes, update.mime.as_deref(), update.filename.as_deref())?;
    if !payload.is_audio() {
        return Err(MediaError::NotAudio);
    }
    let result =
        VoiceTurnPipeline::run(backend, &payload, budget, costs, profile, prefer_voice).await;
    match result {
        Ok(output) => match (output.frame, output.fallback) {
            (Some(frame), _) => Ok(VoiceDispatchAction::Voice {
                text: output.reply,
                frame,
            }),
            (None, Some(reason)) => Ok(VoiceDispatchAction::Text {
                text: output.reply,
                reason,
            }),
            (None, None) => Err(MediaError::Synthesis),
        },
        Err(MediaError::Budget | MediaError::Stt | MediaError::Trinity | MediaError::EmptyText) => {
            Ok(VoiceDispatchAction::UseTextInput {
                caption: update.caption.clone().filter(|s| !s.trim().is_empty()),
            })
        }
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use kian_ai::media_loop::{SttTranscript, SynthesizedAudio};
    use serde_json::json;
    struct Never;
    #[async_trait]
    impl VoiceBackend for Never {
        async fn stt(&self, _: &MultimodalPayload) -> Result<SttTranscript, MediaError> {
            panic!("unexpected call")
        }
        async fn trinity(&self, _: &str) -> Result<String, MediaError> {
            panic!("unexpected call")
        }
        async fn tts(&self, _: &str, _: VoiceProfile) -> Result<SynthesizedAudio, MediaError> {
            panic!("unexpected call")
        }
    }
    fn costs() -> VoiceCosts {
        VoiceCosts {
            stt: 1,
            trinity: 1,
            tts: 1,
        }
    }
    #[test]
    fn parse_telegram_voice_and_audio() {
        for typ in ["voice", "audio"] {
            let mut msg = json!({"message":{"chat":{"id":7},"from":{"id":8},"caption":"hello"}});
            msg["message"][typ] = json!({"file_id":"id","mime_type":"audio/wav"});
            let parsed = VoiceUpdate::telegram(&msg).unwrap();
            assert_eq!(parsed.media_id, "id");
            assert_eq!(parsed.caption.as_deref(), Some("hello"));
        }
    }
    #[test]
    fn reject_nonhuman_telegram() {
        assert!(VoiceUpdate::telegram(&json!({"message":{"chat":{"id":7},"from":{"id":8,"is_bot":true},"voice":{"file_id":"x"}}})).is_none());
    }
    #[tokio::test]
    async fn budget_fallback_uses_caption_without_backend() {
        let mut update = VoiceUpdate::multi_im("discord", "u", "c", "f").unwrap();
        update.caption = Some("typed".into());
        let mut budget = VoiceBudget::new(1, 0).unwrap();
        let out = dispatch_voice(
            &Never,
            &update,
            b"RIFF\x04\0\0\0WAVE".to_vec(),
            &mut budget,
            costs(),
            VoiceProfile::Ara,
            true,
        )
        .await
        .unwrap();
        assert!(matches!(out,VoiceDispatchAction::UseTextInput{caption:Some(s)} if s=="typed"));
    }
    #[tokio::test]
    async fn bad_file_rejected_before_provider() {
        let mut update = VoiceUpdate::multi_im("discord", "u", "c", "f").unwrap();
        update.filename = Some("voice.mp3".into());
        let mut budget = VoiceBudget::new(100, 0).unwrap();
        assert!(matches!(
            dispatch_voice(
                &Never,
                &update,
                b"RIFF\x04\0\0\0WAVE".to_vec(),
                &mut budget,
                costs(),
                VoiceProfile::Ara,
                true
            )
            .await,
            Err(MediaError::Mismatch)
        ));
        assert_eq!(budget.reserved(), 0);
    }
    struct Working;
    #[async_trait]
    impl VoiceBackend for Working {
        async fn stt(&self, _: &MultimodalPayload) -> Result<SttTranscript, MediaError> {
            Ok(SttTranscript {
                text: "hello".into(),
            })
        }
        async fn trinity(&self, _: &str) -> Result<String, MediaError> {
            Ok("world".into())
        }
        async fn tts(&self, _: &str, _: VoiceProfile) -> Result<SynthesizedAudio, MediaError> {
            let mut data = vec![0u8; 28];
            data[..4].copy_from_slice(b"OggS");
            data[5] = 2;
            data[26] = 1;
            data[27] = 19;
            let mut head = [0u8; 19];
            head[..8].copy_from_slice(b"OpusHead");
            head[8] = 1;
            head[9] = 1;
            data.extend_from_slice(&head);
            Ok(SynthesizedAudio {
                ogg_opus: data,
                pcm_mono: vec![2; 8000],
                sample_rate_hz: 8000,
            })
        }
    }
    #[tokio::test]
    async fn dispatch_returns_voice_when_available() {
        let update = VoiceUpdate::multi_im("telegram", "u", "c", "f").unwrap();
        let mut budget = VoiceBudget::new(3, 0).unwrap();
        let action = dispatch_voice(
            &Working,
            &update,
            b"RIFF\x04\0\0\0WAVE".to_vec(),
            &mut budget,
            costs(),
            VoiceProfile::Eve,
            true,
        )
        .await
        .unwrap();
        assert!(
            matches!(action, VoiceDispatchAction::Voice { text, frame } if text == "world" && frame.duration_ms == 1000)
        );
        assert_eq!(budget.reserved(), 3);
    }
    #[tokio::test]
    async fn dispatch_low_bandwidth_returns_generated_text() {
        let update = VoiceUpdate::multi_im("discord", "u", "c", "f").unwrap();
        let mut budget = VoiceBudget::new(3, 0).unwrap();
        let action = dispatch_voice(
            &Working,
            &update,
            b"RIFF\x04\0\0\0WAVE".to_vec(),
            &mut budget,
            costs(),
            VoiceProfile::Leo,
            false,
        )
        .await
        .unwrap();
        assert!(
            matches!(action, VoiceDispatchAction::Text { text, reason: TextFallback::Bandwidth } if text == "world")
        );
        assert_eq!(budget.reserved(), 2);
    }
}
