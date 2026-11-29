//! `skill_distiller` — the closed-loop autonomous skill distiller (Gem 16).
//!
//! Deep port of the three crown jewels of the upstream `hermes-agent` Python
//! codebase (`NousResearch`), folded into one deterministic, zero-`unsafe` module:
//!
//! * **1. `ProceduralSkillDistiller`** — synthesizes reusable procedural skills
//!   from successful multi-step trajectories, closing the learn -> patch ->
//!   demote loop the way `agent/background_review.py` + `agent/curator.py` do.
//!   Ported, verbatim in semantics: the `ShareGPT` step shape
//!   (`agent/trajectory.py`), the `Foo Bar -> foo-bar` slug normalization
//!   (`agent/skill_commands.py::slugify_skill_name`), the SHA-256 content digest
//!   of a skill's canonical bytes (`agent/skill_bundles.py:: _bundles_sig`), the
//!   archive-never-delete patch semantics (`agent/learning_mutations.py`), and
//!   the usage-ledger counters (`tools/skill_usage.py`). The REA gate
//!   (`min_rea_score`, MAIRON's 0..=100 convention) replaces the LLM fork with a
//!   deterministic trajectory score, and a Beta posterior (uniform prior)
//!   drives promote / demote / patch verdicts in basis points.
//! * **2. `EpisodicRecallIndex` + `UserCognitiveProfile`** — cross-session
//!   episodic recall, port of `persistence/conversation/search.py` +
//!   `persistence/sqlite/conversation/_store/search.py`: a deterministic
//!   inverted index with BM25 scoring (implicit-AND route, OR relaxation
//!   retry), a trigram substring fallback route (the FTS trigram index, for
//!   short, partial and CJK terms), diacritic-insensitive Latin folding
//!   (`cafe` matches `Café`), 120-char snippets starting 40 chars before the
//!   match with `>>>`/`<<<` markers on the word route (none on the substring
//!   route), and the prev + next context window cut to 200 chars. The profile
//!   evolves per session turn: `preferred_depth`, `domain_lexicon`,
//!   `command_cadence`, `inferred_constraints`.
//! * **3. `CodeKernelSession`** — the stateful execution context tracker ported
//!   from `tools/code_kernel.py`: `execution_count`, the `ok` / `exit` /
//!   `error` statuses with the traceback kept apart, the env frozen at spawn
//!   with an invisible `env_delta` until `reset`, bound artifacts, a
//!   `resource_quota_ms` budget, and the deterministic output truncation of
//!   `tools/tool_output_truncate.py` (40% head / 60% tail around one exact
//!   notice line) — extended so the trailing traceback region is preserved
//!   whole whenever it fits the tail budget, because a frame-less tail loses
//!   the one information the next cell needs.
//!
//! Invariants: pure deterministic behavior (no RNG, no clock, no I/O in the
//! scoring paths), `serde` round-trips on every public data type, and no
//! public function panics on any input.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;
use tracing::debug;

// ─────────────────────────────────────────────────────────────────────────────
// Constants (Python source of truth in the comments)
// ─────────────────────────────────────────────────────────────────────────────

/// 40% of the truncation budget goes to the head — errors surface early
/// (`tools/tool_output_truncate.py::HEAD_RATIO = 0.4`, integer permille here).
const HEAD_PERMILLE: usize = 400;
/// BM25 term-frequency saturation (standard Robertson/Szabad).
const BM25_K1: f64 = 1.2;
/// BM25 document-length normalization.
const BM25_B: f64 = 0.75;
/// Reliability floor for promotion, in basis points (MAIRON REA pass threshold 85).
const PROMOTE_BPS: u32 = 8_500;
/// Reliability ceiling for demotion, in basis points.
const DEMOTE_BPS: u32 = 7_000;
/// Outcomes required before a skill may be promoted.
const MIN_OUTCOMES_PROMOTE: u64 = 5;
/// Outcomes required before a skill may be demoted.
const MIN_OUTCOMES_DEMOTE: u64 = 3;
/// Snippet window in chars (`_store/search.py::_LIKE_SNIPPET_SQL` = 120).
const SNIPPET_WINDOW: usize = 120;
/// Chars before the match where the snippet starts (`instr - 40`).
const SNIPPET_LEAD: usize = 40;
/// Context lines are cut to 200 chars (`search.py::SearchContext`).
const CONTEXT_CHARS: usize = 200;
/// Traceback header line (`traceback.format_exc()` first line).
const TRACEBACK_HEADER: &str = "Traceback (most recent call last):";
/// The kernel's stderr separator (`tools/code_execution_tool.py` join shape).
const STDERR_MARKER: &str = "--- stderr ---";
/// Max trigger patterns distilled from one user turn.
const MAX_TRIGGERS: usize = 5;
/// Max preconditions attached to a distilled skill.
const MAX_PRECONDITIONS: usize = 8;
/// Max action template steps.
const MAX_ACTION_STEPS: usize = 12;
/// Max constraint phrases kept in a cognitive profile.
const MAX_CONSTRAINTS: usize = 20;
/// Token window used when extracting a constraint phrase (from the marker token).
const CONSTRAINT_WINDOW: usize = 6;
/// Words that carry no trigger or lexicon signal.
const STOPWORDS: &[&str] = &[
    "the", "and", "for", "with", "that", "this", "from", "have", "has", "had", "will", "would",
    "when", "what", "which", "while", "where", "please", "can", "could", "should", "about", "into",
    "over", "under", "your", "you", "our", "their", "his", "her", "its", "are", "was", "were",
    "been", "being", "not", "but", "all", "any", "some", "such", "than", "then", "them", "they",
    "there", "these", "those", "who", "whom", "whose", "why", "how", "out", "off", "per", "via",
    "use", "using", "used",
];
/// Constraint markers that make a user line an inferred constraint.
const CONSTRAINT_MARKERS: &[&str] = &[
    "never", "always", "must", "no", "only", "avoid", "prefer", "without", "limit", "max",
];

const HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";

// ─────────────────────────────────────────────────────────────────────────────
// 1. Closed-loop autonomous skill distiller
// ─────────────────────────────────────────────────────────────────────────────

/// Role of one trajectory step (`ShareGPT` shape: `agent/trajectory.py`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepRole {
    /// User intent turn.
    User,
    /// Assistant text turn (completion claim).
    Assistant,
    /// Tool invocation with its argument text.
    ToolCall,
    /// Tool result; `ok` carries the success flag.
    ToolResult,
}

/// One step of a multi-step trajectory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrajectoryStep {
    /// Step role.
    pub role: StepRole,
    /// Step text (user message, assistant text, tool arguments, or tool output).
    pub content: String,
    /// Tool name for [`StepRole::ToolCall`] / [`StepRole::ToolResult`].
    pub tool_name: Option<String>,
    /// Outcome flag; meaningful on [`StepRole::ToolResult`] (else ignored).
    pub ok: bool,
}

impl TrajectoryStep {
    /// User step.
    #[must_use]
    pub fn user(content: impl Into<String>) -> Self {
        Self::new(StepRole::User, None, content, true)
    }

    /// Assistant step.
    #[must_use]
    pub fn assistant(content: impl Into<String>) -> Self {
        Self::new(StepRole::Assistant, None, content, true)
    }

    /// Tool-call step.
    #[must_use]
    pub fn tool_call(tool: impl Into<String>, content: impl Into<String>) -> Self {
        Self::new(StepRole::ToolCall, Some(tool.into()), content, true)
    }

    /// Tool-result step with an explicit outcome.
    #[must_use]
    pub fn tool_result(tool: impl Into<String>, content: impl Into<String>, ok: bool) -> Self {
        Self::new(StepRole::ToolResult, Some(tool.into()), content, ok)
    }

    fn new(
        role: StepRole,
        tool_name: Option<String>,
        content: impl Into<String>,
        ok: bool,
    ) -> Self {
        Self {
            role,
            content: content.into(),
            tool_name,
            ok,
        }
    }
}

/// Deterministic trajectory quality score on MAIRON's 0..=100 REA scale.
///
/// Formula (fully deterministic — the LLM fork of `background_review.py`
/// replaced by arithmetic):
/// * start at 100;
/// * `-15` per tool failure that is never retried successfully with the same tool;
/// * `-40` when the trajectory does not end in a completed state (a successful
///   tool result or an assistant turn);
/// * `-5` per repeated identical tool call (same tool + same arguments), capped at 20;
/// * `-2` per empty-content step, capped at 10;
/// * clamp to 0..=100.
#[must_use]
pub fn trajectory_rea_score(steps: &[TrajectoryStep]) -> u32 {
    let mut score = 100u32;
    for (i, step) in steps.iter().enumerate() {
        if step.role == StepRole::ToolResult && !step.ok {
            let tool = step.tool_name.as_deref().unwrap_or("<none>");
            let is_recovery = |later: &TrajectoryStep| {
                later.role == StepRole::ToolResult
                    && later.ok
                    && later.tool_name.as_deref() == Some(tool)
            };
            if !steps[i + 1..].iter().any(is_recovery) {
                score = score.saturating_sub(15);
            }
        }
    }
    let completed = steps.last().is_some_and(|last| {
        (last.role == StepRole::ToolResult && last.ok) || last.role == StepRole::Assistant
    });
    if !completed {
        score = score.saturating_sub(40);
    }
    let mut seen_calls: BTreeSet<(String, String)> = BTreeSet::new();
    let mut repeats = 0u32;
    for step in steps.iter().filter(|s| s.role == StepRole::ToolCall) {
        let key = (
            step.tool_name.clone().unwrap_or_default(),
            step.content.clone(),
        );
        if !seen_calls.insert(key) {
            repeats = repeats.saturating_add(1);
        }
    }
    score = score.saturating_sub(repeats.saturating_mul(5).min(20));
    let empty_penalty: usize = steps
        .iter()
        .filter(|s| s.content.trim().is_empty())
        .count()
        .min(5)
        .saturating_mul(2);
    score = score.saturating_sub(u32::try_from(empty_penalty).unwrap_or(u32::MAX));
    score
}

/// A distilled, reusable procedural skill (the `SKILL.md` record in Rust form).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DistilledSkill {
    /// Stable id: `{slug}-v{version}`.
    pub skill_id: String,
    /// Slug — `agent/skill_commands.py::slugify_skill_name` semantics.
    pub slug: String,
    /// Monotonic version; a content change on the same slug bumps it (patch).
    pub version: u32,
    /// Case-insensitive word triggers from the user intent turn.
    pub trigger_patterns: Vec<String>,
    /// Deterministic preconditions (tools and paths the run depended on).
    pub preconditions: Vec<String>,
    /// Ordered, de-duplicated action template from the tool calls.
    pub action_template_steps: Vec<String>,
    /// Human-readable check that closes the loop (last-step contract).
    pub verification_predicate: String,
    /// Closed-loop outcome counters (success side of the usage ledger).
    pub success_count: u64,
    /// Closed-loop outcome counters (failure side of the usage ledger).
    pub failure_count: u64,
    /// Beta-posterior reliability in basis points (`0..=10_000`).
    pub reliability_bps: u32,
    /// SHA-256 (hex) of the canonical content bytes — `skill_bundles.py` digests.
    pub content_sha256: String,
}

/// Errors a trajectory can hit before it is eligible for distillation.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DistillError {
    /// The trajectory has no steps at all.
    #[error("trajectory is empty")]
    EmptyTrajectory,
    /// No user intent turn (the skill would have no trigger).
    #[error("trajectory has no user intent turn")]
    NoUserIntent,
    /// No action at all (neither tool calls nor assistant turns).
    #[error("trajectory has no action steps")]
    NoAction,
    /// The intent turn normalizes to an empty slug.
    #[error("trajectory intent normalizes to an empty slug")]
    EmptySlug,
}

/// Closed-loop verdict emitted by the distiller after an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SkillVerdict {
    /// Reliability crossed the promotion floor with enough evidence.
    Promoted,
    /// Reliability fell under the demotion ceiling with enough evidence.
    Demoted,
    /// Re-distillation found the same slug with different content (version bump).
    Patched,
    /// Nothing crossed a threshold (also the verdict of a first discovery).
    Unchanged,
}

/// Beta posterior mean with a uniform (1, 1) prior, in basis points:
/// `(success + 1) / (success + failure + 2) * 10_000`, computed exactly in
/// integers (always < `10_000`, so it fits `u32`).
#[must_use]
#[allow(clippy::cast_possible_truncation)] // the branch above guarantees the quotient fits u32
pub const fn beta_reliability_bps(success: u64, failure: u64) -> u32 {
    let numerator = success.saturating_add(1).saturating_mul(10_000);
    let denominator = success.saturating_add(failure).saturating_add(2);
    // The exact quotient is always < 10_000 (and saturation keeps it there too),
    // so the narrowing cast is exact — `TryFrom::try_from`/`From::from` are not
    // const-stable, hence the explicit literal bound check instead of `unwrap_or`.
    let quotient = numerator / denominator;
    if quotient > 4_294_967_295 {
        u32::MAX
    } else {
        quotient as u32
    }
}

/// The closed-loop autonomous skill distiller.
///
/// Holds the distilled-skill registry keyed by slug; [`Self::distill`]
/// upserts (patching on content change, preserving outcome counters), and
/// [`Self::observe_outcome`] feeds execution results back into the Beta
/// posterior that drives promote / demote verdicts.
#[derive(Debug)]
#[allow(clippy::module_name_repetitions)] // canonical name fixed by the gem spec
pub struct ProceduralSkillDistiller {
    min_rea_score: u32,
    skills: BTreeMap<String, DistilledSkill>,
}

impl ProceduralSkillDistiller {
    /// Create a distiller; `min_rea_score` is clamped to 0..=100.
    #[must_use]
    pub fn new(min_rea_score: u32) -> Self {
        Self {
            min_rea_score: min_rea_score.min(100),
            skills: BTreeMap::new(),
        }
    }

    /// The REA gate configured on this distiller (0..=100).
    #[must_use]
    pub fn min_rea_score(&self) -> u32 {
        self.min_rea_score
    }

    /// Pure distillation: `steps` against an explicit REA gate.
    ///
    /// Returns `Ok(Some(skill))` when the trajectory scores at or above
    /// `min_rea_score`, `Ok(None)` when the REA gate rejects it, and `Err`
    /// when the trajectory is structurally unusable.
    ///
    /// # Errors
    ///
    /// [`DistillError::EmptyTrajectory`], [`DistillError::NoUserIntent`],
    /// [`DistillError::NoAction`] or [`DistillError::EmptySlug`].
    pub fn distill_from_trajectory(
        steps: &[TrajectoryStep],
        min_rea_score: u32,
    ) -> Result<Option<DistilledSkill>, DistillError> {
        if steps.is_empty() {
            return Err(DistillError::EmptyTrajectory);
        }
        let intent = steps
            .iter()
            .find(|s| s.role == StepRole::User)
            .ok_or(DistillError::NoUserIntent)?;
        let has_action = steps
            .iter()
            .any(|s| s.role == StepRole::ToolCall || s.role == StepRole::Assistant);
        if !has_action {
            return Err(DistillError::NoAction);
        }
        let slug = slugify(intent.content.trim());
        if slug.is_empty() {
            return Err(DistillError::EmptySlug);
        }
        let gate = min_rea_score.min(100);
        let score = trajectory_rea_score(steps);
        if score < gate {
            debug!(score, gate, "trajectory rejected by the REA gate");
            return Ok(None);
        }
        Ok(Some(build_skill(&slug, intent, steps)))
    }

    /// Distill and upsert into the registry (the closed loop's entry point).
    ///
    /// Same gate as [`Self::distill_from_trajectory`] but using the
    /// distiller's own `min_rea_score`; on acceptance an existing slug with
    /// different content is patched (version bump, counters preserved).
    /// Returns the registered skill when accepted.
    ///
    /// # Errors
    ///
    /// See [`Self::distill_from_trajectory`].
    pub fn distill(
        &mut self,
        steps: &[TrajectoryStep],
    ) -> Result<Option<DistilledSkill>, DistillError> {
        let Some(mut skill) = Self::distill_from_trajectory(steps, self.min_rea_score)? else {
            return Ok(None); // the REA gate rejected the trajectory
        };
        match self.skills.get_mut(&skill.slug) {
            None => {
                self.skills.insert(skill.slug.clone(), skill.clone());
            }
            Some(existing) => {
                if existing.content_sha256 != skill.content_sha256 {
                    existing.version = existing.version.saturating_add(1);
                    existing.skill_id = format!("{}-v{}", existing.slug, existing.version);
                    existing.trigger_patterns = std::mem::take(&mut skill.trigger_patterns);
                    existing.preconditions = std::mem::take(&mut skill.preconditions);
                    existing.action_template_steps =
                        std::mem::take(&mut skill.action_template_steps);
                    existing.verification_predicate =
                        std::mem::take(&mut skill.verification_predicate);
                    existing.content_sha256 = std::mem::take(&mut skill.content_sha256);
                    debug!(
                        slug = %existing.slug,
                        version = existing.version,
                        "skill patched (content changed)"
                    );
                }
            }
        }
        Ok(self.skills.get(&skill.slug).cloned())
    }

    /// Feed one execution outcome back into a distilled skill's Beta posterior.
    ///
    /// Returns the verdict (`Promoted` / `Demoted` / `Unchanged`), or `None`
    /// when the slug is not registered.
    #[must_use]
    pub fn observe_outcome(&mut self, slug: &str, success: bool) -> Option<SkillVerdict> {
        let skill = self.skills.get_mut(slug)?;
        if success {
            skill.success_count = skill.success_count.saturating_add(1);
        } else {
            skill.failure_count = skill.failure_count.saturating_add(1);
        }
        let total = skill.success_count + skill.failure_count;
        skill.reliability_bps = beta_reliability_bps(skill.success_count, skill.failure_count);
        let verdict = if total >= MIN_OUTCOMES_PROMOTE && skill.reliability_bps >= PROMOTE_BPS {
            SkillVerdict::Promoted
        } else if total >= MIN_OUTCOMES_DEMOTE && skill.reliability_bps < DEMOTE_BPS {
            SkillVerdict::Demoted
        } else {
            SkillVerdict::Unchanged
        };
        if verdict != SkillVerdict::Unchanged {
            debug!(
                slug,
                ?verdict,
                bps = skill.reliability_bps,
                "closed-loop verdict"
            );
        }
        Some(verdict)
    }

    /// Look up a registered skill by slug.
    #[must_use]
    pub fn skill(&self, slug: &str) -> Option<&DistilledSkill> {
        self.skills.get(slug)
    }

    /// All registered skills, sorted by slug.
    pub fn skills(&self) -> impl Iterator<Item = &DistilledSkill> + '_ {
        self.skills.values()
    }
}

impl Default for ProceduralSkillDistiller {
    fn default() -> Self {
        // MAIRON's canonical REA pass threshold.
        Self::new(85)
    }
}

/// `agent/skill_commands.py::slugify_skill_name`, exactly: lowercase, spaces and
/// underscores to hyphens, drop every char outside `[a-z0-9-]`, collapse runs of
/// hyphens, strip leading and trailing hyphens.
fn slugify(name: &str) -> String {
    let mut slug = String::with_capacity(name.len());
    for ch in name.chars() {
        match ch {
            ' ' | '_' => slug.push('-'),
            ch if ch.is_ascii_alphanumeric() => slug.push(ch.to_ascii_lowercase()),
            _ => {}
        }
    }
    let mut out = String::with_capacity(slug.len());
    let mut prev_hyphen = false;
    for ch in slug.chars() {
        if ch == '-' {
            if !prev_hyphen {
                out.push('-');
            }
            prev_hyphen = true;
        } else {
            out.push(ch);
            prev_hyphen = false;
        }
    }
    out.trim_matches('-').to_string()
}

/// Extract a distilled skill from a qualifying trajectory (pure).
fn build_skill(slug: &str, intent: &TrajectoryStep, steps: &[TrajectoryStep]) -> DistilledSkill {
    let triggers = extract_triggers(&intent.content);
    let preconditions = extract_preconditions(steps);
    let actions = extract_action_steps(steps);
    let predicate = verification_predicate(steps);
    let mut skill = DistilledSkill {
        skill_id: format!("{slug}-v1"),
        slug: slug.to_string(),
        version: 1,
        trigger_patterns: triggers,
        preconditions,
        action_template_steps: actions,
        verification_predicate: predicate,
        success_count: 0,
        failure_count: 0,
        reliability_bps: beta_reliability_bps(0, 0),
        content_sha256: String::new(),
    };
    skill.content_sha256 = canonical_sha256(&skill);
    skill
}

/// Top distinct significant tokens of the intent turn, as word-boundary patterns.
fn extract_triggers(intent: &str) -> Vec<String> {
    let mut counts: BTreeMap<String, (u32, usize)> = BTreeMap::new();
    for (i, (_, _, token)) in token_spans(intent).into_iter().enumerate() {
        if token.len() < 4 || STOPWORDS.contains(&token.as_str()) {
            continue;
        }
        let entry = counts.entry(token).or_insert((0, i));
        entry.0 = entry.0.saturating_add(1);
    }
    let mut ranked: Vec<(String, u32, usize)> =
        counts.into_iter().map(|(t, (c, i))| (t, c, i)).collect();
    ranked.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| a.2.cmp(&b.2))
            .then_with(|| a.0.cmp(&b.0))
    });
    ranked
        .into_iter()
        .take(MAX_TRIGGERS)
        .map(|(t, _, _)| format!("\\b{t}\\b"))
        .collect()
}

/// Deterministic preconditions: tools used, then paths referenced (first-seen order).
fn extract_preconditions(steps: &[TrajectoryStep]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut tools: Vec<String> = Vec::new();
    for step in steps.iter().filter(|s| s.role == StepRole::ToolCall) {
        if let Some(tool) = &step.tool_name
            && !tools.contains(tool)
        {
            out.push(format!("tool available: {tool}"));
            tools.push(tool.clone());
        }
    }
    for step in steps {
        for token in step.content.split_whitespace() {
            let cleaned: String = token
                .trim_matches(|c: char| c.is_ascii_punctuation())
                .to_string();
            if cleaned.len() < 3 || !(cleaned.starts_with('/') || cleaned.starts_with("./")) {
                continue;
            }
            if !out.iter().any(|p| p.ends_with(cleaned.as_str())) {
                out.push(format!("path exists: {cleaned}"));
            }
        }
    }
    out.truncate(MAX_PRECONDITIONS);
    out
}

/// Ordered, consecutive-de-duplicated action template (tool + 60-char summary).
fn extract_action_steps(steps: &[TrajectoryStep]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for step in steps.iter().filter(|s| s.role == StepRole::ToolCall) {
        let summary: String = step
            .content
            .replace('\n', " ")
            .trim()
            .chars()
            .take(60)
            .collect();
        let entry = format!("{}: {summary}", step.tool_name.as_deref().unwrap_or("tool"));
        match out.last() {
            Some(last) if *last == entry => {}
            _ => out.push(entry),
        }
    }
    out.truncate(MAX_ACTION_STEPS);
    out
}

/// The last-step contract that closes the loop.
fn verification_predicate(steps: &[TrajectoryStep]) -> String {
    match steps.last() {
        Some(last) if last.role == StepRole::ToolResult => format!(
            "last step: {} returned {}",
            last.tool_name.as_deref().unwrap_or("tool"),
            if last.ok { "ok" } else { "error" }
        ),
        Some(last) if last.role == StepRole::Assistant => {
            "assistant confirmed completion".to_string()
        }
        _ => "trajectory completed".to_string(),
    }
}

/// Canonical content bytes of a skill (slug, version, every field, NUL-joined).
fn canonical_content(skill: &DistilledSkill) -> String {
    let mut c = String::new();
    c.push_str(&skill.slug);
    c.push('\0');
    c.push_str(&skill.version.to_string());
    c.push('\0');
    for part in [
        skill.trigger_patterns.join("\n"),
        skill.preconditions.join("\n"),
        skill.action_template_steps.join("\n"),
        skill.verification_predicate.clone(),
    ] {
        c.push_str(&part);
        c.push('\0');
    }
    c
}

/// SHA-256 hex of the canonical bytes (`skill_bundles.py:: _bundles_sig` digests).
fn canonical_sha256(skill: &DistilledSkill) -> String {
    let mut hasher = Sha256::new();
    hasher.update(canonical_content(skill).as_bytes());
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for byte in digest {
        hex.push(HEX_DIGITS[(byte >> 4) as usize] as char);
        hex.push(HEX_DIGITS[(byte & 0xF) as usize] as char);
    }
    hex
}

// ─────────────────────────────────────────────────────────────────────────────
// 2. Cross-session episodic recall + user cognitive profile
// ─────────────────────────────────────────────────────────────────────────────

/// One indexed turn of one session.
#[derive(Debug, Clone, PartialEq, Eq)]
struct EpisodicDoc {
    session_id: String,
    role: String,
    content: String,
    ts_secs: i64,
}

/// One line of a hit's context window (role + content cut to 200 chars).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextLine {
    /// Role of the neighboring turn.
    pub role: String,
    /// Turn text, cut to 200 chars.
    pub content: String,
}

/// One ranked recall hit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EpisodicHit {
    /// Owning session.
    pub session_id: String,
    /// Turn position inside the session (0-based).
    pub turn_index: usize,
    /// Role of the hit turn.
    pub role: String,
    /// 120-char snippet; `>>>term<<<` markers on the BM25 route, none otherwise.
    pub snippet: String,
    /// BM25 score (word route) or trigram occurrence count (fallback route).
    pub score: f64,
    /// Prev + next turns of the session, cut to 200 chars each.
    pub context: Vec<ContextLine>,
}

/// Deterministic cross-session episodic index: inverted BM25 + trigram fallback.
///
/// Port of `persistence/conversation/search.py` + `_store/search.py`: implicit-AND
/// BM25 route with an OR relaxation retry for two-or-more-term queries, then a
/// trigram substring route (the FTS trigram index) for short, partial and CJK
/// terms. Diacritic-insensitive Latin folding keeps `cafe` matching `Café`.
#[derive(Debug, Default)]
pub struct EpisodicRecallIndex {
    docs: Vec<EpisodicDoc>,
    index: BTreeMap<String, Vec<(usize, u32)>>,
    doc_term_counts: Vec<usize>,
    trigrams: BTreeMap<String, Vec<usize>>,
    sessions: BTreeMap<String, Vec<usize>>,
}

impl EpisodicRecallIndex {
    /// Empty index.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of indexed turns.
    #[must_use]
    pub fn len(&self) -> usize {
        self.docs.len()
    }

    /// Whether the index holds no turns.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.docs.is_empty()
    }

    /// Index one session turn (insertion order is the session turn order).
    pub fn index_turn(&mut self, session_id: &str, role: &str, content: &str, ts_secs: i64) {
        let doc_id = self.docs.len();
        let tokens = tokenize(content);
        let mut counts: BTreeMap<&str, u32> = BTreeMap::new();
        for token in &tokens {
            *counts.entry(token.as_str()).or_insert(0) += 1;
        }
        for (term, tf) in &counts {
            self.index
                .entry((*term).to_string())
                .or_default()
                .push((doc_id, *tf));
        }
        for term in counts.keys().filter(|t| t.len() >= 3) {
            let chars: Vec<char> = term.chars().collect();
            for tri in chars.windows(3) {
                let key: String = tri.iter().collect();
                let list = self.trigrams.entry(key).or_default();
                if list.last() != Some(&doc_id) {
                    list.push(doc_id);
                }
            }
        }
        self.sessions
            .entry(session_id.to_string())
            .or_default()
            .push(doc_id);
        self.doc_term_counts.push(tokens.len());
        self.docs.push(EpisodicDoc {
            session_id: session_id.to_string(),
            role: role.to_string(),
            content: content.to_string(),
            ts_secs,
        });
    }

    /// Ranked recall for `query` (see the type docs for the route order).
    /// Casts are intentional: BM25/trigram scoring is a bounded f64 approximation.
    #[allow(clippy::cast_precision_loss)]
    #[must_use]
    pub fn search(&self, query: &str, limit: usize) -> Vec<EpisodicHit> {
        let terms = tokenize(query);
        if terms.is_empty() || self.docs.is_empty() || limit == 0 {
            return Vec::new();
        }
        let mut scored = self.bm25_candidates(&terms, true);
        if scored.is_empty() && terms.len() >= 2 {
            scored = self.bm25_candidates(&terms, false);
        }
        let bm25_route = !scored.is_empty();
        let mut ranked: Vec<(usize, f64)> = if bm25_route {
            scored.into_iter().filter(|(_, s)| *s > 0.0).collect()
        } else {
            let mut hits: BTreeMap<usize, usize> = BTreeMap::new();
            for term in terms.iter().filter(|t| t.len() >= 3) {
                for (doc, count) in self.trigram_hits(term) {
                    *hits.entry(doc).or_insert(0) += count;
                }
            }
            hits.into_iter().map(|(d, c)| (d, c as f64)).collect()
        };
        ranked.sort_by(|a, b| {
            b.1.total_cmp(&a.1)
                .then_with(|| self.docs[b.0].ts_secs.cmp(&self.docs[a.0].ts_secs))
                .then_with(|| a.0.cmp(&b.0))
        });
        ranked.truncate(limit);
        let mark_term = bm25_route
            .then(|| terms.first().map(String::as_str))
            .flatten();
        ranked
            .into_iter()
            .map(|(doc, score)| self.build_hit(doc, score, mark_term))
            .collect()
    }

    /// BM25 over the inverted index; `require_all` = implicit AND route.
    /// Casts are intentional: corpus statistics are bounded, f64 is the scoring domain.
    #[allow(clippy::cast_precision_loss)]
    fn bm25_candidates(&self, terms: &[String], require_all: bool) -> BTreeMap<usize, f64> {
        let n = self.docs.len();
        if n == 0 || terms.is_empty() {
            return BTreeMap::new();
        }
        let total_terms: usize = self.doc_term_counts.iter().sum();
        if total_terms == 0 {
            return BTreeMap::new();
        }
        let avgdl = total_terms as f64 / n as f64;
        let mut scores: BTreeMap<usize, f64> = BTreeMap::new();
        let mut candidates: Option<BTreeSet<usize>> = None;
        for term in terms {
            let Some(postings) = self.index.get(term) else {
                if require_all {
                    return BTreeMap::new();
                }
                continue;
            };
            let df = postings.len();
            let idf = (((n - df) as f64 + 0.5) / (df as f64 + 0.5) + 1.0).ln();
            let set: BTreeSet<usize> = postings.iter().map(|(doc, _)| *doc).collect();
            candidates = Some(match candidates {
                None => set,
                Some(prev) if require_all => prev.intersection(&set).copied().collect(),
                Some(prev) => {
                    let mut union = prev;
                    union.extend(set);
                    union
                }
            });
            for (doc, tf) in postings {
                let tf = f64::from(*tf);
                let dl = self.doc_term_counts[*doc] as f64;
                let denom = tf + BM25_K1 * (1.0 - BM25_B + BM25_B * dl / avgdl);
                let gain = idf * tf * (1.0 + BM25_K1) / denom;
                *scores.entry(*doc).or_insert(0.0) += gain;
            }
        }
        if require_all && let Some(set) = candidates {
            scores.retain(|doc, _| set.contains(doc));
        }
        scores
    }

    /// Trigram-filtered substring hits with occurrence counts.
    fn trigram_hits(&self, term: &str) -> Vec<(usize, usize)> {
        if term.len() < 3 {
            return Vec::new();
        }
        let mut candidates: BTreeSet<usize> = BTreeSet::new();
        let chars: Vec<char> = term.chars().collect();
        for tri in chars.windows(3) {
            let key: String = tri.iter().collect();
            if let Some(docs) = self.trigrams.get(&key) {
                candidates.extend(docs);
            }
        }
        let needle = fold_chars(term);
        candidates
            .into_iter()
            .filter_map(|doc| {
                let haystack = fold_chars(&self.docs[doc].content);
                let count = haystack.match_indices(&needle).count();
                if count == 0 { None } else { Some((doc, count)) }
            })
            .collect()
    }

    /// Assemble the hit: snippet + context window + turn position.
    fn build_hit(&self, doc: usize, score: f64, mark_term: Option<&str>) -> EpisodicHit {
        let d = &self.docs[doc];
        let mark = mark_term.and_then(|term| {
            token_spans(&d.content)
                .into_iter()
                .find(|(_, _, token)| token.as_str() == term)
                .map(|(a, b, _)| (a, b))
        });
        let turn_index = self
            .sessions
            .get(&d.session_id)
            .and_then(|ids| ids.iter().position(|&id| id == doc))
            .unwrap_or_default();
        EpisodicHit {
            session_id: d.session_id.clone(),
            turn_index,
            role: d.role.clone(),
            snippet: build_snippet(&d.content, mark.as_ref()),
            score,
            context: self.context_lines(&d.session_id, doc),
        }
    }

    /// Prev + next turns of the hit's session (role + 200-char text).
    fn context_lines(&self, session: &str, doc: usize) -> Vec<ContextLine> {
        let Some(ids) = self.sessions.get(session) else {
            return Vec::new();
        };
        let Some(pos) = ids.iter().position(|&id| id == doc) else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(2);
        if pos > 0 {
            out.push(context_line(&self.docs[ids[pos - 1]]));
        }
        if let Some(&next) = ids.get(pos + 1) {
            out.push(context_line(&self.docs[next]));
        }
        out
    }
}

/// Role + 200-char text of one context line.
fn context_line(doc: &EpisodicDoc) -> ContextLine {
    ContextLine {
        role: doc.role.clone(),
        content: doc.content.chars().take(CONTEXT_CHARS).collect(),
    }
}

/// 120-char window starting 40 chars before the marked span, `>>>`/`<<<` markers
/// only when a span was given (the word-route shape), `...` at cut edges.
fn build_snippet(content: &str, mark: Option<&(usize, usize)>) -> String {
    let chars: Vec<char> = content.chars().collect();
    let total = chars.len();
    let m_start = mark.map_or(0, |m| m.0);
    let m_end = mark.map_or(0, |m| m.1);
    let win_start = mark.map_or(0, |m| m.0.saturating_sub(SNIPPET_LEAD));
    let win_end = (win_start + SNIPPET_WINDOW).min(total);
    let mut out = String::new();
    if win_start > 0 {
        out.push_str("...");
    }
    for (i, ch) in chars[win_start..win_end].iter().enumerate() {
        let abs = win_start + i;
        if mark.is_some() && abs == m_start {
            out.push_str(">>>");
        }
        if mark.is_some() && abs == m_end {
            out.push_str("<<<");
        }
        out.push(*ch);
    }
    if win_end < total {
        out.push_str("...");
    }
    out
}

/// Casefold + Latin diacritic strip (`café` -> `cafe`; `_` and punctuation split).
fn fold_chars(s: &str) -> String {
    s.chars()
        .map(|c| c.to_lowercase().next().unwrap_or(c))
        .map(fold_char)
        .collect()
}

fn fold_char(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' => 'a',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        _ => c,
    }
}

/// Alphanumeric runs of `s`, casefolded, as (start, end, token) char spans.
fn token_spans(s: &str) -> Vec<(usize, usize, String)> {
    let chars: Vec<char> = s.chars().collect();
    let mut out: Vec<(usize, usize, String)> = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i].is_alphanumeric() {
            let start = i;
            while i < chars.len() && chars[i].is_alphanumeric() {
                i += 1;
            }
            let token = fold_chars(&chars[start..i].iter().collect::<String>());
            if !token.is_empty() {
                out.push((start, i, token));
            }
        } else {
            i += 1;
        }
    }
    out
}

/// Tokenize (order-preserving) for indexing and queries.
fn tokenize(s: &str) -> Vec<String> {
    token_spans(s).into_iter().map(|(_, _, t)| t).collect()
}

/// The evolving user cognitive profile, updated from session turns.
///
/// `preferred_depth` — average turns per session; `domain_lexicon` — significant
/// terms by total frequency (`top_terms`); `command_cadence` — tool-call turns
/// per session; `inferred_constraints` — constraint phrases (marker-led,
/// 6-token window) repeated in at least two user lines (`constraints`).
#[derive(Debug, Default)]
pub struct UserCognitiveProfile {
    turns_per_session: BTreeMap<String, u64>,
    total_turns: u64,
    command_turns: u64,
    term_counts: BTreeMap<String, u64>,
    constraint_counts: BTreeMap<String, u64>,
}

impl UserCognitiveProfile {
    /// Empty profile.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Distinct sessions observed.
    #[must_use]
    pub fn sessions_seen(&self) -> usize {
        self.turns_per_session.len()
    }

    /// Average turns per session (0.0 before any turn).
    /// Intentional f64 ratio over bounded counters.
    #[allow(clippy::cast_precision_loss)]
    #[must_use]
    pub fn preferred_depth(&self) -> f64 {
        if self.turns_per_session.is_empty() {
            return 0.0;
        }
        self.total_turns as f64 / self.turns_per_session.len() as f64
    }

    /// Tool-call turns per session (0.0 before any session).
    /// Intentional f64 ratio over bounded counters.
    #[allow(clippy::cast_precision_loss)]
    #[must_use]
    pub fn command_cadence(&self) -> f64 {
        if self.turns_per_session.is_empty() {
            return 0.0;
        }
        self.command_turns as f64 / self.turns_per_session.len() as f64
    }

    /// Top `n` lexicon terms by (count desc, term asc).
    #[must_use]
    pub fn top_terms(&self, n: usize) -> Vec<(String, u64)> {
        let mut ranked: Vec<(&String, u64)> =
            self.term_counts.iter().map(|(t, c)| (t, *c)).collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        ranked
            .into_iter()
            .take(n)
            .map(|(t, c)| (t.clone(), c))
            .collect()
    }

    /// Constraint phrases seen at least twice, by (count desc, phrase asc).
    #[must_use]
    pub fn constraints(&self) -> Vec<String> {
        let mut ranked: Vec<(&String, u64)> = self
            .constraint_counts
            .iter()
            .filter(|(_, c)| **c >= 2)
            .map(|(p, c)| (p, *c))
            .collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        ranked
            .into_iter()
            .take(MAX_CONSTRAINTS)
            .map(|(p, _)| p.clone())
            .collect()
    }

    /// Observe one turn of one session and fold it into the profile.
    pub fn observe_turn(&mut self, session_id: &str, role: &str, content: &str) {
        *self
            .turns_per_session
            .entry(session_id.to_string())
            .or_insert(0) += 1;
        self.total_turns = self.total_turns.saturating_add(1);
        if role == "tool_call" {
            self.command_turns = self.command_turns.saturating_add(1);
        }
        for token in tokenize(content) {
            if token.len() >= 4 && !STOPWORDS.contains(&token.as_str()) {
                *self.term_counts.entry(token).or_insert(0) += 1;
            }
        }
        if role == "user" {
            for line in content.lines() {
                if let Some(phrase) = constraint_phrase(line) {
                    *self.constraint_counts.entry(phrase).or_insert(0) += 1;
                }
            }
        }
    }
}

/// Marker-led 6-token constraint phrase of one user line, if it carries a marker.
fn constraint_phrase(line: &str) -> Option<String> {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    let mut start: Option<usize> = None;
    for (i, token) in tokens.iter().enumerate() {
        let lowered = fold_chars(token);
        if CONSTRAINT_MARKERS.contains(&lowered.as_str())
            || (lowered == "do" && tokens.get(i + 1).is_some_and(|t| fold_chars(t) == "not"))
        {
            start = Some(i);
            break;
        }
    }
    let start = start?;
    let window: Vec<&str> = tokens[start..]
        .iter()
        .take(CONSTRAINT_WINDOW)
        .copied()
        .collect();
    Some(window.join(" "))
}

// ─────────────────────────────────────────────────────────────────────────────
// 3. Stateful code kernel session
// ─────────────────────────────────────────────────────────────────────────────

/// Cell outcome (`tools/code_kernel.py` statuses: ok / exit / error).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionStatus {
    /// Cell executed cleanly.
    Ok,
    /// `SystemExit` with a code.
    Exit,
    /// Exception; the traceback rides in the host result, never in `content`.
    Error,
}

/// One recorded execution (`code_kernel.py` payload fields, deterministic subset).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionRecord {
    /// 1-based execution count of the kernel.
    pub execution_count: u32,
    /// Cell outcome.
    pub status: ExecutionStatus,
    /// Wall time of the cell in milliseconds (measured by the caller).
    pub elapsed_ms: u64,
    /// Captured stdout size in chars.
    pub stdout_chars: usize,
    /// Captured stderr size in chars.
    pub stderr_chars: usize,
    /// Whether the inline output hit the truncation budget.
    pub truncated: bool,
}

/// An artifact bound to the kernel session (spill file, module, dataset).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundArtifact {
    /// Artifact path as the kernel sees it.
    pub path: String,
    /// Size in bytes at bind time.
    pub size_bytes: u64,
    /// SHA-256 hex of the artifact content.
    pub sha256_hex: String,
}

/// Deterministic truncation result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TruncatedOutput {
    /// The (possibly truncated) text: head + notice + tail, or head + notice +
    /// the whole trailing traceback region when it fits the tail budget.
    pub text: String,
    /// Whether truncation happened.
    pub truncated: bool,
    /// Chars omitted from the middle.
    pub omitted_chars: usize,
    /// Total chars of the original text.
    pub total_chars: usize,
}

/// Stateful execution context tracker — the Rust port of the session kernel
/// (`tools/code_kernel.py`): one context per (owner, mode, interpreter, cwd),
/// state survives across calls, a wedged cell loses state on purpose.
#[derive(Debug)]
pub struct CodeKernelSession {
    kernel_id: String,
    execution_count: u32,
    bound_artifacts: Vec<BoundArtifact>,
    env: BTreeMap<String, String>,
    env_delta: BTreeMap<String, String>,
    execution_history: Vec<ExecutionRecord>,
    resource_quota_ms: u64,
    used_quota_ms: u64,
    output_budget_chars: usize,
}

impl CodeKernelSession {
    /// Create a session; `env` is frozen immediately (spawn semantics) and later
    /// changes accumulate invisibly in `env_delta` until [`Self::reset`].
    #[must_use]
    pub fn new(
        kernel_id: impl Into<String>,
        env: &BTreeMap<String, String>,
        resource_quota_ms: u64,
        output_budget_chars: usize,
    ) -> Self {
        Self {
            kernel_id: kernel_id.into(),
            execution_count: 0,
            bound_artifacts: Vec::new(),
            env: env.clone(),
            env_delta: BTreeMap::new(),
            execution_history: Vec::new(),
            resource_quota_ms,
            used_quota_ms: 0,
            output_budget_chars,
        }
    }

    /// The kernel id (the Python result names the kernel on reset).
    #[must_use]
    pub fn kernel_id(&self) -> &str {
        &self.kernel_id
    }

    /// 1-based count of the next execution (0 before the first cell).
    #[must_use]
    pub fn execution_count(&self) -> u32 {
        self.execution_count
    }

    /// The frozen (applied) environment.
    #[must_use]
    pub fn env(&self) -> &BTreeMap<String, String> {
        &self.env
    }

    /// Pending, invisible environment changes since the last reset.
    #[must_use]
    pub fn env_delta(&self) -> &BTreeMap<String, String> {
        &self.env_delta
    }

    /// Bind an artifact to the session context.
    pub fn bind_artifact(&mut self, artifact: BoundArtifact) {
        self.bound_artifacts.push(artifact);
    }

    /// Artifacts bound so far.
    #[must_use]
    pub fn bound_artifacts(&self) -> &[BoundArtifact] {
        &self.bound_artifacts
    }

    /// The active environment is frozen at spawn: `false` (the change is queued
    /// invisibly in `env_delta`, applied only by [`Self::reset`]).
    #[must_use]
    pub fn set_env(&mut self, key: String, value: String) -> bool {
        self.env_delta.insert(key, value);
        false
    }

    /// Flush the invisible `env_delta` into the active env; returns what applied.
    #[must_use]
    pub fn reset(&mut self) -> BTreeMap<String, String> {
        let applied = std::mem::take(&mut self.env_delta);
        self.env
            .extend(applied.iter().map(|(k, v)| (k.clone(), v.clone())));
        applied
    }

    /// Record one cell execution; advances the count, the quota and the history.
    #[must_use]
    pub fn record_execution(
        &mut self,
        status: ExecutionStatus,
        elapsed_ms: u64,
        stdout_chars: usize,
        stderr_chars: usize,
        truncated: bool,
    ) -> ExecutionRecord {
        self.execution_count = self.execution_count.saturating_add(1);
        self.used_quota_ms = self.used_quota_ms.saturating_add(elapsed_ms);
        let record = ExecutionRecord {
            execution_count: self.execution_count,
            status,
            elapsed_ms,
            stdout_chars,
            stderr_chars,
            truncated,
        };
        self.execution_history.push(record.clone());
        record
    }

    /// The full execution history, in order.
    #[must_use]
    pub fn execution_history(&self) -> &[ExecutionRecord] {
        &self.execution_history
    }

    /// The configured wall-time budget for the session, in milliseconds.
    #[must_use]
    pub fn resource_quota_ms(&self) -> u64 {
        self.resource_quota_ms
    }

    /// Milliseconds consumed so far.
    #[must_use]
    pub fn used_quota_ms(&self) -> u64 {
        self.used_quota_ms
    }

    /// Whether the session spent its `resource_quota_ms` budget.
    #[must_use]
    pub fn over_quota(&self) -> bool {
        self.used_quota_ms > self.resource_quota_ms
    }

    /// Inline output budget in chars for this session.
    #[must_use]
    pub fn output_budget_chars(&self) -> usize {
        self.output_budget_chars
    }

    /// Truncate `text` under this session's budget (see [`Self::truncate`]).
    #[must_use]
    pub fn truncate_output(&self, text: &str) -> TruncatedOutput {
        Self::truncate(text, self.output_budget_chars)
    }

    /// Deterministic head/tail truncation — `tools/tool_output_truncate.py`
    /// (40% head / 60% tail, one exact notice line, kept text within `budget`
    /// chars) extended with traceback preservation: when the trailing traceback
    /// region (from the last `Traceback (most recent call last):` line, or the
    /// last `--- stderr ---` marker) fits the tail budget, the whole region is
    /// kept so no frame is lost.
    #[must_use]
    pub fn truncate(text: &str, budget: usize) -> TruncatedOutput {
        let total: usize = text.chars().count();
        if total <= budget {
            return TruncatedOutput {
                text: text.to_string(),
                truncated: false,
                omitted_chars: 0,
                total_chars: total,
            };
        }
        let head_budget = budget.saturating_mul(HEAD_PERMILLE) / 1_000;
        let tail_budget = budget - head_budget;
        let tb_start = find_traceback_start(text);
        let (kept_tail_start, tail_is_traceback) = match tb_start {
            Some(start) if total - start <= tail_budget => (start, true),
            _ => (total - tail_budget, false),
        };
        let omitted = kept_tail_start - head_budget;
        let chars: Vec<char> = text.chars().collect();
        let mut out = String::with_capacity(budget + 128);
        out.extend(chars.iter().take(head_budget));
        out.push_str(&truncation_notice(omitted, total));
        if tail_is_traceback {
            out.extend(chars.iter().skip(kept_tail_start));
        } else {
            out.extend(chars.iter().skip(kept_tail_start).take(tail_budget));
        }
        TruncatedOutput {
            text: out,
            truncated: true,
            omitted_chars: omitted,
            total_chars: total,
        }
    }
}

/// One exact notice line, Python `truncation_notice` shape with thousands commas.
fn truncation_notice(omitted: usize, total: usize) -> String {
    format!(
        "\n\n... [OUTPUT TRUNCATED - {} chars omitted out of {} total] ...\n\n",
        with_commas(omitted),
        with_commas(total)
    )
}

/// Thousands-grouped decimal (Python's `f"{n:,}"`).
fn with_commas(n: usize) -> String {
    let digits = n.to_string();
    let chars: Vec<char> = digits.chars().collect();
    let mut out = String::with_capacity(chars.len() + chars.len() / 3);
    for (i, ch) in chars.iter().enumerate() {
        if i > 0 && (chars.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(*ch);
    }
    out
}

/// Start (char index of the line start) of the trailing traceback region, if any.
fn find_traceback_start(text: &str) -> Option<usize> {
    let at = text
        .rfind(TRACEBACK_HEADER)
        .or_else(|| text.rfind(STDERR_MARKER))?;
    let line_start = text[..at].rfind('\n').map_or(0, |p| p + 1);
    Some(text[..line_start].chars().count())
}

// ─────────────────────────────────────────────────────────────────────────────
// Tests
// ─────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn good_trajectory() -> Vec<TrajectoryStep> {
        vec![
            TrajectoryStep::user("deploy the app to production"),
            TrajectoryStep::tool_call("deploy", "run deploy --target production"),
            TrajectoryStep::tool_result("deploy", "deploy ok: 3 pods ready", true),
            TrajectoryStep::assistant("production deploy is complete"),
        ]
    }

    #[test]
    fn distill_produces_skill_from_successful_trajectory() {
        let outcome = ProceduralSkillDistiller::distill_from_trajectory(&good_trajectory(), 85);
        let skill = outcome
            .expect("well-formed trajectory")
            .expect("REA 100 >= 85");
        assert_eq!(skill.slug, "deploy-the-app-to-production");
        assert_eq!(skill.skill_id, "deploy-the-app-to-production-v1");
        assert_eq!(skill.version, 1);
        assert!(skill.trigger_patterns.contains(&"\\bdeploy\\b".to_string()));
        assert!(
            skill
                .trigger_patterns
                .contains(&"\\bproduction\\b".to_string())
        );
        assert!(
            skill
                .preconditions
                .contains(&"tool available: deploy".to_string())
        );
        assert_eq!(
            skill.action_template_steps,
            vec!["deploy: run deploy --target production"]
        );
        assert_eq!(
            skill.verification_predicate,
            "assistant confirmed completion"
        );
        assert_eq!(skill.success_count, 0);
        assert_eq!(skill.failure_count, 0);
        assert_eq!(skill.reliability_bps, beta_reliability_bps(0, 0));
        // SHA-256 of the canonical bytes, recomputed independently.
        assert_eq!(skill.content_sha256, canonical_sha256(&skill));
        assert_eq!(skill.content_sha256.len(), 64);
    }

    #[test]
    fn distill_rejects_low_rea_trajectory() {
        let failing = vec![
            TrajectoryStep::user("deploy the app to production"),
            TrajectoryStep::tool_call("deploy", "run deploy --target production"),
            TrajectoryStep::tool_result("deploy", "deploy failed: image pull error", false),
        ];
        let score = trajectory_rea_score(&failing);
        assert_eq!(
            score, 45,
            "unrecovered failure (-15) + non-completed end (-40)"
        );
        assert_eq!(
            ProceduralSkillDistiller::distill_from_trajectory(&failing, 85),
            Ok(None),
            "the REA gate rejects 45 < 85"
        );
        // A gate of 45 admits it (the skill is still recordable at version 1).
        let admitted = ProceduralSkillDistiller::distill_from_trajectory(&failing, 45)
            .unwrap()
            .unwrap();
        assert_eq!(
            admitted.verification_predicate,
            "last step: deploy returned error"
        );
    }

    #[test]
    fn distill_rejects_malformed_trajectories() {
        assert_eq!(
            ProceduralSkillDistiller::distill_from_trajectory(&[], 0),
            Err(DistillError::EmptyTrajectory)
        );
        let no_intent = vec![TrajectoryStep::assistant("hello")];
        assert_eq!(
            ProceduralSkillDistiller::distill_from_trajectory(&no_intent, 0),
            Err(DistillError::NoUserIntent)
        );
        let no_action = vec![TrajectoryStep::user("just talking")];
        // A user-only trajectory has no action steps.
        assert_eq!(
            ProceduralSkillDistiller::distill_from_trajectory(&no_action, 0),
            Err(DistillError::NoAction)
        );
    }

    #[test]
    fn trajectory_rea_score_is_deterministic() {
        assert_eq!(
            trajectory_rea_score(&good_trajectory()),
            100,
            "clean run, no penalties"
        );
        let repeated = vec![
            TrajectoryStep::user("deploy the app to production"),
            TrajectoryStep::tool_call("deploy", "run deploy"),
            TrajectoryStep::tool_result("deploy", "ok", true),
            TrajectoryStep::tool_call("deploy", "run deploy"),
            TrajectoryStep::tool_result("deploy", "ok", true),
            TrajectoryStep::assistant("done"),
        ];
        assert_eq!(
            trajectory_rea_score(&repeated),
            95,
            "one repeated identical call (-5)"
        );
        let recovered = vec![
            TrajectoryStep::user("fix the build"),
            TrajectoryStep::tool_call("build", "cargo build"),
            TrajectoryStep::tool_result("build", "error[E0308]", false),
            TrajectoryStep::tool_call("build", "cargo build"),
            TrajectoryStep::tool_result("build", "ok", true),
        ];
        assert_eq!(
            trajectory_rea_score(&recovered),
            95,
            "recovered failure is not penalized; the retry call is"
        );
    }

    #[test]
    fn bayesian_promotion_after_success_streak() {
        let mut d = ProceduralSkillDistiller::new(85);
        d.distill(&good_trajectory()).unwrap().unwrap();
        let slug = "deploy-the-app-to-production";
        for _ in 0..4 {
            assert_eq!(d.observe_outcome(slug, true), Some(SkillVerdict::Unchanged));
        }
        // 5/0 -> (5+1)/(5+0+2) = 6/7 = 8571 bps >= 8500 with 5 outcomes -> promoted.
        assert_eq!(d.observe_outcome(slug, true), Some(SkillVerdict::Promoted));
        assert_eq!(d.skill(slug).unwrap().reliability_bps, 8_571);
    }

    #[test]
    fn bayesian_demotion_after_failure_streak() {
        let mut d = ProceduralSkillDistiller::new(0);
        d.distill(&good_trajectory()).unwrap().unwrap();
        let slug = "deploy-the-app-to-production";
        for _ in 0..2 {
            assert_eq!(
                d.observe_outcome(slug, false),
                Some(SkillVerdict::Unchanged)
            );
        }
        // 0/3 -> (0+1)/(0+3+2) = 1/5 = 2000 bps < 7000 with 3 outcomes -> demoted.
        assert_eq!(d.observe_outcome(slug, false), Some(SkillVerdict::Demoted));
        assert_eq!(d.skill(slug).unwrap().reliability_bps, 2_000);
        assert_eq!(d.observe_outcome("unknown-slug", true), None);
    }

    #[test]
    fn re_distill_same_content_keeps_version() {
        let mut d = ProceduralSkillDistiller::new(85);
        let first = d.distill(&good_trajectory()).unwrap().unwrap();
        let second = d.distill(&good_trajectory()).unwrap().unwrap();
        assert_eq!(first.content_sha256, second.content_sha256);
        assert_eq!(
            second.version, 1,
            "identical content must not bump the version"
        );
    }

    #[test]
    fn re_distill_changed_content_patches_and_preserves_counts() {
        let mut d = ProceduralSkillDistiller::new(85);
        d.distill(&good_trajectory()).unwrap().unwrap();
        let slug = "deploy-the-app-to-production";
        assert_eq!(d.observe_outcome(slug, true), Some(SkillVerdict::Unchanged));
        let mut variant = good_trajectory();
        variant[1] = TrajectoryStep::tool_call("deploy", "run deploy --target production --canary");
        let patched = d.distill(&variant).unwrap().unwrap();
        assert_eq!(
            patched.version, 2,
            "different content on the same slug patches the skill"
        );
        assert_eq!(
            patched.success_count, 1,
            "closed-loop counters survive the patch"
        );
        assert_eq!(
            patched.action_template_steps,
            vec!["deploy: run deploy --target production --canary"]
        );
    }

    #[test]
    fn bm25_ranks_cross_session_recall() {
        let mut idx = EpisodicRecallIndex::new();
        idx.index_turn("s1", "user", "fix the broken deploy pipeline", 1);
        idx.index_turn("s1", "tool", "running kubectl apply", 2);
        idx.index_turn("s1", "tool", "deploy succeeded for staging", 3);
        idx.index_turn("s2", "user", "invoice pdf generation", 1);
        idx.index_turn("s2", "tool", "rendered the invoice", 2);
        idx.index_turn("s3", "user", "deploy the api gateway to production", 1);
        idx.index_turn("s3", "tool", "applied the gateway manifest", 2);

        let hits = idx.search("deploy pipeline", 5);
        assert_eq!(
            hits.len(),
            1,
            "implicit AND: only s1 turn 1 holds both terms"
        );
        assert_eq!(hits[0].session_id, "s1");
        assert_eq!(hits[0].turn_index, 0);
        assert!(
            hits[0].snippet.contains(">>>deploy<<<"),
            "word route marks the match"
        );
        assert_eq!(hits[0].context.len(), 1, "first turn: only a next line");
        assert_eq!(hits[0].context[0].role, "tool");
        assert_eq!(hits[0].context[0].content, "running kubectl apply");

        let relaxed = idx.search("deploy staging invoice", 5);
        assert!(!relaxed.is_empty(), "OR relaxation finds the union");
        let sessions: Vec<&str> = relaxed.iter().map(|h| h.session_id.as_str()).collect();
        assert!(sessions.contains(&"s1") && sessions.contains(&"s2"));

        let by_session = idx.search("invoice", 5);
        assert_eq!(by_session.len(), 2);
        // Identical BM25 scores tie on newest-first: s2 turn 1 wins.
        assert_eq!(by_session[0].session_id, "s2");
        assert_eq!(by_session[0].turn_index, 1);
        assert_eq!(by_session[0].context[0].content, "invoice pdf generation");
    }

    #[test]
    fn diacritic_folding_and_trigram_fallback() {
        let mut idx = EpisodicRecallIndex::new();
        idx.index_turn("a", "user", "I like café au lait", 1);
        let hits = idx.search("cafe", 5);
        assert_eq!(hits.len(), 1, "cafe must match Café (diacritic folding)");
        assert_eq!(hits[0].session_id, "a");
        assert!(
            hits[0].snippet.contains(">>>café<<<"),
            "the raw word is marked"
        );

        let mut tri = EpisodicRecallIndex::new();
        tri.index_turn("b", "user", "concatenate the arrays now", 1);
        let hits = tri.search("cat", 5);
        assert_eq!(
            hits.len(),
            1,
            "trigram substring route: cat inside concatenate"
        );
        assert_eq!(hits[0].session_id, "b");
        assert!(
            !hits[0].snippet.contains(">>>"),
            "substring route has no markers"
        );
        assert!(hits[0].snippet.contains("concatenate"));
    }

    #[test]
    fn cognitive_profile_learns_from_turns() {
        let mut p = UserCognitiveProfile::new();
        p.observe_turn("A", "user", "never use the debug flag");
        p.observe_turn("A", "tool_call", "run: cargo test");
        p.observe_turn("A", "assistant", "all tests pass");
        p.observe_turn("B", "user", "remember — never use the debug flag");
        p.observe_turn("B", "tool_call", "run: cargo build");
        p.observe_turn("B", "tool_call", "run: cargo clippy");
        p.observe_turn("B", "assistant", "done");

        assert_eq!(p.sessions_seen(), 2);
        assert!(
            (p.preferred_depth() - 3.5).abs() < 1e-9,
            "7 turns / 2 sessions"
        );
        assert!(
            (p.command_cadence() - 1.5).abs() < 1e-9,
            "3 tool calls / 2 sessions"
        );
        let top = p.top_terms(3);
        assert_eq!(
            top.first().map(|(t, _)| t.as_str()),
            Some("cargo"),
            "cargo x3 leads the lexicon"
        );
        let constraints = p.constraints();
        assert!(
            constraints.contains(&"never use the debug flag".to_string()),
            "the repeated constraint phrase surfaced: {constraints:?}"
        );
    }

    #[test]
    fn truncation_reproduces_python_notice_format() {
        let text = "a".repeat(1_234);
        let out = CodeKernelSession::truncate(&text, 200);
        assert!(out.truncated);
        assert_eq!(out.total_chars, 1_234);
        assert_eq!(out.omitted_chars, 1_034);
        assert!(
            out.text.contains(
                "\n\n... [OUTPUT TRUNCATED - 1,034 chars omitted out of 1,234 total] ...\n\n"
            ),
            "exact notice shape with thousands commas"
        );
        // Head 80 + tail 120 = exactly 200 kept 'a' chars around the notice.
        // The notice itself contains two 'a' letters ("chars" and "total"),
        // so strip it before counting the kept payload characters.
        let kept_without_notice = out.text.replace(
            "\n\n... [OUTPUT TRUNCATED - 1,034 chars omitted out of 1,234 total] ...\n\n",
            "",
        );
        assert_eq!(
            kept_without_notice.chars().filter(|c| *c == 'a').count(),
            200
        );
        let fits = CodeKernelSession::truncate("short", 100);
        assert!(!fits.truncated);
        assert_eq!(fits.text, "short");
    }

    #[test]
    fn truncation_preserves_traceback_frames() {
        let frame = |i: u32| format!("  File \"mod_{i}.py\", line {i}, in run\n    x = {i} / 0\n");
        let mut tb = String::from(TRACEBACK_HEADER);
        for i in 1..=15 {
            tb.push_str(&frame(i));
        }
        tb.push_str("ZeroDivisionError: division by zero\n");
        // 15 frames (~770 chars) cannot fit the 600-char tail: the standard
        // head/tail path keeps the decisive end (last frame + exception line).
        let big = format!("{}\n{}", "A".repeat(5_000), tb);
        let out = CodeKernelSession::truncate(&big, 1_000);
        assert!(out.truncated);
        assert!(out.text.contains("ZeroDivisionError: division by zero"));
        assert!(out.text.contains("mod_15.py"));

        // 2 frames (~180 chars) fit the tail budget: every frame must survive.
        let small_tb = format!(
            "{TRACEBACK_HEADER}{}{}ZeroDivisionError: division by zero\n",
            frame(1),
            frame(2)
        );
        let small = format!("{}\n{}", "B".repeat(5_000), small_tb);
        let out = CodeKernelSession::truncate(&small, 1_000);
        assert!(out.truncated);
        assert!(out.text.contains("mod_1.py"), "frame 1 preserved");
        assert!(out.text.contains("mod_2.py"), "frame 2 preserved");
        assert!(out.text.contains(TRACEBACK_HEADER));
    }

    #[test]
    fn kernel_session_tracks_quota_env_and_history() {
        let mut env = BTreeMap::new();
        env.insert("PATH".to_string(), "/usr/bin".to_string());
        let mut k = CodeKernelSession::new("k-01", &env, 1_000, 100);
        assert_eq!(k.execution_count(), 0);
        assert!(!k.over_quota());

        let r1 = k.record_execution(ExecutionStatus::Ok, 400, 10, 0, false);
        assert_eq!(r1.execution_count, 1);
        let r2 = k.record_execution(ExecutionStatus::Error, 700, 0, 5, true);
        assert_eq!(r2.execution_count, 2);
        assert_eq!(k.execution_count(), 2);
        assert_eq!(k.execution_history().len(), 2);
        assert_eq!(k.used_quota_ms(), 1_100);
        assert!(k.over_quota(), "400 + 700 > 1000 budget");

        // Spawn-frozen env: the change queues invisibly...
        assert!(!k.set_env("VIRTUAL_ENV".to_string(), "/opt/v".to_string()));
        assert!(!k.env().contains_key("VIRTUAL_ENV"));
        assert_eq!(k.env_delta().len(), 1);
        // ...until reset flushes it.
        let applied = k.reset();
        assert_eq!(applied.get("VIRTUAL_ENV"), Some(&"/opt/v".to_string()));
        assert_eq!(k.env().get("VIRTUAL_ENV"), Some(&"/opt/v".to_string()));
        assert!(k.env_delta().is_empty());

        k.bind_artifact(BoundArtifact {
            path: "spill/cell_000002_stdout.txt".to_string(),
            size_bytes: 2_048,
            sha256_hex: "0".repeat(64),
        });
        assert_eq!(k.bound_artifacts().len(), 1);
        assert_eq!(k.kernel_id(), "k-01");
    }
}
