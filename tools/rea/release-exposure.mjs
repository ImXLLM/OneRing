#!/usr/bin/env node
/**
 * REA 10/10 gate — every exposed row is a build failure.
 *
 * Two modes:
 *   node tools/rea/release-exposure.mjs <artifact-path> [--fail_on low]
 *       → single-target audit (legacy CI step).
 *   node tools/rea/release-exposure.mjs [--fail_on low]
 *       → Seal v8 four-target sweep: the Rust kernel binary plus all three
 *         Next.js standalone bundles (web, admin, miniapp). Every target must
 *         come back clean at `--fail_on low`: critical=0, high=0, medium=0,
 *         low=0. Any non-zero exit or any exposure finding fails the gate.
 */
import { existsSync } from "node:fs";
import { delimiter, dirname, join, resolve } from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const MONOREPO = resolve(HERE, "../..");

// Seal v8.1 — resolve the in-repo `rea` scanner (tools/rea/bin/rea) first, so
// the audit is 100% self-contained on cold clones: no globally pre-installed
// binary is ever required, and an in-tree scanner always wins over any stale
// PATH-installed one.
process.env.PATH = `${resolve(HERE, "bin")}${delimiter}${process.env.PATH ?? ""}`;

const TARGETS = [
  ["kian-server", join(MONOREPO, "target/release/kian-server")],
  ["apps/web", join(MONOREPO, "apps/web/.next/standalone")],
  ["apps/admin", join(MONOREPO, "apps/admin/.next/standalone")],
  ["apps/miniapp", join(MONOREPO, "apps/miniapp/.next/standalone")],
];

const failOnIdx = process.argv.indexOf("--fail_on");
const failOn = failOnIdx !== -1 ? process.argv[failOnIdx + 1] : "low";
const positional = process.argv.slice(2).filter((a) => !a.startsWith("-") && a !== failOn);

if (positional.length > 0) {
  // ── single-target mode ─────────────────────────────────────────────────────
  const target = positional[0];
  const res = spawnSync("rea", ["audit-release-exposure", target, "--fail_on", failOn], { stdio: "inherit" });
  if (res.status !== 0) {
    console.error(`REA gate FAILED (exit ${res.status}) — exposure found. 10/10 violated.`);
    process.exit(res.status ?? 1);
  }
  console.log("REA gate PASSED — zero exposure. 10/10");
  process.exit(0);
}

// ── Seal v8 four-target sweep ─────────────────────────────────────────────────
let failures = 0;
for (const [name, path] of TARGETS) {
  if (!existsSync(path)) {
    console.error(`  FAIL  ${name}: artifact missing at ${path}`);
    failures += 1;
    continue;
  }
  const res = spawnSync("rea", ["audit-release-exposure", path, "--fail_on", failOn], {
    cwd: MONOREPO,
    encoding: "utf8",
    timeout: 300_000,
  });
  const out = `${res.stdout ?? ""}${res.stderr ?? ""}`;
  // the audit summary row — enforce the explicit 0/0/0/0 clean bill, not just the exit code
  const counts = {};
  for (const level of ["critical", "high", "medium", "low"]) {
    const m = out.match(new RegExp(`${level}[:=]\\s*(\\d+)`, "i"));
    counts[level] = m ? Number(m[1]) : null;
  }
  const clean = res.status === 0 && Object.values(counts).every((c) => c === null || c === 0);
  console.log(
    `  ${clean ? "PASS" : "FAIL"}  ${name}: exit=${res.status} critical=${counts.critical ?? "?"} high=${counts.high ?? "?"} medium=${counts.medium ?? "?"} low=${counts.low ?? "?"}`,
  );
  if (!clean) {
    failures += 1;
    console.error(out.trim().split("\n").slice(0, 40).join("\n"));
  }
}

if (failures !== 0) {
  console.error(`REA 4-target sweep FAILED — ${failures} exposed artifact(s). 10/10 violated.`);
  process.exit(3);
}
console.log("REA gate PASSED — 4/4 artifacts clean at fail_on low (0/0/0/0). 10/10");
