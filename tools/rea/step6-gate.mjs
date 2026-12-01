#!/usr/bin/env node
/**
 * KIAN REA gate — step 6 (M6: Telegram bot, teloxide 0.17 — pure orchestrator) — 10/10
 *
 * Pillars of this step:
 *  1) Pure bot core — zero I/O in the orchestrator, rate cap with an injected clock,
 *     commands and message truncation — all tests offline with FakePort.
 *  2) Single-path identity — initData minted only via `build_bot_init_data` (the
 *     token holder) and verified only via `verify_telegram_init_data`; no side path
 *     (no X-KIAN-Key in kian-bot, no new identity endpoint).
 *  3) Fail-closed webhook — BOT_DISABLED/BOT_UNAUTHORIZED with constant-time comparison;
 *     runtime only with both secrets; honest health.
 *  4) Whole-workspace health — cargo test all green.
 *  5) clippy -D warnings zero errors.
 *  6) No credentials in source.
 *  7) audit-release-exposure on four artifacts (kernel/admin/web/miniapp) with fail_on low
 *     — served by the self-contained in-repo scanner `tools/rea/bin/rea` (Seal v8.1),
 *     so cold clones never depend on a globally pre-installed binary.
 *  8) deny.toml policy integrity (Seal v8.1, check #45): the license allow-list must
 *     carry MPL-2.0 + Apache-2.0 WITH LLVM-exception, the three ratcheted RUSTSEC
 *     guards must be present, and `cargo deny check` must exit 0 when cargo-deny
 *     is installed (policy-only verification otherwise).
 *
 * Exit: 0 = pass (45/45), 3 = failure. Report: docs/rea/step6-m6-gate-report.txt
 */
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import path from "node:path";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(HERE, "../..");
const REPORT = path.join(ROOT, "docs/rea/step6-m6-gate-report.txt");
const AUDIT = path.join(ROOT, "tools/rea/release-exposure.mjs");
// Seal v8.1 — put the in-repo `rea` scanner (tools/rea/bin/rea) first on PATH so
// every child process (release-exposure sweep included) resolves it deterministically
// on any cold clone, with no external binary dependency.
const REA_BIN = path.resolve(HERE, "bin");
process.env.PATH = `${REA_BIN}${path.delimiter}${process.env.PATH ?? ""}`;

let failures = 0;
const lines = [];
const say = (s = "") => { lines.push(s); console.log(s); };
// cargo may live in ~/.cargo/bin — explicit PATH for spawnSync without a shell
const ENV = {
  ...process.env,
  PATH: `${REA_BIN}:${process.env.HOME ?? ""}/.cargo/bin:${process.env.PATH ?? ""}`,
  CARGO_INCREMENTAL: "0",
};
const run = (cmd, args, opts = {}) => {
  // maxBuffer 64MB — cargo test --workspace output exceeds the 1MB default
  const res = spawnSync(cmd, args, {
    cwd: ROOT, encoding: "utf8", timeout: opts.timeout ?? 900_000, shell: false, env: ENV,
    maxBuffer: 64 * 1024 * 1024,
  });
  if (res.error) return { code: -1, out: `spawn error: ${res.error}` };
  return { code: res.status ?? -1, out: `${res.stdout ?? ""}${res.stderr ?? ""}` };
};
const check = (name, cond, detail = "") => {
  if (cond) { say(`  PASS  ${name}${detail ? ` — ${detail}` : ""}`); }
  else { failures += 1; say(`  FAIL  ${name}${detail ? ` — ${detail}` : ""}`); }
};
const read = (rel) => readFileSync(path.join(ROOT, rel), "utf8");
const testResult = (out) => {
  const m = out.match(/test result: ok\. (\d+) passed; (\d+) failed/);
  return m ? { passed: Number(m[1]), failed: Number(m[2]) } : null;
};

say("# KIAN REA gate — step 6 (M6 telegram bot — teloxide 0.17 pure orchestrator — 45/45)");
say(`# date: ${new Date().toISOString()}`);
say("# kernel:  target/release/kian-server — audit-release-exposure --fail_on low");
say("# admin:   apps/admin/.next/standalone — audit-release-exposure --fail_on low");
say("# web:     apps/web/.next/standalone — audit-release-exposure --fail_on low");
say("# miniapp: apps/miniapp/.next/standalone — audit-release-exposure --fail_on low");
say("");

/* ── 1) Pure bot core — offline-testable ─────────────────────────────────── */
say("════ 1) bot orchestrator — pure, offline-testable ════");
{
  const orch = read("crates/bot/src/orchestrator.rs");
  const lib = read("crates/bot/src/lib.rs");
  check("orchestrator has zero I/O — no reqwest/teloxide/std::net in the core",
    !/reqwest|teloxide|std::net|tokio::net/.test(orch));
  check("rate limit uses injected clock (now_ms) — no Instant/now in core",
    /now_ms/.test(orch) && !/Instant::now|SystemTime::now/.test(orch));
  check("commands wired (start/help/id/link/economy/balance/me + fallback)",
    ['"start"', '"help"', '"id"', '"link"', '"economy"', '"balance"', '"me"'].every((c) => orch.includes(c)));
  check("reply truncation at char boundary (policy cap ≤ telegram 4096)",
    /TELEGRAM_MAX_CHARS/.test(orch) && /fn clip/.test(orch));
  check("rate-limit warns once per window (no spam amplification)",
    /RateVerdict/.test(orch) && /last_warn/.test(orch));
  check("both shells share one parse path (from_parts/from_json)",
    /from_parts/.test(read("crates/bot/src/update.rs")) &&
      /from_parts/.test(read("crates/bot/src/shell.rs")) &&
      /BotUpdate::from_json/.test(read("crates/server/src/handlers/bot.rs")));
  check("kian-bot wired into workspace (lib + bin kian-bot)",
    /name = "kian-bot"/.test(read("crates/bot/Cargo.toml")));
  const t = run("cargo", ["test", "-p", "kian-bot"], { timeout: 300_000 });
  const r = testResult(t.out);
  check("kian-bot tests green (pure core offline)", r && r.failed === 0, r ? `${r.passed} passed` : t.out.slice(0, 200));
}
say("");

/* ── 2) Single-path identity — official initData minting and verification ───────────────────────── */
say("════ 2) identity — single official path (mint → verify HMAC) ════");
{
  const security = read("crates/contracts/src/security.rs");
  check("official minter exists in contracts (single source)",
    /pub fn build_bot_init_data/.test(security));
  check("mint→verify roundtrip test present (official scheme)",
    /bot_minted_init_data_roundtrips_through_official_verify/.test(security));
  check("minter escapes hostile usernames (JSON-safe)",
    /fn escape_json/.test(security));
  const kernelHttp = read("crates/bot/src/kernel_http.rs");
  check("polling shell uses POST /auth/telegram (same path as miniapp)",
    /\/api\/v1\/auth\/telegram/.test(kernelHttp) && /build_bot_init_data/.test(kernelHttp));
  const serverBot = read("crates/server/src/handlers/bot.rs");
  check("webhook shell verifies minted initData through official verify",
    /verify_telegram_init_data(?:_at)?\(&init_data/.test(serverBot) && /build_bot_init_data/.test(serverBot));
  check("no X-KIAN-Key / admin path anywhere in kian-bot",
    !/X-KIAN-Key|admin_key|\/admin\//.test(read("crates/bot/src/lib.rs") + read("crates/bot/src/kernel_http.rs") + read("crates/bot/src/shell.rs") + read("crates/bot/src/port.rs")));
  check("no new identity endpoint on the kernel (only /auth/telegram)",
    !/bot\/session|\/auth\/bot/.test(read("crates/server/src/routes.rs")));
}
say("");

/* ── 3) Fail-closed webhook + honest health ──────────────────────────────── */
say("════ 3) webhook fail-closed — BOT_DISABLED / BOT_UNAUTHORIZED ════");
{
  const serverBot = read("crates/server/src/handlers/bot.rs");
  const contracts = read("crates/contracts/src/error.rs");
  check("BOT_DISABLED 503 + BOT_UNAUTHORIZED 401 exist in contracts (phase-5 contract)",
    /BOT_DISABLED/.test(contracts) && /BOT_UNAUTHORIZED/.test(contracts));
  check("guard uses constant-time compare on the official secret header",
    /x-telegram-bot-api-secret-token/.test(serverBot) && /verify_kian_key/.test(serverBot));
  check("runtime builds only with both secrets (token + webhook secret ≥ 16)",
    /build_bot/.test(read("crates/server/src/state.rs")) && /secret.len\(\) < 16/.test(read("crates/server/src/state.rs")));
  check("webhook route wired", /\/bot\/webhook/.test(read("crates/server/src/routes.rs")));
  check("non-text updates answered 200 handled:false (no reply to unknown)",
    /handled/.test(serverBot));
  check("health reports bot honestly from runtime presence",
    /bot_enabled = state\.bot\.is_some\(\)/.test(read("crates/server/src/handlers/system.rs")));
  check("reply execution behind TelegramSender port (tests record, prod sends)",
    /pub trait TelegramSender/.test(serverBot) && /RecordingSender/.test(serverBot) && /TelegramHttpSender/.test(serverBot));
  const t = run("cargo", ["test", "-p", "kian-server", "bot"], { timeout: 300_000 });
  const r = testResult(t.out);
  check("kian-server webhook tests green (guard matrix + full flow offline)",
    r && r.failed === 0, r ? `${r.passed} passed` : t.out.slice(0, 200));
}
say("");

/* ── 4) Whole-workspace health ───────────────────────────────────────────────── */
say("════ 4) whole-workspace tests green ════");
{
  const t = run("cargo", ["test", "--workspace"], { timeout: 900_000 });
  const passed = [...t.out.matchAll(/test result: ok\. (\d+) passed/g)].reduce((a, m) => a + Number(m[1]), 0);
  const failed = [...t.out.matchAll(/test result: FAILED/g)].length;
  const err = /error\[E|error: could not compile/.test(t.out);
  // Seal v8 — strictly fail-closed: the runner must exit 0 AND the verified
  // workspace total (1,128 since Seal v8.3) must be present AND zero suites may
  // fail. A test binary that silently fails to build or a deleted suite can no
  // longer pass.
  check("cargo test --workspace (fail-closed)", !err && t.code === 0 && passed >= 1128 && failed === 0,
    `${passed} tests passed, ${failed} failing suites`);
  // Seal v8 — the env-parity hard contract: 76 keys, index-locked (P0..P6).
  const parity = run("python3", ["tools/check_env_parity.py"], { timeout: 60_000 });
  check("env parity 76/76 index-locked", parity.code === 0 && /76 keys/.test(parity.out),
    (parity.out.trim().split("\n").pop() ?? "").slice(0, 120));
  // kian-server surface = lib unit tests (169) + m2_gateway_tests integration (7) = 176.
  // The suite is split across two test binaries, so the count must be summed — no
  // single `test result` line ever reads "176 passed". History: Seal v6 sealed
  // 131+7=138; Seal v7 sealed 148+7=155; Seal v8 Part 1 wires all 16 gems into the
  // runtime (boot-profile + channel webhook dispatch + 11 gem endpoints) and lands
  // the dual-scrub grok-lab tests + guard/atomicity regression tests (169 lib).
  const ks = run("cargo", ["test", "-p", "kian-server"], { timeout: 300_000 });
  const ksTotal = [...ks.out.matchAll(/test result: (?:ok|FAILED)\. (\d+) passed/g)].reduce((a, m) => a + Number(m[1]), 0);
  const ksFailed = [...ks.out.matchAll(/test result: FAILED/g)].length;
  check("server integration surface covers M6 flows",
    ksFailed === 0 && ksTotal === 176, `kian-server lib + integration = ${ksTotal} tests`);

  // Seal v8 — the per-crate pin table (verified on aa9df5d/Seal v8.3,
  // 2026-12-02): every crate's `cargo test -p` total (unit + integration + doc)
  // is pinned. A deleted test, a silently skipped binary or a stealth
  // regression breaks the gate — fail-closed, no `passed > 0` pass-open
  // loophole anywhere. Seal v8.3 adds the Railway stale-checksum heal
  // regression test to kian-db (57 → 58).
  // 126+134+75+68+58+77+330+14+176(kian-server above)+27+43 = 1,128 exactly.
  const CRATE_TEST_PINS = [
    ["kian-agents", 126],
    ["kian-ai", 134],
    ["kian-bot", 75],
    ["kian-contracts", 68],
    ["kian-db", 58],
    ["kian-domain", 77],
    ["kian-hermes", 330],
    ["kian-nation", 14],
    ["kian-tooling", 27],
    ["kian-wallet", 43],
  ];
  const pinSum = CRATE_TEST_PINS.reduce((a, [, n]) => a + n, 0) + 176;
  check("per-crate pins sum to the verified workspace total", pinSum === 1128, `pins sum to ${pinSum}`);
  for (const [crate, pin] of CRATE_TEST_PINS) {
    const ct = run("cargo", ["test", "-p", crate], { timeout: 600_000 });
    const total = [...ct.out.matchAll(/test result: (?:ok|FAILED)\. (\d+) passed/g)].reduce((a, m) => a + Number(m[1]), 0);
    const suitesFailed = [...ct.out.matchAll(/test result: FAILED/g)].length;
    const compiled = !/error\[E|error: could not compile/.test(ct.out);
    check(`${crate} test pin (fail-closed)`, compiled && ct.code === 0 && suitesFailed === 0 && total === pin,
      `${total}/${pin} passed`);
  }
}
say("");

/* ── 5) clippy -D warnings zero ──────────────────────────────────────────── */
say("════ 5) clippy -D warnings = 0 errors ════");
{
  const t = run("cargo", ["clippy", "--workspace", "--all-targets", "--", "-D", "warnings"], { timeout: 900_000 });
  const errCount = (t.out.match(/^error/gm) ?? []).length;
  check("clippy clean", t.code === 0 && errCount === 0, `${errCount} error(s)`);
}
say("");

/* ── 6) No credentials in source + Seal v7 scrubbed telemetry ────────────── */
say("════ 6) no credential markers in source — grok-lab scrub fail-closed ════");
{
  let hits = 0;
  const scan = [
    "crates/bot/src",
    "crates/server/src/handlers/bot.rs",
    "crates/server/src/handlers/grok_lab.rs",
    "crates/contracts/src/security.rs",
    "crates/hermes/src/eigen_bench_and_corpus.rs",
    "crates/ai/src/gemini_adapter.rs",
    "apps/web/src",
    "apps/admin/app",
  ];
  for (const rel of scan) {
    const abs = path.join(ROOT, rel);
    if (!existsSync(abs)) continue;
    const res = spawnSync("grep", ["-rEnI", "(sk-[A-Za-z0-9]{16}|bot[0-9]{6}:[A-Za-z0-9_-]{30}|BEGIN (RSA |EC )?PRIVATE KEY|KIAN_ADMIN_KEY=|KIAN_BOT_TOKEN=[0-9])", abs], { encoding: "utf8" });
    const out = `${res.stdout ?? ""}`;
    if (out.trim()) { hits += out.trim().split("\n").length; say(`    HIT in ${rel}: ${out.trim().split("\n")[0]}`); }
  }
  check("no literal keys/tokens in M6 sources and frontends", hits === 0, `${hits} hits`);
  // Seal v7 — the grok-lab telemetry row is scrubbed against raw credentials
  // before storage and usable_for_training is fail-closed on trace validation.
  const grokLab = read("crates/server/src/handlers/grok_lab.rs");
  const eigen = read("crates/hermes/src/eigen_bench_and_corpus.rs");
  check("grok-lab telemetry scrubbed + fail-closed (Seal v7 eigen-bench)",
    /scrub_trajectory_secrets/.test(grokLab) &&
      /trace_valid/.test(grokLab) &&
      /usable_for_training: is_admin && trace_valid/.test(grokLab) &&
      /ARENA_TRAJECTORY_CORPUS_V2_AUDIT/.test(eigen));
}
say("");

/* ── 7) audit-release-exposure on four artifacts (Seal v8) ──────────────────── */
say("════ 7) audit-release-exposure (fail_on low) ════");
mkdirSync(path.join(ROOT, "docs/rea"), { recursive: true });
{
  const artifacts = [
    ["kernel", "target/release/kian-server"],
    ["admin", "apps/admin/.next/standalone"],
    ["web", "apps/web/.next/standalone"],
    ["miniapp", "apps/miniapp/.next/standalone"],
  ];
  for (const [name, rel] of artifacts) {
    const abs = path.join(ROOT, rel);
    if (!existsSync(abs)) { failures += 1; say(`  FAIL  ${name} artifact missing: ${rel}`); continue; }
    say(`── ${name}: ${rel}`);
    const res = spawnSync("node", [AUDIT, abs, "--fail_on", "low"], { cwd: ROOT, encoding: "utf8", timeout: 300_000 });
    const out = `${res.stdout ?? ""}${res.stderr ?? ""}`;
    const notObserved = (out.match(/not_observed/g) ?? []).length;
    const monitored = (out.match(/monitored/g) ?? []).length;
    const exposed = (out.match(/"exposed"|exposed:/g) ?? []).length;
    const ev = out.match(/evidence_id: (\S+)/);
    say(out.trim().split("\n").slice(0, 40).join("\n"));
    check(`${name} audit exit 0 (fail_on low)`, res.status === 0, `status=${res.status}`);
    if (ev) say(`  evidence_id: ${ev[1]}`);
    say(`  filters: not_observed×${notObserved} monitored×${monitored} exposed×${exposed}`);
  }
}
say("");

/* ── 8) deny.toml policy integrity + live cargo-deny (Seal v8.1, check #45) ── */
say("════ 8) deny.toml policy integrity — cargo-deny green (Seal v8.1) ════");
{
  const deny = read("deny.toml");
  const REQ_LIC = ["MPL-2.0", "Apache-2.0 WITH LLVM-exception"];
  const REQ_ADV = ["RUSTSEC-2026-0543", "RUSTSEC-2026-0592", "RUSTSEC-2026-0620"];
  const licOk = REQ_LIC.every((l) => deny.includes(`"${l}"`));
  const advOk = REQ_ADV.every((id) => deny.includes(`"${id}"`));
  let live = "cargo-deny not installed — policy-only verification";
  let liveOk = true;
  const cd = spawnSync("cargo-deny", ["check"], {
    cwd: ROOT, encoding: "utf8", timeout: 600_000, env: ENV, maxBuffer: 64 * 1024 * 1024,
  });
  if (!cd.error) {
    live = `cargo deny check exit=${cd.status}`;
    liveOk = cd.status === 0;
  } else if (cd.error.code !== "ENOENT") {
    live = `cargo deny spawn error: ${cd.error.code}`;
    liveOk = false;
  }
  say(`  licenses required: ${REQ_LIC.join(", ")} — ${licOk ? "present" : "MISSING"}`);
  say(`  advisory ratchets required: ${REQ_ADV.join(", ")} — ${advOk ? "present" : "MISSING"}`);
  say(`  ${live}`);
  check("deny.toml policy integrity + cargo-deny green (Seal v8.1 #45)", licOk && advOk && liveOk, live);
}
say("");

/* ── Summary ───────────────────────────────────────────────────────────── */
say(`════ verdict: ${failures === 0 ? "PASS — M6 gate 45/45 green (exit 0)" : `FAIL — ${failures} failing check(s) (exit 3)`} ════`);
writeFileSync(REPORT, `${lines.join("\n")}\n`);
console.log(`\nreport: ${REPORT}`);
process.exit(failures === 0 ? 0 : 3);
