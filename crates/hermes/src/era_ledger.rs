//! In-memory, Artemis-inspired session transcript ledger.
//!
//! The host owns authorization, durable storage, accurate token accounting and
//! context-window enforcement. Compaction reduces the rendered context, not the
//! retained lossless backing records. No images are interpreted by this module.
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

const SUMMARY_ITEMS: usize = 4;
const SUMMARY_CHARS: usize = 120;
const MAX_QUERY_BYTES: usize = 1024;

/// An ordered transcript block. `data` is retained byte-for-byte, including images.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TranscriptEvent {
    /// Host-assigned role, e.g. user, assistant, or tool.
    pub role: String,
    /// Arbitrary host-assigned kind, e.g. text, `tool_call`, `tool_result`, image.
    pub kind: String,
    /// MIME type or another host-specific encoding label.
    pub media_type: String,
    /// Original block bytes; no normalization or truncation is applied.
    pub data: Vec<u8>,
    /// Optional host-produced image description; not generated or verified here.
    pub visual_description: Option<String>,
}
/// The host commits a complete turn atomically, including all tool-call/result blocks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepInput {
    pub events: Vec<TranscriptEvent>,
    /// Host-estimated cost of this raw turn in the model context, including images.
    pub estimated_tokens: u64,
}
/// An immutable, lossless committed turn; IDs are contiguous within one ledger.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepRecord {
    pub step: u64,
    pub elapsed: Duration,
    pub timestamp: String,
    pub input: StepInput,
}
/// Image summary is supplied by the host; an absent description stays explicitly absent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VisualFrameSummary {
    pub step: u64,
    pub event_index: usize,
    pub media_type: String,
    pub description: Option<String>,
}
/// Small, lossy context representation with a pointer to intact backing records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompressedEraChunk {
    pub era_id: u64,
    pub start_step: u64,
    pub end_step: u64,
    pub first_timestamp: String,
    pub last_timestamp: String,
    pub step_count: usize,
    pub visual_frames: Vec<VisualFrameSummary>,
    pub omitted_visual_frames: usize,
    pub tool_previews: Vec<String>,
    pub omitted_tool_outputs: usize,
}
/// Both thresholds are based only on the current raw window, not all rendered context.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompactionPolicy {
    pub keep_recent_turns: usize,
    pub raw_step_threshold: usize,
    pub raw_token_threshold: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LedgerError {
    InvalidPolicy,
    ClockWentBackwards,
    CounterOverflow,
    EmptyQuery,
    QueryTooLarge,
    UnknownEra,
    InvalidRange,
    ResponseTooLarge,
}
/// Result of an append, including the case where nothing old is eligible to fold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppendOutcome {
    pub step: u64,
    pub compacted_era: Option<u64>,
    /// True when a threshold remains crossed after compaction.
    pub raw_threshold_exceeded: bool,
}
/// Search uses deterministic keyword matching, not semantic or BM25 ranking.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchHit {
    pub step: u64,
    pub timestamp: String,
    pub era_id: Option<u64>,
    /// Number of distinct query terms matched by a step.
    pub matched_terms: usize,
}
/// Session-local monotonic clock; minimum two digits, minutes never wrap.
#[must_use]
pub fn format_session_offset(elapsed: Duration) -> String {
    let seconds = elapsed.as_secs();
    format!("T+{:02}:{:02}", seconds / 60, seconds % 60)
}

/// All records remain in memory. Treat the owning instance as tenant-sensitive.
pub struct SessionTranscriptLedger {
    started: Instant,
    policy: CompactionPolicy,
    records: Vec<StepRecord>,
    eras: Vec<CompressedEraChunk>,
    raw_start: usize,
    raw_tokens: u64,
}
impl SessionTranscriptLedger {
    /// Create a session. Thresholds must be nonzero; recent count may be zero.
    ///
    /// # Errors
    /// Returns `InvalidPolicy` for a zero threshold.
    pub fn new(policy: CompactionPolicy) -> Result<Self, LedgerError> {
        if policy.raw_step_threshold == 0 || policy.raw_token_threshold == 0 {
            return Err(LedgerError::InvalidPolicy);
        }
        Ok(Self {
            started: Instant::now(),
            policy,
            records: Vec::new(),
            eras: Vec::new(),
            raw_start: 0,
            raw_tokens: 0,
        })
    }
    /// Append one complete turn, timestamped from this ledger's monotonic clock.
    ///
    /// # Errors
    /// Counter overflow or a backwards monotonic clock is reported without mutation.
    pub fn append(&mut self, input: StepInput) -> Result<AppendOutcome, LedgerError> {
        let elapsed = Instant::now()
            .checked_duration_since(self.started)
            .ok_or(LedgerError::ClockWentBackwards)?;
        self.append_at(input, elapsed)
    }
    fn append_at(
        &mut self,
        input: StepInput,
        elapsed: Duration,
    ) -> Result<AppendOutcome, LedgerError> {
        if self.records.last().is_some_and(|r| elapsed < r.elapsed) {
            return Err(LedgerError::ClockWentBackwards);
        }
        let step = u64::try_from(self.records.len())
            .map_err(|_| LedgerError::CounterOverflow)?
            .checked_add(1)
            .ok_or(LedgerError::CounterOverflow)?;
        let tokens = self
            .raw_tokens
            .checked_add(input.estimated_tokens)
            .ok_or(LedgerError::CounterOverflow)?;
        // Check the possible era counter before mutating the ledger.
        let raw_len = self
            .records
            .len()
            .saturating_sub(self.raw_start)
            .checked_add(1)
            .ok_or(LedgerError::CounterOverflow)?;
        let will_compact = (raw_len >= self.policy.raw_step_threshold
            || tokens >= self.policy.raw_token_threshold)
            && raw_len > self.policy.keep_recent_turns;
        if will_compact {
            u64::try_from(self.eras.len())
                .map_err(|_| LedgerError::CounterOverflow)?
                .checked_add(1)
                .ok_or(LedgerError::CounterOverflow)?;
        }
        self.records.push(StepRecord {
            step,
            elapsed,
            timestamp: format_session_offset(elapsed),
            input,
        });
        self.raw_tokens = tokens;
        let compacted_era = if self.threshold_exceeded() {
            self.compact_into_era()?
        } else {
            None
        };
        Ok(AppendOutcome {
            step,
            compacted_era,
            raw_threshold_exceeded: self.threshold_exceeded(),
        })
    }
    #[must_use]
    pub fn eras(&self) -> &[CompressedEraChunk] {
        &self.eras
    }
    #[must_use]
    pub fn recent_raw(&self) -> &[StepRecord] {
        &self.records[self.raw_start..]
    }
    #[must_use]
    pub const fn raw_tokens(&self) -> u64 {
        self.raw_tokens
    }
    #[must_use]
    pub fn threshold_exceeded(&self) -> bool {
        self.recent_raw().len() >= self.policy.raw_step_threshold
            || self.raw_tokens >= self.policy.raw_token_threshold
    }
    /// Fold all eligible oldest turns in one era, preserving the newest window.
    /// Safe to invoke explicitly even below a threshold; returns `None` if no turn is eligible.
    ///
    /// # Errors
    /// Reports an era-counter overflow without mutating the ledger.
    pub fn compact_into_era(&mut self) -> Result<Option<u64>, LedgerError> {
        let end = self
            .records
            .len()
            .saturating_sub(self.policy.keep_recent_turns);
        if end <= self.raw_start {
            return Ok(None);
        }
        let era_id = u64::try_from(self.eras.len())
            .map_err(|_| LedgerError::CounterOverflow)?
            .checked_add(1)
            .ok_or(LedgerError::CounterOverflow)?;
        let old = &self.records[self.raw_start..end];
        let chunk = build_chunk(era_id, old);
        let removed = old.iter().map(|r| r.input.estimated_tokens).sum::<u64>();
        self.raw_tokens -= removed;
        self.raw_start = end;
        self.eras.push(chunk);
        Ok(Some(era_id))
    }
    /// Search full retained records by distinct Unicode-alphanumeric keywords (case-insensitive).
    /// Matches ANY query term; rank by matched term count, then ascending step ID.
    /// Only UTF-8 event data and host-supplied visual descriptions are searchable.
    /// `era_filter` is an era ID, or `None` for the whole session, including recent turns.
    ///
    /// # Errors
    /// Empty/oversized query or an unknown era is rejected.
    pub fn search_history(
        &self,
        query: &str,
        era_filter: Option<u64>,
        limit: usize,
    ) -> Result<Vec<SearchHit>, LedgerError> {
        if query.len() > MAX_QUERY_BYTES {
            return Err(LedgerError::QueryTooLarge);
        }
        let terms = words(query);
        if terms.is_empty() {
            return Err(LedgerError::EmptyQuery);
        }
        let range = if let Some(id) = era_filter {
            let era = self
                .eras
                .iter()
                .find(|e| e.era_id == id)
                .ok_or(LedgerError::UnknownEra)?;
            (era.start_step, era.end_step)
        } else {
            (1, u64::try_from(self.records.len()).unwrap_or(u64::MAX))
        };
        let mut hits = Vec::new();
        for record in self
            .records
            .iter()
            .filter(|r| r.step >= range.0 && r.step <= range.1)
        {
            let mut matched = BTreeSet::new();
            for event in &record.input.events {
                // Never index raw binary even if it happens to decode as UTF-8.
                if !event.media_type.starts_with("image/")
                    && let Ok(text) = std::str::from_utf8(&event.data)
                {
                    matched.extend(words(text).intersection(&terms).cloned());
                }
                if let Some(text) = &event.visual_description {
                    matched.extend(words(text).intersection(&terms).cloned());
                }
            }
            if !matched.is_empty() {
                let era_id = self
                    .eras
                    .iter()
                    .find(|e| record.step >= e.start_step && record.step <= e.end_step)
                    .map(|e| e.era_id);
                hits.push(SearchHit {
                    step: record.step,
                    timestamp: record.timestamp.clone(),
                    era_id,
                    matched_terms: matched.len(),
                });
            }
        }
        hits.sort_by(|a, b| {
            b.matched_terms
                .cmp(&a.matched_terms)
                .then(a.step.cmp(&b.step))
        });
        hits.truncate(limit);
        Ok(hits)
    }
    /// Return the exact inclusive original step range, or reject rather than truncate.
    /// The byte budget covers recorded event strings and payloads, not allocator overhead.
    ///
    /// # Errors
    /// Invalid/missing ranges or budgets exceeded return an error; no partial replay.
    pub fn replay_steps(
        &self,
        start_step: u64,
        end_step: u64,
        max_steps: usize,
        max_bytes: usize,
    ) -> Result<Vec<StepRecord>, LedgerError> {
        if start_step == 0 || end_step < start_step {
            return Err(LedgerError::InvalidRange);
        }
        let first = usize::try_from(start_step - 1).map_err(|_| LedgerError::InvalidRange)?;
        let end = usize::try_from(end_step).map_err(|_| LedgerError::InvalidRange)?;
        let range = self
            .records
            .get(first..end)
            .ok_or(LedgerError::InvalidRange)?;
        if range.len() > max_steps {
            return Err(LedgerError::ResponseTooLarge);
        }
        let mut total = 0usize;
        for record in range {
            total = total
                .checked_add(record.timestamp.len())
                .ok_or(LedgerError::ResponseTooLarge)?;
            for e in &record.input.events {
                for size in [
                    e.role.len(),
                    e.kind.len(),
                    e.media_type.len(),
                    e.data.len(),
                    e.visual_description.as_ref().map_or(0, String::len),
                ] {
                    total = total
                        .checked_add(size)
                        .ok_or(LedgerError::ResponseTooLarge)?;
                }
            }
        }
        if total > max_bytes {
            return Err(LedgerError::ResponseTooLarge);
        }
        Ok(range.to_vec())
    }
}
fn words(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase)
        .collect()
}
fn clip(s: &str) -> String {
    let mut chars = s.chars();
    let head: String = chars.by_ref().take(SUMMARY_CHARS).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}
fn build_chunk(era_id: u64, records: &[StepRecord]) -> CompressedEraChunk {
    let mut frames = Vec::new();
    let mut tools = Vec::new();
    let mut omitted_frames = 0usize;
    let mut omitted_tools = 0usize;
    for r in records {
        for (index, e) in r.input.events.iter().enumerate() {
            if e.media_type.starts_with("image/") {
                if frames.len() < SUMMARY_ITEMS {
                    frames.push(VisualFrameSummary {
                        step: r.step,
                        event_index: index,
                        media_type: clip(&e.media_type),
                        description: e.visual_description.as_deref().map(clip),
                    });
                } else {
                    omitted_frames = omitted_frames.saturating_add(1);
                }
            }
            if e.kind == "tool_result" {
                if tools.len() < SUMMARY_ITEMS {
                    let preview = std::str::from_utf8(&e.data)
                        .map_or_else(|_| "[non-UTF-8 tool output]".to_owned(), clip);
                    tools.push(format!("step {}: {}", r.step, preview));
                } else {
                    omitted_tools = omitted_tools.saturating_add(1);
                }
            }
        }
    }
    let first = &records[0];
    let last = &records[records.len() - 1];
    CompressedEraChunk {
        era_id,
        start_step: first.step,
        end_step: last.step,
        first_timestamp: first.timestamp.clone(),
        last_timestamp: last.timestamp.clone(),
        step_count: records.len(),
        visual_frames: frames,
        omitted_visual_frames: omitted_frames,
        tool_previews: tools,
        omitted_tool_outputs: omitted_tools,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn policy(keep: usize, steps: usize, tokens: u64) -> CompactionPolicy {
        CompactionPolicy {
            keep_recent_turns: keep,
            raw_step_threshold: steps,
            raw_token_threshold: tokens,
        }
    }
    fn event(kind: &str, media: &str, data: &[u8]) -> TranscriptEvent {
        TranscriptEvent {
            role: "tool".into(),
            kind: kind.into(),
            media_type: media.into(),
            data: data.to_vec(),
            visual_description: None,
        }
    }
    fn turn(text: &str, cost: u64) -> StepInput {
        StepInput {
            events: vec![event("tool_result", "text/plain", text.as_bytes())],
            estimated_tokens: cost,
        }
    }
    fn append(l: &mut SessionTranscriptLedger, text: &str, secs: u64) -> AppendOutcome {
        l.append_at(turn(text, 1), Duration::from_secs(secs))
            .unwrap()
    }
    #[test]
    fn timestamps_do_not_wrap_minutes() {
        for (secs, expected) in [
            (0, "T+00:00"),
            (9, "T+00:09"),
            (60, "T+01:00"),
            (3599, "T+59:59"),
            (3600, "T+60:00"),
            (6000, "T+100:00"),
        ] {
            assert_eq!(format_session_offset(Duration::from_secs(secs)), expected);
        }
        assert_eq!(
            format_session_offset(Duration::from_millis(1999)),
            "T+00:01"
        );
    }
    #[test]
    fn step_threshold_folds_oldest_and_keeps_raw_tail() {
        let mut l = SessionTranscriptLedger::new(policy(2, 4, 100)).unwrap();
        for i in 0..3 {
            assert_eq!(append(&mut l, "a", i).compacted_era, None);
        }
        assert_eq!(append(&mut l, "b", 3).compacted_era, Some(1));
        assert_eq!((l.eras()[0].start_step, l.eras()[0].end_step), (1, 2));
        assert_eq!(
            l.recent_raw().iter().map(|r| r.step).collect::<Vec<_>>(),
            vec![3, 4]
        );
        assert_eq!(l.raw_tokens(), 2);
    }
    #[test]
    fn token_threshold_fires_automatically() {
        let mut l = SessionTranscriptLedger::new(policy(1, 99, 7)).unwrap();
        assert_eq!(
            l.append_at(turn("a", 3), Duration::ZERO)
                .unwrap()
                .compacted_era,
            None
        );
        let out = l.append_at(turn("b", 4), Duration::from_secs(1)).unwrap();
        assert_eq!(out.compacted_era, Some(1));
        assert_eq!(l.raw_tokens(), 4);
        assert!(!out.raw_threshold_exceeded);
    }
    #[test]
    fn oversized_recent_window_signals_threshold_not_solved() {
        let mut l = SessionTranscriptLedger::new(policy(3, 1, 1)).unwrap();
        let out = append(&mut l, "huge", 0);
        assert_eq!(out.compacted_era, None);
        assert!(out.raw_threshold_exceeded);
    }
    #[test]
    fn lossless_replay_preserves_order_binary_and_metadata_across_eras() {
        let mut l = SessionTranscriptLedger::new(policy(1, 2, 100)).unwrap();
        let mut image = event("image", "image/png", &[0, 255, 1, 2]);
        image.visual_description = Some("باغ".into());
        let original = StepInput {
            events: vec![
                event("tool_call", "application/json", b"{\"q\":1}"),
                event("tool_result", "text/plain", b"answer"),
                image,
            ],
            estimated_tokens: 2,
        };
        l.append_at(original.clone(), Duration::from_millis(99))
            .unwrap();
        append(&mut l, "two", 2);
        append(&mut l, "three", 3);
        let replay = l.replay_steps(1, 3, 3, 1000).unwrap();
        assert_eq!(replay[0].input, original);
        assert_eq!(replay[0].elapsed, Duration::from_millis(99));
        assert_eq!(
            replay.iter().map(|r| r.step).collect::<Vec<_>>(),
            vec![1, 2, 3]
        );
        assert_eq!(l.eras().len(), 2);
    }
    #[test]
    fn era_visual_summaries_are_bounded_and_honest() {
        let mut l = SessionTranscriptLedger::new(policy(0, 1, 99)).unwrap();
        let mut frames = Vec::new();
        for i in 0..6 {
            let mut e = event("image", "image/png", &[0, 1]);
            if i == 0 {
                e.visual_description = Some("a".repeat(200));
            }
            frames.push(e);
        }
        l.append_at(
            StepInput {
                events: frames,
                estimated_tokens: 1,
            },
            Duration::ZERO,
        )
        .unwrap();
        let era = &l.eras()[0];
        assert_eq!(era.visual_frames.len(), 4);
        assert_eq!(era.omitted_visual_frames, 2);
        assert_eq!(
            era.visual_frames[0]
                .description
                .as_ref()
                .unwrap()
                .chars()
                .count(),
            121
        );
        assert_eq!(era.visual_frames[1].description, None);
        assert_eq!(
            l.replay_steps(1, 1, 1, 1000).unwrap()[0].input.events.len(),
            6
        );
    }
    #[test]
    fn tool_summaries_bounded_but_search_scans_full_output() {
        let mut l = SessionTranscriptLedger::new(policy(0, 1, 99)).unwrap();
        let mut events = Vec::new();
        for _ in 0..6 {
            events.push(event(
                "tool_result",
                "text/plain",
                format!("{} secretneedle", "a".repeat(140)).as_bytes(),
            ));
        }
        l.append_at(
            StepInput {
                events,
                estimated_tokens: 1,
            },
            Duration::ZERO,
        )
        .unwrap();
        assert_eq!(l.eras()[0].tool_previews.len(), 4);
        assert_eq!(l.eras()[0].omitted_tool_outputs, 2);
        assert_eq!(
            l.search_history("secretneedle", None, 2).unwrap()[0].step,
            1
        );
    }
    #[test]
    fn keyword_search_ranks_matches_ties_and_filters_era() {
        let mut l = SessionTranscriptLedger::new(policy(1, 2, 99)).unwrap();
        append(&mut l, "RED fox", 0);
        append(&mut l, "red", 1);
        append(&mut l, "red fox jumps", 2);
        let h = l.search_history("fox RED red", None, 10).unwrap();
        assert_eq!(h.iter().map(|h| h.step).collect::<Vec<_>>(), vec![1, 3, 2]);
        assert_eq!(h[0].matched_terms, 2);
        assert_eq!(
            l.search_history("red", Some(1), 10)
                .unwrap()
                .iter()
                .map(|h| h.step)
                .collect::<Vec<_>>(),
            vec![1]
        );
        assert_eq!(
            l.search_history("red", Some(33), 10),
            Err(LedgerError::UnknownEra)
        );
        assert_eq!(l.search_history("red", None, 0).unwrap(), vec![]);
    }
    #[test]
    fn image_bytes_not_indexed_descriptions_are() {
        let mut l = SessionTranscriptLedger::new(policy(0, 1, 100)).unwrap();
        let mut img = event("image", "image/png", b"fake secretmarker");
        img.visual_description = Some("A yellow flower".into());
        l.append_at(
            StepInput {
                events: vec![img],
                estimated_tokens: 1,
            },
            Duration::ZERO,
        )
        .unwrap();
        assert_eq!(l.search_history("secretmarker", None, 10).unwrap(), vec![]);
        assert_eq!(l.search_history("flower", Some(1), 10).unwrap()[0].step, 1);
    }
    #[test]
    fn replay_limits_and_invalid_ranges_fail_closed() {
        let mut l = SessionTranscriptLedger::new(policy(1, 2, 100)).unwrap();
        append(&mut l, "123456", 0);
        append(&mut l, "abc", 1);
        for (a, b) in [(0, 1), (2, 1), (1, 3)] {
            assert_eq!(
                l.replay_steps(a, b, 10, 1000),
                Err(LedgerError::InvalidRange)
            );
        }
        assert_eq!(
            l.replay_steps(1, 2, 1, 1000),
            Err(LedgerError::ResponseTooLarge)
        );
        assert_eq!(
            l.replay_steps(1, 1, 10, 2),
            Err(LedgerError::ResponseTooLarge)
        );
    }
    #[test]
    fn clock_rollback_and_token_overflow_do_not_mutate() {
        let mut l = SessionTranscriptLedger::new(policy(9, 99, u64::MAX)).unwrap();
        l.append_at(turn("one", u64::MAX), Duration::from_secs(5))
            .unwrap();
        assert_eq!(
            l.append_at(turn("two", 1), Duration::from_secs(4)),
            Err(LedgerError::ClockWentBackwards)
        );
        assert_eq!(
            l.append_at(turn("two", 1), Duration::from_secs(5)),
            Err(LedgerError::CounterOverflow)
        );
        assert_eq!(l.recent_raw().len(), 1);
    }
    #[test]
    fn manual_compaction_is_idempotent_without_eligible_steps() {
        let mut l = SessionTranscriptLedger::new(policy(1, 99, 99)).unwrap();
        append(&mut l, "a", 0);
        assert_eq!(l.compact_into_era().unwrap(), None);
        append(&mut l, "b", 1);
        assert_eq!(l.compact_into_era().unwrap(), Some(1));
        assert_eq!(l.compact_into_era().unwrap(), None);
        assert_eq!(l.eras().len(), 1);
    }
    #[test]
    fn public_append_and_search_validation() {
        assert!(matches!(
            SessionTranscriptLedger::new(policy(1, 0, 2)),
            Err(LedgerError::InvalidPolicy)
        ));
        let mut l = SessionTranscriptLedger::new(policy(1, 2, 100)).unwrap();
        assert_eq!(l.append(turn("hello", 1)).unwrap().step, 1);
        assert_eq!(
            l.search_history("--", None, 3),
            Err(LedgerError::EmptyQuery)
        );
        assert_eq!(
            l.search_history(&"x".repeat(1025), None, 3),
            Err(LedgerError::QueryTooLarge)
        );
    }
    #[test]
    fn handles_120_steps_with_exact_cross_era_replay() {
        let mut l = SessionTranscriptLedger::new(policy(5, 10, 9999)).unwrap();
        for i in 0..120 {
            append(&mut l, &format!("step {i} zebra"), i);
        }
        assert_eq!(l.replay_steps(1, 120, 120, 100_000).unwrap().len(), 120);
        assert!(l.eras().len() > 1);
        assert_eq!(l.search_history("zebra", None, 200).unwrap().len(), 120);
        assert!(l.recent_raw().len() >= 5);
    }
}
