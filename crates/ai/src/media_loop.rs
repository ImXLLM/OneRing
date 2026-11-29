//! Offline multimodal turn core. Provider I/O and durable accounting are injected by the host.
//! Magic bytes are only an initial filter, not a full decoder or a malware/PII scan.
use crate::redaction::redact;
use async_trait::async_trait;

/// Hard upper bound before any provider call.
pub const MAX_MEDIA_BYTES: usize = 16 * 1024 * 1024;

/// Explicit supported media kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaKind {
    AudioOggOpus,
    AudioMp3,
    AudioWav,
    ImagePng,
    ImageJpeg,
    DocumentPdf,
}

/// Validated bytes paired with their detected kind; fields cannot be forged by callers.
#[derive(Clone)]
pub struct MultimodalPayload {
    kind: MediaKind,
    bytes: Vec<u8>,
}

/// Non-sensitive failures; no provider error text or media is exposed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum MediaError {
    #[error("empty or oversized media")]
    Size,
    #[error("unrecognized or malformed media header")]
    Magic,
    #[error("declared media type or extension does not match bytes")]
    Mismatch,
    #[error("media is not audio")]
    NotAudio,
    #[error("invalid budget or cost")]
    InvalidBudget,
    #[error("insufficient budget")]
    Budget,
    #[error("speech recognition unavailable")]
    Stt,
    #[error("Trinity unavailable")]
    Trinity,
    #[error("empty transcript or response")]
    EmptyText,
    #[error("invalid synthesis metadata")]
    Synthesis,
}

fn is_ogg_opus(data: &[u8]) -> bool {
    // The Opus identification packet must be complete on the BOS page.
    if data.len() < 28 || !data.starts_with(b"OggS") || data[4] != 0 || data[5] & 2 == 0 {
        return false;
    }
    let n = usize::from(data[26]);
    if n == 0 || data.len() < 27 + n {
        return false;
    }
    let mut packet_len = 0usize;
    let mut complete = false;
    for &segment in &data[27..27 + n] {
        packet_len += usize::from(segment);
        if segment < 255 {
            complete = true;
            break;
        }
    }
    let start = 27 + n;
    if !complete || packet_len < 19 || data.len() < start + packet_len {
        return false;
    }
    let head = &data[start..start + packet_len];
    head.starts_with(b"OpusHead") && head[8] <= 15 && head[9] > 0
}

fn is_mp3_frame(data: &[u8]) -> bool {
    data.len() >= 4
        && data[0] == 0xff
        && data[1] & 0xe0 == 0xe0
        && data[1] & 0x18 != 0x08
        && data[1] & 0x06 != 0
        && data[2] & 0xf0 != 0
        && data[2] & 0xf0 != 0xf0
        && data[2] & 0x0c != 0x0c
}
fn is_mp3(data: &[u8]) -> bool {
    if data.starts_with(b"ID3") {
        if data.len() < 10 || data[6..10].iter().any(|x| x & 0x80 != 0) {
            return false;
        }
        let size = data[6..10]
            .iter()
            .fold(0usize, |a, &b| (a << 7) | usize::from(b));
        let Some(end) = 10usize.checked_add(size) else {
            return false;
        };
        return data.get(end..).is_some_and(is_mp3_frame);
    }
    is_mp3_frame(data)
}

impl MultimodalPayload {
    /// Detect from bytes, then compare optional declared MIME and filename extension.
    ///
    /// # Errors
    /// Reject unknown headers, oversize inputs or contradictory declarations.
    pub fn validate(
        bytes: Vec<u8>,
        mime: Option<&str>,
        filename: Option<&str>,
    ) -> Result<Self, MediaError> {
        if bytes.is_empty() || bytes.len() > MAX_MEDIA_BYTES {
            return Err(MediaError::Size);
        }
        let kind = if is_ogg_opus(&bytes) {
            MediaKind::AudioOggOpus
        } else if is_mp3(&bytes) {
            MediaKind::AudioMp3
        } else if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WAVE" {
            MediaKind::AudioWav
        } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            MediaKind::ImagePng
        } else if bytes.starts_with(b"\xff\xd8\xff") {
            MediaKind::ImageJpeg
        } else if bytes.starts_with(b"%PDF-") {
            MediaKind::DocumentPdf
        } else {
            return Err(MediaError::Magic);
        };
        if let Some(mime) = mime {
            let mime = mime
                .split(';')
                .next()
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            let valid = match kind {
                MediaKind::AudioOggOpus => matches!(mime.as_str(), "audio/ogg" | "audio/opus"),
                MediaKind::AudioMp3 => mime == "audio/mpeg",
                MediaKind::AudioWav => matches!(mime.as_str(), "audio/wav" | "audio/x-wav"),
                MediaKind::ImagePng => mime == "image/png",
                MediaKind::ImageJpeg => mime == "image/jpeg",
                MediaKind::DocumentPdf => mime == "application/pdf",
            };
            if !valid {
                return Err(MediaError::Mismatch);
            }
        }
        if let Some(filename) = filename {
            let ext = filename
                .rsplit_once('.')
                .map_or("", |(_, ext)| ext)
                .to_ascii_lowercase();
            let valid = match kind {
                MediaKind::AudioOggOpus => matches!(ext.as_str(), "ogg" | "opus"),
                MediaKind::AudioMp3 => ext == "mp3",
                MediaKind::AudioWav => ext == "wav",
                MediaKind::ImagePng => ext == "png",
                MediaKind::ImageJpeg => matches!(ext.as_str(), "jpg" | "jpeg"),
                MediaKind::DocumentPdf => ext == "pdf",
            };
            if !valid {
                return Err(MediaError::Mismatch);
            }
        }
        Ok(Self { kind, bytes })
    }
    /// Detected type.
    #[must_use]
    pub const fn kind(&self) -> MediaKind {
        self.kind
    }
    /// Bytes for a sandboxed decoder or provider. Do not log them.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    /// Whether a speech recognizer may be invoked.
    #[must_use]
    pub const fn is_audio(&self) -> bool {
        matches!(
            self.kind,
            MediaKind::AudioOggOpus | MediaKind::AudioMp3 | MediaKind::AudioWav
        )
    }
}

/// Logical voice choices; the provider adapter must map them to supported voices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiceProfile {
    Ara,
    Eve,
    Leo,
    Sal,
}

/// STT output; may contain sensitive data. Do not log.
pub struct SttTranscript {
    pub text: String,
}

/// Encoded audio and matching mono PCM from the trusted TTS adapter. Do not log.
pub struct SynthesizedAudio {
    pub ogg_opus: Vec<u8>,
    pub pcm_mono: Vec<i16>,
    pub sample_rate_hz: u32,
}

/// Synthesis output and metadata; the adapter must guarantee PCM corresponds to the encoded audio.
pub struct TtsSynthesisFrame {
    pub ogg_opus: Vec<u8>,
    pub duration_ms: u64,
    pub waveform: [u8; 64],
    pub voice: VoiceProfile,
}

/// Peak in each of 64 contiguous bins, normalized against the global peak to 0..=255.
#[must_use]
pub fn waveform_bars(samples: &[i16]) -> [u8; 64] {
    let mut peaks = [0u32; 64];
    for (i, peak) in peaks.iter_mut().enumerate() {
        // Quotient/remainder avoids multiplying a potentially huge sample length by 64.
        let start = samples.len() / 64 * i + (samples.len() % 64 * i) / 64;
        let end = samples.len() / 64 * (i + 1) + (samples.len() % 64 * (i + 1)) / 64;
        *peak = samples[start..end]
            .iter()
            .map(|&x| i32::from(x).unsigned_abs())
            .max()
            .unwrap_or(0);
    }
    let max = peaks.iter().copied().max().unwrap_or(0);
    let mut bars = [0u8; 64];
    for (out, peak) in bars.iter_mut().zip(peaks) {
        let value = (peak * 255 + max / 2).checked_div(max).unwrap_or(0);
        *out = u8::try_from(value).unwrap_or(255);
    }
    bars
}

/// Local per-turn reservation ledger in host-defined units, not necessarily tokens or currency.
/// The host must atomically reserve and persist across workers and reconcile provider billing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoiceBudget {
    cap: u64,
    reserved: u64,
}
impl VoiceBudget {
    /// Start from an already loaded/locked budget state.
    ///
    /// # Errors
    /// Fails if existing reservations exceed the cap.
    pub fn new(cap: u64, reserved: u64) -> Result<Self, MediaError> {
        if reserved > cap {
            return Err(MediaError::InvalidBudget);
        }
        Ok(Self { cap, reserved })
    }
    /// Total committed reservations, including failed calls; no automatic refund.
    #[must_use]
    pub const fn reserved(&self) -> u64 {
        self.reserved
    }
    fn can_reserve(&self, units: u64) -> bool {
        self.reserved
            .checked_add(units)
            .is_some_and(|x| x <= self.cap)
    }
    fn reserve(&mut self, units: u64) -> Result<(), MediaError> {
        if !self.can_reserve(units) {
            return Err(MediaError::Budget);
        }
        self.reserved += units;
        Ok(())
    }
}

/// Conservative, nonzero per-stage reservations; the provider must enforce matching ceilings.
#[derive(Clone, Copy, Debug)]
pub struct VoiceCosts {
    pub stt: u64,
    pub trinity: u64,
    pub tts: u64,
}

/// Injectable external services. The caller must bind `trinity` to the actual MAIRON Trinity
/// implementation. This crate cannot depend on kian-hermes: Hermes already depends on kian-ai.
#[async_trait]
pub trait VoiceBackend: Send + Sync {
    /// Transcribe only already-validated audio.
    async fn stt(&self, audio: &MultimodalPayload) -> Result<SttTranscript, MediaError>;
    /// Send only the redacted transcript to the real Trinity integration.
    async fn trinity(&self, redacted_transcript: &str) -> Result<String, MediaError>;
    /// Synthesize redacted reply into Ogg Opus plus matching mono PCM.
    async fn tts(
        &self,
        redacted_reply: &str,
        voice: VoiceProfile,
    ) -> Result<SynthesizedAudio, MediaError>;
}

/// Delivery reason for a text response.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextFallback {
    Bandwidth,
    TtsBudget,
    TtsUnavailable,
}

/// Generated answer and, when available, a voice frame. Contains sensitive text/audio.
pub struct VoiceTurnResult {
    pub reply: String,
    pub frame: Option<TtsSynthesisFrame>,
    pub fallback: Option<TextFallback>,
}

/// Stateless orchestrator: validation -> budget -> STT -> redaction -> Trinity -> redaction -> TTS.
pub struct VoiceTurnPipeline;
impl VoiceTurnPipeline {
    /// Execute with an injected backend and mutable reservation ledger.
    ///
    /// # Errors
    /// Invalid media/costs, insufficient core budget, failed STT/Trinity or empty output.
    pub async fn run<B: VoiceBackend>(
        backend: &B,
        audio: &MultimodalPayload,
        budget: &mut VoiceBudget,
        costs: VoiceCosts,
        voice: VoiceProfile,
        voice_allowed: bool,
    ) -> Result<VoiceTurnResult, MediaError> {
        if !audio.is_audio() {
            return Err(MediaError::NotAudio);
        }
        if costs.stt == 0 || costs.trinity == 0 || costs.tts == 0 {
            return Err(MediaError::InvalidBudget);
        }
        let core = costs
            .stt
            .checked_add(costs.trinity)
            .ok_or(MediaError::InvalidBudget)?;
        if !budget.can_reserve(core) {
            return Err(MediaError::Budget);
        }
        budget.reserve(costs.stt)?;
        let transcript = backend.stt(audio).await.map_err(|_| MediaError::Stt)?;
        if transcript.text.trim().is_empty() {
            return Err(MediaError::EmptyText);
        }
        let sanitized = redact(&transcript.text).text;
        budget.reserve(costs.trinity)?;
        let reply = backend
            .trinity(&sanitized)
            .await
            .map_err(|_| MediaError::Trinity)?;
        let reply = redact(&reply).text;
        if reply.trim().is_empty() {
            return Err(MediaError::EmptyText);
        }
        let fallback = if !voice_allowed {
            Some(TextFallback::Bandwidth)
        } else if !budget.can_reserve(costs.tts) {
            Some(TextFallback::TtsBudget)
        } else {
            None
        };
        if let Some(reason) = fallback {
            return Ok(VoiceTurnResult {
                reply,
                frame: None,
                fallback: Some(reason),
            });
        }
        budget.reserve(costs.tts)?;
        let frame = match backend.tts(&reply, voice).await {
            Ok(s) => frame(s, voice).ok(),
            Err(_) => None,
        };
        let fallback = frame.is_none().then_some(TextFallback::TtsUnavailable);
        Ok(VoiceTurnResult {
            reply,
            frame,
            fallback,
        })
    }
}

fn frame(audio: SynthesizedAudio, voice: VoiceProfile) -> Result<TtsSynthesisFrame, MediaError> {
    if audio.ogg_opus.len() > MAX_MEDIA_BYTES
        || !is_ogg_opus(&audio.ogg_opus)
        || audio.pcm_mono.is_empty()
        || audio.pcm_mono.len() > 16_000_000
        || !(8_000..=192_000).contains(&audio.sample_rate_hz)
    {
        return Err(MediaError::Synthesis);
    }
    let count = u64::try_from(audio.pcm_mono.len()).map_err(|_| MediaError::Synthesis)?;
    let duration_ms =
        count.checked_mul(1000).ok_or(MediaError::Synthesis)? / u64::from(audio.sample_rate_hz);
    if duration_ms == 0 {
        return Err(MediaError::Synthesis);
    }
    Ok(TtsSynthesisFrame {
        ogg_opus: audio.ogg_opus,
        duration_ms,
        waveform: waveform_bars(&audio.pcm_mono),
        voice,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    fn opus() -> Vec<u8> {
        let mut d = vec![0u8; 28];
        d[..4].copy_from_slice(b"OggS");
        d[5] = 2;
        d[26] = 1;
        d[27] = 19;
        let mut head = [0u8; 19];
        head[..8].copy_from_slice(b"OpusHead");
        head[8] = 1;
        head[9] = 1;
        d.extend_from_slice(&head);
        d
    }
    fn wav() -> Vec<u8> {
        b"RIFF\x04\0\0\0WAVE".to_vec()
    }
    #[test]
    fn accept_ogg_opus() {
        assert_eq!(
            MultimodalPayload::validate(opus(), Some("audio/ogg"), Some("a.ogg"))
                .unwrap()
                .kind(),
            MediaKind::AudioOggOpus
        );
    }
    #[test]
    fn reject_ogg_vorbis_or_truncated() {
        let mut b = opus();
        b[28..36].copy_from_slice(b"\x01vorbis!");
        assert!(matches!(
            MultimodalPayload::validate(b, None, None),
            Err(MediaError::Magic)
        ));
        assert!(matches!(
            MultimodalPayload::validate(opus()[..30].to_vec(), None, None),
            Err(MediaError::Magic)
        ));
    }
    #[test]
    fn reject_spoofed_extension_and_mime() {
        assert!(matches!(
            MultimodalPayload::validate(wav(), Some("image/png"), None),
            Err(MediaError::Mismatch)
        ));
        assert!(matches!(
            MultimodalPayload::validate(wav(), None, Some("file.mp3")),
            Err(MediaError::Mismatch)
        ));
    }
    #[test]
    fn image_pdf_and_audio_magic() {
        for (bytes, kind) in [
            (b"\x89PNG\r\n\x1a\n".to_vec(), MediaKind::ImagePng),
            (b"\xff\xd8\xff".to_vec(), MediaKind::ImageJpeg),
            (b"%PDF-1.7".to_vec(), MediaKind::DocumentPdf),
            (vec![0xff, 0xfb, 0x90, 0x64], MediaKind::AudioMp3),
            (wav(), MediaKind::AudioWav),
        ] {
            assert_eq!(
                MultimodalPayload::validate(bytes, None, None)
                    .unwrap()
                    .kind(),
                kind
            );
        }
        assert!(matches!(
            MultimodalPayload::validate(b"ID3".to_vec(), None, None),
            Err(MediaError::Magic)
        ));
    }
    #[test]
    fn size_guard() {
        assert!(matches!(
            MultimodalPayload::validate(vec![0; MAX_MEDIA_BYTES + 1], None, None),
            Err(MediaError::Size)
        ));
    }
    #[test]
    fn waveform_silent_and_empty() {
        assert_eq!(waveform_bars(&[]), [0; 64]);
        assert_eq!(waveform_bars(&[0; 100]), [0; 64]);
    }
    #[test]
    fn waveform_quantizes_peak_and_negative_extreme() {
        let mut pcm = [0i16; 64];
        pcm[0] = i16::MIN;
        pcm[1] = 16384;
        pcm[2] = 8192;
        let w = waveform_bars(&pcm);
        assert_eq!(w[0], 255);
        assert_eq!(w[1], 128);
        assert_eq!(w[2], 64);
        assert!(w[3..].iter().all(|x| *x == 0));
    }
    #[test]
    fn waveform_short_and_long_samples_are_bounded() {
        for n in [1, 63, 65, 130] {
            let w = waveform_bars(&vec![7; n]);
            assert_eq!(w.iter().copied().max(), Some(255));
        }
    }
    struct Fake {
        seen: Mutex<Vec<String>>,
        tts_fails: bool,
    }
    #[async_trait]
    impl VoiceBackend for Fake {
        async fn stt(&self, _: &MultimodalPayload) -> Result<SttTranscript, MediaError> {
            self.seen.lock().unwrap().push("stt".into());
            Ok(SttTranscript {
                text: format!("key 0x{}", "a".repeat(64)),
            })
        }
        async fn trinity(&self, text: &str) -> Result<String, MediaError> {
            self.seen.lock().unwrap().push(text.into());
            Ok("Reply from Trinity".into())
        }
        async fn tts(&self, _: &str, _: VoiceProfile) -> Result<SynthesizedAudio, MediaError> {
            self.seen.lock().unwrap().push("tts".into());
            if self.tts_fails {
                return Err(MediaError::Synthesis);
            }
            Ok(SynthesizedAudio {
                ogg_opus: opus(),
                pcm_mono: vec![1000; 8000],
                sample_rate_hz: 8000,
            })
        }
    }
    fn fake() -> Fake {
        Fake {
            seen: Mutex::new(vec![]),
            tts_fails: false,
        }
    }
    fn costs() -> VoiceCosts {
        VoiceCosts {
            stt: 2,
            trinity: 3,
            tts: 4,
        }
    }
    fn payload() -> MultimodalPayload {
        MultimodalPayload::validate(opus(), None, None).unwrap()
    }
    #[tokio::test]
    async fn voice_turn_redacts_and_accounts() {
        let b = fake();
        let mut budget = VoiceBudget::new(10, 0).unwrap();
        let out = VoiceTurnPipeline::run(
            &b,
            &payload(),
            &mut budget,
            costs(),
            VoiceProfile::Ara,
            true,
        )
        .await
        .unwrap();
        assert_eq!(budget.reserved(), 9);
        let f = out.frame.unwrap();
        assert_eq!(f.duration_ms, 1000);
        assert_eq!(f.waveform, [255; 64]);
        let seen = b.seen.lock().unwrap();
        assert!(seen[1].contains("[REDACTED:"));
        assert!(!seen[1].contains(&"a".repeat(64)));
    }
    #[tokio::test]
    async fn core_budget_denial_makes_no_calls() {
        let b = fake();
        let mut budget = VoiceBudget::new(4, 0).unwrap();
        assert!(matches!(
            VoiceTurnPipeline::run(
                &b,
                &payload(),
                &mut budget,
                costs(),
                VoiceProfile::Eve,
                true
            )
            .await,
            Err(MediaError::Budget)
        ));
        assert!(b.seen.lock().unwrap().is_empty());
        assert_eq!(budget.reserved(), 0);
    }
    #[tokio::test]
    async fn tts_budget_degrades_to_text() {
        let b = fake();
        let mut budget = VoiceBudget::new(5, 0).unwrap();
        let out = VoiceTurnPipeline::run(
            &b,
            &payload(),
            &mut budget,
            costs(),
            VoiceProfile::Leo,
            true,
        )
        .await
        .unwrap();
        assert_eq!(out.fallback, Some(TextFallback::TtsBudget));
        assert_eq!(budget.reserved(), 5);
        assert_eq!(b.seen.lock().unwrap().len(), 2);
    }
    #[tokio::test]
    async fn bandwidth_suppresses_tts() {
        let b = fake();
        let mut budget = VoiceBudget::new(100, 0).unwrap();
        let out = VoiceTurnPipeline::run(
            &b,
            &payload(),
            &mut budget,
            costs(),
            VoiceProfile::Sal,
            false,
        )
        .await
        .unwrap();
        assert_eq!(out.fallback, Some(TextFallback::Bandwidth));
        assert_eq!(budget.reserved(), 5);
    }
    #[tokio::test]
    async fn failed_tts_reservation_is_retained() {
        let b = Fake {
            tts_fails: true,
            ..fake()
        };
        let mut budget = VoiceBudget::new(100, 0).unwrap();
        let out = VoiceTurnPipeline::run(
            &b,
            &payload(),
            &mut budget,
            costs(),
            VoiceProfile::Ara,
            true,
        )
        .await
        .unwrap();
        assert_eq!(out.fallback, Some(TextFallback::TtsUnavailable));
        assert_eq!(budget.reserved(), 9);
    }
    #[tokio::test]
    async fn non_audio_never_reaches_backend() {
        let b = fake();
        let img = MultimodalPayload::validate(b"%PDF-1.7".to_vec(), None, None).unwrap();
        let mut budget = VoiceBudget::new(100, 0).unwrap();
        assert!(matches!(
            VoiceTurnPipeline::run(&b, &img, &mut budget, costs(), VoiceProfile::Ara, true).await,
            Err(MediaError::NotAudio)
        ));
        assert!(b.seen.lock().unwrap().is_empty());
    }
    #[test]
    fn budget_invalid_and_overflow_fail_closed() {
        assert!(VoiceBudget::new(1, 2).is_err());
        let mut b = VoiceBudget::new(u64::MAX, u64::MAX).unwrap();
        assert!(b.reserve(1).is_err());
    }
}
