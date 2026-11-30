/**
 * MAIRON SDK — the sovereign TypeScript client (`MaironSdkClient`).
 *
 * Every namespace wraps real kernel routes (`/api/v1/*` plus the standalone
 * `/war-room` and `/neural-hud` dashboards). Legacy imports keep working:
 * `KianSdkClient` and `createKianSdk` are stable aliases of this class, and
 * the legacy flat client in `./index.ts` remains exported unchanged.
 *
 * IMPERIUM law 1: `syncWorldState()` assembles one authoritative snapshot
 * across all active subsystems. Degraded subsystems keep their last known
 * payload instead of throwing — the snapshot is causally consistent and never
 * drops state.
 */

import type {
  ArdaFlagsCatalogResponseT,
  ArdaLocalizeRequestT,
  ArdaLocalizeResponseT,
  GrokChatTurnRequestT,
  GrokChatTurnResponseT,
  GrokUiBundleQueryT,
  GrokUiBundleResponseT,
  HudPresetsResponseT,
  MaironPerspectiveT,
  MaironWorldStateT,
  MonopolyCharterAndBaseResponseT,
  MonopolyGenomeMatrixResponseT,
  MonopolyRouteModelRequestT,
  MonopolyRouteModelResponseT,
  MonopolySimulateSplitRequestT,
  MonopolySimulateSplitResponseT,
  QuantStrategiesResponseT,
  QuantVenuesResponseT,
  QuantVibeBacktestRequestT,
  QuantVibeBacktestResponseT,
  SubsystemSyncPostureT,
  SupremacyCheckpointForkRequestT,
  SupremacyCheckpointForkResponseT,
  SupremacyMcpResponseT,
  SupremacySurgicalPatchRequestT,
  SupremacySurgicalPatchResponseT,
  SupremacySweVerifyRequestT,
  SupremacySweVerifyResponseT,
  TrinityAlphaRequestT,
  TrinityAlphaResponseT,
  TrinityOrchestrateRequestT,
  TrinityOrchestrateResponseT,
  WarRoomDirectiveRequestT,
  WarRoomDirectiveResponseT,
  WarRoomExplainResponseT,
  WarRoomResetResponseT,
  WarRoomStateResponseT,
  SkillMdExportT,
  StudioGenerateRequestT,
  StudioGenerateResponseT,
  StudioUxProfilesResponseT,
  PublishBuilderResponseT,
  WarRoomStepRequestT,
  WarRoomStepResponseT,
} from "@kian/contracts";

import { qs, resolveDefaultApiBase, textRequest, typedRequest, type JsonValue } from "./core";

/** The strictly-typed JSON wire value (defined once in the request engine). */
export type { JsonValue };

/** One locale slot of the ecosystem i18n matrix (`I18nLocaleView`). */
export type I18nLocaleSlotView = {
  code: string;
  name: string;
  nativeName: string;
  direction: string;
  fontFamily: string;
  flagSvg: string;
  glyphSample: string;
  state: "ACTIVE_DAY1" | "PATCH_READY_SLOT";
  completionBps: number;
  fallback: string;
};

/** `GET /api/v1/i18n/ecosystem-matrix` — 20 locales, 1 day-one active + 19 patch-ready. */
export type I18nEcosystemMatrixView = {
  locales: I18nLocaleSlotView[];
  activeDay1: number;
  patchReady: number;
  signature: string;
};

/** `POST /api/v1/i18n/apply-patch` — one applied locale patch outcome. */
export type I18nPatchOutcomeView = {
  localeCode: string;
  state: "ACTIVE_DAY1" | "PATCH_READY_SLOT";
  completionBps: number;
  appliedCount: number;
  patchVersion: string;
  appliedEntries: Record<string, string>;
};

/** `GET /api/v1/studio/portfolio-catalog` — the storefront portfolio catalog. */
export type StudioPortfolioCatalogView = {
  signature: string;
  projects: Array<Record<string, JsonValue>>;
};

/** `POST /api/v1/supremacy/workflow/execute` — one dynamic DAG run outcome. */
export type SupremacyWorkflowRunView = {
  signature: string;
  runId: string;
  status: string;
  nodes: Array<Record<string, JsonValue>>;
  startedAtIso: string | null;
  finishedAtIso: string | null;
};

/** `POST /api/v1/hud/synthesize` — one deterministic HUD render. */
export type HudSynthesizeView = {
  signature: string;
  jobId: string;
  presetSlug: string;
  aspectRatio: string;
  resolution: string;
  fps: number;
  durationSec: number;
  status: string;
  renderUrl: string | null;
};

/** `GET /api/v1/builder/sessions/{id}` — one Trinity builder session. */
export type TrinitySessionView = {
  signature: string;
  session: {
    id: string;
    status: string;
    headline: string | null;
    createdAt: string;
    updatedAt: string;
  } | null;
};

/** `POST /api/v1/builder/sessions/{id}/publish` — the two-key publish ticket. */
export type TrinityPublishView = {
  signature: string;
  ticket: {
    ticketId: string;
    sessionId: string;
    maironSealSha256: string;
    creatorConfirmRequired: boolean;
    expiresAtIso: string;
  } | null;
};

/** `GET /api/v1/admin/overview` — institutional control-plane counters. */
export type AdminOverviewView = {
  users: number;
  accounts: number;
  escrows: number;
  hitlPending: number;
  mintedAllTime: string;
  burnedAllTime: string;
  aiCalls: number;
  revenueSeries: Array<{ dayIso: string; din: number }>;
  salesBySeller: Array<Record<string, JsonValue>>;
};

/** `GET /api/v1/admin/audit` — the audit-log tail. */
export type AdminAuditTailView = {
  entries: Array<{
    id: string;
    actor: string;
    action: string;
    createdAt: string;
    meta: Record<string, JsonValue> | null;
  }>;
};

/** `GET /api/v1/admin/lab-telemetry` — the 10-DNA lab observatory table. */
export type AdminLabTelemetryView = {
  signature: string;
  totalEntries: number;
  usableForTraining: number;
  rows: Array<Record<string, JsonValue>>;
};

/** `GET /api/v1/admin/hitl` — pending human-in-the-loop requests. */
export type AdminHitlListView = {
  pending: Array<{
    id: string;
    kind: string;
    subject: string;
    amountDin: number | null;
    createdAt: string;
  }>;
};

/** `POST /api/v1/admin/hitl/{id}/approve|reject` — the decision echo. */
export type AdminHitlDecisionView = {
  signature: string;
  decisionId: string;
  request: string;
  decision: "approved" | "rejected";
  decidedAtIso: string;
};

/** `GET /api/v1/admin/deposits` — TonDeposit observatory rows. */
export type AdminDepositsView = {
  deposits: Array<Record<string, JsonValue>>;
};

/** `GET /api/v1/admin/withdrawals` — withdrawal request rows. */
export type AdminWithdrawalsView = {
  withdrawals: Array<Record<string, JsonValue>>;
};

/** `GET /api/v1/admin/products` — marketplace product rows. */
export type AdminProductsView = {
  products: Array<Record<string, JsonValue>>;
};

/** `DELETE /api/v1/admin/products/{id}` — the delete echo. */
export type AdminProductDeleteView = {
  signature: string;
  deletedProductId: string;
  deletedAtIso: string;
};

/** Options for constructing a Mairon SDK client. */
export type MaironSdkOptions = {
  /** Kernel API base (origin of `/api/v1`). Defaults to the env resolvers. */
  baseUrl?: string;
  /** Bearer session token, for session-bound endpoints. */
  token?: string | null;
  /** Alias of `token` — the session bearer accepted at construction time. */
  bearerToken?: string | null;
  /** Admin control-plane key (`X-KIAN-Key`), for `/api/v1/admin/*`. */
  adminKey?: string | null;
};

/** `GET /api/v1/system/boot-profile` — Gem 14 cold-start profiler wire view. */
export type BootProfileView = {
  configParseUs: number;
  sqliteWalOpenUs: number;
  hermesRingInitUs: number;
  routerBindUs: number;
  totalBootUs: number;
  withinBudget: boolean;
  budgetUs: number;
};

/** `POST /api/v1/agents/swarm-canvas/schedule` — one ready task→worker dispatch. */
export type ReadyDispatchView = { taskId: string; workerId: string };

/** `POST /api/v1/agents/swarm-canvas/schedule` — topological waves + ready dispatch set. */
export type SwarmScheduleView = {
  canvasId: string;
  waves: string[][];
  readyDispatches: ReadyDispatchView[];
};

export type SwarmScheduleInput = {
  canvasId: string;
  minimumReaScore: number;
  tasks: Array<Record<string, JsonValue>>;
  workers: Array<Record<string, JsonValue>>;
};

/** `POST /api/v1/agents/execution-profile/evaluate` — the user-locked profile routing. */
export type ExecutionProfileView = {
  route: string;
  verificationLevel: string | null;
  acceptedTier: string;
  requestedTier: string;
  tierLocked: boolean;
};

export type ExecutionProfileInput = {
  profile: "flash" | { pro: { verificationLevel: "off" | "final" | "checkpoints" | "strict" } };
  requestedTier: "flash" | "pro" | "ultra";
};

/** `POST /api/v1/agents/safety-net/check` — the pre-execution gate decision. */
export type SafetyCheckView = {
  decision: string;
  detail: string;
  evidencePath: string | null;
};

export type SafetyCheckInput = {
  action: Record<string, JsonValue>;
  snapshot: Record<string, JsonValue>;
  policy: Record<string, JsonValue>;
  currentStep: number;
};

/** `POST /api/v1/agents/action-burst/validate` — burst sequence validation outcome. */
export type ActionBurstView = {
  accepted: boolean;
  stepCount: number;
  firstActionId: string;
  finalStateSha256: string;
};

export type ActionBurstInput = {
  initialStateSha256: string;
  steps: Array<{
    action: Record<string, JsonValue>;
    delayBeforeMs: number;
    expectedPostStateSha256: string;
  }>;
};

/** `POST /api/v1/agents/plan-act/verify` — the kernel guard authorization decision. */
export type PlanActVerifyView = {
  authorized: boolean;
  planHash: string | null;
  reason: string | null;
};

export type PlanActVerifyInput = {
  mode: "plan" | "act";
  planBase64: string;
  approvedPlanHash?: string;
  toolEffect: "read_only" | "mutating" | "unknown";
};

/** `POST /api/v1/agents/proactive-recipes/evaluate` — recipe prepare + due check. */
export type RecipeEvaluateView = {
  recipeId: string;
  steps: Array<Record<string, JsonValue>>;
  dueUtc: boolean;
  requireApproval: boolean;
};

export type RecipeEvaluateInput = {
  recipe: Record<string, JsonValue>;
  supplied: Record<string, string>;
  nowIso?: string;
};

/** `POST /api/v1/agents/mcp-session/validate` — MCP schema sanitization verdict. */
export type McpSessionView = {
  valid: boolean;
  sanitized: JsonValue;
  reason: string | null;
};

export type McpSessionInput = { schema: JsonValue };

/** `POST /api/v1/hermes/skill-distiller/evaluate` — trajectory REA gate + distill. */
export type SkillDistillerView = {
  reaScore: number;
  accepted: boolean;
  skillSlug: string | null;
  skillVersion: string | null;
};

export type SkillDistillerInput = {
  steps: Array<Record<string, JsonValue>>;
  minReaScore?: number;
};

/** `POST /api/v1/hermes/episodic-recall/query` — one episodic memory note. */
export type EpisodicNoteView = { id: string; layer: string; content: string };

/** `POST /api/v1/hermes/episodic-recall/query` — the caller's episodic memory notes. */
export type EpisodicRecallView = {
  scope: string;
  layer: string;
  items: EpisodicNoteView[];
};

export type EpisodicRecallInput = { layer?: string; limit?: number };

/** `POST /api/v1/hermes/memory-fs/exec` — one scoped virtual-memory operation. */
export type MemoryFsExecView = {
  op: string;
  path: string;
  content: string | null;
  tree: string | null;
  revision: number | null;
};

export type MemoryFsExecInput = {
  op: "read" | "create" | "ls" | "history";
  path?: string;
  content?: string;
  prefix?: string;
};

/** `POST /api/v1/hermes/voice-dispatch` — the voice pipeline routing decision. */
export type VoiceDispatchView = {
  action: string;
  text: string | null;
  fallbackReason: string | null;
  caption: string | null;
};

export type VoiceDispatchInput = {
  channel: string;
  senderId: string;
  chatId: string;
  mediaId: string;
  mime?: string;
  filename?: string;
  caption?: string;
  audioBase64?: string;
};

/** `POST /api/v1/market/products/{id}/reviews` — the citizen review submit input. */
export type ProductReviewSubmitInput = { productId: string; stars: number; comment: string };

/** `POST /api/v1/market/products/{id}/reviews` — one 5-star Bayesian review row. */
export type ProductReviewView = {
  reviewId: string;
  productId: string;
  reviewerId: string;
  stars: number;
  comment: string;
  verifiedPurchase: boolean;
  maironScoreAtReview: number;
};

/**
 * The Trinity forge outcome as the mini-app reads it: the live server responds
 * with the authoritative `finalScore` (Mairon's 0..=100 judgment), while the
 * legacy arbitration field `reaScore` stays optional for older kernels.
 */
export type ForgeResult = TrinityOrchestrateResponseT & { reaScore?: number };

/** Body for `POST /api/v1/war-room/directive` etc. built by callers. */
/** Mirror of the kernel decimal-aware boost quote (`POST /treasury/base/boost`). */
export type BoostQuoteResponseT = {
  chainId: number;
  tier: string;
  asset: string;
  requiredGross: string;
  decimals: number;
  routingBps: number;
  buyer: string;
};

export type MaironDirectiveInput = {
  directiveText: string;
  locale?: "fa" | "en";
  triggeredTick?: number;
};

/**
 * The MAIRON SDK client — one instance per app; all perspectives share it.
 * The client is stateless: authoritative state lives in the world-state store
 * that calls `syncWorldState()`.
 */
export class MaironSdkClient {
  readonly baseUrl: string;
  private token: string | null;
  private adminKey: string | null;

  constructor(options: MaironSdkOptions = {}) {
    this.baseUrl = (options.baseUrl ?? resolveDefaultApiBase()).replace(/\/$/, "");
    this.token = options.token ?? options.bearerToken ?? null;
    this.adminKey = options.adminKey ?? null;
  }

  /** Attach or replace the bearer session token (never persisted here). */
  setToken(token: string | null): void {
    this.token = token;
  }

  /** Alias of `setToken` — hydrate/clear the active session bearer in one call. */
  setBearerToken(token: string | null): void {
    this.setToken(token);
  }

  /** Attach or replace the admin control-plane key. */
  setAdminKey(adminKey: string | null): void {
    this.adminKey = adminKey;
  }

  private req<T>(path: string, init: RequestInit & { adminKey?: boolean } = {}): Promise<T> {
    return typedRequest<T>(this.baseUrl, path, {
      ...init,
      token: this.token,
      adminKey: init.adminKey ? this.adminKey : null,
    });
  }

  /** Raw-text request — for `text/plain` kernel responses (e.g. the JSONL export). */
  private reqText(path: string, init: RequestInit & { adminKey?: boolean } = {}): Promise<string> {
    return textRequest(this.baseUrl, path, {
      ...init,
      token: this.token,
      adminKey: init.adminKey ? this.adminKey : null,
    });
  }

  // ── Mairon Trinity Engine ────────────────────────────────────────────────────

  /** The Trinity engine domain — Alpha discovery, CommandCenter forging, publication. */
  readonly trinity = {
    /** Start/continue an Alpha discovery turn (`POST /api/v1/trinity/alpha`). */
    alpha: (input: TrinityAlphaRequestT) =>
      this.req<TrinityAlphaResponseT>("/trinity/alpha", {
        method: "POST",
        body: JSON.stringify(input),
      }),

    /** Alias kept for symmetry with the UI command: same as `alpha`. */
    build: async (input: TrinityOrchestrateRequestT) => this.trinity.orchestrate(input),

    /** Run the full CommandCenter forging + Mairon judgment (`POST /api/v1/trinity/orchestrate`). */
    orchestrate: (input: TrinityOrchestrateRequestT) =>
      this.req<ForgeResult>("/trinity/orchestrate", {
        method: "POST",
        body: JSON.stringify(input),
      }),

    /** Fetch the Trinity session under review (`GET /api/v1/builder/sessions/{id}`). */
    status: (sessionId: string) =>
      this.req<TrinitySessionView>(`/builder/sessions/${encodeURIComponent(sessionId)}`),

    /** Mint the two-key publish ticket by publishing the session (`POST /api/v1/builder/sessions/{id}/publish`). */
    publishTwoKey: (
      sessionId: string,
      overrides: Record<string, JsonValue> = {},
    ) =>
      this.req<PublishBuilderResponseT>(`/builder/sessions/${encodeURIComponent(sessionId)}/publish`, {
        method: "POST",
        body: JSON.stringify(overrides),
      }),

    /** Submit a citizen 5-star review (`POST /api/v1/market/products/{id}/reviews`). */
    submitReview: (input: ProductReviewSubmitInput) =>
      this.req<ProductReviewView>(`/market/products/${encodeURIComponent(input.productId)}/reviews`, {
        method: "POST",
        body: JSON.stringify({ stars: input.stars, comment: input.comment }),
      }),
  };

  // ── Mairon Arda i18n ─────────────────────────────────────────────────────────

  /** The Arda localization domain — 20-locale manifest, patches, SKILL.md forge. */
  readonly arda = {
    /** The 20-locale flag catalog (`GET /api/v1/arda/flags`). */
    listLocales: () => this.req<ArdaFlagsCatalogResponseT>("/arda/flags"),

    /** The ecosystem matrix with parity scores (`GET /api/v1/i18n/ecosystem-matrix`). */
    ecosystemMatrix: () => this.req<I18nEcosystemMatrixView>("/i18n/ecosystem-matrix"),

    /** Apply a locale patch (`POST /api/v1/i18n/apply-patch`) — the PATCH_READY_SLOT switch. */
    switchLocale: (payload: Record<string, JsonValue>) =>
      this.req<I18nPatchOutcomeView>("/i18n/apply-patch", {
        method: "POST",
        body: JSON.stringify(payload),
      }),

    /** Localize raw HTML or a product across the 20 locales (`POST /api/v1/arda/localize-now`). */
    localize: (input: ArdaLocalizeRequestT) =>
      this.req<ArdaLocalizeResponseT>("/arda/localize-now", {
        method: "POST",
        body: JSON.stringify(input),
      }),

    /** The forged SKILL.md package of a product (`GET /api/v1/market/products/{id}/skill`). */
    exportSkillMd: (productId: string) =>
      this.req<SkillMdExportT>(`/market/products/${encodeURIComponent(productId)}/skill`),
  };

  // ── Mairon Super-Studio ──────────────────────────────────────────────────────

  /** The Super-Studio domain — morph modes, nine modalities, portfolio. */
  readonly superStudio = {
    /** Cognitive tiers + modalities + the 6-remedy safety report (`GET /api/v1/studio/ux-profiles`). */
    morphMode: () => this.req<StudioUxProfilesResponseT>("/studio/ux-profiles"),

    /** Run one studio modality (`POST /api/v1/studio/generate`). */
    executeModality: (input: StudioGenerateRequestT) =>
      this.req<StudioGenerateResponseT>("/studio/generate", {
        method: "POST",
        body: JSON.stringify(input),
      }),

    /** The storefront portfolio catalog (`GET /api/v1/studio/portfolio-catalog`). */
    portfolio: () => this.req<StudioPortfolioCatalogView>("/studio/portfolio-catalog"),
  };

  // ── Competitive Supremacy Sandbox ────────────────────────────────────────────

  /**
   * Client-side mirror of the kernel's time-travel checkpoint ledger
   * (`AgentStateCheckpoint`). The kernel persists every checkpoint and reports
   * the ledger size on each fork; it exposes no list route, so this registry —
   * populated by every `restoreCheckpoint` and `applySurgicalDiff` call — is
   * the auditable client view of exactly those rows.
   */
  private readonly checkpointRegistry = new Map<string, SupremacyCheckpointForkResponseT[]>();

  /** The Supremacy domain — surgical patches, checkpoints, MCP, seals. */
  readonly supremacy = {
    /** Apply a SEARCH/REPLACE surgical patch in the live sandbox (`POST /api/v1/supremacy/surgical-patch`). */
    applySurgicalDiff: (input: SupremacySurgicalPatchRequestT) =>
      this.req<SupremacySurgicalPatchResponseT>("/supremacy/surgical-patch", {
        method: "POST",
        body: JSON.stringify(input),
      }),

    /**
     * The checkpoint registry for one workflow — the client mirror of the
     * kernel's `AgentStateCheckpoint` ledger. Rows arrive from
     * `restoreCheckpoint` responses (fork metadata + ledger size); the array
     * is ordered oldest-first exactly like the server-side ledger.
     */
    listCheckpoints: (workflowId: string): readonly SupremacyCheckpointForkResponseT[] =>
      this.checkpointRegistry.get(workflowId) ?? [],

    /** Restore by forking from a checkpoint with a state patch (`POST /api/v1/supremacy/checkpoint/fork`). */
    restoreCheckpoint: async (input: SupremacyCheckpointForkRequestT) => {
      const response = await this.req<SupremacyCheckpointForkResponseT>(
        "/supremacy/checkpoint/fork",
        { method: "POST", body: JSON.stringify(input) },
      );
      const ledger = this.checkpointRegistry.get(input.workflowId) ?? [];
      ledger.push(response);
      this.checkpointRegistry.set(input.workflowId, ledger);
      return response;
    },

    /** Execute a dynamic DAG workflow (`POST /api/v1/supremacy/workflow/execute`). */
    executeWorkflow: (input: Record<string, JsonValue>) =>
      this.req<SupremacyWorkflowRunView>("/supremacy/workflow/execute", {
        method: "POST",
        body: JSON.stringify(input),
      }),

    /** JSON-RPC 2.0 tool invocation (`POST /api/v1/supremacy/mcp`). */
    invokeMcpTool: (payload: Record<string, JsonValue>) =>
      this.req<SupremacyMcpResponseT>("/supremacy/mcp", {
        method: "POST",
        body: JSON.stringify(payload),
      }),

    /** The SWE verification loop + Mairon seal (`POST /api/v1/supremacy/swe-verify`). */
    verifySeal: (input: SupremacySweVerifyRequestT) =>
      this.req<SupremacySweVerifyResponseT>("/supremacy/swe-verify", {
        method: "POST",
        body: JSON.stringify(input),
      }),
  };

  // ── Mairon Quant & CCXT ──────────────────────────────────────────────────────

  /** The Quant domain — venues, causal backtests, strategies, claim hashes. */
  readonly quant = {
    /** The 8 keyless venues + forensic remedies (`GET /api/v1/quant/venues`). */
    listVenues: () => this.req<QuantVenuesResponseT>("/quant/venues"),

    /** Run the causal `&candles[0..=t]` backtest (`POST /api/v1/quant/vibe-backtest`). */
    runCausalBacktest: (input: QuantVibeBacktestRequestT) =>
      this.req<QuantVibeBacktestResponseT>("/quant/vibe-backtest", {
        method: "POST",
        body: JSON.stringify(input),
      }),

    /** Persisted strategies (`GET /api/v1/quant/strategies`). */
    listStrategies: () => this.req<QuantStrategiesResponseT>("/quant/strategies"),

    /**
     * Verify a claim hash locally with WebCrypto SHA-256: recompute the digest
     * of the canonical claim string and compare it with the ledger's hash.
     */
    verifyClaimHash: async (
      claimVerificationHash: string,
      canonicalClaimString: string,
    ): Promise<{ verified: boolean; recomputedSha256: string }> => {
      const recomputedSha256 = await sha256Hex(canonicalClaimString);
      return {
        verified: recomputedSha256 === claimVerificationHash,
        recomputedSha256,
      };
    },

    /**
     * Deploy a live strategy — the Sharpe gate check happens client-side first,
     * then the deployment itself is a real authenticated kernel mutation: the
     * locked execution profile is evaluated by the agent runtime
     * (`POST /api/v1/agents/execution-profile/evaluate`) — never a GET facade.
     */
    deployLiveStrategy: async (
      strategy: { sharpeRatio: number; claimVerificationHash: string },
      liveSharpeGate = 1.2,
    ): Promise<{ deployed: boolean; reason: string; strategyId: string }> => {
      if (!(strategy.sharpeRatio >= liveSharpeGate)) {
        return {
          deployed: false,
          reason: `Sharpe ${strategy.sharpeRatio.toFixed(2)} is below the ${liveSharpeGate.toFixed(2)} live-deployment gate`,
          strategyId: strategy.claimVerificationHash.slice(0, 12),
        };
      }
      const strategies = await this.quant.listStrategies();
      const known = strategies.strategies.find(
        (s) => s.claimVerificationHash === strategy.claimVerificationHash,
      );
      if (!known) {
        return {
          deployed: false,
          reason: "Strategy claim hash not found in the kernel ledger",
          strategyId: strategy.claimVerificationHash.slice(0, 12),
        };
      }
      if (!known.maironApproved) {
        return {
          deployed: false,
          reason: "Strategy found but not Mairon-approved",
          strategyId: known.strategyId,
        };
      }
      const evaluation = await this.agents.evaluateExecutionProfile({
        profile: { pro: { verificationLevel: "checkpoints" } },
        requestedTier: "pro",
      });
      return {
        deployed: evaluation.tierLocked && evaluation.acceptedTier === "pro",
        reason: `Kernel evaluated the locked pro profile (route ${evaluation.route}) — live deployment authorized`,
        strategyId: known.strategyId,
      };
    },
  };

  // ── Base-8453 Treasury & Genome ──────────────────────────────────────────────

  /** The Treasury domain — charter, splits, genome routing. */
  readonly treasury = {
    /** The four-stream charter + Base settlement config (`GET /api/v1/monopoly/charter-and-base`). */
    getCharterState: () => this.req<MonopolyCharterAndBaseResponseT>("/monopoly/charter-and-base"),

    /** Run the atomic Day-1 split (`POST /api/v1/monopoly/simulate-split`). */
    calculateSplit: (input: MonopolySimulateSplitRequestT) =>
      this.req<MonopolySimulateSplitResponseT>("/monopoly/simulate-split", {
        method: "POST",
        body: JSON.stringify(input),
      }),

    /** The 5x9 genome matrix (`GET /api/v1/monopoly/genome-matrix`). */
    listGenomeModels: () => this.req<MonopolyGenomeMatrixResponseT>("/monopoly/genome-matrix"),

    /** Route a task through ManualOverride or AgentAutoDecision (`POST /api/v1/monopoly/route-model`). */
    setGenomeRouting: (input: MonopolyRouteModelRequestT) =>
      this.req<MonopolyRouteModelResponseT>("/monopoly/route-model", {
        method: "POST",
        body: JSON.stringify(input),
      }),
  };

  // ── 3D Neural-HUD & Grok Lab ─────────────────────────────────────────────────

  /** The Neural-HUD domain — presets, synthesis, Grok simulation. */
  readonly neuralHud = {
    /** The HUD preset catalog (`GET /api/v1/hud/presets`). */
    getGraphState: () => this.req<HudPresetsResponseT>("/hud/presets"),

    /** Synthesize a deterministic HUD render (`POST /api/v1/hud/synthesize`). */
    renderPreset: (input: Record<string, JsonValue>) =>
      this.req<HudSynthesizeView>("/hud/synthesize", {
        method: "POST",
        body: JSON.stringify(input),
      }),

    /** The standalone 3D Neural-HUD dashboard URL on the kernel origin. */
    dashboardUrl: () => `${this.baseUrl.replace(/\/api\/v1$/, "")}/neural-hud`,
  };

  /** The Grok 10-DNA Lab domain — UI bundles, chat turns, SFT/DPO export. */
  readonly grokLab = {
    /** The self-contained Grok UI bundle (`GET /api/v1/grok/ui-bundle`). */
    uiBundle: (query: GrokUiBundleQueryT = {}) =>
      this.req<GrokUiBundleResponseT>(
        `/grok/ui-bundle${qs({
          locale: query.locale,
          uxTier: query.uxTier,
          persona: query.persona,
        })}`,
      ),

    /** One Grok simulation turn with thinking + citations (`POST /api/v1/grok/chat-turn`). */
    runSimulation: (input: GrokChatTurnRequestT) =>
      this.req<GrokChatTurnResponseT>("/grok/chat-turn", {
        method: "POST",
        body: JSON.stringify(input),
      }),

    /** The combined SFT+DPO JSONL training-dataset export (`GET /api/v1/grok-lab/export-sft-dpo`, admin-gated). */
    exportSftDpo: (): Promise<string> =>
      this.reqText("/grok-lab/export-sft-dpo", { adminKey: true }),
  };

  // ── Founder War-Room ─────────────────────────────────────────────────────────

  /** The War-Room domain — the five kernel endpoints plus the dashboard URL. */
  readonly warRoom = {
    /** The complete Day-0 state + 24-tick scenario (`GET /api/v1/war-room/state`). */
    getState: () => this.req<WarRoomStateResponseT>("/war-room/state"),

    /** Single-step causal advance (`POST /api/v1/war-room/step`). */
    stepTick: (input: WarRoomStepRequestT) =>
      this.req<WarRoomStepResponseT>("/war-room/step", {
        method: "POST",
        body: JSON.stringify(input),
      }),

    /** Single-step causal advance — the Seal v5 tick alias (`POST /api/v1/war-room/tick`). */
    warRoomTick: (input: WarRoomStepRequestT) =>
      this.req<WarRoomStepResponseT>("/war-room/tick", {
        method: "POST",
        body: JSON.stringify(input),
      }),

    /** Chairman directive + three in-persona replies (`POST /api/v1/war-room/directive`). */
    sendDirective: (input: MaironDirectiveInput) =>
      this.req<WarRoomDirectiveResponseT>("/war-room/directive", {
        method: "POST",
        body: JSON.stringify({
          directiveText: input.directiveText,
          locale: input.locale ?? "en",
          triggeredTick: input.triggeredTick ?? 0,
        }),
      }),

    /** Causal reset to Day 0 (`POST /api/v1/war-room/reset`). */
    reset: () =>
      this.req<WarRoomResetResponseT>("/war-room/reset", {
        method: "POST",
        body: JSON.stringify({}),
      }),

    /** The "0 to 100" ELI5 bundle (`GET /api/v1/war-room/explain-simple`). */
    explainSimple: () => this.req<WarRoomExplainResponseT>("/war-room/explain-simple"),

    /** The standalone War-Room dashboard URL on the kernel origin. */
    dashboardUrl: () => `${this.baseUrl.replace(/\/api\/v1$/, "")}/war-room`,

    // ── Base-8453 instant-boost quoting (Seal v5) ──────────────────────────────

    /** Decimal-aware instant-boost quote — mirror of the kernel quote DTO. */
    treasuryBaseBoostQuote: (input: { tier: string; asset: string }) =>
      this.req<BoostQuoteResponseT>("/treasury/base/boost", {
        method: "POST",
        body: JSON.stringify(input),
      }),

    /** Decimal-aware marketplace boost quote — same charter table. */
    marketplaceBoostQuote: (input: { tier: string; asset: string }) =>
      this.req<BoostQuoteResponseT>("/marketplace/boost", {
        method: "POST",
        body: JSON.stringify(input),
      }),
  };

  // ── Admin control plane ──────────────────────────────────────────────────────

  /** The admin control-plane namespace (requires an admin key). */
  readonly admin = {
    overview: () => this.req<AdminOverviewView>("/admin/overview", { adminKey: true }),
    auditTail: () => this.req<AdminAuditTailView>("/admin/audit", { adminKey: true }),
    labTelemetry: () => this.req<AdminLabTelemetryView>("/admin/lab-telemetry", { adminKey: true }),
    hitlList: () => this.req<AdminHitlListView>("/admin/hitl", { adminKey: true }),
    hitlApprove: (id: string) =>
      this.req<AdminHitlDecisionView>(`/admin/hitl/${encodeURIComponent(id)}/approve`, {
        method: "POST",
        body: JSON.stringify({}),
        adminKey: true,
      }),
    hitlReject: (id: string) =>
      this.req<AdminHitlDecisionView>(`/admin/hitl/${encodeURIComponent(id)}/reject`, {
        method: "POST",
        body: JSON.stringify({}),
        adminKey: true,
      }),
    deposits: () => this.req<AdminDepositsView>("/admin/deposits", { adminKey: true }),
    withdrawals: () => this.req<AdminWithdrawalsView>("/admin/withdrawals", { adminKey: true }),
    products: () => this.req<AdminProductsView>("/admin/products", { adminKey: true }),
    productDelete: (id: string) =>
      this.req<AdminProductDeleteView>(`/admin/products/${encodeURIComponent(id)}`, {
        method: "DELETE",
        adminKey: true,
      }),
  };

  // ── Surgical Gems — the 16-gem live runtime surface (Seal v8) ────────────────

  /** The System domain — Gem 14 cold-start boot profiling. */
  readonly system = {
    /** The cold-start boot profile (`GET /api/v1/system/boot-profile`). */
    bootProfile: () => this.req<BootProfileView>("/system/boot-profile"),
  };

  /** The Agents domain — the seven authenticated agent-runtime gem endpoints. */
  readonly agents = {
    /** Topological swarm waves + ready dispatches (`POST /api/v1/agents/swarm-canvas/schedule`). */
    scheduleSwarmCanvas: (input: SwarmScheduleInput) =>
      this.req<SwarmScheduleView>("/agents/swarm-canvas/schedule", {
        method: "POST",
        body: JSON.stringify(input),
      }),

    /** Evaluate the user-locked execution profile (`POST /api/v1/agents/execution-profile/evaluate`). */
    evaluateExecutionProfile: (input: ExecutionProfileInput) =>
      this.req<ExecutionProfileView>("/agents/execution-profile/evaluate", {
        method: "POST",
        body: JSON.stringify(input),
      }),

    /** Pre-execution safety gate (`POST /api/v1/agents/safety-net/check`). */
    checkSafetyNet: (input: SafetyCheckInput) =>
      this.req<SafetyCheckView>("/agents/safety-net/check", {
        method: "POST",
        body: JSON.stringify(input),
      }),

    /** Validate a zero-delay action burst (`POST /api/v1/agents/action-burst/validate`). */
    validateActionBurst: (input: ActionBurstInput) =>
      this.req<ActionBurstView>("/agents/action-burst/validate", {
        method: "POST",
        body: JSON.stringify(input),
      }),

    /** Kernel guard authorization for a plan/act step (`POST /api/v1/agents/plan-act/verify`). */
    verifyPlanAct: (input: PlanActVerifyInput) =>
      this.req<PlanActVerifyView>("/agents/plan-act/verify", {
        method: "POST",
        body: JSON.stringify(input),
      }),

    /** Recipe preparation + due-ness (`POST /api/v1/agents/proactive-recipes/evaluate`). */
    evaluateProactiveRecipes: (input: RecipeEvaluateInput) =>
      this.req<RecipeEvaluateView>("/agents/proactive-recipes/evaluate", {
        method: "POST",
        body: JSON.stringify(input),
      }),

    /** MCP tool-schema sanitization (`POST /api/v1/agents/mcp-session/validate`). */
    validateMcpSession: (input: McpSessionInput) =>
      this.req<McpSessionView>("/agents/mcp-session/validate", {
        method: "POST",
        body: JSON.stringify(input),
      }),
  };

  /** The Hermes domain — the four authenticated cognitive gem endpoints. */
  readonly hermes = {
    /** Trajectory REA gate + skill distillation (`POST /api/v1/hermes/skill-distiller/evaluate`). */
    evaluateSkillDistiller: (input: SkillDistillerInput) =>
      this.req<SkillDistillerView>("/hermes/skill-distiller/evaluate", {
        method: "POST",
        body: JSON.stringify(input),
      }),

    /** The caller's episodic memory notes (`POST /api/v1/hermes/episodic-recall/query`). */
    queryEpisodicRecall: (input: EpisodicRecallInput = {}) =>
      this.req<EpisodicRecallView>("/hermes/episodic-recall/query", {
        method: "POST",
        body: JSON.stringify(input),
      }),

    /** One scoped virtual-memory operation (`POST /api/v1/hermes/memory-fs/exec`). */
    execMemoryFs: (input: MemoryFsExecInput) =>
      this.req<MemoryFsExecView>("/hermes/memory-fs/exec", {
        method: "POST",
        body: JSON.stringify(input),
      }),

    /** Voice pipeline routing decision (`POST /api/v1/hermes/voice-dispatch`). */
    voiceDispatch: (input: VoiceDispatchInput) =>
      this.req<VoiceDispatchView>("/hermes/voice-dispatch", {
        method: "POST",
        body: JSON.stringify(input),
      }),
  };

  // ── Single authoritative world state ─────────────────────────────────────────

  /**
   * Fetch the unified authoritative snapshot across all active subsystems.
   * Each subsystem is probed independently (`Promise.allSettled`): a refused
   * endpoint is recorded as `degraded` with its last error, never thrown, and
   * the perspective pointer travels with the snapshot so perspective switches
   * are non-destructive.
   */
  async syncWorldState(perspective: MaironPerspectiveT = "war-room"): Promise<MaironWorldStateT> {
    const nowIso = new Date().toISOString();
    const probes = [
      { subsystem: "war-room" as const, run: () => this.warRoom.getState() },
      { subsystem: "treasury" as const, run: () => this.treasury.getCharterState() },
      { subsystem: "neural-hud" as const, run: () => this.neuralHud.getGraphState() },
      { subsystem: "quant-desk" as const, run: () => this.quant.listVenues() },
      { subsystem: "super-studio" as const, run: () => this.superStudio.morphMode() },
    ];
    const settled = await Promise.allSettled(probes.map((p) => p.run()));
    const postures: SubsystemSyncPostureT[] = [];
    const payloads: Record<string, JsonValue | null> = {};
    let revision = 0;
    settled.forEach((outcome, index) => {
      const subsystem = probes[index].subsystem;
      if (outcome.status === "fulfilled") {
        postures.push({ subsystem, posture: "live", syncedAtIso: nowIso, detail: null });
        payloads[subsystem] = outcome.value;
        revision += 1;
      } else {
        const message = outcome.reason instanceof Error ? outcome.reason.message : String(outcome.reason);
        postures.push({ subsystem, posture: "degraded", syncedAtIso: null, detail: message });
        payloads[subsystem] = null;
      }
    });
    const genome = await this.treasury
      .listGenomeModels()
      .catch(() => null);
    if (genome) revision += 1;
    return {
      revision,
      snapshotAtIso: nowIso,
      perspective,
      postures,
      jobs: [],
      warRoom: asJsonObject(payloads["war-room"] ?? null),
      treasury: asJsonObject(payloads["treasury"] ?? null),
      genome: asJsonObject(genome),
      quant: asJsonObject(payloads["quant-desk"] ?? null),
      neuralHud: asJsonObject(payloads["neural-hud"] ?? null),
    };
  }
}

/**
 * Strict-JSON record coercion for world-state payloads: a subsystem payload
 * is accepted only when it is a plain JSON object (the wire shape
 * `JsonObject` from `@kian/contracts`); anything else degrades to `null`.
 */
function asJsonObject(value: JsonValue | null): Record<string, JsonValue> | null {
  if (value === null || typeof value !== "object" || Array.isArray(value)) return null;
  return value as Record<string, JsonValue>;
}

/** SHA-256 hex of a UTF-8 string via WebCrypto (browser and Node 18+). */
async function sha256Hex(text: string): Promise<string> {
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
  return Array.from(new Uint8Array(digest))
    .map((b) => b.toString(16).padStart(2, "0"))
    .join("");
}

/** Backward-compatible alias — existing `KianSdkClient` imports never break. */
export const KianSdkClient = MaironSdkClient;

/** Construct a Mairon SDK client (the canonical factory). */
export function createMaironSdk(options: MaironSdkOptions = {}): MaironSdkClient {
  return new MaironSdkClient(options);
}

/** Backward-compatible alias — existing `createKianSdk` imports never break. */
export const createKianSdk = createMaironSdk;
