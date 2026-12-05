"use client";

import { useCallback, useEffect, useMemo, useState } from "react";
import {
  Activity,
  ArrowRight,
  BadgeCheck,
  BarChart3,
  Coins,
  Cpu,
  Download,
  Eye,
  Flame,
  Landmark,
  Layers,
  Loader2,
  LogIn,
  LogOut,
  Pause,
  Play,
  Plus,
  RefreshCw,
  RotateCcw,
  Search,
  Send,
  ShieldCheck,
  ShoppingBag,
  Sparkles,
  Terminal,
  TrendingUp,
  Wallet,
  X,
} from "lucide-react";
import { AsciiDragonBanner } from "./ascii-icons";
import type { ThemeSpec } from "./claude-themes";
import {
  formatDinCompact,
  oneRingKernel,
  type KernelBacktestResult,
  type KernelEconomy,
  type KernelGenomeModel,
  type KernelLabTelemetryItem,
  type KernelMeResponse,
  type KernelProduct,
  type KernelQuantVenue,
  type KernelWarRoomState,
} from "./onering-kernel";

type CommonViewProps = {
  theme: ThemeSpec;
  onToast: (msg: string) => void;
  sessionMe: KernelMeResponse | null;
  onRefreshSession: () => Promise<void>;
  onOpenArtifactPreview?: (title: string, html: string) => void;
};

/* ============================================================================
 * 1. MARKET VIEW — Atomic Escrow Marketplace & 80/20 Creator Storefront
 * ==========================================================================*/
export function OneRingMarketView({
  theme,
  onToast,
  sessionMe,
  onRefreshSession,
  onOpenArtifactPreview,
}: CommonViewProps) {
  const [products, setProducts] = useState<KernelProduct[]>([]);
  const [loading, setLoading] = useState(true);
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState("all");
  const [busyId, setBusyId] = useState<string | null>(null);
  const [previewProduct, setPreviewProduct] = useState<KernelProduct | null>(null);
  const [splitPreview, setSplitPreview] = useState<{
    productTitle: string;
    creatorNet: number;
    treasury: number;
    zeroSumProof: string;
  } | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const res = await oneRingKernel.listProducts();
      setProducts(res.items ?? []);
    } catch (err) {
      onToast(err instanceof Error ? err.message : "Failed to load marketplace");
    } finally {
      setLoading(false);
    }
  }, [onToast]);

  useEffect(() => {
    void load();
  }, [load]);

  const categories = useMemo(() => {
    const set = new Set<string>(["all"]);
    products.forEach((p) => {
      if (p.category) set.add(p.category);
    });
    return Array.from(set);
  }, [products]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return products.filter((p) => {
      if (category !== "all" && p.category !== category) return false;
      if (!q) return true;
      return (
        p.title.toLowerCase().includes(q) ||
        p.description.toLowerCase().includes(q) ||
        p.category.toLowerCase().includes(q)
      );
    });
  }, [products, query, category]);

  async function handleSimulateSplit(p: KernelProduct) {
    setBusyId(p.id);
    try {
      const res = await oneRingKernel.simulateSplit({
        grossAmountMicros: Math.max(1_000_000, p.priceDin || 10_000_000),
        scenario: "marketplace_sale",
        settlementAsset: "USDC",
      });
      setSplitPreview({
        productTitle: p.title,
        creatorNet: res.creatorNetMicros,
        treasury: res.kiaTreasuryMicros,
        zeroSumProof: res.zeroSumProof,
      });
      onToast(`80/20 Base-8453 split verified for "${p.title}"`);
    } catch (err) {
      onToast(err instanceof Error ? err.message : "Split simulation failed");
    } finally {
      setBusyId(null);
    }
  }

  async function handleBuy(p: KernelProduct) {
    if (!sessionMe) {
      onToast("Sign in via Wallet / Dev Session first to purchase");
      return;
    }
    setBusyId(p.id);
    try {
      await oneRingKernel.purchaseProduct(p.id);
      await onRefreshSession();
      onToast(`Escrow funded for "${p.title}"`);
    } catch {
      // Fallback to split simulation in preview mode if purchase route isn't mocked
      await handleSimulateSplit(p);
    } finally {
      setBusyId(null);
    }
  }

  return (
    <div className="mx-auto w-full max-w-[1040px] px-4 py-8 sm:px-8">
      <div className="mb-6 flex flex-wrap items-center justify-between gap-4">
        <div>
          <div className="flex items-center gap-2.5">
            <ShoppingBag className="size-6" style={{ color: theme.accent }} />
            <h1 className="font-serif text-[28px] tracking-tight" style={{ color: theme.textPrimary }}>
              OneRing Market
            </h1>
          </div>
          <p className="mt-1 text-[13.5px]" style={{ color: theme.textMuted }}>
            Atomic Đ escrow artifacts with MAIRON REA verification and perpetual 80/20 creator split.
          </p>
        </div>

        <div className="flex items-center gap-2">
          {sessionMe && (
            <div
              className="rounded-lg px-3 py-1.5 text-[12.5px] font-medium"
              style={{
                backgroundColor: theme.accentSoftBg,
                color: theme.accent,
                border: `1px solid ${theme.border}`,
              }}
            >
              Balance: {formatDinCompact(sessionMe.balance)}
            </div>
          )}
          <button
            type="button"
            onClick={() => void load()}
            className="flex items-center gap-1.5 rounded-lg px-3 py-2 text-[13px] transition-colors"
            style={{
              backgroundColor: theme.surfaceBg,
              border: `1px solid ${theme.border}`,
              color: theme.textSecondary,
            }}
          >
            <RefreshCw className={`size-3.5 ${loading ? "animate-spin" : ""}`} />
            Refresh
          </button>
        </div>
      </div>

      {/* Filter bar */}
      <div className="mb-6 flex flex-wrap items-center gap-3">
        <div
          className="flex flex-1 min-w-[240px] items-center gap-2.5 rounded-xl px-3.5 py-2.5"
          style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}` }}
        >
          <Search className="size-4 shrink-0" style={{ color: theme.textMuted }} />
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search artifacts, skills, quant bots..."
            className="w-full bg-transparent text-[13.5px] outline-none"
            style={{ color: theme.textPrimary }}
          />
        </div>
        <div className="flex flex-wrap items-center gap-1.5">
          {categories.map((cat) => {
            const active = category === cat;
            return (
              <button
                key={cat}
                type="button"
                onClick={() => setCategory(cat)}
                className="rounded-lg px-3 py-1.5 text-[12.5px] font-medium capitalize transition-colors"
                style={{
                  backgroundColor: active ? theme.accentSoftBg : theme.pillBg,
                  color: active ? theme.accent : theme.textSecondary,
                  border: `1px solid ${active ? theme.accent : theme.border}`,
                }}
              >
                {cat}
              </button>
            );
          })}
        </div>
      </div>

      {splitPreview && (
        <div
          className="mb-5 flex flex-wrap items-center justify-between gap-3 rounded-xl px-4 py-3 text-[13px]"
          style={{
            backgroundColor: theme.accentSoftBg,
            border: `1px solid ${theme.accent}`,
            color: theme.textPrimary,
          }}
        >
          <div>
            <strong>{splitPreview.productTitle}</strong> · Base-8453 Zero-Sum Proof:{" "}
            <code className="text-[12px]" dir="ltr">
              {splitPreview.zeroSumProof}
            </code>
          </div>
          <button type="button" onClick={() => setSplitPreview(null)} style={{ color: theme.textMuted }}>
            <X className="size-4" />
          </button>
        </div>
      )}

      {loading ? (
        <div className="flex items-center justify-center gap-2 py-20 text-[14px]" style={{ color: theme.textMuted }}>
          <Loader2 className="size-4 animate-spin" /> Loading OneRing marketplace...
        </div>
      ) : filtered.length === 0 ? (
        <div
          className="rounded-2xl p-12 text-center text-[14px]"
          style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}`, color: theme.textMuted }}
        >
          No products matched your filter.
        </div>
      ) : (
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2 lg:grid-cols-3">
          {filtered.map((p) => (
            <div
              key={p.id}
              className="flex flex-col justify-between rounded-2xl p-5 transition-colors"
              style={{
                backgroundColor: theme.surfaceBg,
                border: `1px solid ${theme.border}`,
              }}
            >
              <div>
                <div className="mb-2 flex items-center justify-between gap-2">
                  <span
                    className="rounded-md px-2 py-0.5 text-[11px] font-medium uppercase tracking-wide"
                    style={{ backgroundColor: theme.pillBg, color: theme.textMuted }}
                  >
                    {p.category || "artifact"}
                  </span>
                  {typeof p.maironScore === "number" && (
                    <span
                      className="inline-flex items-center gap-1 rounded-md px-2 py-0.5 text-[11px] font-semibold"
                      style={{ backgroundColor: theme.accentSoftBg, color: theme.accent }}
                    >
                      <BadgeCheck className="size-3" /> REA {p.maironScore}
                    </span>
                  )}
                </div>
                <h3 className="text-[15px] font-semibold leading-snug" style={{ color: theme.textPrimary }}>
                  {p.title}
                </h3>
                <p
                  className="mt-1.5 line-clamp-3 text-[13px] leading-relaxed"
                  style={{ color: theme.textMuted }}
                >
                  {p.description}
                </p>
              </div>

              <div className="mt-5 flex items-center justify-between gap-2 pt-3" style={{ borderTop: `1px solid ${theme.border}` }}>
                <span className="text-[14px] font-semibold" style={{ color: theme.textPrimary }}>
                  {formatDinCompact(p.priceDin)}
                </span>
                <div className="flex items-center gap-1.5">
                  {p.previewHtml && (
                    <button
                      type="button"
                      onClick={() => {
                        if (onOpenArtifactPreview && p.previewHtml) {
                          onOpenArtifactPreview(p.title, p.previewHtml);
                        } else {
                          setPreviewProduct(p);
                        }
                      }}
                      className="rounded-lg p-2 transition-colors"
                      style={{
                        backgroundColor: theme.pillBg,
                        border: `1px solid ${theme.border}`,
                        color: theme.textSecondary,
                      }}
                      title="Preview HTML artifact"
                    >
                      <Eye className="size-3.5" />
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={() => void handleSimulateSplit(p)}
                    disabled={busyId === p.id}
                    className="rounded-lg px-2.5 py-1.5 text-[12px] font-medium transition-colors"
                    style={{
                      backgroundColor: theme.pillBg,
                      border: `1px solid ${theme.border}`,
                      color: theme.textSecondary,
                    }}
                  >
                    80/20
                  </button>
                  <button
                    type="button"
                    onClick={() => void handleBuy(p)}
                    disabled={busyId === p.id}
                    className="rounded-lg px-3 py-1.5 text-[12px] font-semibold transition-opacity hover:opacity-90"
                    style={{
                      backgroundColor: theme.accent,
                      color: theme.accentTextOn,
                    }}
                  >
                    {busyId === p.id ? "..." : "Acquire"}
                  </button>
                </div>
              </div>
            </div>
          ))}
        </div>
      )}

      {previewProduct && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm">
          <div
            className="flex h-[75vh] w-full max-w-3xl flex-col overflow-hidden rounded-2xl"
            style={{ backgroundColor: theme.mainBg, border: `1px solid ${theme.border}` }}
          >
            <div
              className="flex items-center justify-between px-4 py-3"
              style={{ borderBottom: `1px solid ${theme.border}` }}
            >
              <span className="text-[14px] font-medium" style={{ color: theme.textPrimary }}>
                {previewProduct.title}
              </span>
              <button type="button" onClick={() => setPreviewProduct(null)} style={{ color: theme.textMuted }}>
                <X className="size-4" />
              </button>
            </div>
            <iframe
              title={previewProduct.title}
              srcDoc={previewProduct.previewHtml || ""}
              sandbox=""
              className="h-full w-full flex-1 bg-white"
            />
          </div>
        </div>
      )}
    </div>
  );
}

/* ============================================================================
 * 2. WALLET & BASE-8453 TREASURY VIEW
 * ==========================================================================*/
export function OneRingWalletView({
  theme,
  onToast,
  sessionMe,
  onRefreshSession,
}: CommonViewProps) {
  const [economy, setEconomy] = useState<KernelEconomy | null>(null);
  const [charter, setCharter] = useState<{
    charterMotto: string;
    baseChainId: number;
    baseUsdcContract: string;
    streams: Array<{ stream: number; name: string; bps: number; note: string }>;
  } | null>(null);
  const [busy, setBusy] = useState(false);
  const [splitAmount, setSplitAmount] = useState("10000000");
  const [splitScenario, setSplitScenario] = useState("marketplace_sale");
  const [splitResult, setSplitResult] = useState<{
    creatorNetMicros: number;
    kiaTreasuryMicros: number;
    referrerMicros: number;
    zeroSumProof: string;
    eip681PaymentUri: string;
  } | null>(null);

  const loadData = useCallback(async () => {
    try {
      const [eco, ch] = await Promise.all([
        oneRingKernel.economy(),
        oneRingKernel.charterAndBase(),
      ]);
      setEconomy(eco);
      setCharter(ch);
    } catch {
      /* ignore if offline */
    }
  }, []);

  useEffect(() => {
    void loadData();
  }, [loadData]);

  async function handleDevLogin() {
    setBusy(true);
    try {
      await oneRingKernel.devLogin();
      await onRefreshSession();
      onToast("Connected to OneRing Kernel session");
    } catch (err) {
      onToast(err instanceof Error ? err.message : "Login failed");
    } finally {
      setBusy(false);
    }
  }

  async function handleLogout() {
    setBusy(true);
    try {
      await oneRingKernel.logout();
      await onRefreshSession();
      onToast("Signed out");
    } finally {
      setBusy(false);
    }
  }

  async function handleFaucet() {
    setBusy(true);
    try {
      const res = await oneRingKernel.faucet();
      await onRefreshSession();
      onToast(`Faucet credited! Balance: ${formatDinCompact(res.balance)}`);
    } catch (err) {
      onToast(err instanceof Error ? err.message : "Faucet failed");
    } finally {
      setBusy(false);
    }
  }

  async function handleSimulate() {
    setBusy(true);
    try {
      const res = await oneRingKernel.simulateSplit({
        grossAmountMicros: Number(splitAmount) || 10_000_000,
        scenario: splitScenario,
        settlementAsset: "USDC",
        referrerUserId: splitScenario === "referred_sale" ? "ref:demo" : undefined,
      });
      setSplitResult(res);
      onToast("Base-8453 zero-sum split simulated");
    } catch (err) {
      onToast(err instanceof Error ? err.message : "Simulation failed");
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="mx-auto w-full max-w-[980px] px-4 py-8 sm:px-8">
      <div className="mb-6 flex flex-wrap items-center justify-between gap-4">
        <div>
          <div className="flex items-center gap-2.5">
            <Wallet className="size-6" style={{ color: theme.accent }} />
            <h1 className="font-serif text-[28px] tracking-tight" style={{ color: theme.textPrimary }}>
              Wallet & Base-8453 Treasury
            </h1>
          </div>
          <p className="mt-1 text-[13.5px]" style={{ color: theme.textMuted }}>
            Double-entry Din (Đ) ledger, 4-chain USDT/TON settlement, and 80/20 creator charter.
          </p>
        </div>

        <div className="flex items-center gap-2">
          {sessionMe ? (
            <>
              <button
                type="button"
                onClick={() => void handleFaucet()}
                disabled={busy}
                className="flex items-center gap-1.5 rounded-lg px-3.5 py-2 text-[13px] font-semibold"
                style={{ backgroundColor: theme.accent, color: theme.accentTextOn }}
              >
                <Coins className="size-4" />
                Faucet +500M Đ
              </button>
              <button
                type="button"
                onClick={() => void handleLogout()}
                disabled={busy}
                className="flex items-center gap-1.5 rounded-lg px-3 py-2 text-[13px]"
                style={{
                  backgroundColor: theme.surfaceBg,
                  border: `1px solid ${theme.border}`,
                  color: theme.textSecondary,
                }}
              >
                <LogOut className="size-3.5" />
                Sign out
              </button>
            </>
          ) : (
            <button
              type="button"
              onClick={() => void handleDevLogin()}
              disabled={busy}
              className="flex items-center gap-1.5 rounded-lg px-4 py-2 text-[13px] font-semibold"
              style={{ backgroundColor: theme.accent, color: theme.accentTextOn }}
            >
              <LogIn className="size-4" />
              Connect Kernel Session
            </button>
          )}
        </div>
      </div>

      {/* Balance & Economy Cards */}
      <div className="mb-6 grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <div
          className="rounded-2xl p-4"
          style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}` }}
        >
          <div className="text-[12px]" style={{ color: theme.textMuted }}>
            Session Balance
          </div>
          <div className="mt-1.5 text-[22px] font-bold" style={{ color: theme.accent }}>
            {sessionMe ? formatDinCompact(sessionMe.balance) : "Guest Mode"}
          </div>
          <div className="mt-1 text-[11.5px]" style={{ color: theme.textMuted }}>
            {sessionMe ? `@${sessionMe.user.username || sessionMe.user.telegramId}` : "Connect session to mint"}
          </div>
        </div>

        <div
          className="rounded-2xl p-4"
          style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}` }}
        >
          <div className="text-[12px]" style={{ color: theme.textMuted }}>
            Circulating Supply
          </div>
          <div className="mt-1.5 text-[22px] font-bold" style={{ color: theme.textPrimary }}>
            {economy ? `${economy.circulatingSupply.toLocaleString()} Đ` : "—"}
          </div>
          <div className="mt-1 text-[11.5px]" style={{ color: theme.textMuted }}>
            {economy?.balanced ? "Zero-sum trial balance verified" : "Ledger sync"}
          </div>
        </div>

        <div
          className="rounded-2xl p-4"
          style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}` }}
        >
          <div className="text-[12px]" style={{ color: theme.textMuted }}>
            Treasury Reserve
          </div>
          <div className="mt-1.5 text-[22px] font-bold" style={{ color: theme.textPrimary }}>
            {economy ? formatDinCompact(economy.treasuryBalance) : "—"}
          </div>
          <div className="mt-1 text-[11.5px]" style={{ color: theme.textMuted }}>
            Base Chain ID {charter?.baseChainId ?? 8453}
          </div>
        </div>

        <div
          className="rounded-2xl p-4"
          style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}` }}
        >
          <div className="text-[12px]" style={{ color: theme.textMuted }}>
            Open Escrows
          </div>
          <div className="mt-1.5 text-[22px] font-bold" style={{ color: theme.textPrimary }}>
            {economy?.openEscrows ?? sessionMe?.openEscrows ?? 0}
          </div>
          <div className="mt-1 text-[11.5px]" style={{ color: theme.textMuted }}>
            Article 8 state machine
          </div>
        </div>
      </div>

      {/* Base-8453 Simulator */}
      <div
        className="mb-6 rounded-2xl p-5"
        style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}` }}
      >
        <div className="mb-4 flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="text-[16px] font-semibold" style={{ color: theme.textPrimary }}>
              Base-8453 Revenue Split Simulator
            </h2>
            <p className="text-[12.5px]" style={{ color: theme.textMuted }}>
              {charter?.charterMotto || "80% Perpetual Creator · 10-20% Sovereign Treasury · Base Mainnet"}
            </p>
          </div>
          <span
            className="rounded-md px-2.5 py-1 font-mono text-[11px]"
            style={{ backgroundColor: theme.pillBg, color: theme.textMuted }}
            dir="ltr"
          >
            USDC: {(charter?.baseUsdcContract || "0x8335...2913").slice(0, 14)}...
          </span>
        </div>

        <div className="flex flex-wrap items-end gap-3">
          <div className="flex-1 min-w-[180px]">
            <label className="mb-1 block text-[12px]" style={{ color: theme.textMuted }}>
              Gross Amount (USDC Micros · 10,000,000 = $10)
            </label>
            <input
              value={splitAmount}
              onChange={(e) => setSplitAmount(e.target.value)}
              className="w-full rounded-xl px-3 py-2 text-[13.5px] outline-none"
              style={{
                backgroundColor: theme.pillBg,
                border: `1px solid ${theme.border}`,
                color: theme.textPrimary,
              }}
              dir="ltr"
            />
          </div>
          <div className="w-56">
            <label className="mb-1 block text-[12px]" style={{ color: theme.textMuted }}>
              Scenario
            </label>
            <select
              value={splitScenario}
              onChange={(e) => setSplitScenario(e.target.value)}
              className="w-full rounded-xl px-3 py-2 text-[13.5px] outline-none"
              style={{
                backgroundColor: theme.pillBg,
                border: `1px solid ${theme.border}`,
                color: theme.textPrimary,
              }}
            >
              <option value="marketplace_sale">Marketplace Sale (80 / 20)</option>
              <option value="referred_sale">Referred Sale (80 / 10 / 10)</option>
              <option value="instant_boost">Instant Boost (0 / 100)</option>
            </select>
          </div>
          <button
            type="button"
            onClick={() => void handleSimulate()}
            disabled={busy}
            className="flex items-center gap-1.5 rounded-xl px-4 py-2.5 text-[13px] font-semibold"
            style={{ backgroundColor: theme.accent, color: theme.accentTextOn }}
          >
            Simulate Split
            <ArrowRight className="size-3.5" />
          </button>
        </div>

        {splitResult && (
          <div
            className="mt-4 grid grid-cols-1 gap-3 rounded-xl p-4 sm:grid-cols-3"
            style={{ backgroundColor: theme.pillBg, border: `1px solid ${theme.border}` }}
          >
            <div>
              <div className="text-[11.5px]" style={{ color: theme.textMuted }}>
                Creator Net (80%)
              </div>
              <div className="text-[16px] font-bold" style={{ color: theme.accent }}>
                ${(splitResult.creatorNetMicros / 1_000_000).toFixed(2)} USDC
              </div>
            </div>
            <div>
              <div className="text-[11.5px]" style={{ color: theme.textMuted }}>
                Treasury
              </div>
              <div className="text-[16px] font-bold" style={{ color: theme.textPrimary }}>
                ${(splitResult.kiaTreasuryMicros / 1_000_000).toFixed(2)} USDC
              </div>
            </div>
            <div>
              <div className="text-[11.5px]" style={{ color: theme.textMuted }}>
                Zero-Sum Proof
              </div>
              <div className="truncate font-mono text-[12px]" style={{ color: theme.textSecondary }} dir="ltr">
                {splitResult.zeroSumProof}
              </div>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}

/* ============================================================================
 * 3. QUANT EXECUTION DESK VIEW
 * ==========================================================================*/
export function OneRingQuantView({ theme, onToast }: CommonViewProps) {
  const [venues, setVenues] = useState<KernelQuantVenue[]>([]);
  const [strategies, setStrategies] = useState<unknown[]>([]);
  const [symbol, setSymbol] = useState("BTC/USDT");
  const [timeframe, setTimeframe] = useState("1h");
  const [bars, setBars] = useState("720");
  const [prompt, setPrompt] = useState("EMA 21/55 causal momentum with ATR risk guard");
  const [running, setRunning] = useState(false);
  const [result, setResult] = useState<KernelBacktestResult | null>(null);

  useEffect(() => {
    void (async () => {
      try {
        const [v, s] = await Promise.all([
          oneRingKernel.quantVenues(),
          oneRingKernel.quantStrategies(),
        ]);
        setVenues(v.venues ?? []);
        setStrategies(s.strategies ?? []);
      } catch {
        /* ignore */
      }
    })();
  }, []);

  async function runBacktest() {
    setRunning(true);
    try {
      const res = await oneRingKernel.vibeBacktest({
        symbol,
        timeframe,
        bars: Number(bars) || 720,
        prompt,
      });
      setResult(res);
      onToast(`Causal backtest complete · Sharpe ${res.metrics.sharpeRatio}`);
    } catch (err) {
      onToast(err instanceof Error ? err.message : "Backtest failed");
    } finally {
      setRunning(false);
    }
  }

  return (
    <div className="mx-auto w-full max-w-[980px] px-4 py-8 sm:px-8">
      <div className="mb-6">
        <div className="flex items-center gap-2.5">
          <TrendingUp className="size-6" style={{ color: theme.accent }} />
          <h1 className="font-serif text-[28px] tracking-tight" style={{ color: theme.textPrimary }}>
            Quantitative Execution Desk
          </h1>
        </div>
        <p className="mt-1 text-[13.5px]" style={{ color: theme.textMuted }}>
          Keyless CEX/DEX liquidity feeds and causal-slice Vibe-Trading strategy verification.
        </p>
      </div>

      {/* Venues */}
      <div className="mb-6 grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
        {venues.map((v) => (
          <div
            key={v.id}
            className="rounded-xl p-3.5"
            style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}` }}
          >
            <div className="flex items-center justify-between gap-2">
              <span className="text-[13px] font-semibold" style={{ color: theme.textPrimary }}>
                {v.displayName}
              </span>
              <span
                className="rounded px-1.5 py-0.5 text-[10px] font-medium uppercase"
                style={{ backgroundColor: theme.accentSoftBg, color: theme.accent }}
              >
                {v.venueKind}
              </span>
            </div>
            <div className="mt-1 text-[11.5px]" style={{ color: theme.textMuted }}>
              {v.note || "Keyless feed"}
            </div>
          </div>
        ))}
      </div>

      {/* Vibe Backtester */}
      <div
        className="mb-6 rounded-2xl p-5"
        style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}` }}
      >
        <h2 className="mb-3 text-[16px] font-semibold" style={{ color: theme.textPrimary }}>
          Vibe-Trading Causal Backtester
        </h2>
        <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
          <div>
            <label className="mb-1 block text-[12px]" style={{ color: theme.textMuted }}>
              Pair
            </label>
            <input
              value={symbol}
              onChange={(e) => setSymbol(e.target.value)}
              className="w-full rounded-xl px-3 py-2 text-[13.5px] outline-none"
              style={{
                backgroundColor: theme.pillBg,
                border: `1px solid ${theme.border}`,
                color: theme.textPrimary,
              }}
              dir="ltr"
            />
          </div>
          <div>
            <label className="mb-1 block text-[12px]" style={{ color: theme.textMuted }}>
              Timeframe
            </label>
            <select
              value={timeframe}
              onChange={(e) => setTimeframe(e.target.value)}
              className="w-full rounded-xl px-3 py-2 text-[13.5px] outline-none"
              style={{
                backgroundColor: theme.pillBg,
                border: `1px solid ${theme.border}`,
                color: theme.textPrimary,
              }}
            >
              <option value="15m">15m</option>
              <option value="1h">1h</option>
              <option value="4h">4h</option>
              <option value="1d">1d</option>
            </select>
          </div>
          <div>
            <label className="mb-1 block text-[12px]" style={{ color: theme.textMuted }}>
              Candles
            </label>
            <input
              value={bars}
              onChange={(e) => setBars(e.target.value)}
              className="w-full rounded-xl px-3 py-2 text-[13.5px] outline-none"
              style={{
                backgroundColor: theme.pillBg,
                border: `1px solid ${theme.border}`,
                color: theme.textPrimary,
              }}
              dir="ltr"
            />
          </div>
        </div>
        <div className="mt-3 flex flex-wrap items-center gap-3">
          <input
            value={prompt}
            onChange={(e) => setPrompt(e.target.value)}
            placeholder="Describe causal strategy..."
            className="flex-1 min-w-[220px] rounded-xl px-3.5 py-2.5 text-[13.5px] outline-none"
            style={{
              backgroundColor: theme.pillBg,
              border: `1px solid ${theme.border}`,
              color: theme.textPrimary,
            }}
          />
          <button
            type="button"
            onClick={() => void runBacktest()}
            disabled={running}
            className="flex items-center gap-2 rounded-xl px-4 py-2.5 text-[13px] font-semibold"
            style={{ backgroundColor: theme.accent, color: theme.accentTextOn }}
          >
            {running ? <Loader2 className="size-4 animate-spin" /> : <BarChart3 className="size-4" />}
            Run Causal Backtest
          </button>
        </div>

        {result && (
          <div className="mt-5 grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-6">
            {[
              { label: "Sharpe", val: result.metrics.sharpeRatio.toFixed(2) },
              { label: "Sortino", val: result.metrics.sortinoRatio.toFixed(2) },
              { label: "Total Return", val: `${result.metrics.totalReturnPct.toFixed(1)}%` },
              { label: "Max DD", val: `${result.metrics.maxDrawdownPct.toFixed(1)}%` },
              { label: "Win Rate", val: `${result.metrics.winRatePct.toFixed(1)}%` },
              { label: "Causal Proof", val: result.metrics.causalSliceProof ? "Verified" : "Failed" },
            ].map((stat) => (
              <div
                key={stat.label}
                className="rounded-xl p-3"
                style={{ backgroundColor: theme.pillBg, border: `1px solid ${theme.border}` }}
              >
                <div className="text-[11px]" style={{ color: theme.textMuted }}>
                  {stat.label}
                </div>
                <div className="mt-1 text-[16px] font-bold" style={{ color: theme.textPrimary }}>
                  {stat.val}
                </div>
              </div>
            ))}
          </div>
        )}
      </div>

      <div className="text-[12.5px]" style={{ color: theme.textMuted }}>
        Persisted Quant Strategies in Registry: {strategies.length}
      </div>
    </div>
  );
}

/* ============================================================================
 * 4. FOUNDER WAR-ROOM VIEW
 * ==========================================================================*/
export function OneRingWarRoomView({ theme, onToast }: CommonViewProps) {
  const [state, setState] = useState<KernelWarRoomState | null>(null);
  const [playing, setPlaying] = useState(false);
  const [directive, setDirective] = useState("");
  const [busy, setBusy] = useState(false);
  const [directiveReplies, setDirectiveReplies] = useState<
    Array<{ speakerNameEn: string; messageFa: string; messageEn: string; accentHex: string; terminalCmd?: string }>
  >([]);

  const refresh = useCallback(async () => {
    try {
      const s = await oneRingKernel.warRoomState();
      setState(s);
    } catch {
      /* ignore */
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  async function handleStep() {
    setBusy(true);
    try {
      await oneRingKernel.warRoomStep();
      await refresh();
    } catch (err) {
      onToast(err instanceof Error ? err.message : "Step failed");
    } finally {
      setBusy(false);
    }
  }

  useEffect(() => {
    if (!playing) return;
    const id = window.setInterval(() => {
      void oneRingKernel.warRoomStep().then(() => refresh()).catch(() => setPlaying(false));
    }, 1800);
    return () => window.clearInterval(id);
  }, [playing, refresh]);

  async function handleReset() {
    setPlaying(false);
    setBusy(true);
    try {
      await oneRingKernel.warRoomReset();
      setDirectiveReplies([]);
      await refresh();
      onToast("War-Room reset to tick 0");
    } finally {
      setBusy(false);
    }
  }

  async function handleSendDirective() {
    const text = directive.trim();
    if (!text) return;
    setBusy(true);
    try {
      const res = await oneRingKernel.warRoomDirective(text);
      setDirectiveReplies(res.replies ?? []);
      setDirective("");
      onToast("Chairman directive dispatched");
    } catch (err) {
      onToast(err instanceof Error ? err.message : "Directive failed");
    } finally {
      setBusy(false);
    }
  }

  const executedTicks = state
    ? state.scenario.slice(0, Math.max(1, state.tickCursor))
    : [];

  return (
    <div className="mx-auto w-full max-w-[1000px] px-4 py-8 sm:px-8">
      <div className="mb-6 flex flex-wrap items-center justify-between gap-4">
        <div>
          <div className="flex items-center gap-2.5">
            <Flame className="size-6" style={{ color: theme.accent }} />
            <h1 className="font-serif text-[28px] tracking-tight" style={{ color: theme.textPrimary }}>
              Founder War Room
            </h1>
          </div>
          <p className="mt-1 text-[13.5px]" style={{ color: theme.textMuted }}>
            24-tick autonomous execution bridge · Base-8453 live revenue & co-founder directives.
          </p>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => setPlaying((p) => !p)}
            className="flex items-center gap-1.5 rounded-lg px-3.5 py-2 text-[13px] font-semibold"
            style={{ backgroundColor: theme.accent, color: theme.accentTextOn }}
          >
            {playing ? <Pause className="size-3.5" /> : <Play className="size-3.5" />}
            {playing ? "Pause" : "Auto-Play"}
          </button>
          <button
            type="button"
            onClick={() => void handleStep()}
            disabled={busy}
            className="rounded-lg px-3 py-2 text-[13px]"
            style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}`, color: theme.textPrimary }}
          >
            Step +1
          </button>
          <button
            type="button"
            onClick={() => void handleReset()}
            disabled={busy}
            className="rounded-lg p-2"
            style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}`, color: theme.textMuted }}
            title="Reset to tick 0"
          >
            <RotateCcw className="size-4" />
          </button>
        </div>
      </div>

      {/* Founders + Progress */}
      {state && (
        <div
          className="mb-6 rounded-2xl p-5"
          style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}` }}
        >
          <div className="mb-3 flex flex-wrap items-center justify-between gap-2 text-[13px]">
            <span style={{ color: theme.textSecondary }}>
              Tick <strong>{state.tickCursor} / 24</strong> ({state.progressPercent}%)
            </span>
            <span style={{ color: theme.accent }}>
              Earned: {state.wallet.earnedRevenueUsd || `$${(state.wallet.earnedRevenueMicros / 1e6).toFixed(2)}`} · Users:{" "}
              {state.wallet.activeUsers}
            </span>
          </div>
          <div className="h-2 w-full overflow-hidden rounded-full" style={{ backgroundColor: theme.pillBg }}>
            <div
              className="h-full transition-all duration-300"
              style={{ width: `${state.progressPercent}%`, backgroundColor: theme.accent }}
            />
          </div>

          <div className="mt-4 grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
            {state.founders.map((f) => (
              <div
                key={f.personaId}
                className="rounded-xl p-3"
                style={{ backgroundColor: theme.pillBg, border: `1px solid ${theme.border}` }}
              >
                <div className="flex items-center gap-2">
                  <span className="size-2.5 rounded-full" style={{ backgroundColor: f.accentHex }} />
                  <span className="text-[13px] font-semibold" style={{ color: theme.textPrimary }}>
                    {f.displayNameEn}
                  </span>
                </div>
                <div className="mt-1 text-[11.5px]" style={{ color: theme.textMuted }}>
                  {f.mandateEn}
                </div>
              </div>
            ))}
          </div>
        </div>
      )}

      {/* Directive input */}
      <div
        className="mb-6 flex items-center gap-2.5 rounded-2xl p-3"
        style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}` }}
      >
        <input
          value={directive}
          onChange={(e) => setDirective(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && void handleSendDirective()}
          placeholder="Issue Chairman Directive to Elon, CZ & Jeff..."
          className="flex-1 bg-transparent px-2 text-[14px] outline-none"
          style={{ color: theme.textPrimary }}
        />
        <button
          type="button"
          onClick={() => void handleSendDirective()}
          disabled={busy || !directive.trim()}
          className="flex items-center gap-1.5 rounded-xl px-4 py-2 text-[13px] font-semibold disabled:opacity-40"
          style={{ backgroundColor: theme.accent, color: theme.accentTextOn }}
        >
          <Send className="size-3.5" />
          Dispatch
        </button>
      </div>

      {directiveReplies.length > 0 && (
        <div className="mb-6 space-y-2.5">
          {directiveReplies.map((r, idx) => (
            <div
              key={idx}
              className="rounded-xl p-4"
              style={{ backgroundColor: theme.accentSoftBg, border: `1px solid ${theme.accent}` }}
            >
              <div className="text-[13px] font-semibold" style={{ color: theme.textPrimary }}>
                {r.speakerNameEn}
              </div>
              <p className="mt-1 text-[13px]" style={{ color: theme.textSecondary }}>
                {r.messageEn}
              </p>
              {r.messageFa && (
                <p className="mt-1 text-[13px]" style={{ color: theme.textPrimary }} dir="rtl">
                  {r.messageFa}
                </p>
              )}
              {r.terminalCmd && (
                <code className="mt-2 block font-mono text-[11.5px]" style={{ color: theme.accent }} dir="ltr">
                  $ {r.terminalCmd}
                </code>
              )}
            </div>
          ))}
        </div>
      )}

      {/* Tick Timeline */}
      <div className="space-y-2.5">
        {executedTicks.map((t) => (
          <div
            key={t.tickIndex}
            className="rounded-xl p-4"
            style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}` }}
          >
            <div className="flex items-center justify-between text-[12px]">
              <span className="font-semibold" style={{ color: theme.textPrimary }}>
                #{t.tickIndex + 1} · {t.speakerNameEn}
              </span>
              <span style={{ color: theme.accent }}>
                Total ${(t.walletTotalUsdcMicros / 1e6).toFixed(2)} USDC
              </span>
            </div>
            <p className="mt-1 text-[13px]" style={{ color: theme.textSecondary }}>
              {t.messageEn}
            </p>
          </div>
        ))}
      </div>
    </div>
  );
}

/* ============================================================================
 * 5. NEURAL HUD & GENOME MATRIX VIEW
 * ==========================================================================*/
export function OneRingNeuralHudView({ theme, onToast }: CommonViewProps) {
  const [models, setModels] = useState<KernelGenomeModel[]>([]);
  const [presets, setPresets] = useState<
    Array<{ slug: string; title: string; tagline: string; badge: string; nodeLabels: string[] }>
  >([]);
  const [telemetry, setTelemetry] = useState<KernelLabTelemetryItem[]>([]);
  const [routePrompt, setRoutePrompt] = useState("Architect a low-latency Base-8453 swap router");
  const [routed, setRouted] = useState<{
    selectedModel: string;
    confidenceScore: number;
    routedDomain: string;
    decisionRationale: string;
  } | null>(null);

  useEffect(() => {
    void (async () => {
      try {
        const [gm, hp, lab] = await Promise.all([
          oneRingKernel.genomeMatrix(),
          oneRingKernel.hudPresets(),
          oneRingKernel.labTelemetry(),
        ]);
        setModels(gm.models ?? []);
        setPresets(hp.presets ?? []);
        setTelemetry(lab.items ?? []);
      } catch {
        /* ignore */
      }
    })();
  }, []);

  async function handleRoute() {
    try {
      const res = await oneRingKernel.routeModel(routePrompt, true);
      setRouted(res);
      onToast(`Routed to ${res.selectedModel}`);
    } catch (err) {
      onToast(err instanceof Error ? err.message : "Route failed");
    }
  }

  async function handleExportJsonl() {
    try {
      const txt = await oneRingKernel.exportSftDpo();
      const blob = new Blob([txt], { type: "application/jsonl" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = "onering-sft-dpo.jsonl";
      a.click();
      URL.revokeObjectURL(url);
      onToast("Exported SFT/DPO JSONL dataset");
    } catch (err) {
      onToast(err instanceof Error ? err.message : "Export failed");
    }
  }

  return (
    <div className="mx-auto w-full max-w-[1000px] px-4 py-8 sm:px-8">
      <div className="mb-6 flex flex-wrap items-center justify-between gap-4">
        <div>
          <div className="flex items-center gap-2.5">
            <Cpu className="size-6" style={{ color: theme.accent }} />
            <h1 className="font-serif text-[28px] tracking-tight" style={{ color: theme.textPrimary }}>
              Neural HUD & 5-Model Genome
            </h1>
          </div>
          <p className="mt-1 text-[13.5px]" style={{ color: theme.textMuted }}>
            OMNI-MODEL-GENOME 45-file routing matrix, 180-node presets, and SFT/DPO lab telemetry.
          </p>
        </div>

        <button
          type="button"
          onClick={() => void handleExportJsonl()}
          className="flex items-center gap-1.5 rounded-lg px-3.5 py-2 text-[13px] font-medium"
          style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}`, color: theme.textPrimary }}
        >
          <Download className="size-3.5" />
          Export SFT/DPO (.jsonl)
        </button>
      </div>

      <div className="mb-3">
        <AsciiDragonBanner color={theme.accent} mutedColor={theme.textMuted} />
      </div>

      {/* Genome Matrix */}
      <div className="my-6 grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-5">
        {models.map((m) => (
          <div
            key={m.modelId}
            className="rounded-xl p-3.5"
            style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}` }}
          >
            <div className="text-[12.5px] font-semibold truncate" style={{ color: theme.textPrimary }}>
              {m.modelId}
            </div>
            <div className="mt-1 text-[11px]" style={{ color: theme.textMuted }}>
              {m.specialty}
            </div>
            <div className="mt-2 flex items-center justify-between text-[11px]">
              <span style={{ color: theme.accent }}>{m.trinityAvatar}</span>
              <span style={{ color: theme.textSecondary }}>{m.filesVerified}/9 verified</span>
            </div>
          </div>
        ))}
      </div>

      {/* Interactive Genome Router */}
      <div
        className="mb-6 rounded-2xl p-5"
        style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}` }}
      >
        <h2 className="mb-3 text-[15px] font-semibold" style={{ color: theme.textPrimary }}>
          Live Agent Auto-Decision Router
        </h2>
        <div className="flex flex-wrap items-center gap-2.5">
          <input
            value={routePrompt}
            onChange={(e) => setRoutePrompt(e.target.value)}
            className="flex-1 min-w-[220px] rounded-xl px-3.5 py-2 text-[13.5px] outline-none"
            style={{ backgroundColor: theme.pillBg, border: `1px solid ${theme.border}`, color: theme.textPrimary }}
          />
          <button
            type="button"
            onClick={() => void handleRoute()}
            className="flex items-center gap-1.5 rounded-xl px-4 py-2 text-[13px] font-semibold"
            style={{ backgroundColor: theme.accent, color: theme.accentTextOn }}
          >
            <Sparkles className="size-3.5" />
            Route Task
          </button>
        </div>
        {routed && (
          <div
            className="mt-3 rounded-xl p-3 text-[13px]"
            style={{ backgroundColor: theme.accentSoftBg, border: `1px solid ${theme.accent}`, color: theme.textPrimary }}
          >
            Champion: <strong>{routed.selectedModel}</strong> · Domain: {routed.routedDomain} · Confidence:{" "}
            {(routed.confidenceScore * 100).toFixed(0)}% — {routed.decisionRationale}
          </div>
        )}
      </div>

      {/* Presets & Telemetry */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <div
          className="rounded-2xl p-5"
          style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}` }}
        >
          <h3 className="mb-3 flex items-center gap-2 text-[15px] font-semibold" style={{ color: theme.textPrimary }}>
            <Layers className="size-4" style={{ color: theme.accent }} />
            Neural HUD Presets
          </h3>
          <div className="space-y-2.5">
            {presets.map((p) => (
              <div
                key={p.slug}
                className="rounded-xl p-3"
                style={{ backgroundColor: theme.pillBg, border: `1px solid ${theme.border}` }}
              >
                <div className="flex items-center justify-between">
                  <span className="text-[13.5px] font-semibold" style={{ color: theme.textPrimary }}>
                    {p.title}
                  </span>
                  <span className="text-[11px] font-medium" style={{ color: theme.accent }}>
                    {p.badge}
                  </span>
                </div>
                <p className="mt-1 text-[12px]" style={{ color: theme.textMuted }}>
                  {p.tagline}
                </p>
              </div>
            ))}
          </div>
        </div>

        <div
          className="rounded-2xl p-5"
          style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}` }}
        >
          <h3 className="mb-3 flex items-center gap-2 text-[15px] font-semibold" style={{ color: theme.textPrimary }}>
            <Activity className="size-4" style={{ color: theme.accent }} />
            10-DNA Lab Telemetry ({telemetry.length})
          </h3>
          <div className="space-y-2 max-h-64 overflow-y-auto pr-1">
            {telemetry.slice(0, 6).map((t) => (
              <div
                key={t.id}
                className="rounded-xl p-3 text-[12px]"
                style={{ backgroundColor: theme.pillBg, border: `1px solid ${theme.border}` }}
              >
                <div className="flex items-center justify-between">
                  <span className="font-mono font-semibold" style={{ color: theme.accent }}>
                    {t.dnaCode} · {t.modelSlug}
                  </span>
                  <span style={{ color: theme.textMuted }}>
                    REA {t.reaScore} · {t.latencyMs}ms
                  </span>
                </div>
                <div className="mt-1 truncate" style={{ color: theme.textSecondary }}>
                  {t.promptText}
                </div>
              </div>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}
