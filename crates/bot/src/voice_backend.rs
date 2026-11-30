//! Gem 02 (Seal v8) — the `GeminiVoiceBackend`: wires the Gemini `inlineData` multimodal
//! adapter into the [`kian_ai::media_loop`] voice pipeline (`stt` → `trinity` → `tts`).
//!
//! The backend is transport-free: the host supplies a [`GeminiMediaPort`] (the server
//! shell binds it to reqwest). TTS is honestly unsupported (`MediaError::Synthesis`) —
//! the pipeline falls back to text replies, which is the safe voice contract for this
//! stage: every path is offline-testable with a scripted port.

use async_trait::async_trait;
use kian_ai::gemini_adapter::{
    GeminiGenerateContentBody, GeminiRequestContent, GeminiRequestPart, GeminiRole,
    build_inline_audio_stt_body, generate_content_endpoint, parse_generate_content_response,
};
use kian_ai::media_loop::{
    MediaError, MultimodalPayload, SttTranscript, SynthesizedAudio, VoiceBackend, VoiceProfile,
};

const STT_INSTRUCTION: &str =
    "Transcribe this audio verbatim. Reply with the transcript text only, no commentary.";

/// The transport port the host must implement — one call, one response envelope.
pub trait GeminiMediaPort: Send + Sync {
    /// POST the body to the Gemini `generateContent` endpoint; returns the raw envelope.
    ///
    /// # Errors
    /// Transport or HTTP-status failures surface as [`MediaError::Stt`]/`Trinity`.
    fn generate_content(
        &self,
        model: &str,
        api_key: &str,
        body: &GeminiGenerateContentBody,
    ) -> impl std::future::Future<Output = Result<String, String>> + Send;
}

/// The Gemini-backed voice backend — pure orchestration over the injected port.
pub struct GeminiVoiceBackend<P: GeminiMediaPort> {
    port: P,
    model: String,
    api_key: String,
}

impl<P: GeminiMediaPort> GeminiVoiceBackend<P> {
    /// Build with the host port, the canonical Gemini model id and the API key.
    /// The key never enters logs or wire URLs (header-only contract of the adapter).
    pub fn new(port: P, model: impl Into<String>, api_key: impl Into<String>) -> Self {
        Self {
            port,
            model: model.into(),
            api_key: api_key.into(),
        }
    }

    async fn complete(
        &self,
        body: &GeminiGenerateContentBody,
        kind: &'static str,
    ) -> Result<String, MediaError> {
        let raw = self
            .port
            .generate_content(&self.model, &self.api_key, body)
            .await
            .map_err(|e| {
                tracing::warn!(kind, error = %e, "gemini media port failed");
                if kind == "stt" {
                    MediaError::Stt
                } else {
                    MediaError::Trinity
                }
            })?;
        let parsed = parse_generate_content_response(&raw).map_err(|e| {
            tracing::warn!(kind, error = %e, "gemini response parse failed");
            if kind == "stt" {
                MediaError::Stt
            } else {
                MediaError::Trinity
            }
        })?;
        Ok(parsed.text)
    }
}

#[async_trait]
impl<P: GeminiMediaPort + Sync> VoiceBackend for GeminiVoiceBackend<P> {
    /// Multimodal STT — the audio bytes ride the `inlineData` blob (base64) to Gemini.
    async fn stt(&self, media: &MultimodalPayload) -> Result<SttTranscript, MediaError> {
        use base64::Engine as _;
        let encoded = base64::engine::general_purpose::STANDARD.encode(media.bytes());
        let mime = match media.kind() {
            kian_ai::media_loop::MediaKind::AudioOggOpus => "audio/ogg",
            kian_ai::media_loop::MediaKind::AudioMp3 => "audio/mpeg",
            kian_ai::media_loop::MediaKind::AudioWav => "audio/wav",
            kian_ai::media_loop::MediaKind::ImagePng => "image/png",
            kian_ai::media_loop::MediaKind::ImageJpeg => "image/jpeg",
            kian_ai::media_loop::MediaKind::DocumentPdf => "application/pdf",
        };
        let body = build_inline_audio_stt_body(&encoded, mime, STT_INSTRUCTION);
        let text = self.complete(&body, "stt").await?;
        let text = text.trim().to_owned();
        if text.is_empty() {
            return Err(MediaError::EmptyText);
        }
        Ok(SttTranscript { text })
    }

    /// The trinity reply over the transcribed text — one Gemini text turn.
    async fn trinity(&self, prompt: &str) -> Result<String, MediaError> {
        let body = GeminiGenerateContentBody {
            system_instruction: None,
            contents: vec![GeminiRequestContent {
                role: GeminiRole::User,
                parts: vec![GeminiRequestPart {
                    text: Some(prompt.to_owned()),
                    ..GeminiRequestPart::default()
                }],
            }],
            tools: None,
            generation_config: None,
        };
        let text = self.complete(&body, "trinity").await?;
        let text = text.trim().to_owned();
        if text.is_empty() {
            return Err(MediaError::EmptyText);
        }
        Ok(text)
    }

    /// TTS is honestly unsupported at this stage — the pipeline falls back to text.
    async fn tts(
        &self,
        _text: &str,
        _profile: VoiceProfile,
    ) -> Result<SynthesizedAudio, MediaError> {
        Err(MediaError::Synthesis)
    }
}

/// The canonical model id used by the server shell when none is pinned in config.
pub const DEFAULT_GEMINI_VOICE_MODEL: &str = "gemini-2.0-flash";

/// Expose the endpoint builder so the shell resolves the URL the same way.
#[must_use]
pub fn voice_generate_content_endpoint(model: &str) -> String {
    generate_content_endpoint(model)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kian_ai::media_loop::{MediaKind, VoiceBudget, VoiceCosts};

    struct Scripted {
        transcript: Option<&'static str>,
        reply: &'static str,
    }
    impl GeminiMediaPort for Scripted {
        fn generate_content(
            &self,
            model: &str,
            _api_key: &str,
            body: &GeminiGenerateContentBody,
        ) -> impl std::future::Future<Output = Result<String, String>> + Send {
            self.reply_inner(model, body)
        }
    }

    impl Scripted {
        fn reply_inner(
            &self,
            model: &str,
            body: &GeminiGenerateContentBody,
        ) -> std::future::Ready<Result<String, String>> {
            assert_eq!(model, "gemini-2.0-flash");
            if let Some(transcript) = self.transcript
                && body.contents[0].parts.len() == 2
            {
                // the STT body: instruction + inlineData blob in one user turn
                let blob = body.contents[0].parts[1]
                    .inline_data
                    .as_ref()
                    .expect("inlineData rides the STT turn");
                assert_eq!(blob.mime_type, "audio/ogg");
                return std::future::ready(Ok(format!(
                    r#"{{"candidates":[{{"content":{{"parts":[{{"text":"{transcript}"}}]}}}}]}}"#
                )));
            }
            std::future::ready(Ok(format!(
                r#"{{"candidates":[{{"content":{{"parts":[{{"text":"{}"}}]}}}}]}}"#,
                self.reply
            )))
        }
    }

    fn ogg_bytes() -> Vec<u8> {
        // a minimal BOS page that validates as ogg opus: "OggS" + version 0 +
        // header-type bit1 (continued=0, bos=2 in bit 1 → data[5]&2) + one segment
        // table entry covering the 19-byte OpusHead id packet.
        let mut v = b"OggS".to_vec();
        v.push(0); // version
        v.push(0x02); // header type: BOS
        v.extend_from_slice(&[0u8; 8]); // granule position
        v.extend_from_slice(&[1u8, 0, 0, 0]); // serial
        v.extend_from_slice(&[0u8; 4]); // page sequence
        v.extend_from_slice(&[0u8; 4]); // CRC (validator checks magic, not CRC)
        v.push(1); // segment table: 1 segment
        v.push(19); // segment length = OpusHead size
        v.extend_from_slice(b"OpusHead"); // 8 bytes of the id packet
        v.push(1); // opus version (<= 15)
        v.push(2); // channel count (> 0)
        v.extend_from_slice(&[0u8; 9]); // rest of the 19-byte id packet
        v
    }

    #[tokio::test]
    async fn stt_returns_transcript_and_trinity_replies() {
        let backend = GeminiVoiceBackend::new(
            Scripted {
                transcript: Some("hello from voice"),
                reply: "voice reply",
            },
            DEFAULT_GEMINI_VOICE_MODEL,
            "test-key",
        );
        let payload =
            MultimodalPayload::validate(ogg_bytes(), Some("audio/ogg"), Some("n.ogg")).unwrap();
        assert_eq!(payload.kind(), MediaKind::AudioOggOpus);
        let stt = backend.stt(&payload).await.unwrap();
        assert_eq!(stt.text, "hello from voice");
        let reply = backend.trinity("what did I say?").await.unwrap();
        assert_eq!(reply, "voice reply");
    }

    #[tokio::test]
    async fn empty_transcript_fails_closed() {
        let backend = GeminiVoiceBackend::new(
            Scripted {
                transcript: None,
                reply: "",
            },
            DEFAULT_GEMINI_VOICE_MODEL,
            "test-key",
        );
        let payload = MultimodalPayload::validate(ogg_bytes(), Some("audio/ogg"), None).unwrap();
        assert_eq!(
            backend.stt(&payload).await.err(),
            Some(MediaError::EmptyText)
        );
        assert_eq!(
            backend.trinity("x").await.err(),
            Some(MediaError::EmptyText)
        );
    }

    /// TTS is honestly unsupported — the pipeline falls back to a text reply.
    #[tokio::test]
    async fn tts_is_honestly_unsupported() {
        let backend = GeminiVoiceBackend::new(
            Scripted {
                transcript: None,
                reply: "x",
            },
            DEFAULT_GEMINI_VOICE_MODEL,
            "test-key",
        );
        assert_eq!(
            backend.tts("hi", VoiceProfile::Ara).await.err(),
            Some(MediaError::Synthesis)
        );
        let budget = VoiceBudget::new(10, 0).unwrap();
        let _ = budget; // the pipeline owns the budget; construction stays honest
        let _ = VoiceCosts {
            stt: 1,
            trinity: 1,
            tts: 1,
        };
    }
}
