/**
 * OneRing Kernel Client (`onering-kernel.ts`)
 * Clean, typed bridge between the rewritten Claude-style UI shell and OneRing's `/api/v1/*` backend.
 */

export const SESSION_TOKEN_KEY = "onering_kernel_token_v1";

export type KernelUser = {
  id: string;
  telegramId: string;
  username?: string | null;
  accountId: string;
  tonAddress?: string | null;
  createdAt?: string;
};

export type KernelMeResponse = {
  user: KernelUser;
  balance: number;
  openEscrows?: number;
};

export type KernelHealth = {
  status: string;
  service?: string;
  version?: string;
  llmConfigured?: boolean;
  llmModel?: string;
  ai?: string;
};

export type KernelEconomy = {
  currency: string;
  trialBalanceSum: number;
  balanced: boolean;
  accountCount: number;
  openEscrows: number;
  escrowLocked: number;
  circulatingSupply: number;
  treasuryBalance: number;
  mintedAllTime?: number;
};

export type KernelProduct = {
  id: string;
  sellerId: string;
  title: string;
  description: string;
  priceDin: number;
  category: string;
  previewHtml?: string | null;
  affiliateBps?: number;
  artifactKind?: string;
  active: boolean;
  createdAt?: string;
  maironScore?: number;
  maironBadge?: string;
};

export type KernelEscrow = {
  id: string;
  productId?: string;
  buyerId?: string;
  sellerId?: string;
  amountDin?: number;
  status: string;
  createdAt?: string;
};

export type KernelQuantVenue = {
  id: string;
  displayName: string;
  venueKind: string;
  baseUrl: string;
  auth: string;
  note?: string;
};

export type KernelBacktestResult = {
  strategyId: string;
  metrics: {
    causalSliceProof: boolean;
    sharpeRatio: number;
    sortinoRatio: number;
    maxDrawdownPct: number;
    totalReturnPct: number;
    cagrPct: number;
    winRatePct: number;
    profitFactor: number;
    totalTrades: number;
    bars: number;
    finalEquity: number;
    claimVerificationHash?: string;
  };
  gate?: { approved: boolean; reason: string };
  skillMd?: string;
};

export type KernelWarRoomFounder = {
  personaId: string;
  handle: string;
  displayNameEn: string;
  displayNameFa: string;
  mandateEn: string;
  accentHex: string;
  isCoFounder: boolean;
};

export type KernelWarRoomTick = {
  tickIndex: number;
  simulationSecond: number;
  speakerId: string;
  speakerNameEn: string;
  speakerNameFa?: string;
  speakerAccentHex?: string;
  messageFa?: string;
  messageEn: string;
  terminalCmd?: string | null;
  walletDeltaUsdcMicros: number;
  walletTotalUsdcMicros: number;
  activePipelineStage?: string;
  revenueStream?: string;
};

export type KernelWarRoomState = {
  signature: string;
  githubRepo?: string;
  baseChainId: number;
  elapsedSeconds: number;
  tickCursor: number;
  progressPercent: number;
  playing: boolean;
  wallet: {
    earnedRevenueUsd?: string;
    cryptoSeedUsd?: string;
    earnedRevenueMicros: number;
    creatorPayoutsMicros: number;
    activeUsers: number;
    funnelPurchases: number;
  };
  founders: KernelWarRoomFounder[];
  scenario: KernelWarRoomTick[];
};

export type KernelGenomeModel = {
  modelId: string;
  specialty: string;
  trinityAvatar: string;
  filesVerified: number;
  isComplete: boolean;
};

export type KernelStudioGenerateResponse = {
  creationId: string;
  cognitiveTier: string;
  modality: string;
  title: string;
  artifactHtml: string;
  reaScore: number;
  supportedLocales?: string[];
  skillMd?: string;
};

export type KernelSweVerifyResponse = {
  verified: boolean;
  attemptsUsed: number;
  reaScore: number;
  checks: Array<{ name: string; passed: boolean; detail: string }>;
  artifactSha256: string;
  seal?: { sealId: string; reaScore: number };
};

export type KernelLabTelemetryItem = {
  id: string;
  dnaCode: string;
  userHandle: string;
  uxTier: string;
  locale: string;
  grokPersona: string;
  modelSlug: string;
  promptText: string;
  responseText: string;
  reaScore: number;
  latencyMs: number;
};

export type KernelBill = {
  id: string;
  title: string;
  description?: string;
  status: string;
  yesVotes?: number;
  noVotes?: number;
};

export function getStoredToken(): string | null {
  if (typeof window === "undefined") return null;
  try {
    return window.localStorage.getItem(SESSION_TOKEN_KEY);
  } catch {
    return null;
  }
}

export function setStoredToken(token: string | null) {
  if (typeof window === "undefined") return;
  try {
    if (token) window.localStorage.setItem(SESSION_TOKEN_KEY, token);
    else window.localStorage.removeItem(SESSION_TOKEN_KEY);
  } catch {
    /* ignore */
  }
}

async function kernelFetch<T>(
  path: string,
  init: RequestInit = {},
  token?: string | null,
): Promise<T> {
  const base =
    (typeof window !== "undefined" &&
      (process.env.NEXT_PUBLIC_KIAN_API || "").replace(/\/+$/, "")) ||
    "/api/v1";
  const url = path.startsWith("http")
    ? path
    : `${base}${path.startsWith("/") ? path : `/${path}`}`;

  const headers = new Headers(init.headers);
  if (!headers.has("Content-Type") && init.body) {
    headers.set("Content-Type", "application/json");
  }
  const authToken = token ?? getStoredToken();
  if (authToken && !headers.has("Authorization")) {
    headers.set("Authorization", `Bearer ${authToken}`);
  }

  const res = await fetch(url, { ...init, headers });
  const text = await res.text();
  let parsed: unknown = null;
  try {
    parsed = text ? JSON.parse(text) : {};
  } catch {
    parsed = text;
  }
  if (!res.ok) {
    const errObj = parsed as { error?: { message?: string }; message?: string };
    throw new Error(
      errObj?.error?.message || errObj?.message || `Kernel HTTP ${res.status}`,
    );
  }
  return parsed as T;
}

async function kernelFetchText(path: string, token?: string | null): Promise<string> {
  const base =
    (typeof window !== "undefined" &&
      (process.env.NEXT_PUBLIC_KIAN_API || "").replace(/\/+$/, "")) ||
    "/api/v1";
  const url = `${base}${path.startsWith("/") ? path : `/${path}`}`;
  const headers: Record<string, string> = {};
  const authToken = token ?? getStoredToken();
  if (authToken) headers.Authorization = `Bearer ${authToken}`;
  const res = await fetch(url, { headers });
  if (!res.ok) throw new Error(`Kernel HTTP ${res.status}`);
  return res.text();
}

export const oneRingKernel = {
  // Auth & Session
  async devLogin(tgUserId = "8198598635", username = "kia_operator") {
    const res = await kernelFetch<{ token: string; user: KernelUser }>(
      "/auth/dev-login",
      {
        method: "POST",
        body: JSON.stringify({ tgUserId, username }),
      },
      null,
    );
    setStoredToken(res.token);
    return res;
  },
  async telegramAuth(initData: string) {
    const res = await kernelFetch<{ token: string; user: KernelUser }>(
      "/auth/telegram",
      {
        method: "POST",
        body: JSON.stringify({ initData }),
      },
      null,
    );
    setStoredToken(res.token);
    return res;
  },
  async logout() {
    const tok = getStoredToken();
    try {
      if (tok) await kernelFetch("/auth/logout", { method: "POST" }, tok);
    } finally {
      setStoredToken(null);
    }
  },
  me: (token?: string | null) => kernelFetch<KernelMeResponse>("/me", {}, token),

  // System & Economy
  health: () => kernelFetch<KernelHealth>("/health"),
  economy: () => kernelFetch<KernelEconomy>("/economy"),

  // Super-Studio, Trinity & Supremacy
  uxProfiles: () =>
    kernelFetch<{
      tiers: Array<{
        tier: string;
        faLabel: string;
        layoutSummary: string;
        maxActionsPerScreen: number;
      }>;
      modalities: Array<{ modality: string; engine: string; zeroCost: boolean }>;
    }>("/studio/ux-profiles"),
  studioGenerate: (body: {
    prompt: string;
    cognitiveTier?: string;
    modality?: string;
    originLocale?: string;
  }) =>
    kernelFetch<KernelStudioGenerateResponse>("/studio/generate", {
      method: "POST",
      body: JSON.stringify(body),
    }),
  trinityAlpha: (prompt: string) =>
    kernelFetch<{
      reply: string;
      provider: string;
      artifacts?: { planMd?: string; html?: string };
    }>("/trinity/alpha", {
      method: "POST",
      body: JSON.stringify({ prompt }),
    }),
  trinityOrchestrate: (prompt: string) =>
    kernelFetch<{
      sessionId: string;
      reply: string;
      maironScore: number;
      provider: string;
      html: string;
    }>("/trinity/orchestrate", {
      method: "POST",
      body: JSON.stringify({ prompt }),
    }),
  sweVerify: (artifact: string) =>
    kernelFetch<KernelSweVerifyResponse>("/supremacy/swe-verify", {
      method: "POST",
      body: JSON.stringify({ artifact }),
    }),

  // Market & Escrows
  listProducts: () => kernelFetch<{ items: KernelProduct[] }>("/market/products"),
  myMarket: () =>
    kernelFetch<{
      selling?: KernelProduct[];
      buying?: KernelEscrow[];
      orders?: KernelEscrow[];
      products?: KernelProduct[];
      escrows?: KernelEscrow[];
    }>("/market/my"),
  purchaseProduct: (productId: string) =>
    kernelFetch<{ escrow: KernelEscrow }>("/market/purchase", {
      method: "POST",
      body: JSON.stringify({ productId }),
    }),
  createProduct: (body: {
    title: string;
    description: string;
    priceDin: number;
    category: string;
    previewHtml?: string;
  }) =>
    kernelFetch<{ product: KernelProduct }>("/market/products", {
      method: "POST",
      body: JSON.stringify(body),
    }),

  // Wallet, Faucet & Base-8453
  faucet: () =>
    kernelFetch<{ ok: boolean; txId: string; balance: number }>("/wallet/faucet", {
      method: "POST",
    }),
  tonDeposits: () => kernelFetch<{ items: unknown[] }>("/wallet/ton-deposits"),
  withdrawals: () => kernelFetch<{ items: unknown[] }>("/wallet/withdrawals"),
  charterAndBase: () =>
    kernelFetch<{
      signature: string;
      charterMotto: string;
      baseChainId: number;
      baseRpcUrl: string;
      baseUsdcContract: string;
      streams: Array<{ stream: number; name: string; bps: number; note: string }>;
    }>("/monopoly/charter-and-base"),
  simulateSplit: (body: {
    grossAmountMicros: number;
    scenario: string;
    settlementAsset: string;
    referrerUserId?: string;
  }) =>
    kernelFetch<{
      splitId: string;
      kiaTreasuryMicros: number;
      referrerMicros: number;
      creatorNetMicros: number;
      zeroSumProof: string;
      eip681PaymentUri: string;
    }>("/monopoly/simulate-split", {
      method: "POST",
      body: JSON.stringify(body),
    }),

  // Quant Desk
  quantVenues: () =>
    kernelFetch<{ venues: KernelQuantVenue[]; signature: string }>("/quant/venues"),
  quantStrategies: () =>
    kernelFetch<{ strategies: unknown[]; count: number }>("/quant/strategies"),
  vibeBacktest: (body: { symbol: string; timeframe: string; bars: number; prompt?: string }) =>
    kernelFetch<KernelBacktestResult>("/quant/vibe-backtest", {
      method: "POST",
      body: JSON.stringify(body),
    }),

  // War Room
  warRoomState: () => kernelFetch<KernelWarRoomState>("/war-room/state"),
  warRoomStep: () =>
    kernelFetch<{
      executed: KernelWarRoomTick;
      tickCursor: number;
      progressPercent: number;
      wallet: KernelWarRoomState["wallet"];
    }>("/war-room/step", { method: "POST", body: JSON.stringify({}) }),
  warRoomDirective: (directiveText: string) =>
    kernelFetch<{
      directiveText: string;
      replies: Array<{
        speakerId: string;
        speakerNameEn: string;
        speakerNameFa: string;
        accentHex: string;
        messageFa: string;
        messageEn: string;
        terminalCmd?: string;
      }>;
    }>("/war-room/directive", {
      method: "POST",
      body: JSON.stringify({ directiveText, locale: "fa" }),
    }),
  warRoomReset: () =>
    kernelFetch<{ tickCursor: number; messageEn: string }>("/war-room/reset", {
      method: "POST",
      body: JSON.stringify({}),
    }),

  // Neural HUD, Genome & Grok Lab
  genomeMatrix: () =>
    kernelFetch<{
      signature: string;
      models: KernelGenomeModel[];
      totalFilesVerified: number;
      expectedFileCount: number;
    }>("/monopoly/genome-matrix"),
  routeModel: (prompt: string, agentMode = true, manualModelOverride?: string) =>
    kernelFetch<{
      selectedModel: string;
      selectionMode: string;
      confidenceScore: number;
      decisionRationale: string;
      routedDomain: string;
      trinityAvatar: string;
    }>("/monopoly/route-model", {
      method: "POST",
      body: JSON.stringify({ prompt, agentMode, manualModelOverride }),
    }),
  hudPresets: () =>
    kernelFetch<{
      signature: string;
      presets: Array<{
        slug: string;
        title: string;
        tagline: string;
        accentHex: string;
        badge: string;
        nodeLabels: string[];
      }>;
    }>("/hud/presets"),
  labTelemetry: () =>
    kernelFetch<{ items: KernelLabTelemetryItem[] }>("/admin/lab-telemetry"),
  exportSftDpo: () => kernelFetchText("/grok-lab/export-sft-dpo"),

  // Hermes, MCP, Channels, Nation
  hermesSkills: () =>
    kernelFetch<{
      items: Array<{ id: string; title: string; category: string; description: string }>;
    }>("/hermes/skills"),
  mcpTools: () => kernelFetch<{ items?: unknown[]; tools?: unknown[] }>("/mcp/tools"),
  channelsCatalog: () => kernelFetch<{ providers?: unknown[]; items?: unknown[] }>("/channels/catalog"),
  nationBills: () => kernelFetch<{ items: KernelBill[] }>("/nation/bills"),
};

export function formatDinCompact(din: number): string {
  if (!Number.isFinite(din)) return "0 Đ";
  if (din >= 1_000_000_000) return `${(din / 1_000_000_000).toFixed(2)}B Đ`;
  if (din >= 1_000_000) return `${(din / 1_000_000).toFixed(2)}M Đ`;
  if (din >= 1_000) return `${(din / 1_000).toFixed(1)}K Đ`;
  return `${din.toLocaleString()} Đ`;
}
