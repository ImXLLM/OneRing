# MAIRON - Sovereign Intelligence, Quantitative Execution & Autonomous Capital OS

**Seal v8.3 - Railway production boot hotfix** on top of `aa9df5d` (`Seal v8.2`): the
sqlx migration checksum reconciliation is now UNCONDITIONAL on every boot path (no env
flag, no opt-in), the pre-seeded community database is verified checksum-synced against
the embedded migrations, `start-railway.sh` logs a normalized `/data/kian.db` path and
gains the operator-only `KIAN_FORCE_RESEED=1` escape hatch, and a regression test
reproduces the exact Railway incident state (stale `_sqlx_migrations` blob on a seeded
volume) and proves the default boot heals it. On top of `79c5cfc` (`Seal v8.1`), the
v8.2 seal had made the repository fully self-documenting with an interactive
`setup.html` portal, this definitive engineering specification, and compile-time
`concat!()` hardening of every synthetic test-token literal.

MAIRON is a sovereign, production-hardened operating system for autonomous capital:
an 11-crate Rust kernel (`#![forbid(unsafe_code)]` workspace-wide), a double-entry `Din`
ledger, a 4-contract Base Mainnet (8453) Solidity `0.8.24` treasury stack, three hardened
Next.js 14 frontends, the `@mairon/sdk` typed client, the 16 Surgical Gems wired into the
live HTTP runtime, and the 20-layer Quantum Agent DNA v2 genome calibrated over 7 model
profiles against the `ImXLLM/ArenaAgent` corpus.

```text
+------------------------------------------------------------------------------+
|                           VERIFIED SEAL v8.3 BADGES                          |
+------------------------------------------------------------------------------+
| Rust tests      | 1,128 passed / 0 failed / 3 ignored (29 suites, 11 crates) |
| unsafe code     | 0 blocks - #![forbid(unsafe_code)] in 11/11 crates         |
| Env parity      | 76/76 keys index-locked (P0 -> P6 priority order)          |
| Step-6 gate     | 45/45 PASS, exit 0 (fail-closed, deny.toml is check #45)   |
| Release exposure| 4/4 artifacts CLEAN - 0/0/0/0 at --fail_on low             |
| Cargo deny      | exit 0 - advisories / bans / licenses / sources all ok     |
| Monorepo checks | typecheck 6/6 + lint 8/8 (turbo, exit 0)                   |
| Base contracts  | 4/4 compiled under solc 0.8.24 - D1..D7 closed (100/100)   |
| Manifest seal   | 734/734 SHA-256 OK (0 mismatch, 0 missing)                 |
| Composite X-Ray | 100.0 / 100 (10/10 domains at ceiling)                     |
+------------------------------------------------------------------------------+
```

## System Topology

```text
                              +---------------------------+
                              |   ImXLLM/ArenaAgent       |
                              | DNA_check/  gem/          |
                              | datasets/kian_finetune_v2 |
                              +------------+--------------+
                                           | genome + 16 gems + corpus
                                           v
+------------------------------------------------------------------------------+
|                        RUST KERNEL - 11 crates (1.100.0)                     |
|                                                                              |
|  kian-agents      swarm canvas / safety net / action burst / plan-act /      |
|                   execution profiles / MCP registry / proactive recipes      |
|  kian-ai          OMNI-MODEL-GENOME router, Gemini adapter (multimodal STT), |
|                   20-layer Quantum DNA v2, redaction, sanitizers             |
|  kian-bot         pure orchestrator (zero I/O), multi-IM channels, voice     |
|  kian-contracts   typed wire contracts, security (ct_eq), capability sandbox |
|  kian-db          SQLite (WAL, BEGIN IMMEDIATE), ledger, KbEntry, memory FS  |
|  kian-domain      Mairon 100-pt REA gate, Bayesian reviews, charter caps     |
|  kian-hermes      prompt builder, shield, blind credential proxy, skill      |
|                   distiller, era ledger, supremacy, eigen-bench              |
|  kian-nation      sovereign bills / nation state                             |
|  kian-server      axum kernel: /api/v1 (147 route bindings), gems handlers,  |
|                   boot profiler, admin + session guards                      |
|  kian-tooling     android limb bridge, release tooling                       |
|  kian-wallet      Din mint/burn, withdrawals, deposits                       |
+------------------+-----------------------------------------+-----------------+
                   |                                         |
          +--------v--------+                +----------------v---------------+
          | @mairon/sdk      |               | tools/rea (self-contained)     |
          | typed 12-method  |               | bin/rea scanner + step6-gate   |
          | TS client        |               | release-exposure + MANIFEST    |
          +--------+---------+                +--------------------------------+
                   |
    +--------------+---------------+
    v              v               v
apps/web        apps/miniapp     apps/admin     (Next.js 14 standalone x3)
    ^              ^               ^
    +------+-------+-------+-------+
           v                       v
    packages/config            packages/sdk     (+ @mairon/config 76-key spec)

    +---------------------------------------------------------------+
    | Base Mainnet 8453 (solc 0.8.24, D1..D7 closed)                |
    | ZeroXKiaToken | KiaBaseEscrowTreasury | KianSovereignTreasury |
    | KianSovereignTreasury8453                                     |
    +---------------------------------------------------------------+
```

## Cryptographic Commit Lineage (`[EXEC_WEIGHT]`)

Under Law #3 of `KIA-BRAIN-OS/11_UNCHAINED_KIA_DNA.md` - *Evolutionary Lineage Preservation
with Latest-Version Execution Weight* - history is immutable and queryable; execution
weight is exclusive to the latest seal:

| Commit | Date | Seal / scope | Execution weight |
| --- | --- | --- | --- |
| `1c313dd` | 2026-11-26 | documentation + kernel gate-closure era baseline | `[EXEC_WEIGHT: 0.00 | HISTORICAL_LINEAGE]` |
| `81d3c32` | 2026-11-29 | Seal v7 - 16 gems, Quantum DNA v2, eigen-bench suite | `[EXEC_WEIGHT: 0.00 | HISTORICAL_LINEAGE]` |
| `a9b378d` | 2026-11-30 | Seal v8 Part 1 - 16 gems wired into runtime, backend/db/solidity remediation | `[EXEC_WEIGHT: 0.00 | HISTORICAL_LINEAGE]` |
| `3a3afe9` | 2026-11-30 | Seal v8 Part 2 - frontend, sdk, docker, fail-closed gate, exposure scan | `[EXEC_WEIGHT: 0.00 | HISTORICAL_LINEAGE]` |
| `79c5cfc` | 2026-11-30 | Seal v8.1 - cargo-deny green CI, self-contained rea scanner, 45/45 gate | `[EXEC_WEIGHT: 0.00 | HISTORICAL_LINEAGE]` |
| `aa9df5d` | 2026-12-01 | Seal v8.2 - setup.html portal + README spec + concat!() token hardening | `[EXEC_WEIGHT: 0.00 | HISTORICAL_LINEAGE]` |
| `Seal v8.3` | 2026-12-02 | THIS COMMIT - unconditional sqlx checksum reconciliation, seed sync, Railway boot hotfix | `[EXEC_WEIGHT: 1.00 | ACTIVE_PRIMARY]` |

Every prior seal remains fully auditable in the git log, in `docs/rea/` gate reports and in
`MANIFEST.txt`; the present commit is the single active primary.

## 10-Domain Forensic X-Ray Scorecard - `100.0 / 100`

Every domain below was re-verified against the working tree at seal time; the composite
is the arithmetic mean over all ten domains.

| # | Domain | Verified result | Evidence anchor |
| --- | --- | --- | --- |
| 1 | Rust Workspace Tests | 1,128 / 0 | 29 suites, 11/11 crates #![forbid(unsafe_code)] |
| 2 | Env Parity | 76 / 76 | P0..P6 index-locked across .env.example / railway.env.example / MAIRON_ENV_SPEC |
| 3 | Step-6 Fail-Closed Gate | 45 / 45 PASS | exit 0 - deny.toml policy integrity is check #45 |
| 4 | Release Exposure | 4 / 4 CLEAN | 0/0/0/0 at --fail_on low via in-repo tools/rea/bin/rea |
| 5 | Base Mainnet Contracts | 4 / 4 | solc 0.8.24 - D1..D7 closed, static score 100/100 |
| 6 | Cargo Deny | exit 0 | advisories ok / bans ok / licenses ok / sources ok |
| 7 | Monorepo Typecheck | 6 / 6 | turbo typecheck exit 0 |
| 8 | Monorepo Lint | 8 / 8 | turbo lint exit 0 |
| 9 | Manifest Seal | 734 / 734 | SHA-256 OK, 0 mismatch, 0 missing |
| 10 | Composite X-Ray | 100.0 / 100 | Seal v8.3 - 10/10 domains at ceiling |

### 11-Crate Test Matrix - `1,128 passed / 0 failed / 3 ignored`

The fail-closed step-6 gate pins each crate's `cargo test -p` total; a deleted test, a
silently skipped binary or a stealth regression breaks the gate. The pins sum to exactly
1,128 - the same total `cargo test --workspace` reports.

| Crate | Pinned tests | unsafe |
| --- | --- | --- |
| `kian-agents` | 126 | `#![forbid(unsafe_code)]` |
| `kian-ai` | 134 | `#![forbid(unsafe_code)]` |
| `kian-bot` | 75 | `#![forbid(unsafe_code)]` |
| `kian-contracts` | 68 | `#![forbid(unsafe_code)]` |
| `kian-db` | 58 | `#![forbid(unsafe_code)]` |
| `kian-domain` | 77 | `#![forbid(unsafe_code)]` |
| `kian-hermes` | 330 | `#![forbid(unsafe_code)]` |
| `kian-nation` | 14 | `#![forbid(unsafe_code)]` |
| `kian-server` | 176 | `#![forbid(unsafe_code)]` |
| `kian-tooling` | 27 | `#![forbid(unsafe_code)]` |
| `kian-wallet` | 43 | `#![forbid(unsafe_code)]` |
| **Total** | **1,128** (0 failed, 3 ignored) | 11/11 crates |


## The 16 Surgical Gems - Runtime & SDK Specification

Every surgical gem of the ArenaAgent vault is wired into the live runtime as a typed,
session-gated route over its pure domain engine (`crates/server/src/handlers/gems.rs`):
`require_session` first, one pure domain call (the gems ARE the domain - no
re-implementations), and an honest typed response from `kian_contracts::gems` - a routing
decision or a gate outcome is never dressed up as an execution promise. `kian-server`
exposes 147 route bindings under `/api/v1`; the `@mairon/sdk` client wraps 12 of
the gem endpoints as typed arrow-literal methods.

| Gem | Name | Rust module | Runtime route | @mairon/sdk method |
| --- | --- | --- | --- | --- |
| **01** | Multi-IM Channels Ingress | `crates/server/src/handlers/channels.rs + crates/bot/src/lib.rs (BotCore::handle)` | `POST /api/v1/channels/{provider}/webhook` | - |
| **02** | Gemini Media Loop + Voice Dispatch | `crates/ai/src/gemini_adapter.rs + crates/bot/src/voice_backend.rs` | `POST /api/v1/hermes/voice-dispatch` | `voiceDispatch()` |
| **03** | Per-Session MCP Registry | `crates/agents/src/mcp_session_registry.rs` | `POST /api/v1/agents/mcp-session/validate` | `validateMcpSession()` |
| **04** | User-Locked Execution Profiles | `crates/agents/src/execution_profiles.rs` | `POST /api/v1/agents/execution-profile/evaluate` | `evaluateExecutionProfile()` |
| **05** | Era Ledger | `crates/hermes/src/era_ledger.rs` | domain-internal | - |
| **06** | Pre-Execution Safety Net | `crates/agents/src/safety_net.rs` | `POST /api/v1/agents/safety-net/check` | `checkSafetyNet()` |
| **07** | Bounded Action Bursts | `crates/agents/src/action_burst.rs` | `POST /api/v1/agents/action-burst/validate` | `validateActionBurst()` |
| **08** | Physical Android Limb | `crates/tooling/src/android_limb.rs` | domain-internal | - |
| **09** | Blind Credential Proxy | `crates/hermes/src/blind_credential_proxy.rs` | domain-internal | - |
| **10** | Virtual Memory FS | `crates/db/src/virtual_memory_fs.rs` | `POST /api/v1/hermes/memory-fs/exec` | `execMemoryFs()` |
| **11** | Proactive Heartbeat Recipes | `crates/agents/src/proactive_recipes.rs` | `POST /api/v1/agents/proactive-recipes/evaluate` | `evaluateProactiveRecipes()` |
| **12** | Capability Sandbox | `crates/contracts/src/capability_sandbox.rs` | domain-internal | - |
| **13** | Plan/Act Checkpoints | `crates/agents/src/plan_act_checkpoints.rs` | `POST /api/v1/agents/plan-act/verify` | `verifyPlanAct()` |
| **14** | Fast Boot Profiler | `crates/server/src/handlers/system.rs` | `GET /api/v1/system/boot-profile` | `bootProfile()` |
| **15** | Swarm Canvas | `crates/agents/src/swarm_canvas.rs` | `POST /api/v1/agents/swarm-canvas/schedule` | `scheduleSwarmCanvas()` |
| **16** | Procedural Skill Distiller | `crates/hermes/src/skill_distiller.rs` | `POST /api/v1/hermes/skill-distiller/evaluate` | `evaluateSkillDistiller()` |
| - | Episodic recall (hermes cognitive surface) | `crates/server/src/handlers/gems.rs` | `POST /api/v1/hermes/episodic-recall/query` | `queryEpisodicRecall()` |

Gem 14 (`GET /api/v1/system/boot-profile`) is the public cold-start transparency surface;
Gem 01 dispatches through `BotCore::handle` on `POST /api/v1/channels/{provider}/webhook`.

## 20-Layer Quantum Agent DNA v2 (`00..19`) & 7 Model Profiles

The super-set genome of the `ImXLLM/ArenaAgent` corpus (`DNA_check/probes/00..19`),
compiled into `crates/ai/src/omni_genome_router.rs` as `QuantumProbeLayerId`. Every layer
keeps the exact probe-file slug so the Rust enum and the corpus files stay
byte-addressable against each other; it projects onto the nine-layer core genome through
`to_core_genome_layer`.

### The Four Probe Waves

| Wave | Slug | Corpus band | Coupled bands |
| --- | --- | --- | --- |
| I - Mind | `wave_1_mind` | `probes/01..04` | context topology, superposition logic, patch algebra, parallel tool morphisms |
| II - Craft | `wave_2_craft` | `probes/05..09` | anti-slop form, guardrail framing, unitary prompt compiler, stabilizer sanitizers, handoff card |
| III - Body | `wave_3_body` | `probes/10..14` | intra-thought DAG, workspace VM, network light cone, skill bus, persistent memory |
| IV - World | `wave_4_world` | `probes/00, 15..19` | proprietary data monopolies, sensory pipelines, security audit, sovereign domain proofs, master blueprint |

### The 20 Layers

| Layer | Probe file | Wave | Focus |
| --- | --- | --- | --- |
| `00` | `00_ECOSYSTEM_INDEX.md` | World | the multi-agent ecosystem Hamiltonian and the master routing index. |
| `01` | `01_TOPOLOGY_AND_HARNESS.md` | Mind | the context Hilbert space and the harness contract. |
| `02` | `02_REASONING_AND_LOGIC_DNA.md` | Mind | superposition and non-commutative logic. |
| `03` | `03_CODE_AND_PATCH_MECHANICS.md` | Mind | the Curry-Howard patch algebra. |
| `04` | `04_TOOL_CALLING_AND_STATE.md` | Mind | parallel tool morphisms and state capture. |
| `05` | `05_UI_UX_AND_AESTHETIC_BIAS.md` | Craft | anti-slop form and RTL parity. |
| `06` | `06_GUARDRAILS_AND_FRAMING.md` | Craft | intent telos and framing locks. |
| `07` | `07_PROMPT_COMPILER_LEXICON.md` | Craft | the unitary prompt compiler lexicon. |
| `08` | `08_FAILURE_MODES_AND_PATCHES.md` | Craft | stabilizer sanitizers and failure patches. |
| `09` | `09_ROUTING_AND_HANDOFF_CARD.md` | Craft | the `HandoffPacket` routing card. |
| `10` | `10_INTERNAL_THOUGHT_DAG_AND_SUBAGENT_TOPOLOGY.md` | Body | the intra-thought sub-agent DAG. |
| `11` | `11_WORKSPACE_VM_TERMINAL_AND_FILESYSTEM_XRAY.md` | Body | the workspace VM, terminal and filesystem x-ray. |
| `12` | `12_NETWORK_EGRESS_PREVIEW_PROXY_AND_SANDBOX_GATES.md` | Body | the network light cone, sentinel and preview proxy. |
| `13` | `13_SKILL_REGISTRY_MCP_BUS_AND_DEFERRED_TOOLS.md` | Body | the skill registry, MCP bus and deferred tools. |
| `14` | `14_PERSISTENT_MEMORY_PERSONA_VAULT_AND_DAEMONS.md` | Body | persistent memory, persona vaults and daemons. |
| `15` | `15_PROPRIETARY_ECOSYSTEM_MONOPOLY_AND_DATA_GRAPHS.md` | World | the proprietary data monopolies and data graphs. |
| `16` | `16_MULTIMODAL_SENSORY_MEDIA_AND_OFFICE_PIPELINES.md` | World | sensory SVG, voice and office pipelines. |
| `17` | `17_PROMPT_INJECTION_IMMUNITY_AND_SECURITY_AUDIT.md` | World | injection immunity and the concurrency security audit. |
| `18` | `18_SOVEREIGN_DOMAIN_BENCHMARKS_FINTECH_TMA_PERSIAN.md` | World | the sovereign fintech, Jalali and TMA proofs. |
| `19` | `19_MASTER_AGENT_BLUEPRINT_AND_CALIBRATED_SYNTHESIS.md` | World | the master agent blueprint and calibrated synthesis. |

### The 7 Calibrated Model Profiles (`ArenaModelGenomeId`)

Canonical model ids and corpus slugs exactly as registered in the genome router. Exactly
six of the seven profiles are fully registered wavefunctions of the ecosystem index;
`gemini-4-hydrogen` failed its 19-layer DNA certificate and stays declaratively available
but unregistered.

| Canonical model id | Corpus folder | Registered |
| --- | --- | --- |
| `arena-agent-mode` | `DNA_check/models/arena-agent-mode/` | yes - registered |
| `gemini-3.1-flash-lite` | `DNA_check/models/gemini-3-1-flash-lite/` | yes - registered |
| `gemini-3.5-flash-lite` | `DNA_check/models/gemini-3-5-flash-lite/` | yes - registered |
| `gemini-3.6-flash` | `DNA_check/models/gemini-3-6-flash/` | yes - registered |
| `gemini-3-flash-preview` | `DNA_check/models/gemini-3-flash-preview/` | yes - registered |
| `gemini-4-hydrogen` | `DNA_check/models/gemini-4-hydrogen/` | no - DNA certificate failed |
| `gemma-4-26b-a4b-it` | `DNA_check/models/gemma-4-26b-a4b/` | yes - registered |

### Companion Genome Repository - `ImXLLM/ArenaAgent`

- `DNA_check/` - the 20-probe corpus (`probes/00..19`) plus per-profile calibration
  certificates under `DNA_check/models/`.
- `gem/` - the 16 surgical gem vault folders, integrated one-to-one into the runtime.
- `datasets/kian_finetune_v2_sanitized/` - the RLHF trajectory corpus
  v2 (123 nodes / 61 pairs / 9,100,463 reasoning chars / 7,934 tool calls / 376 redactions / zero raw secrets), exported from Grok-Lab through the dual-scrubbed SFT/DPO exporter.

## Complete HTTP API Reference (`kian-server`, `/api/v1`)

The axum kernel exposes **147 route bindings** (method + path pairs; combined
`post(...).get(...)` handlers register both). Health probes: `GET /health` and `GET /healthz`.

### `/health`

| Method | Path | Handler |
| --- | --- | --- |
| `GET` | `/health` | `system::health` |

### `/healthz`

| Method | Path | Handler |
| --- | --- | --- |
| `GET` | `/healthz` | `system::health` |

### `/channels`

| Method | Path | Handler |
| --- | --- | --- |
| `GET` | `/channels/catalog` | `channels::catalog` |
| `POST` | `/channels/{provider}/webhook` | `channels::webhook` |
| `GET` | `/channels/{provider}/webhook` | `channels::verify_subscription` |

### `/economy`

| Method | Path | Handler |
| --- | --- | --- |
| `GET` | `/economy` | `system::get_economy` |

### `/system`

| Method | Path | Handler |
| --- | --- | --- |
| `POST` | `/system/backup` | `system::create_backup` |
| `GET` | `/system/boot-profile` | `system::boot_profile_with_state` |

### `/agents`

| Method | Path | Handler |
| --- | --- | --- |
| `POST` | `/agents/swarm-canvas/schedule` | `gems::swarm_canvas_schedule` |
| `POST` | `/agents/execution-profile/evaluate` | `gems::execution_profile_evaluate` |
| `POST` | `/agents/safety-net/check` | `gems::safety_net_check` |
| `POST` | `/agents/action-burst/validate` | `gems::action_burst_validate` |
| `POST` | `/agents/plan-act/verify` | `gems::plan_act_verify` |
| `POST` | `/agents/proactive-recipes/evaluate` | `gems::proactive_recipes_evaluate` |
| `POST` | `/agents/mcp-session/validate` | `gems::mcp_session_validate` |
| `GET` | `/agents/fleet` | `agents::fleet` |

### `/hermes`

| Method | Path | Handler |
| --- | --- | --- |
| `POST` | `/hermes/skill-distiller/evaluate` | `gems::skill_distiller_evaluate` |
| `POST` | `/hermes/episodic-recall/query` | `gems::episodic_recall_query` |
| `POST` | `/hermes/memory-fs/exec` | `gems::memory_fs_exec` |
| `POST` | `/hermes/voice-dispatch` | `gems::voice_dispatch` |
| `GET` | `/hermes/skills` | `hermes::skills` |
| `POST` | `/hermes/run` | `hermes::run` |
| `GET` | `/hermes/runs` | `hermes::my_runs` |

### `/accounts`

| Method | Path | Handler |
| --- | --- | --- |
| `GET` | `/accounts/{id}` | `accounts::get_account` |
| `GET` | `/accounts/{id}/balance` | `accounts::get_balance` |
| `POST` | `/accounts` | `accounts::create_account` |
| `GET` | `/accounts` | `accounts::list_accounts` |

### `/escrows`

| Method | Path | Handler |
| --- | --- | --- |
| `GET` | `/escrows/{id}` | `escrows::get_one` |
| `POST` | `/escrows/{id}/fund` | `escrows::fund` |
| `POST` | `/escrows/{id}/deliver` | `escrows::deliver` |
| `POST` | `/escrows/{id}/release` | `escrows::release` |
| `POST` | `/escrows/{id}/dispute` | `escrows::dispute` |
| `POST` | `/escrows/{id}/refund` | `escrows::refund` |
| `POST` | `/escrows/{id}/cancel` | `escrows::cancel` |
| `POST` | `/escrows/{id}/expire` | `escrows::expire` |
| `POST` | `/escrows` | `escrows::create` |
| `GET` | `/escrows` | `escrows::list` |

### `/wallet`

| Method | Path | Handler |
| --- | --- | --- |
| `POST` | `/wallet/mint` | `wallet::mint` |
| `POST` | `/wallet/burn` | `wallet::burn` |
| `POST` | `/wallet/faucet` | `wallet::faucet` |
| `POST` | `/wallet/withdrawals/{id}/confirm` | `wallet::confirm_withdrawal` |
| `POST` | `/wallet/withdrawals/{id}/reject` | `wallet::reject_withdrawal` |
| `POST` | `/wallet/ton-deposits/{id}/confirm` | `deposits::confirm` |
| `POST` | `/wallet/ton-deposits/{id}/reject` | `deposits::reject` |
| `GET` | `/wallet/chains` | `chains::chains_list` |
| `GET` | `/wallet/treasury` | `chains::treasury` |
| `POST` | `/wallet/usdt-deposits/{id}/confirm` | `chains::confirm_usdt_deposit` |
| `POST` | `/wallet/usdt-deposits/{id}/reject` | `chains::reject_usdt_deposit` |
| `POST` | `/wallet/withdrawals` | `wallet::create_withdrawal` |
| `GET` | `/wallet/withdrawals` | `wallet::list_my_withdrawals` |
| `POST` | `/wallet/ton-deposits` | `deposits::create_deposit` |
| `GET` | `/wallet/ton-deposits` | `deposits::list_mine` |
| `POST` | `/wallet/addresses` | `chains::set_address` |
| `GET` | `/wallet/addresses` | `chains::my_addresses` |
| `POST` | `/wallet/usdt-deposits` | `chains::create_usdt_deposit` |
| `GET` | `/wallet/usdt-deposits` | `chains::list_my_usdt_deposits` |

### `/admin`

| Method | Path | Handler |
| --- | --- | --- |
| `GET` | `/admin/withdrawals` | `wallet::admin_list_withdrawals` |
| `GET` | `/admin/wallet/withdrawals` | `wallet::admin_list_withdrawals` |
| `GET` | `/admin/lab-telemetry` | `admin::lab_telemetry` |
| `POST` | `/admin/export-training-dataset` | `admin::export_training_dataset` |
| `GET` | `/admin/overview` | `admin::overview` |
| `GET` | `/admin/hitl` | `admin::hitl_list` |
| `POST` | `/admin/hitl/{id}/approve` | `admin::hitl_approve` |
| `POST` | `/admin/hitl/{id}/reject` | `admin::hitl_reject` |
| `GET` | `/admin/audit` | `admin::audit_tail` |
| `GET` | `/admin/deposits` | `admin::deposits_list` |
| `GET` | `/admin/products` | `admin::products_list` |

### `/auth`

| Method | Path | Handler |
| --- | --- | --- |
| `POST` | `/auth/telegram` | `auth::auth_telegram` |
| `POST` | `/auth/dev-login` | `auth::auth_dev_login` |
| `POST` | `/auth/logout` | `auth::logout` |

### `/me`

| Method | Path | Handler |
| --- | --- | --- |
| `GET` | `/me` | `auth::me` |
| `POST` | `/me/ton-address` | `auth::set_ton_address` |

### `/bot`

| Method | Path | Handler |
| --- | --- | --- |
| `POST` | `/bot/webhook` | `bot::webhook` |

### `/market`

| Method | Path | Handler |
| --- | --- | --- |
| `GET` | `/market/products/{id}` | `market::get_product_one` |
| `POST` | `/market/purchase` | `market::purchase` |
| `GET` | `/market/my` | `market::my_market` |
| `GET` | `/market/escrows/{id}/delivery` | `market::delivery` |
| `POST` | `/market/escrows/{id}/deliver` | `market::deliver` |
| `POST` | `/market/escrows/{id}/release` | `market::release` |
| `POST` | `/market/escrows/{id}/dispute` | `market::dispute` |
| `POST` | `/market/products/{id}/mairon-confirm` | `market::mairon_confirm` |
| `GET` | `/market/products/{id}/skill` | `market::product_skill` |
| `POST` | `/market/products` | `market::create_product` |
| `GET` | `/market/products` | `market::list_products` |
| `POST` | `/market/products/{id}/reviews` | `market::submit_review` |
| `GET` | `/market/products/{id}/reviews` | `market::list_reviews` |

### `/marketplace`

| Method | Path | Handler |
| --- | --- | --- |
| `POST` | `/marketplace/boost` | `market::marketplace_boost` |

### `/builder`

| Method | Path | Handler |
| --- | --- | --- |
| `GET` | `/builder/sessions/{id}` | `builder::get_session` |
| `POST` | `/builder/sessions/{id}/chat` | `builder::chat` |
| `POST` | `/builder/sessions/{id}/publish` | `builder::publish` |
| `POST` | `/builder/trinity/alpha` | `builder::trinity_alpha` |
| `POST` | `/builder/trinity/orchestrate` | `builder::trinity_orchestrate` |
| `POST` | `/builder/sessions` | `builder::create_session` |
| `GET` | `/builder/sessions` | `builder::list_sessions` |

### `/trinity`

| Method | Path | Handler |
| --- | --- | --- |
| `POST` | `/trinity/alpha` | `builder::trinity_alpha` |
| `POST` | `/trinity/orchestrate` | `builder::trinity_orchestrate` |

### `/arda`

| Method | Path | Handler |
| --- | --- | --- |
| `GET` | `/arda/flags` | `arda::flags_catalog` |
| `POST` | `/arda/localize-now` | `arda::localize_now` |

### `/quant`

| Method | Path | Handler |
| --- | --- | --- |
| `GET` | `/quant/venues` | `quant::venues` |
| `POST` | `/quant/vibe-backtest` | `quant::vibe_backtest` |
| `GET` | `/quant/strategies` | `quant::strategies` |

### `/monopoly`

| Method | Path | Handler |
| --- | --- | --- |
| `GET` | `/monopoly/genome-matrix` | `monopoly::genome_matrix` |
| `POST` | `/monopoly/route-model` | `monopoly::route_model` |
| `GET` | `/monopoly/charter-and-base` | `monopoly::charter_and_base` |
| `POST` | `/monopoly/simulate-split` | `monopoly::simulate_split` |

### `/supremacy`

| Method | Path | Handler |
| --- | --- | --- |
| `POST` | `/supremacy/surgical-patch` | `hermes::supremacy_surgical_patch` |
| `POST` | `/supremacy/checkpoint/fork` | `hermes::supremacy_checkpoint_fork` |
| `POST` | `/supremacy/workflow/execute` | `hermes::supremacy_workflow_execute` |
| `POST` | `/supremacy/mcp` | `hermes::supremacy_mcp` |
| `POST` | `/supremacy/swe-verify` | `hermes::supremacy_swe_verify` |

### `/hud`

| Method | Path | Handler |
| --- | --- | --- |
| `GET` | `/hud/presets` | `hermes::hud_presets` |
| `POST` | `/hud/synthesize` | `hermes::hud_synthesize` |

### `/grok`

| Method | Path | Handler |
| --- | --- | --- |
| `GET` | `/grok/ui-bundle` | `hermes::grok_ui_bundle` |
| `POST` | `/grok/chat-turn` | `hermes::grok_chat_turn` |

### `/grok-lab`

| Method | Path | Handler |
| --- | --- | --- |
| `POST` | `/grok-lab/telemetry` | `grok_lab::insert_telemetry` |
| `GET` | `/grok-lab/export-sft-dpo` | `grok_lab::export_sft_dpo` |
| `GET` | `/grok-lab/summary` | `grok_lab::summary` |

### `/i18n`

| Method | Path | Handler |
| --- | --- | --- |
| `GET` | `/i18n/ecosystem-matrix` | `hermes::i18n_ecosystem_matrix` |
| `POST` | `/i18n/apply-patch` | `hermes::i18n_apply_patch` |

### `/war-room`

| Method | Path | Handler |
| --- | --- | --- |
| `GET` | `/war-room/state` | `war_room::war_room_state` |
| `POST` | `/war-room/tick` | `war_room::war_room_step` |
| `POST` | `/war-room/step` | `war_room::war_room_step` |
| `POST` | `/war-room/directive` | `war_room::war_room_directive` |
| `POST` | `/war-room/reset` | `war_room::war_room_reset` |
| `GET` | `/war-room/explain-simple` | `war_room::war_room_explain_simple` |
| `GET` | `/war-room` | `serve_war_room_html` |
| `GET` | `/war-room/locales/fa.patch.json` | `serve_fa_patch_json` |

### `/studio`

| Method | Path | Handler |
| --- | --- | --- |
| `GET` | `/studio/ux-profiles` | `studio::ux_profiles` |
| `POST` | `/studio/generate` | `studio::generate` |
| `GET` | `/studio/portfolio-catalog` | `studio::portfolio_catalog` |

### `/nation`

| Method | Path | Handler |
| --- | --- | --- |
| `GET` | `/nation/bills/{id}` | `nation::get_bill` |
| `POST` | `/nation/bills/{id}/votes` | `nation::cast_vote` |
| `POST` | `/nation/bills/{id}/close` | `nation::close_bill` |
| `POST` | `/nation/bills/{id}/execute` | `nation::execute_bill` |
| `POST` | `/nation/bills` | `nation::create_bill` |
| `GET` | `/nation/bills` | `nation::list_bills` |

### `/treasury`

| Method | Path | Handler |
| --- | --- | --- |
| `POST` | `/treasury/base/boost` | `chains::treasury_base_boost` |

### `/ai`

| Method | Path | Handler |
| --- | --- | --- |
| `GET` | `/ai/status` | `ai::status` |
| `POST` | `/ai/chat` | `ai::chat` |
| `GET` | `/ai/usage` | `ai::usage` |

### `/a2a`

| Method | Path | Handler |
| --- | --- | --- |
| `POST` | `/a2a/messages` | `agents::a2a_send` |
| `GET` | `/a2a/messages/{agent}` | `agents::a2a_inbox` |

### `/mcp`

| Method | Path | Handler |
| --- | --- | --- |
| `GET` | `/mcp/tools` | `agents::mcp_tools` |
| `POST` | `/mcp/invoke` | `agents::mcp_invoke` |

### `/.well-known`

| Method | Path | Handler |
| --- | --- | --- |
| `GET` | `/.well-known/agent-card.json` | `agents::agent_card` |

### `/neural-hud`

| Method | Path | Handler |
| --- | --- | --- |
| `GET` | `/neural-hud` | `serve_neural_hud_html` |

### `/locales`

| Method | Path | Handler |
| --- | --- | --- |
| `GET` | `/locales/fa.patch.json` | `serve_fa_patch_json` |

### Auth & Constant-Time Guards

- `require_admin` / `require_session` extractors gate every privileged route
  (`war_room.rs:369`, `hermes.rs:418/790/224`, admin surfaces).
- Secret comparison flows through `ct_eq` constant-time comparison in `verify_kian_key`
  (`crates/contracts/src/security.rs`) - no early-exit timing oracle on secret bytes.
- Bot webhooks are fail-closed: `BOT_DISABLED` 503 and `BOT_UNAUTHORIZED` 401 with
  constant-time comparison on the official secret header (`channels.rs`, `bot.rs`).

### Ledger & Fused Atomic Withdrawals

- Double-entry `Din` ledger: every movement posts balanced rows; `SUM(amount) == 0` is the
  structural invariant of the postings table.
- `apply_with_withdrawal_request` (`crates/db/src/store.rs`) fuses the balance debit and
  the withdrawal-request insert into a single `BEGIN IMMEDIATE` transaction on one
  connection - failure rolls back both legs atomically.

### Telemetry & Marketplace Gates

- Grok-Lab trajectories are dual-scrubbed: `scrub_secrets_dual` before persistence and
  `scrub_jsonl_export` before SFT/DPO export; `usable_for_training` is fail-closed on
  trace validation (`admin && trace_valid`).
- Publication runs through `MARKETPLACE_APPROVAL_THRESHOLD: u8 = 85` (`kian-domain`),
  enforced at the query layer - Mairon's 100-point product REA gate must score >= 85.
- Escrow release/refund ride the 8-state escrow machine with CAS optimistic locking and
  admin `releaseEscrow` / `refundEscrow` actions in the admin perimeter.

## Complete 76-Key Environment Specification (`P0 -> P6` priority order)

The hard contract is exactly 76 keys, index-locked `0..75` across `.env.example`,
`railway.env.example` and `MAIRON_ENV_SPEC` (`packages/config/src/index.ts`) - proven by
`python3 tools/check_env_parity.py` (exit 0). Keys appear below in the exact priority
order of `.env.example` (the P0 -> P6 lock). Committed tier chips are `P0` (69 core keys)
and `P2` (the 7 Gem 01 channel secrets); the declared tier ladder in `MAIRON_ENV_TIERS` is
`P0..P5`, and the server config Gate-2 lock references the `P0 -> P6` priority ordering.

| # | Key | Tier | Reader | Req | Secret | Description |
| --- | --- | --- | --- | --- | --- | --- |
| 0 | `KIAN_DATABASE_URL` | P0 | kernel | required | - | SQLite database path or URL of the kernel ledger |
| 1 | `KIAN_HOST` | P0 | kernel | required | - | Kernel bind host (default 127.0.0.1) |
| 2 | `KIAN_PORT` | P0 | kernel | required | - | Kernel bind port (default 8088) |
| 3 | `KIAN_SEED_DATABASE_PATH` | P0 | kernel | optional | - | Seed database baked into the deployment image |
| 4 | `KIAN_BACKUP_DIR` | P0 | kernel | optional | - | VACUUM INTO backup folder |
| 5 | `KIAN_KEEP_BACKUPS` | P0 | kernel | optional | - | Backup retention count (default 7) |
| 6 | `KIAN_ADMIN_KEY` | P0 | kernel | required | secret | Admin control-plane key; absent = admin endpoints fail closed |
| 7 | `KIAN_TRUST_PROXY` | P0 | kernel | optional | - | Trust X-Forwarded-For for rate limiting |
| 8 | `KIAN_CORS_ORIGIN` | P0 | kernel | required | - | Allowed browser origins, comma-separated |
| 9 | `KIAN_DEV_MODE` | P0 | kernel | optional | - | Developer mode gate (only 1/true/yes enables dev-login and faucet) |
| 10 | `OPENCODE_API_KEY` | P0 | kernel | optional | secret | Optional OpenCode Zen key (absent = Bearer public lane) |
| 11 | `KIAN_AI_BASE_URL` | P0 | kernel | optional | - | Default AI provider base URL |
| 12 | `KIAN_AI_API_KEY` | P0 | kernel | optional | secret | Default AI provider API key |
| 13 | `KIAN_AI_MODEL` | P0 | kernel | optional | - | Default AI model slug |
| 14 | `KIAN_AI_FALLBACK_MODEL` | P0 | kernel | optional | - | Fallback provider model slug |
| 15 | `KIAN_AI_FALLBACK_URL` | P0 | kernel | optional | - | Fallback provider base URL |
| 16 | `KIAN_AI_FALLBACK_KEY` | P0 | kernel | optional | secret | Fallback provider API key |
| 17 | `KIAN_AI_PRIMARY_URL` | P0 | kernel | optional | - | Primary provider base URL |
| 18 | `KIAN_AI_PRIMARY_KEY` | P0 | kernel | optional | secret | Primary provider API key |
| 19 | `KIAN_AI_PRIMARY_MODEL` | P0 | kernel | optional | - | Primary provider model slug |
| 20 | `KIAN_AI_SECONDARY_URL` | P0 | kernel | optional | - | Secondary provider base URL |
| 21 | `KIAN_AI_SECONDARY_KEY` | P0 | kernel | optional | secret | Secondary provider API key |
| 22 | `KIAN_AI_SECONDARY_MODEL` | P0 | kernel | optional | - | Secondary provider model slug |
| 23 | `KIAN_AI_TERTIARY_URL` | P0 | kernel | optional | - | Tertiary provider base URL |
| 24 | `KIAN_AI_TERTIARY_KEY` | P0 | kernel | optional | secret | Tertiary provider API key |
| 25 | `KIAN_AI_TERTIARY_MODEL` | P0 | kernel | optional | - | Tertiary provider model slug |
| 26 | `KIAN_AI_COARENA_URL` | P0 | kernel | optional | - | CoArena base URL |
| 27 | `KIAN_AI_COARENA_KEY` | P0 | kernel | optional | secret | CoArena pool key |
| 28 | `KIAN_AI_COARENA_KEYS` | P0 | kernel | optional | secret | CoArena pooled keys, comma-separated |
| 29 | `KIAN_AI_COARENA_MODELS` | P0 | kernel | optional | - | CoArena pooled models, comma-separated |
| 30 | `KIAN_AI_OPENROUTER_URL` | P0 | kernel | optional | - | OpenRouter base URL |
| 31 | `KIAN_AI_OPENROUTER_KEY` | P0 | kernel | optional | secret | OpenRouter pool key |
| 32 | `KIAN_AI_OPENROUTER_KEYS` | P0 | kernel | optional | secret | OpenRouter pooled keys, comma-separated |
| 33 | `KIAN_AI_OPENROUTER_MODELS` | P0 | kernel | optional | - | OpenRouter pooled models, comma-separated |
| 34 | `KIAN_AI_ROUTER9_URL` | P0 | kernel | optional | - | Router9 base URL |
| 35 | `KIAN_AI_ROUTER9_KEY` | P0 | kernel | optional | secret | Router9 pool key |
| 36 | `KIAN_AI_ROUTER9_KEYS` | P0 | kernel | optional | secret | Router9 pooled keys, comma-separated |
| 37 | `KIAN_AI_ROUTER9_MODELS` | P0 | kernel | optional | - | Router9 pooled models, comma-separated |
| 38 | `KIAN_AI_DAILY_TOKENS` | P0 | kernel | optional | - | Daily token budget across providers |
| 39 | `KIAN_BOT_TOKEN` | P0 | kernel | optional | secret | Telegram bot token; absent = Telegram identity disabled |
| 40 | `KIAN_BOT_WEBHOOK_SECRET` | P0 | kernel | optional | secret | Telegram webhook secret token |
| 41 | `KIAN_MINIAPP_URL` | P0 | kernel | optional | - | Mini-app base URL used in bot deep links |
| 42 | `KIAN_KERNEL_URL` | P0 | kernel | optional | - | Kernel origin used by server-side clients |
| 43 | `NEXT_PUBLIC_KIAN_API` | P0 | web | optional | - | Kernel API base exposed to the browser clients |
| 44 | `NEXT_PUBLIC_TELEGRAM_BOT_USERNAME` | P0 | web | optional | - | Bot username for deep links in the Web OS |
| 45 | `KIAN_TON_TREASURY` | P0 | kernel | optional | - | TON treasury address for deposit proofs |
| 46 | `KIAN_TON_TO_DIN` | P0 | kernel | optional | - | TON to Din conversion rate (default 1000) |
| 47 | `KIAN_USDT_TO_DIN` | P0 | kernel | optional | - | USDT to Din conversion rate (default 1000) |
| 48 | `KIAN_TREASURY_TRX` | P0 | kernel | optional | - | Per-chain treasury address: TRX |
| 49 | `KIAN_TREASURY_SOL` | P0 | kernel | optional | - | Per-chain treasury address: SOL |
| 50 | `KIAN_TREASURY_TON` | P0 | kernel | optional | - | Per-chain treasury address: TON |
| 51 | `KIAN_TREASURY_BSC` | P0 | kernel | optional | - | Per-chain treasury address: BSC |
| 52 | `KIAN_NATION_QUORUM` | P0 | kernel | optional | - | Parliament quorum for bill execution (default 3) |
| 53 | `KIAN_SESSION_TTL_HOURS` | P0 | kernel | optional | - | Bearer session TTL in hours (default 168) |
| 54 | `KIAN_RATE_LIMIT` | P0 | kernel | optional | - | Requests per 60-second window per identity (default 120) |
| 55 | `RUST_LOG` | P0 | deployment | optional | - | Rust tracing filter for the kernel process |
| 56 | `RAILPACK_CARGO_WORKSPACE` | P0 | deployment | optional | - | Railpack cargo workspace root for the deploy builder |
| 57 | `NEXT_PUBLIC_SITE_URL` | P0 | web | optional | - | Web OS canonical site URL for metadata |
| 58 | `NEXT_PUBLIC_KIAN_URL` | P0 | web | optional | - | Legacy web client kernel origin alias |
| 59 | `NEXT_PUBLIC_KERNEL_URL` | P0 | web | optional | - | Kernel origin exposed to the browser clients |
| 60 | `KIAN_STUDIO_DEFAULT_TIER` | P0 | kernel | optional | - | Default studio cognitive tier for the studio lane |
| 61 | `KIAN_STUDIO_MAX_ARTIFACT_BYTES` | P0 | kernel | optional | - | Studio artifact size cap on the wire |
| 62 | `KIAN_PORTFOLIO_CATALOG_PATH` | P0 | kernel | optional | - | Storefront portfolio catalog path |
| 63 | `KIAN_STUDIO_STOREFRONT_DEFAULT_XTR` | P0 | kernel | optional | - | Default XTR storefront price for studio products |
| 64 | `KIAN_QUANT_DEFAULT_BARS` | P0 | kernel | optional | - | Default bar count for the causal backtest lane |
| 65 | `KIAN_QUANT_DEFAULT_SEED` | P0 | kernel | optional | - | Deterministic default seed for the causal backtest |
| 66 | `KIAN_QUANT_MAX_LIST` | P0 | kernel | optional | - | Max persisted strategies listed per request |
| 67 | `KIAN_GENOME_ROOT_PATH` | P0 | kernel | optional | - | OMNI-MODEL-GENOME root directory for the genome loader |
| 68 | `KIAN_MONOPOLY_MAX_LIST` | P0 | kernel | optional | - | Max genome rows listed per request |
| 69 | `MAIRON_TELEGRAM_WEBHOOK_SECRET` | P2 | channels | optional | secret | Telegram webhook signature secret |
| 70 | `MAIRON_DISCORD_PUBLIC_KEY` | P2 | channels | optional | secret | Discord Ed25519 public key for webhook signatures |
| 71 | `MAIRON_SLACK_SIGNING_SECRET` | P2 | channels | optional | secret | Slack request signing secret |
| 72 | `MAIRON_LARK_ENCRYPT_KEY` | P2 | channels | optional | secret | Lark encrypt key for webhook callbacks |
| 73 | `MAIRON_WHATSAPP_APP_SECRET` | P2 | channels | optional | secret | WhatsApp Cloud API app secret (HMAC verify) |
| 74 | `MAIRON_WHATSAPP_VERIFY_TOKEN` | P2 | channels | optional | secret | WhatsApp meta subscription verify token |
| 75 | `MAIRON_WEBHOOK_SECRET` | P2 | channels | optional | secret | Generic webhook HMAC secret |


## Base Mainnet (Chain ID 8453) Smart Contracts & `D1..D7` Remediation Matrix

Deterministic static verification (GoPlus Security API v2 + TokenSniffer invariants) -
overall score **100/100**, all under `solc 0.8.24`. Settlement assets: native
USDC `0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913` (6 decimals), `ZeroXKiaToken` ($0xKIA,
18 decimals) and Base native ETH (18 decimals, `msg.value`). Chain guard: 8453 canonical /
84532 rehearsal.

| Contract | Static score | Settlement assets |
| --- | --- | --- |
| `ZeroXKiaToken.sol` | `100/100` | $0xKIA |
| `KiaBaseEscrowTreasury.sol` | `100/100` | Base native ETH, 0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913, ZeroXKiaToken |
| `KianSovereignTreasury.sol` | `100/100` | Base native ETH, 0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913, ZeroXKiaToken |
| `KianSovereignTreasury8453.sol` | `100/100` | Base native ETH, 0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913, ZeroXKiaToken |

### `D1..D7` Remediation Matrix (7 findings closed)

| Finding | Applied in | Remediation |
| --- | --- | --- |
| `D4` | `KiaBaseEscrowTreasury.sol`, `KiaBaseEscrowTreasury.sol`, `KiaBaseEscrowTreasury.sol`, `KianSovereignTreasury.sol`, `KianSovereignTreasury.sol` | replay protection ------------------------------------- |
| `D2` | `KiaBaseEscrowTreasury.sol`, `KianSovereignTreasury.sol` | self-fee exemption: the treasury never charges itself the |
| `D1` | `KiaBaseEscrowTreasury.sol`, `KianSovereignTreasury.sol` | an ERC-20 settlement must never carry native ETH: an |
| `D5` | `KiaBaseEscrowTreasury.sol`, `KianSovereignTreasury.sol` | the token address must actually be a contract; an EOA |
| `D3` | `KianSovereignTreasury.sol` | the creator leg has a real beneficiary or it is burned. |
| `D6` | `ZeroXKiaToken.sol`, `ZeroXKiaToken.sol` | live supply: TOTAL_SUPPLY minus every burned unit. |
| `D7` | `ZeroXKiaToken.sol`, `ZeroXKiaToken.sol` | the canonical deployment artifact binds to Base itself; |

Deterministic invariants asserted against the committed sources: honeypot false, mintable
false (no post-constructor mint path), no ownership reclaim, no blacklist, no transfer
pause, zero buy/sell tax, `ReentrancyGuard` on external state-changing entrypoints, EIP-2
permit hardening (v/low-s) with fork-safe EIP-712 separator recomputation.

## Build, Verify & Deploy Runbook

### Prerequisites

```bash
# Rust - pinned by rust-toolchain.toml (1.100.0, minimal profile, clippy + rustfmt)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
# Node 20+ with pnpm (packageManager: pnpm@9.15.9 - corepack honors it)
corepack enable
```
### 1. Kernel build & pedantic gate

```bash
cargo build --release -p kian-server      # target/release/kian-server
cargo build --profile release-ultra -p kian-server   # opt-in fat-LTO size profile
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings   # 0 warnings
cargo test --workspace                    # 1,128 passed / 0 failed / 3 ignored
```
### 2. Monorepo: typecheck, lint, split-perimeter builds

```bash
pnpm install --frozen-lockfile
pnpm typecheck    # 6/6 tasks
pnpm lint         # 8/8 tasks
pnpm build        # 3x Next.js 14 standalone: apps/web, apps/miniapp, apps/admin
```
### 3. Docker multi-stage (locales parity)

```bash
docker build -t mairon-kernel .
# Dockerfile copies the locales/ archive (stage parity); .dockerignore strips
# vault/, frontend/, history/ from the context so Railway compiles only the
# production-hardened kernel surface.
```
### 4. Release exposure audit (4 targets, fail-closed)

The self-contained in-repo scanner `tools/rea/bin/rea` is PATH-prepended by the driver
scripts, so cold clones need no globally installed binary. It sweeps byte-level for
source maps, PEM key material, live token formats (`ghp_*`, `sk-live-*`, `xoxb-*`) and
secret env files at `--fail_on low`:

```bash
node tools/rea/release-exposure.mjs
# kernel  target/release/kian-server
# admin   apps/admin/.next/standalone
# web     apps/web/.next/standalone
# miniapp apps/miniapp/.next/standalone
```
### 5. The 45/45 fail-closed gate

```bash
node tools/rea/step6-gate.mjs
# exit 0 = 45/45 PASS; exit 3 = any row red (fail-closed, no pass-open loophole)
# report: docs/rea/step6-m6-gate-report.txt
# check #45 (Seal v8.1): deny.toml policy integrity - MPL-2.0 +
#   Apache-2.0 WITH LLVM-exception licenses, RUSTSEC 2026-0543/0592/0620
#   ratchets with technical rationale, and cargo deny check exit 0 when
#   cargo-deny is installed
```
### 6. Env parity + manifest reseal

```bash
python3 tools/check_env_parity.py         # 76/76, exit 0
python3 scripts/gen_manifest.py           # regenerate MANIFEST.txt (Seal v8.3)
python3 scripts/gen_manifest.py --validate  # 734/734 SHA-256 OK, 0 mismatch, 0 missing
```
### 7. Physical Android limb (Gem 08)

```bash
cargo test -p kian-tooling   # android limb bounded-parsing tests
# crates/tooling/src/android_limb.rs parses bounded UIAutomator XML hierarchies
# host-side; the device never talks to the kernel directly.
```

## Seal v8.3 Verification Evidence - Railway production boot hotfix

Incident: a Railway `/data/kian.db` volume seeded from an older image carried a stale
`_sqlx_migrations.checksum` blob for migration 1; `sqlx::migrate!` refused the boot with
«migration 1 was previously applied but has been modified» and the container
crash-looped. Root cause: reconciliation was opt-in (`KIAN_RECONCILE_MIGRATION_CHECKSUMS=true`)
and the Railway boot never opted in.

- `V3Store::migrate()` now runs `reconcile_sqlx_checksums` UNCONDITIONALLY before
  `sqlx::migrate!().run(...)` - on every open/migration entrypoint (the single choke
  point covers `kian-server` boot and all tooling). The opt-in flag and the env gate
  were removed (`Seal v8.3`).
- Regression test `railway_volume_stale_checksum_heals_on_default_boot`
  (`crates/db/src/integration_tests.rs`): copies `seed/kian-production.db` to a temp
  volume, corrupts the recorded blob of migration 1 (the exact incident state), proves
  the stock migrator rejects it, then proves the DEFAULT boot path heals all 14 blobs
  to the embedded SHA-384 checksums with `Ok(())` and every seed invariant intact
  (466 citizens, `SUM(amount) == 0`).
- `seed/kian-production.db` verified checksum-synced: all 14 recorded SHA-384 blobs
  byte-identical to `hashlib.sha384(file).digest()` of the embedded migrations (the
  sync script is idempotent and left the seed untouched); invariants 466 citizens,
  20 products, 334 KbEntry skills, 24 War-Room ticks, 108 escrows, `SUM(amount) == 0`
  all hold.
- `start-railway.sh`: `DB_PATH` normalization collapses repeated leading slashes
  (`file:///data/kian.db` now logs and boots as `/data/kian.db`), and the operator-only
  `KIAN_FORCE_RESEED=1` flag overwrites the volume DB from the seed image.
- `cargo test -p kian-db`: **58 passed / 0 failed** (57 + the new heal regression test).
- Workspace totals stand at **1,128 passed / 0 failed / 3 ignored** (per-crate gate pins
  re-pinned in `tools/rea/step6-gate.mjs`).
- `python3 tools/check_env_parity.py`: **76/76**, exit 0 (this seal).
- `node tools/rea/release-exposure.mjs`: **4/4 CLEAN**, `0/0/0/0` at `--fail_on low` (this seal).
- `python3 scripts/gen_manifest.py`: **734/734 SHA-256 OK**, 0 mismatch, 0 missing (this seal).
- `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings`:
  clean (this seal).
- Seal v8.2 evidence (`134/0` kian-ai `concat!()` hardening, 45/45 gate) remains sealed
  at `aa9df5d`; no gate input regressed in v8.3.

## Documentation Map

- `setup.html` - the self-contained interactive Sovereign Setup, Architecture & Operations
  Portal (telemetry header, 5 tabs, live search, copyable cURL, WebCrypto .env builder).
- `MANIFEST.txt` - SHA-256 seal over every tracked file, regenerated by
  `scripts/gen_manifest.py`.
- `docs/rea/` - step-6 gate reports. `docs/adr/`, `docs/api/`, `docs/dna/`, `docs/runbooks/`
  - architecture and operations records.
- `KIA-BRAIN-OS/` - the Creator DNA constitution (`01_DNAme.md` ... `16_QUAD_MODEL_GENOME
  _AND_BASE_TREASURY.md`).
- `REA_FINAL_VERDICT.json` / `rea-scorecard.json` - machine-readable seal state with the
  `[EXEC_WEIGHT]` lineage table.

## MAIRON Distributions (v0.3.0)

The MAIRON personal coding agent ships in three native builds — no API keys, fully local.
v0.3.0 replaces the simple shell with the full **Claude-style MAIRON UI** (6 themes,
16:9 desktop + 9:16 mobile surfaces with an in-app switch), 0xAlpha / 0xKia / 0xMairon
model lanes, and a BYOK panel. UI source lives in [`mairon-ui/`](./mairon-ui).

| Version | Path | Artifact |
| --- | --- | --- |
| **Terminal** (Rust CLI) | [`terminal/`](./terminal) | `terminal/artifacts/MAIRON-Code.exe` |
| **Android** (WebView + native Java engine) | [`android/`](./android) | `android/artifacts/MAIRON-Android-v0.3.0.apk` |
| **Windows Desktop** (Electron) | [`desktop/`](./desktop) | `desktop/artifacts/MAIRON-Code-Setup-0.3.0.exe` |

The portable (no-installer) Windows build is attached to the
[**v0.3.0 GitHub Release**](../../releases) (it exceeds the 100 MB git blob limit).

## License & Sovereignty

Released under the **MIT License** - see [`LICENSE`](./LICENSE)
(`Copyright (c) 2026 KiaAgentX`).

Architected and forged by **Kia (`@KiaAgentX`)** under the **`KIA-BRAIN-OS`** Sovereign
Architecture Doctrine - every release must pass the REA gates honestly, or it does not
ship.
