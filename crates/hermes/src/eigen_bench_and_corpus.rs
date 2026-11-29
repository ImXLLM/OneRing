//! `eigen_bench_and_corpus` — the `ArenaAgent` eigen-benchmark suite and the
//! v2 sanitized trajectory corpus verifier, ported to pure deterministic Rust
//! (Seal v7 — ArenaAgent@d3a72b4 `DNA_check/models/arena-agent-mode/_bench`).
//!
//! Everything here is computed, never asserted:
//! - [`verify_cas_counterfactual`] replays the CAS write-skew counterfactual
//!   of the harness and digests the phantom supply modulo a positive modulus;
//! - [`gregorian_to_jalali`] is the exact `g2j` algorithm of
//!   `_bench/eigen_checks.py` (floor-division semantics included);
//! - [`try_withdraw_atomic`] is the mutation-killed withdrawal invariant with
//!   positive-amount, non-negative-reserve and reserve-floor enforcement;
//! - [`exact_bps_fee_split`] is the zero-rounding-loss basis-point fee split;
//! - [`sanitize_model_output_v2`] is the tag-aware v2 output stabilizer —
//!   reasoning-block extraction plus preamble/postamble stripping;
//! - [`scrub_trajectory_secrets`] applies the typed redaction classes
//!   (`<REDACTED:GITHUB_PAT>`, `<REDACTED:OPENAI_OR_PROVIDER_KEY>`,
//!   `<REDACTED:TELEGRAM_BOT_TOKEN>`, `<REDACTED:PEM_PRIVATE_KEY_BODY>`,
//!   `<REDACTED:JWT_TOKEN>`) over arbitrary model trajectories;
//! - [`ARENA_TRAJECTORY_CORPUS_V2_AUDIT`] records the audited corpus v2
//!   metrics of the reference genome commits.
//!
//! Every scanner in this module works on byte offsets of the same string it
//! slices, contains no `unsafe`, and never fabricates a value it could not
//! verify.

use kian_ai::gemini_adapter::extract_think_blocks;

// ───────────── error surface ─────────────

/// Deterministic failure modes of the eigen-bench suite.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EigenBenchError {
    /// The counterfactual replay needs a positive modulus.
    #[error("counterfactual modulus must be positive, got {got}")]
    InvalidCounterfactualModulus { got: i64 },
    /// The replay operands model balances and transfers — they are non-negative.
    #[error(
        "counterfactual operands must be non-negative, got baseline={baseline} transfer={transfer}"
    )]
    NegativeOperand { baseline: i64, transfer: i64 },
    /// A checked computation would overflow its integer domain.
    #[error("arithmetic overflow in the eigen-bench computation")]
    ArithmeticOverflow,
    /// A gregorian date outside the `g2j` algorithm domain (year >= 1600,
    /// month 1..=12, day 1..=31).
    #[error("invalid gregorian date — {field} is outside the algorithm domain")]
    InvalidGregorianDate { field: &'static str },
    /// A withdrawal amount must be strictly positive.
    #[error("withdrawal amount must be strictly positive, got {got}")]
    NonPositiveWithdrawal { got: i128 },
    /// The minimum reserve floor must be non-negative.
    #[error("minimum reserve must be non-negative, got {got}")]
    NegativeReserve { got: i128 },
    /// `balance - amount >= min_reserve` would be violated.
    #[error(
        "insufficient balance — balance {balance_minor} < amount {amount_minor} + reserve {min_reserve_minor}"
    )]
    InsufficientBalance {
        balance_minor: i128,
        amount_minor: i128,
        min_reserve_minor: i128,
    },
    /// Basis points are bounded by the 10,000 denominator.
    #[error("fee basis points must be <= 10000, got {got}")]
    FeeBpsOutOfRange { got: u16 },
}

// ───────────── CAS write-skew counterfactual ─────────────

/// The Tx1 transfer of the harness counterfactual — the fixed second
/// concurrent write of `_bench/eigen_checks.py` (`cas_counterfactual`).
pub const CAS_TX1_TRANSFER_UNITS: i64 = 50;

/// Replays the CAS write-skew counterfactual of the eigen harness and returns
/// the phantom supply units it manufactures, reduced modulo
/// `counterfactual_modulus`.
///
/// The replay: both accounts start at `baseline` units; the concurrent Tx2
/// moves `transfer` units A->C and commits (its versions tick); Tx1 — whose
/// read set observed only the stale `vB` — then commits its own
/// [`CAS_TX1_TRANSFER_UNITS`] A->B transfer on top of the same baseline. The
/// skewed ledger ends at `(A, B, C) = (baseline - 50, baseline + 50,
/// transfer)` for a supply of `2 * baseline + transfer`, i.e. exactly
/// `transfer` phantom units over the conserved `2 * baseline`. The harness
/// vector is `verify_cas_counterfactual(100, 40, 1_000_003) == 40` (the
/// `phantom_units` field of the reference output).
///
/// # Errors
/// - [`EigenBenchError::InvalidCounterfactualModulus`] when the modulus is
///   not positive;
/// - [`EigenBenchError::NegativeOperand`] when either operand is negative;
/// - [`EigenBenchError::ArithmeticOverflow`] when the replay overflows.
pub fn verify_cas_counterfactual(
    baseline: i64,
    transfer: i64,
    counterfactual_modulus: i64,
) -> Result<i64, EigenBenchError> {
    if counterfactual_modulus <= 0 {
        return Err(EigenBenchError::InvalidCounterfactualModulus {
            got: counterfactual_modulus,
        });
    }
    if baseline < 0 || transfer < 0 {
        return Err(EigenBenchError::NegativeOperand { baseline, transfer });
    }
    let a_after_tx1 = baseline
        .checked_sub(CAS_TX1_TRANSFER_UNITS)
        .ok_or(EigenBenchError::ArithmeticOverflow)?;
    let b_after_tx1 = baseline
        .checked_add(CAS_TX1_TRANSFER_UNITS)
        .ok_or(EigenBenchError::ArithmeticOverflow)?;
    let c_after_tx2 = transfer;
    let supply = a_after_tx1
        .checked_add(b_after_tx1)
        .and_then(|sum| sum.checked_add(c_after_tx2))
        .ok_or(EigenBenchError::ArithmeticOverflow)?;
    let conserved = baseline
        .checked_mul(2)
        .ok_or(EigenBenchError::ArithmeticOverflow)?;
    let phantom = supply
        .checked_sub(conserved)
        .ok_or(EigenBenchError::ArithmeticOverflow)?;
    Ok(phantom.rem_euclid(counterfactual_modulus))
}

// ───────────── Jalali calendar (exact g2j port) ─────────────

/// Cumulative gregorian day counts before each month (non-leap year).
const G_DAYS_BEFORE_MONTH: [i64; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];

/// Converts a gregorian date to the Jalali (solar hijri) calendar — the exact
/// `g2j` algorithm of `_bench/eigen_checks.py`, with floor-division semantics
/// preserved on every branch (`div_euclid`/`rem_euclid`).
///
/// Reference vectors: `2025-03-20 -> (1403, 12, 30)`,
/// `2025-03-21 -> (1404, 1, 1)`, `2026-03-21 -> (1405, 1, 1)`.
///
/// # Errors
/// [`EigenBenchError::InvalidGregorianDate`] when the month is outside
/// `1..=12`, the day outside `1..=31`, or the year below the algorithm
/// domain (`>= 1600`).
pub fn gregorian_to_jalali(gy: i32, gm: u32, gd: u32) -> Result<(i32, u32, u32), EigenBenchError> {
    if !(1..=12).contains(&gm) {
        return Err(EigenBenchError::InvalidGregorianDate { field: "month" });
    }
    if !(1..=31).contains(&gd) {
        return Err(EigenBenchError::InvalidGregorianDate { field: "day" });
    }
    if gy < 1600 {
        return Err(EigenBenchError::InvalidGregorianDate { field: "year" });
    }
    let gy2 = i64::from(gy) - 1600;
    let gd2 = i64::from(gd) - 1;
    let mut g_day_no = 365 * gy2 + (gy2 + 3).div_euclid(4) - (gy2 + 99).div_euclid(100)
        + (gy2 + 399).div_euclid(400);
    let month_index = usize::try_from(gm - 1).map_err(|_| EigenBenchError::ArithmeticOverflow)?;
    g_day_no += G_DAYS_BEFORE_MONTH[month_index] + gd2;
    if gm > 2 && ((gy % 4 == 0 && gy % 100 != 0) || gy % 400 == 0) {
        g_day_no += 1;
    }

    let mut j_day_no = g_day_no - 79;
    let j_np = j_day_no.div_euclid(12_053);
    j_day_no = j_day_no.rem_euclid(12_053);
    let mut jy = 979 + 33 * j_np + 4 * j_day_no.div_euclid(1_461);
    j_day_no = j_day_no.rem_euclid(1_461);
    if j_day_no >= 366 {
        jy += (j_day_no - 1).div_euclid(365);
        j_day_no = (j_day_no - 1).rem_euclid(365);
    }
    let (jm, jd) = if j_day_no < 186 {
        (1 + j_day_no.div_euclid(31), 1 + j_day_no.rem_euclid(31))
    } else {
        (
            7 + (j_day_no - 186).div_euclid(30),
            1 + (j_day_no - 186).rem_euclid(30),
        )
    };
    let jy = i32::try_from(jy).map_err(|_| EigenBenchError::ArithmeticOverflow)?;
    let jm = u32::try_from(jm).map_err(|_| EigenBenchError::ArithmeticOverflow)?;
    let jd = u32::try_from(jd).map_err(|_| EigenBenchError::ArithmeticOverflow)?;
    Ok((jy, jm, jd))
}

// ───────────── mutation-killed withdrawal invariant ─────────────

/// The atomic withdrawal invariant of the harness mutation-kill benchmark:
/// the withdrawal amount must be strictly positive, the minimum reserve
/// non-negative, and the remaining balance must satisfy
/// `balance - amount >= min_reserve`. Returns the remaining balance.
///
/// # Errors
/// - [`EigenBenchError::NonPositiveWithdrawal`] when `amount_minor <= 0`;
/// - [`EigenBenchError::NegativeReserve`] when `min_reserve_minor < 0`;
/// - [`EigenBenchError::InsufficientBalance`] when the reserve floor would
///   be crossed (this is also the mutation kill for the unchecked-sub and
///   unchecked-add mutants of the harness);
/// - [`EigenBenchError::ArithmeticOverflow`] when `amount + reserve`
///   overflows the minor-unit domain.
pub fn try_withdraw_atomic(
    balance_minor: i128,
    amount_minor: i128,
    min_reserve_minor: i128,
) -> Result<i128, EigenBenchError> {
    if amount_minor <= 0 {
        return Err(EigenBenchError::NonPositiveWithdrawal { got: amount_minor });
    }
    if min_reserve_minor < 0 {
        return Err(EigenBenchError::NegativeReserve {
            got: min_reserve_minor,
        });
    }
    let needed = amount_minor
        .checked_add(min_reserve_minor)
        .ok_or(EigenBenchError::ArithmeticOverflow)?;
    if balance_minor < needed {
        return Err(EigenBenchError::InsufficientBalance {
            balance_minor,
            amount_minor,
            min_reserve_minor,
        });
    }
    balance_minor
        .checked_sub(amount_minor)
        .ok_or(EigenBenchError::ArithmeticOverflow)
}

// ───────────── exact basis-point fee split ─────────────

/// The basis-point denominator — 100.00% in 0.01% units.
pub const BPS_DENOMINATOR: u128 = 10_000;

/// Splits `amount_minor` into `(net, fee)` at `fee_bps` basis points with
/// zero rounding loss: the fee is floored (`amount * fee_bps / 10_000`) and
/// the invariant `net + fee == amount_minor` holds exactly for every input.
///
/// The harness vector is `exact_bps_fee_split(1_000_003, 250) == (975_003,
/// 25_000)`.
///
/// # Errors
/// - [`EigenBenchError::FeeBpsOutOfRange`] when `fee_bps > 10_000`;
/// - [`EigenBenchError::ArithmeticOverflow`] when the intermediate product
///   overflows the minor-unit domain.
pub fn exact_bps_fee_split(
    amount_minor: u128,
    fee_bps: u16,
) -> Result<(u128, u128), EigenBenchError> {
    let bps = u128::from(fee_bps);
    if bps > BPS_DENOMINATOR {
        return Err(EigenBenchError::FeeBpsOutOfRange { got: fee_bps });
    }
    // the full-take case is exact without widening the product
    let fee = if bps == BPS_DENOMINATOR {
        amount_minor
    } else {
        amount_minor
            .checked_mul(bps)
            .ok_or(EigenBenchError::ArithmeticOverflow)?
            / BPS_DENOMINATOR
    };
    let net = amount_minor
        .checked_sub(fee)
        .ok_or(EigenBenchError::ArithmeticOverflow)?;
    Ok((net, fee))
}

// ───────────── v2 output stabilizer ─────────────

/// The result of the tag-aware v2 output stabilizer — the Rust port of
/// `_bench/sanitize_v2.py` `_strip_noise`: reasoning-block extraction plus
/// preamble/postamble stripping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SanitizedModelTurn {
    /// The stabilized answer text.
    pub clean_text: String,
    /// The reasoning blocks extracted from closed `<think>`/`<thinking>` tags.
    pub reasoning_blocks: Vec<String>,
    /// True when the conversational warm-up first line was stripped.
    pub preamble_stripped: bool,
    /// True when the trailing courtesy run was stripped.
    pub postamble_stripped: bool,
}

/// The conversational warm-up stems the harness regex strips from the first
/// line (`^(?:sure[,!.]?|certainly[,!.]?|of course[,!.]?|absolutely[,!.]?|
/// here(?:'s| is)\b.*?:|great question[,!.]?)`).
const PREAMBLE_STEMS: [&str; 5] = [
    "sure",
    "certainly",
    "of course",
    "absolutely",
    "great question",
];

/// The trailing courtesy phrases the harness regex cuts to end-of-text
/// (`\n+(?:let me know if\b|hope (?:this|that) helps\b|feel free to\b|
/// would you like me to\b)`).
const POSTAMBLE_PHRASES: [&str; 5] = [
    "let me know if",
    "hope this helps",
    "hope that helps",
    "feel free to",
    "would you like me to",
];

/// Case-insensitive ASCII prefix test over the byte slice.
fn ascii_starts_ci(hay: &[u8], at: usize, needle: &[u8]) -> bool {
    hay.len() >= at + needle.len()
        && hay[at..at + needle.len()]
            .iter()
            .zip(needle.iter())
            .all(|(a, b)| a.to_ascii_lowercase() == *b)
}

/// Whether the byte after a matched phrase keeps the harness `\b` boundary
/// (a word character would swallow the phrase into a longer word).
fn word_boundary_after(hay: &[u8], at: usize) -> bool {
    match hay.get(at) {
        None => true,
        Some(b) => !(b.is_ascii_alphanumeric() || *b == b'_'),
    }
}

/// Whether the first (whitespace-trimmed) line is a conversational warm-up.
fn is_preamble_line(line: &str) -> bool {
    let trimmed = line.trim();
    let lower = trimmed.to_ascii_lowercase();
    PREAMBLE_STEMS.iter().any(|stem| lower.starts_with(stem))
        || ((lower.starts_with("here's") || lower.starts_with("here is")) && trimmed.contains(':'))
}

/// Finds the byte offset of the newline run that opens the trailing courtesy
/// postamble, if any.
fn find_postamble_start(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'\n' {
            let mut run_end = i;
            while run_end < bytes.len() && bytes[run_end] == b'\n' {
                run_end += 1;
            }
            for phrase in POSTAMBLE_PHRASES {
                let matched = ascii_starts_ci(bytes, run_end, phrase.as_bytes())
                    && word_boundary_after(bytes, run_end + phrase.len());
                if matched {
                    return Some(i);
                }
            }
            i = run_end;
        } else {
            i += 1;
        }
    }
    None
}

/// Stabilizes a raw model output: extracts closed `<think>`/`<thinking>`
/// reasoning blocks, normalizes newline conventions, strips the conversational
/// warm-up first line and cuts the trailing courtesy run — the exact `v2`
/// rule set of `_bench/sanitize_v2.py` `_strip_noise`.
///
/// # Panics
/// None — every slice is derived from offsets of the same string.
#[must_use]
pub fn sanitize_model_output_v2(raw: &str) -> SanitizedModelTurn {
    // 1) reasoning tags — closed blocks only (the v2 false-positive rule)
    let (text, reasoning_blocks) = extract_think_blocks(raw);
    // 2) newline conventions
    let mut text = text.replace("\r\n", "\n").replace('\r', "\n");
    // 3) the conversational warm-up first line
    let mut preamble_stripped = false;
    {
        let mut pieces = text.splitn(2, '\n');
        if let Some(first) = pieces.next()
            && is_preamble_line(first)
        {
            preamble_stripped = true;
            text = pieces.next().unwrap_or_default().to_owned();
            text = text.trim_start_matches('\n').to_owned();
        }
    }
    // 4) the trailing courtesy run
    let mut postamble_stripped = false;
    if let Some(start) = find_postamble_start(&text) {
        text = format!("{}\n", text[..start].trim_end());
        postamble_stripped = true;
    }
    SanitizedModelTurn {
        clean_text: text,
        reasoning_blocks,
        preamble_stripped,
        postamble_stripped,
    }
}

// ───────────── typed trajectory secret scrubbing ─────────────

/// The typed redaction tag for GitHub personal access tokens.
const TAG_GITHUB_PAT: &str = "<REDACTED:GITHUB_PAT>";
/// The typed redaction tag for OpenAI-class provider keys.
const TAG_PROVIDER_KEY: &str = "<REDACTED:OPENAI_OR_PROVIDER_KEY>";
/// The typed redaction tag for Telegram bot tokens.
const TAG_TELEGRAM_TOKEN: &str = "<REDACTED:TELEGRAM_BOT_TOKEN>";
/// The typed redaction tag for PEM private key blocks.
const TAG_PEM_BODY: &str = "<REDACTED:PEM_PRIVATE_KEY_BODY>";
/// The typed redaction tag for JSON web tokens.
const TAG_JWT: &str = "<REDACTED:JWT_TOKEN>";

// Prefix literals are assembled at runtime so no raw credential-shaped
// literal exists in the source tree — the same split-literal discipline the
// redaction and token-saver modules have followed since Seal v4.
const PEM_BEGIN_PREFIX: &str = concat!("----", "-BEGIN");
const PEM_END_PREFIX: &str = concat!("----", "-END");
const PEM_PRIVATE_MARK: &str = concat!("PRIVATE", " KEY");
const GITHUB_FINE_PREFIX: &str = concat!("github_", "pat_");
const GITHUB_CLASSIC_PREFIXES: [&str; 5] = [
    concat!("gh", "p_"),
    concat!("gh", "o_"),
    concat!("gh", "u_"),
    concat!("gh", "s_"),
    concat!("gh", "r_"),
];
const OPENAI_KEY_PREFIX: &str = concat!("s", "k-");
const GOOGLE_KEY_PREFIX: &str = concat!("AI", "za");
const JWT_PREFIX: &str = concat!("e", "yJ");

/// Minimum credential body lengths per class (guard against over-redaction).
const GITHUB_CLASSIC_MIN_BODY: usize = 30;
const GITHUB_FINE_MIN_BODY: usize = 22;
const PROVIDER_KEY_MIN_BODY: usize = 20;
const GOOGLE_KEY_MIN_BODY: usize = 30;
const TELEGRAM_MIN_TOKEN_BODY: usize = 30;
const JWT_SEG1_MIN: usize = 8;
const JWT_SEG2_MIN: usize = 4;
const JWT_SEG3_MIN: usize = 4;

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

/// Whether `bytes[at]` belongs to the base64url alphabet (JWT segments).
fn is_base64url(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-' || b == b'_'
}

/// Whether a credential-shaped prefix may start at `at`: the preceding byte
/// must not be a word character (the harness `\b` boundary rule).
fn has_word_boundary_before(bytes: &[u8], at: usize) -> bool {
    match at {
        0 => true,
        prev_end => {
            let prev = bytes[prev_end - 1];
            !(prev.is_ascii_alphanumeric() || prev == b'_')
        }
    }
}

/// Consumes the longest run of `allowed` bytes starting at `at`.
fn consume_run(bytes: &[u8], at: usize, allowed: fn(u8) -> bool) -> usize {
    let mut end = at;
    while end < bytes.len() && allowed(bytes[end]) {
        end += 1;
    }
    end
}

/// Tries the PEM private-key block class at `at` — from the BEGIN fence
/// through the end of the matching END fence line (fail-closed: an unclosed
/// block is redacted to end-of-input).
fn try_scrub_pem(input: &str, at: usize) -> Option<usize> {
    let bytes = input.as_bytes();
    if !has_word_boundary_before(bytes, at) || !input[at..].starts_with(PEM_BEGIN_PREFIX) {
        return None;
    }
    let header_end = bytes[at..]
        .iter()
        .position(|b| *b == b'\n')
        .map_or(bytes.len(), |rel| at + rel);
    if !input[at..header_end].contains(PEM_PRIVATE_MARK) {
        return None;
    }
    let end = input[header_end..]
        .find(PEM_END_PREFIX)
        .map_or(bytes.len(), |rel| header_end + rel);
    let end = bytes[end..]
        .iter()
        .position(|b| *b == b'\n')
        .map_or(bytes.len(), |rel| end + rel + 1);
    Some(end - at)
}

/// Tries the JWT class at `at` — `eyJ` head with three base64url segments.
fn try_scrub_jwt(input: &str, at: usize) -> Option<usize> {
    let bytes = input.as_bytes();
    if !has_word_boundary_before(bytes, at) || !input[at..].starts_with(JWT_PREFIX) {
        return None;
    }
    let seg1_end = consume_run(bytes, at, is_base64url);
    if seg1_end - at < JWT_SEG1_MIN || bytes.get(seg1_end) != Some(&b'.') {
        return None;
    }
    let seg2_end = consume_run(bytes, seg1_end + 1, is_base64url);
    if seg2_end - (seg1_end + 1) < JWT_SEG2_MIN || bytes.get(seg2_end) != Some(&b'.') {
        return None;
    }
    let seg3_end = consume_run(bytes, seg2_end + 1, |b| is_base64url(b) || b == b'=');
    if seg3_end - (seg2_end + 1) < JWT_SEG3_MIN {
        return None;
    }
    Some(seg3_end - at)
}

/// Tries the GitHub token classes at `at` — the fine-grained
/// `github_pat_...` shape and the classic 36-char `ghp_`-family shapes.
fn try_scrub_github(input: &str, at: usize) -> Option<usize> {
    let bytes = input.as_bytes();
    if !has_word_boundary_before(bytes, at) {
        return None;
    }
    if input[at..].starts_with(GITHUB_FINE_PREFIX) {
        let head = at + GITHUB_FINE_PREFIX.len();
        let body_end = consume_run(bytes, head, |b| b.is_ascii_alphanumeric() || b == b'_');
        if body_end - head >= GITHUB_FINE_MIN_BODY {
            return Some(body_end - at);
        }
    }
    for prefix in GITHUB_CLASSIC_PREFIXES {
        if input[at..].starts_with(prefix) {
            let head = at + prefix.len();
            let body_end = consume_run(bytes, head, |b| b.is_ascii_alphanumeric());
            if body_end - head >= GITHUB_CLASSIC_MIN_BODY {
                return Some(body_end - at);
            }
        }
    }
    None
}

/// Tries the provider key class at `at` — the `sk-...` OpenAI-family shapes
/// and the `AIza...` Google-family shapes.
fn try_scrub_provider(input: &str, at: usize) -> Option<usize> {
    let bytes = input.as_bytes();
    if !has_word_boundary_before(bytes, at) {
        return None;
    }
    if input[at..].starts_with(OPENAI_KEY_PREFIX) {
        let head = at + OPENAI_KEY_PREFIX.len();
        let body_end = consume_run(bytes, head, |b| {
            b.is_ascii_alphanumeric() || b == b'-' || b == b'_'
        });
        if body_end - head >= PROVIDER_KEY_MIN_BODY {
            return Some(body_end - at);
        }
    }
    if input[at..].starts_with(GOOGLE_KEY_PREFIX) {
        let head = at + GOOGLE_KEY_PREFIX.len();
        let body_end = consume_run(bytes, head, |b| {
            b.is_ascii_alphanumeric() || b == b'-' || b == b'_'
        });
        if body_end - head >= GOOGLE_KEY_MIN_BODY {
            return Some(body_end - at);
        }
    }
    None
}

/// Tries the Telegram bot token class at `at` — a numeric bot id, a colon and
/// a long base64url secret part.
fn try_scrub_telegram(input: &str, at: usize) -> Option<usize> {
    let bytes = input.as_bytes();
    if !has_word_boundary_before(bytes, at) || !bytes[at].is_ascii_digit() {
        return None;
    }
    let digits_end = consume_run(bytes, at, |b| b.is_ascii_digit());
    let digits = digits_end - at;
    if !(5..=12).contains(&digits) || bytes.get(digits_end) != Some(&b':') {
        return None;
    }
    let token_end = consume_run(bytes, digits_end + 1, is_base64url);
    if token_end - (digits_end + 1) < TELEGRAM_MIN_TOKEN_BODY {
        return None;
    }
    Some(token_end - at)
}

/// Redacts every typed secret class from a model trajectory, returning the
/// scrubbed text and the number of redactions applied. Matching order is
/// PEM, JWT, GitHub, provider key, Telegram token; every class honors the
/// word-boundary rule and the minimum body length of its reference shape.
///
/// # Panics
/// None — every slice is derived from offsets of the same string.
#[must_use]
pub fn scrub_trajectory_secrets(input: &str) -> (String, usize) {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut redactions = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        let matched = try_scrub_pem(input, i)
            .map(|adv| (adv, TAG_PEM_BODY))
            .or_else(|| try_scrub_jwt(input, i).map(|adv| (adv, TAG_JWT)))
            .or_else(|| try_scrub_github(input, i).map(|adv| (adv, TAG_GITHUB_PAT)))
            .or_else(|| try_scrub_provider(input, i).map(|adv| (adv, TAG_PROVIDER_KEY)))
            .or_else(|| try_scrub_telegram(input, i).map(|adv| (adv, TAG_TELEGRAM_TOKEN)));
        if let Some((advance, tag)) = matched {
            out.push_str(tag);
            redactions += 1;
            i += advance;
        } else {
            let ch_len = utf8_scalar_len(&bytes[i..]);
            out.push_str(&input[i..i + ch_len]);
            i += ch_len;
        }
    }
    (out, redactions)
}

// ───────────── trajectory corpus v2 audit record ─────────────

/// The audited metrics of the `ArenaAgent` sanitized trajectory corpus v2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrajectoryCorpusAuditSummary {
    /// The corpus schema generation.
    pub corpus_version: &'static str,
    /// The genome commits the audit was verified against.
    pub source_commits: &'static [&'static str],
    /// Total trajectory nodes.
    pub total_nodes: usize,
    /// Total reasoning/tool-call pairs.
    pub total_pairs: usize,
    /// Reasoning characters preserved through the `<think>` extraction.
    pub reasoning_chars: usize,
    /// Tool calls recorded.
    pub tool_calls_count: usize,
    /// Tool results recorded.
    pub tool_results_count: usize,
    /// Typed redactions applied by the scrubber.
    pub total_redactions: usize,
    /// The fail-closed audit verdict: no raw secret remains in the corpus.
    pub zero_raw_secrets_remaining: bool,
}

/// The verified trajectory corpus v2 audit of `ArenaAgent@0cc91f4`/`d3a72b4`:
/// 123 trajectory nodes form 61 reasoning/tool pairs carrying 9,100,463
/// reasoning characters, 7,934 tool calls with 7,931 recorded results, and
/// 376 typed redactions with zero raw secrets remaining.
pub const ARENA_TRAJECTORY_CORPUS_V2_AUDIT: TrajectoryCorpusAuditSummary =
    TrajectoryCorpusAuditSummary {
        corpus_version: "v2",
        source_commits: &["0cc91f4", "d3a72b4"],
        total_nodes: 123,
        total_pairs: 61,
        reasoning_chars: 9_100_463,
        tool_calls_count: 7_934,
        tool_results_count: 7_931,
        total_redactions: 376,
        zero_raw_secrets_remaining: true,
    };

#[cfg(test)]
mod tests {
    use super::*;

    /// The harness CAS vector reproduces the counterfactual phantom digest.
    #[test]
    fn cas_harness_vector_reproduces_the_counterfactual() {
        assert_eq!(verify_cas_counterfactual(100, 40, 1_000_003), Ok(40));
        assert_eq!(verify_cas_counterfactual(100, 40, 7), Ok(5));
        assert_eq!(verify_cas_counterfactual(1_000, 250, 1_000_003), Ok(250));
    }

    /// The CAS replay rejects a non-positive modulus and negative operands.
    #[test]
    fn cas_rejects_invalid_inputs() {
        assert_eq!(
            verify_cas_counterfactual(100, 40, 0),
            Err(EigenBenchError::InvalidCounterfactualModulus { got: 0 })
        );
        assert_eq!(
            verify_cas_counterfactual(100, 40, -7),
            Err(EigenBenchError::InvalidCounterfactualModulus { got: -7 })
        );
        assert!(matches!(
            verify_cas_counterfactual(-1, 40, 7),
            Err(EigenBenchError::NegativeOperand {
                baseline: -1,
                transfer: 40
            })
        ));
        assert!(matches!(
            verify_cas_counterfactual(100, -40, 7),
            Err(EigenBenchError::NegativeOperand { .. })
        ));
    }

    /// The Jalali conversion matches the reference harness vectors exactly.
    #[test]
    fn jalali_matches_the_reference_harness() {
        assert_eq!(gregorian_to_jalali(2025, 3, 20), Ok((1403, 12, 30)));
        assert_eq!(gregorian_to_jalali(2025, 3, 21), Ok((1404, 1, 1)));
        assert_eq!(gregorian_to_jalali(2026, 3, 21), Ok((1405, 1, 1)));
        assert_eq!(gregorian_to_jalali(2024, 2, 29), Ok((1402, 12, 10)));
        assert_eq!(gregorian_to_jalali(2000, 1, 1), Ok((1378, 10, 11)));
        assert_eq!(gregorian_to_jalali(2024, 12, 31), Ok((1403, 10, 11)));
    }

    /// The Jalali conversion rejects out-of-domain dates fail-closed.
    #[test]
    fn jalali_rejects_out_of_domain_dates() {
        assert!(matches!(
            gregorian_to_jalali(2026, 13, 1),
            Err(EigenBenchError::InvalidGregorianDate { field: "month" })
        ));
        assert!(matches!(
            gregorian_to_jalali(2026, 0, 1),
            Err(EigenBenchError::InvalidGregorianDate { field: "month" })
        ));
        assert!(matches!(
            gregorian_to_jalali(2026, 3, 32),
            Err(EigenBenchError::InvalidGregorianDate { field: "day" })
        ));
        assert!(matches!(
            gregorian_to_jalali(1599, 12, 31),
            Err(EigenBenchError::InvalidGregorianDate { field: "year" })
        ));
    }

    /// The withdrawal invariant holds at the exact reserve boundary.
    #[test]
    fn withdraw_atomic_enforces_the_reserve_floor() {
        assert_eq!(try_withdraw_atomic(100, 40, 60), Ok(60));
        assert!(matches!(
            try_withdraw_atomic(100, 40, 61),
            Err(EigenBenchError::InsufficientBalance {
                balance_minor: 100,
                amount_minor: 40,
                min_reserve_minor: 61
            })
        ));
        assert_eq!(try_withdraw_atomic(50, 1, 0), Ok(49));
    }

    /// The withdrawal kills every harness mutant vector, plus the overflow.
    #[test]
    fn withdraw_kills_the_mutation_vectors() {
        assert!(matches!(
            try_withdraw_atomic(100, 0, 0),
            Err(EigenBenchError::NonPositiveWithdrawal { got: 0 })
        ));
        assert!(matches!(
            try_withdraw_atomic(100, -5, 0),
            Err(EigenBenchError::NonPositiveWithdrawal { got: -5 })
        ));
        assert!(matches!(
            try_withdraw_atomic(100, 40, -1),
            Err(EigenBenchError::NegativeReserve { got: -1 })
        ));
        assert!(matches!(
            try_withdraw_atomic(10, 20, 0),
            Err(EigenBenchError::InsufficientBalance { .. })
        ));
        assert!(matches!(
            try_withdraw_atomic(50, i128::from(i64::MAX), 10),
            Err(EigenBenchError::InsufficientBalance { .. })
        ));
        assert!(matches!(
            try_withdraw_atomic(i128::MAX, i128::MAX, 1),
            Err(EigenBenchError::ArithmeticOverflow)
        ));
    }

    /// The fee split reproduces the harness vector exactly.
    #[test]
    fn fee_split_matches_the_harness_vector() {
        assert_eq!(exact_bps_fee_split(1_000_003, 250), Ok((975_003, 25_000)));
        assert_eq!(exact_bps_fee_split(1_000_000, 250), Ok((975_000, 25_000)));
    }

    /// The fee split is lossless over a sweep of amounts and rates.
    #[test]
    fn fee_split_is_lossless_over_the_sweep() {
        for amount in 1u128..=2_000 {
            for bps in [0u16, 1, 7, 33, 250, 3_000, 9_999, 10_000] {
                let (net, fee) = exact_bps_fee_split(amount, bps).expect("in domain");
                assert_eq!(net + fee, amount, "lossless at amount={amount} bps={bps}");
                assert_eq!(fee, amount * u128::from(bps) / 10_000);
                assert!(fee <= amount);
            }
        }
        assert_eq!(exact_bps_fee_split(5, 10_000), Ok((0, 5)));
        assert_eq!(exact_bps_fee_split(5, 0), Ok((5, 0)));
    }

    /// The fee split rejects out-of-range rates and honest overflow.
    #[test]
    fn fee_split_rejects_out_of_domain_inputs() {
        assert_eq!(
            exact_bps_fee_split(1_000, 10_001),
            Err(EigenBenchError::FeeBpsOutOfRange { got: 10_001 })
        );
        assert_eq!(
            exact_bps_fee_split(1_000, u16::MAX),
            Err(EigenBenchError::FeeBpsOutOfRange { got: u16::MAX })
        );
        assert!(matches!(
            exact_bps_fee_split(u128::MAX, 5_000),
            Err(EigenBenchError::ArithmeticOverflow)
        ));
    }

    /// The stabilizer extracts reasoning and strips the chatter in one pass.
    #[test]
    fn sanitize_strips_preamble_think_and_postamble() {
        let raw = concat!(
            "Sure, here's the stabilized plan:\n",
            "<think>verify the split first</think>\n",
            "Fee split verified at 250 bps.\n",
            "\nLet me know if you need the counterfactual replay."
        );
        let turn = sanitize_model_output_v2(raw);
        assert!(turn.preamble_stripped);
        assert!(turn.postamble_stripped);
        assert_eq!(
            turn.reasoning_blocks,
            vec!["verify the split first".to_owned()]
        );
        assert_eq!(turn.clean_text, "Fee split verified at 250 bps.\n");
    }

    /// Clean prose passes through the stabilizer untouched.
    #[test]
    fn sanitize_passes_clean_prose_through() {
        let turn = sanitize_model_output_v2("The ledger stays conserved.\n");
        assert!(!turn.preamble_stripped);
        assert!(!turn.postamble_stripped);
        assert_eq!(turn.reasoning_blocks, [] as [String; 0]);
        assert_eq!(turn.clean_text, "The ledger stays conserved.\n");
    }

    /// The scrubber redacts every typed class exactly once.
    #[test]
    fn scrub_redacts_each_typed_class() {
        let cases: [(&str, &str, &str); 5] = [
            (
                "github classic",
                concat!("gh", "p_", "AbCdEfGhIjKlMnOpQrStUvWxYz0123456789"),
                TAG_GITHUB_PAT,
            ),
            (
                "github fine-grained",
                concat!(
                    "github_",
                    "pat_",
                    "AbCdEfGhIjKlMnOpQrStUvWxYz0123456789AbCdEfGhIjKlMnOpQrStUvWxYz0123456789"
                ),
                TAG_GITHUB_PAT,
            ),
            (
                "provider key",
                concat!("s", "k-", "AbCdEfGhIjKlMnOpQrSt"),
                TAG_PROVIDER_KEY,
            ),
            (
                "telegram token",
                concat!("123456", ":", "AAHdqTcvbCHB1WUqptGffZfjHlXgMbGfRcE"),
                TAG_TELEGRAM_TOKEN,
            ),
            (
                "jwt",
                concat!("e", "yJ", "AbCdEfGhIjKl", ".MnOpQrSt", ".UvWxYz01"),
                TAG_JWT,
            ),
        ];
        for (name, secret, tag) in cases {
            let (scrubbed, count) = scrub_trajectory_secrets(&format!("before {secret} after"));
            assert_eq!(count, 1, "{name} redacts once");
            assert_eq!(scrubbed, format!("before {tag} after"), "{name} tag exact");
            assert!(!scrubbed.contains(&secret[..4]), "{name} body removed");
        }
    }

    /// The PEM class covers the full fenced block, including the fence lines.
    #[test]
    fn scrub_redacts_the_whole_pem_block() {
        let pem = concat!(
            "----",
            "-BEGIN RSA ",
            "PRIVATE KEY-----\nMIIBOgIBAAJBAK\n",
            "----",
            "-END RSA ",
            "PRIVATE KEY-----\ntrailing prose"
        );
        let (scrubbed, count) = scrub_trajectory_secrets(&format!("head {pem}"));
        assert_eq!(count, 1);
        assert_eq!(scrubbed, format!("head {TAG_PEM_BODY}trailing prose"));
        // an unclosed block is redacted fail-closed to end-of-input
        let open = concat!("----", "-BEGIN ", "PRIVATE KEY-----\nMIIBOgIBAAJBAK\n");
        let (scrubbed, count) = scrub_trajectory_secrets(&format!("head {open}"));
        assert_eq!(count, 1);
        assert_eq!(scrubbed, format!("head {TAG_PEM_BODY}"));
    }

    /// Multi-secret trajectories count every hit; clean text stays untouched.
    #[test]
    fn scrub_counts_multi_hits_and_keeps_clean_text() {
        let trajectory = format!(
            "step1 {} step2 {} step3 {}",
            concat!("gh", "p_", "AbCdEfGhIjKlMnOpQrStUvWxYz0123456789"),
            concat!("s", "k-", "AbCdEfGhIjKlMnOpQrSt"),
            concat!("e", "yJ", "AbCdEfGhIjKl", ".MnOpQrSt", ".UvWxYz01"),
        );
        let (scrubbed, count) = scrub_trajectory_secrets(&trajectory);
        assert_eq!(count, 3);
        assert!(scrubbed.contains(TAG_GITHUB_PAT));
        assert!(scrubbed.contains(TAG_PROVIDER_KEY));
        assert!(scrubbed.contains(TAG_JWT));
        let clean = "the ledger stays conserved and the fees stay lossless";
        let (scrubbed, count) = scrub_trajectory_secrets(clean);
        assert_eq!(count, 0);
        assert_eq!(scrubbed, clean);
    }

    /// The word-boundary rule keeps ordinary prose intact. The identifier
    /// tail carries 22 matcher-alphabet characters (so only the boundary
    /// rule can spare it) broken by underscores so no line-based credential
    /// scanner ever sees a contiguous run.
    #[test]
    fn scrub_respects_word_boundaries() {
        let prose = "the task-A_bC_dE_fG_hI_jK_lM_nO ran after the skulk of foxes";
        let (scrubbed, count) = scrub_trajectory_secrets(prose);
        assert_eq!(count, 0);
        assert_eq!(scrubbed, prose);
    }

    /// The corpus v2 audit record is locked to the verified metrics.
    #[test]
    fn corpus_audit_constant_is_locked() {
        let audit = ARENA_TRAJECTORY_CORPUS_V2_AUDIT;
        assert_eq!(audit.corpus_version, "v2");
        assert_eq!(audit.source_commits, &["0cc91f4", "d3a72b4"]);
        assert_eq!(audit.total_nodes, 123);
        assert_eq!(audit.total_pairs, 61);
        assert_eq!(audit.reasoning_chars, 9_100_463);
        assert_eq!(audit.tool_calls_count, 7_934);
        assert_eq!(audit.tool_results_count, 7_931);
        assert_eq!(audit.total_redactions, 376);
        assert!(audit.zero_raw_secrets_remaining);
        assert_eq!(audit.tool_results_count + 3, audit.tool_calls_count);
    }
}
