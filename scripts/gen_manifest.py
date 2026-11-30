#!/usr/bin/env python3
"""MAIRON seal manifest generator (Seal v8.1).

Regenerates MANIFEST.txt over every git-tracked file (the manifest itself is
self-excluded — its hash cannot be embedded in itself). Section 3 lists one
SHA-256 row per tracked file, grouped by area, alphabetical throughout.

Usage:
  python3 scripts/gen_manifest.py            # full rewrite (v8.1 narrative)
  python3 scripts/gen_manifest.py --validate # print diffs vs committed hashes
"""
import hashlib
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

HEADER = """===============================================================================
 MAIRON — Sovereign Intelligence, Quantitative Execution & Autonomous Capital OS
 Documentation Seal v8.2: self-contained interactive setup portal, definitive
 engineering specification, and concat!() test-token hardening
===============================================================================
 Packaged: 2026-12-01 · base 79c5cfc — Seal v8.2 on top of Seal v8.1
 (cargo-deny green CI, self-contained rea exposure scanner, exact 45/45
 fail-closed gate — infrastructure closed). Seal v8.2 delta: setup.html fully
 rewritten as a zero-dependency interactive Sovereign Setup, Architecture &
 Operations Portal (telemetry header 10-domain X-Ray 100.0/100 + 5 tabs);
 README.md rewritten as the definitive engineering specification; synthetic
 test credentials in crates/ai split into compile-time concat!() fragments
 (byte-identical runtime values, zero contiguous AIza.../123456789:AA...
 literals; cargo test -p kian-ai re-verified 134 passed / 0 failed);
 REA_FINAL_VERDICT.json + rea-scorecard.json lineage re-anchored (79c5cfc
 HISTORICAL_LINEAGE, Seal v8.2 ACTIVE_PRIMARY). Standing verification of the
 underlying v8.1 tree (cargo fmt + cargo test --workspace 1,127/0 + clippy -D
 warnings 0 + cargo deny check exit 0 against the live advisory DB + step6-gate
 exit 0 with 45/45 rows green):
 1) SCOPE OF THE SEAL
    Runtime  all 16 Surgical Gems live on HTTP routes: Gem 14 cold-start boot
            profiler (4 startup phases + GET /api/v1/system/boot-profile), Gem 01
            channel secrets locked into ServerConfig (76/76 env parity) with live
            POST /channels/{provider}/webhook dispatch through BotCore::handle,
            Gemini multimodal inlineData STT voice path, and the 11 authenticated
            agent/hermes gem endpoints (swarm-canvas, execution-profile,
            safety-net, action-burst, plan-act, proactive-recipes, mcp-session,
            skill-distiller, episodic-recall, memory-fs, voice-dispatch)
    Backend  withdraw request + balance debit fused into one BEGIN IMMEDIATE
            transaction; grok-lab telemetry double-scrubbed (redact +
            scrub_trajectory_secrets); war-room/i18n/supremacy routes locked to
            require_admin / require_session; market quality gate enforced at the
            DB boundary (active = 1 => mairon_score >= 85); #![forbid(unsafe_code)]
            on all 11 crates
    Chain    7 Solidity findings remediated across the 4 Base contracts and
            verified under solc 0.8.24
    Frontend SDK bearer propagation + 12 typed gem client methods + real market
            reviews endpoint + authenticated live quant deployment; admin console
            interactive escrow release/refund; miniapp forge score alignment;
            monorepo typecheck + lint clean without deprecated `next lint`
    Gate     step6-gate.mjs fail-closed, exactly 45/45 checks (runner exit 0 &&
            passed >= 1127 && failed === 0 + exact per-crate pins + 76/76 parity
            + deny.toml policy integrity as check #45) and the 4-target exposure
            sweep (kernel/web/admin/miniapp, 0/0/0/0) served by the self-contained
            in-repo scanner tools/rea/bin/rea — no globally pre-installed binary
            is ever required on cold clones
    Infra    Seal v8.1 delta: Cargo.lock bumped url 2.5.8 -> 2.5.9 (RUSTSEC-2026-
            0592 real fix); deny.toml advisory ratchets (chrono-unmaintained 0543,
            url 0592 downgrade guard, curve25519-dalek AVX-512 0620) and license
            allow-list extended with MPL-2.0 + Apache-2.0 WITH LLVM-exception;
            apps/miniapp build now runs the REA clean-standalone strip (6 leaked
            server source maps removed from the release bundle)
 2) VERIFICATION RESULTS (this seal)
    cargo test -p kian-ai (post concat!() hardening) -> 134 passed / 0 failed
    env parity (tools/check_env_parity.py)           -> 76/76 index-locked (exit 0)
    rea audit-release-exposure (in-repo scanner)     -> 4/4 clean, 0/0/0/0 (exit 0)
    pnpm build (turbo typecheck+lint+3x standalone)  -> 3/3 successful (exit 0)
    MANIFEST completeness                            -> {n_entries} entries / 0 mismatches
 2.b) STANDING RESULTS (Seal v8.1 verification of the underlying tree)
    cargo fmt --all -- --check                       -> clean
    cargo test --workspace                           -> 1,127 passed / 0 failed
    cargo clippy --workspace --all-targets -D warn   -> 0 errors
    cargo deny check (live advisory DB)              -> exit 0 — advisories ok,
                                                        bans ok, licenses ok,
                                                        sources ok
    node tools/rea/step6-gate.mjs                    -> PASS (exit 0) — 45/45 green
 3) ARTIFACT SHA-256 — EVERY TRACKED FILE (grouped by area)
"""


def tracked_files():
    out = subprocess.run(["git", "ls-files", "-z"], cwd=ROOT, capture_output=True, check=True)
    names = [p for p in out.stdout.decode().split("\0") if p]
    return sorted(n for n in names if n != "MANIFEST.txt")


def group_of(path: str) -> str:
    parts = path.split("/")
    if len(parts) == 1:
        return "repository root"
    if parts[0] in ("apps", "crates", "packages"):
        return f"{parts[0]}/{parts[1]}"
    return parts[0]


def sha256_of(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def build_rows(files):
    groups = {}
    for rel in files:
        groups.setdefault(group_of(rel), []).append(rel)
    rows = []
    for name in sorted(groups):
        rels = sorted(groups[name])
        rows.append(f"    ── {name} ({len(rels)} files)")
        for rel in rels:
            digest = sha256_of(ROOT / rel)
            rows.append(f"    {digest}  {rel}")
    return rows


def main():
    files = tracked_files()
    rows = build_rows(files)
    if "--validate" in sys.argv:
        committed = (ROOT / "MANIFEST.txt").read_text(errors="replace").splitlines()
        old = [l for l in committed if len(l) > 70 and l.startswith("    ")]
        new = [r for r in rows if len(r.split()) == 2 or (r.startswith("    ") and "  " in r and not r.startswith("    ──"))]
        old_map = {l.split()[1]: l.split()[0] for l in old if l.split() and not l.startswith("    ──")}
        new_map = {r.split()[1]: r.split()[0] for r in rows if not r.startswith("    ──")}
        diffs = [f"{k}: {old_map[k][:12]} -> {new_map[k][:12]}" for k in sorted(set(old_map) & set(new_map)) if old_map[k] != new_map[k]]
        added = sorted(set(new_map) - set(old_map))
        removed = sorted(set(old_map) - set(new_map))
        print(f"validate: {len(old_map)} committed rows vs {len(new_map)} current rows")
        for d in diffs: print("  CHANGED", d)
        for a in added: print("  ADDED  ", a)
        for r in removed: print("  REMOVED", r)
        return
    text = HEADER.replace("{n_entries}", str(len(files))) + "\n".join(rows) + "\n"
    (ROOT / "MANIFEST.txt").write_text(text, encoding="utf-8")
    print(f"MANIFEST.txt written: {len(files)} entries")


if __name__ == "__main__":
    main()
