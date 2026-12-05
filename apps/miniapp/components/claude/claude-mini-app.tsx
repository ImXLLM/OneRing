"use client";

import { useEffect, useMemo, useRef, useState } from "react";
import {
  ArrowUp,
  AudioLines,
  Check,
  ChevronDown,
  Code2,
  Cpu,
  Flame,
  FolderKanban,
  Layers,
  Menu,
  MessageSquare,
  Mic,
  Monitor,
  Palette,
  Plug,
  Plus,
  Search,
  Settings,
  ShoppingBag,
  Sparkles,
  SquarePen,
  TrendingUp,
  Wallet,
  X,
} from "lucide-react";
import {
  DRAGON_DARK_128_URI,
  DRAGON_DARK_512_URI,
  DRAGON_LIGHT_128_URI,
  DRAGON_LIGHT_512_URI,
} from "./dragon-logo-data";
import {
  DEFAULT_USER_PROFILE,
  INITIAL_PLUGINS,
  MODELS,
  QUICK_CHIPS,
  SAMPLE_ARTIFACTS,
  SAMPLE_PROJECTS,
  SLASH_SKILLS,
  THEMES,
  type ChatThread,
  type ComposerMode,
  type NavSection,
  type SettingsTab,
  type ThemeId,
  type ThemeSpec,
  type UserProfileState,
} from "./claude-themes";
import { FormattedMessage } from "./formatted-message";
import {
  getStoredToken,
  oneRingKernel,
  type KernelMeResponse,
} from "./onering-kernel";
import {
  OneRingMarketView,
  OneRingNeuralHudView,
  OneRingQuantView,
  OneRingWalletView,
  OneRingWarRoomView,
} from "./onering-views";

type MiniTab = "chat" | "chats" | "tools" | "search";

function OneRingLogo({
  isLight,
  variant = "icon",
  className = "size-7",
}: {
  isLight?: boolean;
  variant?: "icon" | "hero";
  className?: string;
}) {
  const src =
    variant === "hero"
      ? isLight
        ? DRAGON_LIGHT_512_URI
        : DRAGON_DARK_512_URI
      : isLight
        ? DRAGON_LIGHT_128_URI
        : DRAGON_DARK_128_URI;
  const px = variant === "hero" ? 512 : 128;
  return (
    <img
      src={src}
      alt="OneRing"
      width={px}
      height={px}
      decoding="sync"
      className={`${className} object-contain shrink-0 select-none`}
    />
  );
}

function GhostIcon({ className = "size-[18px]" }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.7"
      strokeLinecap="round"
      strokeLinejoin="round"
      className={className}
      aria-hidden="true"
    >
      <path d="M9 10h.01" />
      <path d="M15 10h.01" />
      <path d="M12 2a8 8 0 0 0-8 8v11l2.8-2 2.6 2 2.6-2 2.6 2 2.6-2 2.8 2V10a8 8 0 0 0-8-8Z" />
    </svg>
  );
}

export type ClaudeMiniAppProps = {
  theme: ThemeSpec;
  onSelectTheme: (id: ThemeId) => void;
  threads: ChatThread[];
  activeThreadId: string | null;
  onSelectThread: (id: string | null) => void;
  prompt: string;
  setPrompt: (val: string) => void;
  composerMode: ComposerMode;
  setComposerMode: (m: ComposerMode) => void;
  selectedModel: (typeof MODELS)[number];
  setSelectedModel: (m: (typeof MODELS)[number]) => void;
  incognito: boolean;
  setIncognito: (v: boolean | ((p: boolean) => boolean)) => void;
  onSubmit: () => void;
  onNewChat: () => void;
  profile?: UserProfileState;
  onOpenSettings?: (tab?: SettingsTab) => void;
  onSwitchToDesktop?: () => void;
  framedOnDesktop?: boolean;
  initialTab?: MiniTab;
  initialTool?: Exclude<NavSection, "home">;
};

export function ClaudeMiniApp({
  theme,
  onSelectTheme,
  threads,
  activeThreadId,
  onSelectThread,
  prompt,
  setPrompt,
  composerMode,
  setComposerMode,
  selectedModel,
  setSelectedModel,
  incognito,
  setIncognito,
  onSubmit,
  onNewChat,
  profile = DEFAULT_USER_PROFILE,
  onOpenSettings,
  onSwitchToDesktop,
  framedOnDesktop = false,
  initialTab = "chat",
  initialTool = "market",
}: ClaudeMiniAppProps) {
  const [miniTab, setMiniTab] = useState<MiniTab>(initialTab);
  const [activeTool, setActiveTool] = useState<Exclude<NavSection, "home">>(initialTool);
  const [sessionMe, setSessionMe] = useState<KernelMeResponse | null>(null);
  const [miniToast, setMiniToast] = useState<string | null>(null);

  function showMiniToast(msg: string) {
    setMiniToast(msg);
    setTimeout(() => setMiniToast(null), 2200);
  }

  async function refreshSession() {
    try {
      const tok = getStoredToken();
      if (!tok) {
        setSessionMe(null);
        return;
      }
      setSessionMe(await oneRingKernel.me(tok));
    } catch {
      setSessionMe(null);
    }
  }

  useEffect(() => {
    void refreshSession();
  }, []);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [themeSheetOpen, setThemeSheetOpen] = useState(false);
  const [modelSheetOpen, setModelSheetOpen] = useState(false);
  const [searchQuery, setSearchQuery] = useState("");
  const textareaRef = useRef<HTMLTextAreaElement | null>(null);

  const activeThread = useMemo(
    () => threads.find((t) => t.id === activeThreadId) ?? null,
    [threads, activeThreadId],
  );

  const filteredThreads = useMemo(() => {
    if (!searchQuery.trim()) return threads;
    const q = searchQuery.toLowerCase();
    return threads.filter((t) => t.title.toLowerCase().includes(q));
  }, [threads, searchQuery]);

  const showSlashMenu = prompt.startsWith("/") && !prompt.includes(" ");

  useEffect(() => {
    const el = textareaRef.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = `${Math.min(el.scrollHeight, 140)}px`;
  }, [prompt]);

  function handleChip(starter: string) {
    setPrompt(starter);
    setMiniTab("chat");
    setTimeout(() => {
      const el = textareaRef.current;
      if (!el) return;
      el.focus();
      el.setSelectionRange(starter.length, starter.length);
    }, 0);
  }

  return (
    <div
      className={
        framedOnDesktop
          ? "min-h-[100dvh] w-full flex items-center justify-center md:py-5 md:px-4 transition-colors duration-200"
          : "h-[100dvh] w-full flex flex-col overflow-hidden transition-colors duration-200"
      }
      style={{
        backgroundColor: framedOnDesktop ? theme.sidebarBg : theme.mainBg,
        color: theme.textPrimary,
        fontFamily:
          "var(--font-inter), var(--font-vazirmatn), system-ui, -apple-system, sans-serif",
      }}
    >
      <div
        className={
          framedOnDesktop
            ? "relative flex flex-col w-full h-[100dvh] md:h-[min(860px,calc(100dvh-2.5rem))] md:max-w-[430px] md:rounded-[28px] overflow-hidden shadow-2xl"
            : "relative flex flex-col w-full h-full overflow-hidden"
        }
        style={{
          backgroundColor: theme.mainBg,
          border: framedOnDesktop ? `1px solid ${theme.composerBorder}` : undefined,
          boxShadow: framedOnDesktop ? theme.composerGlow : undefined,
        }}
      >
        {/* ── MOBILE MINI-APP TOP BAR ─────────────────────────────────── */}
        <header
          className="h-13 px-3 flex items-center justify-between shrink-0"
          style={{
            backgroundColor: theme.sidebarBg,
            borderBottom: `1px solid ${theme.border}`,
          }}
        >
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => setDrawerOpen(true)}
              className="size-9 rounded-xl flex items-center justify-center cursor-pointer"
              style={{ color: theme.textSecondary }}
              aria-label="Open menu"
            >
              <Menu className="size-5" strokeWidth={1.8} />
            </button>
            <button
              type="button"
              onClick={() => {
                onNewChat();
                setMiniTab("chat");
              }}
              className="flex items-center gap-2 text-[19px] font-normal tracking-[-0.02em] cursor-pointer"
              style={{
                color: theme.textPrimary,
                fontFamily: "var(--font-claude-serif), Georgia, serif",
              }}
            >
              <OneRingLogo isLight={theme.isLight} className="size-7" />
              <span>OneRing</span>
            </button>
            <span
              className="rounded-full px-2 py-0.5 text-[10px] font-medium"
              style={{
                backgroundColor: theme.upgradeBg,
                border: `1px solid ${theme.upgradeBorder}`,
                color: theme.upgradeText,
              }}
            >
              Mini
            </span>
          </div>

          <div className="flex items-center gap-1">
            {onSwitchToDesktop && (
              <button
                type="button"
                onClick={onSwitchToDesktop}
                title="Switch to Desktop Web App"
                aria-label="Switch to Desktop Web App"
                className="h-8 px-2 rounded-lg flex items-center gap-1 text-[11px] font-medium cursor-pointer"
                style={{
                  backgroundColor: theme.surfaceBg,
                  border: `1px solid ${theme.border}`,
                  color: theme.textSecondary,
                }}
              >
                <Monitor className="size-3.5" />
                <span className="hidden xs:inline">PC</span>
              </button>
            )}

            <button
              type="button"
              onClick={() => setThemeSheetOpen(true)}
              aria-label="Theme"
              className="size-8 rounded-lg flex items-center justify-center cursor-pointer"
              style={{
                backgroundColor: theme.surfaceBg,
                border: `1px solid ${theme.border}`,
              }}
            >
              <span
                className="size-3 rounded-full"
                style={{
                  backgroundColor: theme.swatch,
                  border: theme.isLight ? "1px solid rgba(15,23,42,0.25)" : "1px solid rgba(255,255,255,0.25)",
                  boxShadow: theme.id === "claude-default" ? undefined : `0 0 8px ${theme.swatch}`,
                }}
              />
            </button>

            <button
              type="button"
              onClick={() => setIncognito((v) => !v)}
              aria-label="Incognito"
              className="size-8 rounded-lg flex items-center justify-center cursor-pointer"
              style={{
                backgroundColor: incognito ? theme.activeNavBg : "transparent",
                color: incognito ? theme.textPrimary : theme.textMuted,
              }}
            >
              <GhostIcon className="size-[17px]" />
            </button>

            <button
              type="button"
              onClick={() => {
                onNewChat();
                setMiniTab("chat");
              }}
              aria-label="New chat"
              className="size-8 rounded-lg flex items-center justify-center cursor-pointer"
              style={{ color: theme.textPrimary }}
            >
              <SquarePen className="size-[17px]" strokeWidth={1.8} />
            </button>
          </div>
        </header>

        {/* ── MAIN MINI-APP BODY ──────────────────────────────────────── */}
        {miniTab === "chats" ? (
          <div className="flex-1 overflow-y-auto px-3 py-3 space-y-1.5">
            <div className="flex items-center justify-between px-1 pb-1">
              <h2 className="text-[13px] font-semibold" style={{ color: theme.textMuted }}>
                Chats and tasks ({threads.length})
              </h2>
              <button
                type="button"
                onClick={() => {
                  onNewChat();
                  setMiniTab("chat");
                }}
                className="text-[12px] font-medium flex items-center gap-1 cursor-pointer"
                style={{ color: theme.accent }}
              >
                <Plus className="size-3.5" />
                <span>New</span>
              </button>
            </div>
            {threads.map((t) => {
              const isActive = t.id === activeThreadId;
              return (
                <button
                  key={t.id}
                  type="button"
                  onClick={() => {
                    onSelectThread(t.id);
                    setMiniTab("chat");
                  }}
                  className="w-full rounded-xl px-3 py-3 flex items-center gap-3 text-left transition-colors cursor-pointer"
                  style={{
                    backgroundColor: isActive ? theme.activeNavBg : theme.surfaceBg,
                    border: `1px solid ${theme.border}`,
                  }}
                >
                  <span
                    className="size-2 rounded-full shrink-0"
                    style={{
                      backgroundColor: isActive ? theme.accent : "transparent",
                      border: `1.5px solid ${isActive ? theme.accent : theme.textMuted}`,
                    }}
                  />
                  <span
                    dir={t.rtl ? "rtl" : "ltr"}
                    className="flex-1 truncate text-[14px]"
                    style={{ color: theme.textPrimary }}
                  >
                    {t.title}
                  </span>
                </button>
              );
            })}
          </div>
        ) : miniTab === "tools" ? (
          <div className="flex-1 overflow-y-auto px-3.5 py-4 space-y-4">
            {miniToast && (
              <div
                className="rounded-xl px-3 py-2 text-[12px] font-medium"
                style={{
                  backgroundColor: theme.accentSoftBg,
                  border: `1px solid ${theme.accent}`,
                  color: theme.textPrimary,
                }}
              >
                {miniToast}
              </div>
            )}
            <div className="grid grid-cols-4 gap-1.5">
              {(
                [
                  { id: "market", label: "Market", icon: ShoppingBag },
                  { id: "wallet", label: "Wallet", icon: Wallet },
                  { id: "quant", label: "Quant", icon: TrendingUp },
                  { id: "war-room", label: "WarRoom", icon: Flame },
                  { id: "neural-hud", label: "Neural", icon: Cpu },
                  { id: "projects", label: "Projects", icon: FolderKanban },
                  { id: "artifacts", label: "Artifacts", icon: Layers },
                  { id: "code", label: "Code", icon: Code2 },
                ] as const
              ).map((item) => {
                const Icon = item.icon;
                const active = activeTool === item.id;
                return (
                  <button
                    key={item.id}
                    type="button"
                    onClick={() => setActiveTool(item.id)}
                    className="rounded-xl py-2 px-1 flex flex-col items-center gap-1 text-[10.5px] font-medium cursor-pointer"
                    style={{
                      backgroundColor: active ? theme.activeNavBg : theme.surfaceBg,
                      border: `1px solid ${active ? theme.composerBorder : theme.border}`,
                      color: active ? theme.textPrimary : theme.textMuted,
                    }}
                  >
                    <Icon className="size-3.5" style={{ color: active ? theme.accent : undefined }} />
                    <span>{item.label}</span>
                  </button>
                );
              })}
            </div>

            {activeTool === "market" ? (
              <div className="-mx-3.5">
                <OneRingMarketView
                  theme={theme}
                  onToast={showMiniToast}
                  sessionMe={sessionMe}
                  onRefreshSession={refreshSession}
                />
              </div>
            ) : activeTool === "wallet" ? (
              <div className="-mx-3.5">
                <OneRingWalletView
                  theme={theme}
                  onToast={showMiniToast}
                  sessionMe={sessionMe}
                  onRefreshSession={refreshSession}
                />
              </div>
            ) : activeTool === "quant" ? (
              <div className="-mx-3.5">
                <OneRingQuantView
                  theme={theme}
                  onToast={showMiniToast}
                  sessionMe={sessionMe}
                  onRefreshSession={refreshSession}
                />
              </div>
            ) : activeTool === "war-room" ? (
              <div className="-mx-3.5">
                <OneRingWarRoomView
                  theme={theme}
                  onToast={showMiniToast}
                  sessionMe={sessionMe}
                  onRefreshSession={refreshSession}
                />
              </div>
            ) : activeTool === "neural-hud" ? (
              <div className="-mx-3.5">
                <OneRingNeuralHudView
                  theme={theme}
                  onToast={showMiniToast}
                  sessionMe={sessionMe}
                  onRefreshSession={refreshSession}
                />
              </div>
            ) : activeTool === "plugins" ? (
              <div className="space-y-2.5">
                {INITIAL_PLUGINS.slice(0, 6).map((pl) => (
                  <div
                    key={pl.id}
                    className="rounded-xl p-3 flex items-center gap-3"
                    style={{
                      backgroundColor: theme.surfaceBg,
                      border: `1px solid ${theme.border}`,
                    }}
                  >
                    <div
                      className="size-8 rounded-lg flex items-center justify-center text-[12px] font-bold shrink-0"
                      style={{ backgroundColor: theme.activeNavBg, color: pl.brandColor }}
                    >
                      {pl.name[0]}
                    </div>
                    <div className="min-w-0 flex-1">
                      <p className="text-[13px] font-medium" style={{ color: theme.textPrimary }}>
                        {pl.name}
                      </p>
                      <p className="text-[11.5px] truncate" style={{ color: theme.textMuted }}>
                        {pl.description}
                      </p>
                    </div>
                  </div>
                ))}
              </div>
            ) : activeTool === "projects" ? (
              <div className="space-y-2.5">
                {SAMPLE_PROJECTS.map((p) => (
                  <div
                    key={p.id}
                    className="rounded-xl p-3.5"
                    style={{
                      backgroundColor: theme.surfaceBg,
                      border: `1px solid ${theme.border}`,
                    }}
                  >
                    <div className="flex items-center justify-between">
                      <p className="text-[13.5px] font-medium" style={{ color: theme.textPrimary }}>
                        {p.name}
                      </p>
                      <span className="text-[11px]" style={{ color: theme.accent }}>
                        {p.knowledgePct}%
                      </span>
                    </div>
                    <p className="text-[12px] mt-1" style={{ color: theme.textMuted }}>
                      {p.description}
                    </p>
                  </div>
                ))}
              </div>
            ) : activeTool === "artifacts" ? (
              <div className="space-y-2.5">
                {SAMPLE_ARTIFACTS.map((art) => (
                  <div
                    key={art.id}
                    className="rounded-xl p-3.5"
                    style={{
                      backgroundColor: theme.surfaceBg,
                      border: `1px solid ${theme.border}`,
                    }}
                  >
                    <p dir={art.rtl ? "rtl" : "ltr"} className="text-[13.5px] font-medium" style={{ color: theme.textPrimary }}>
                      {art.title}
                    </p>
                    <p className="text-[11.5px] mt-1" style={{ color: theme.textMuted }}>
                      {art.dateLabel}{art.viewsLabel ? ` · ${art.viewsLabel} views` : ""}
                    </p>
                  </div>
                ))}
              </div>
            ) : (
              /* Special ASCII Art Terminal Block inside Code Tool */
              <pre
                className="rounded-xl p-3.5 font-mono text-[11.5px] leading-6 overflow-x-auto"
                style={{
                  backgroundColor: theme.surfaceBg,
                  border: `1px solid ${theme.border}`,
                  color: theme.textSecondary,
                }}
              >
{`┌─[ ONERING MINI CODE ]───────────┐
│ $ onering status                │
│ CLI Agent : Ready               │
│ Theme     : ${theme.name.padEnd(19, " ")}│
└─────────────────────────────────┘`}
              </pre>
            )}
          </div>
        ) : miniTab === "search" ? (
          <div className="flex-1 flex flex-col overflow-hidden px-3 py-3 gap-3">
            <div
              className="flex items-center gap-2 rounded-xl px-3 h-11 shrink-0"
              style={{
                backgroundColor: theme.composerBg,
                border: `1px solid ${theme.composerBorder}`,
              }}
            >
              <Search className="size-4" style={{ color: theme.textMuted }} />
              <input
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                placeholder="Search chats and tasks..."
                className="flex-1 bg-transparent text-[15px] outline-none"
                style={{ color: theme.textPrimary }}
              />
              {searchQuery && (
                <button
                  type="button"
                  onClick={() => setSearchQuery("")}
                  className="cursor-pointer"
                  style={{ color: theme.textMuted }}
                >
                  <X className="size-4" />
                </button>
              )}
            </div>
            <div className="flex-1 overflow-y-auto space-y-1.5">
              {filteredThreads.map((t) => (
                <button
                  key={t.id}
                  type="button"
                  onClick={() => {
                    onSelectThread(t.id);
                    setMiniTab("chat");
                  }}
                  className="w-full rounded-xl px-3 py-2.5 flex items-center gap-2.5 text-left cursor-pointer"
                  style={{
                    backgroundColor: theme.surfaceBg,
                    border: `1px solid ${theme.border}`,
                  }}
                >
                  <span className="size-1.5 rounded-full shrink-0" style={{ backgroundColor: theme.accent }} />
                  <span
                    dir={t.rtl ? "rtl" : "ltr"}
                    className="flex-1 truncate text-[13.5px]"
                    style={{ color: theme.textPrimary }}
                  >
                    {t.title}
                  </span>
                </button>
              ))}
            </div>
          </div>
        ) : (
          /* ── MINI-APP HOME / ACTIVE CHAT TAB ───────────────────────── */
          <div className="flex-1 flex flex-col min-h-0">
            {activeThread ? (
              <div className="flex-1 overflow-y-auto px-3.5 py-4 space-y-4 select-text">
                {activeThread.messages.map((msg) => (
                  <div
                    key={msg.id}
                    className={`flex gap-2.5 ${msg.role === "user" ? "justify-end" : "justify-start"}`}
                  >
                    {msg.role === "assistant" && (
                      <div className="mt-0.5 shrink-0">
                        <OneRingLogo
                          isLight={theme.isLight}
                          className="size-5"
                        />
                      </div>
                    )}
                    <div
                      dir="auto"
                      className={
                        msg.role === "user"
                          ? "max-w-[85%] rounded-2xl px-3.5 py-2.5 text-[14.5px] leading-relaxed whitespace-pre-wrap"
                          : "flex-1 min-w-0 text-[14.5px]"
                      }
                      style={
                        msg.role === "user"
                          ? {
                              backgroundColor: theme.userMessageBg,
                              border: `1px solid ${theme.border}`,
                              color: theme.textPrimary,
                            }
                          : { color: theme.textPrimary }
                      }
                    >
                      {msg.role === "assistant" ? (
                        <FormattedMessage content={msg.content} theme={theme} />
                      ) : (
                        msg.content
                      )}
                    </div>
                  </div>
                ))}
              </div>
            ) : (
              <div className="flex-1 flex flex-col items-center justify-center px-5 text-center">
                <OneRingLogo
                  isLight={theme.isLight}
                  variant="hero"
                  className="size-20 mb-3.5"
                />
                <h1
                  className="text-[25px] leading-snug font-normal tracking-[-0.015em]"
                  style={{
                    color: theme.textPrimary,
                    fontFamily: "var(--font-claude-serif), Georgia, serif",
                  }}
                >
                  {incognito ? "Off the record." : "What shall we think through?"}
                </h1>
                <p className="mt-1.5 text-[12.5px]" style={{ color: theme.textMuted }}>
                  {incognito ? "Incognito session" : `${selectedModel.label} ${selectedModel.badge} · ${theme.name}`}
                </p>
              </div>
            )}

            {/* Quick Action Chips */}
            {!activeThread && (
              <div className="px-3 pb-2.5 flex items-center gap-2 overflow-x-auto no-scrollbar shrink-0">
                {QUICK_CHIPS.map((chip) => {
                  const Icon = chip.icon;
                  return (
                    <button
                      key={chip.id}
                      type="button"
                      onClick={() => handleChip(chip.prompt)}
                      className="h-8 px-3 rounded-full shrink-0 flex items-center gap-1.5 text-[12.5px] cursor-pointer"
                      style={{
                        backgroundColor: theme.pillBg,
                        border: `1px solid ${theme.border}`,
                        color: theme.textSecondary,
                      }}
                    >
                      <Icon className="size-3.5" style={{ color: theme.textMuted }} />
                      <span>{chip.label}</span>
                    </button>
                  );
                })}
              </div>
            )}

            {/* Mobile Bottom-Docked Composer */}
            <div className="px-3 pb-2.5 shrink-0 relative">
              {showSlashMenu && (
                <div
                  className="absolute bottom-full left-3 right-3 mb-2 rounded-2xl p-1.5 shadow-2xl z-30"
                  style={{
                    backgroundColor: theme.surfaceBg,
                    border: `1px solid ${theme.composerBorder}`,
                  }}
                >
                  <div className="px-2.5 py-1 text-[11px] font-medium flex items-center gap-1.5" style={{ color: theme.textMuted }}>
                    <Sparkles className="size-3" style={{ color: theme.accent }} />
                    <span>Skills</span>
                  </div>
                  {SLASH_SKILLS.filter((s) => s.cmd.startsWith(prompt.toLowerCase())).map((s) => (
                    <button
                      key={s.cmd}
                      type="button"
                      onClick={() => {
                        setPrompt(`${s.cmd} `);
                        textareaRef.current?.focus();
                      }}
                      className="w-full px-2.5 py-2 rounded-xl text-left flex items-center justify-between cursor-pointer"
                    >
                      <span className="text-[13px] font-medium" style={{ color: theme.textPrimary }}>
                        {s.cmd}
                      </span>
                      <span className="text-[11px] truncate max-w-[58%]" style={{ color: theme.textMuted }}>
                        {s.desc}
                      </span>
                    </button>
                  ))}
                </div>
              )}

              <div
                className="rounded-2xl px-3.5 pt-2.5 pb-2 transition-all"
                style={{
                  backgroundColor: theme.composerBg,
                  border: `1px solid ${theme.composerBorder}`,
                  boxShadow: theme.composerGlow,
                }}
              >
                <textarea
                  ref={textareaRef}
                  rows={1}
                  dir="auto"
                  value={prompt}
                  onChange={(e) => setPrompt(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" && !e.shiftKey) {
                      e.preventDefault();
                      onSubmit();
                    }
                  }}
                  placeholder="Type / for skills"
                  className="w-full resize-none bg-transparent text-[16px] leading-6 outline-none select-text min-h-[28px] max-h-[140px]"
                  style={{ color: theme.textPrimary }}
                />

                <div className="flex items-center justify-between pt-2">
                  <div className="flex items-center gap-1.5">
                    <button
                      type="button"
                      className="size-8 rounded-lg flex items-center justify-center cursor-pointer"
                      style={{ color: theme.textMuted }}
                      aria-label="Attach"
                    >
                      <Plus className="size-[18px]" />
                    </button>

                    <div
                      className="inline-flex items-center rounded-lg p-0.5"
                      style={{ backgroundColor: theme.mainBg }}
                    >
                      {(["Chat", "Cowork"] as const).map((m) => {
                        const active = composerMode === m;
                        return (
                          <button
                            key={m}
                            type="button"
                            onClick={() => setComposerMode(m)}
                            className="px-2 py-1 rounded-[6px] text-[12px] font-medium cursor-pointer"
                            style={
                              active
                                ? { backgroundColor: theme.activeNavBg, color: theme.textPrimary }
                                : { color: theme.textMuted }
                            }
                          >
                            {m}
                          </button>
                        );
                      })}
                    </div>
                  </div>

                  <div className="flex items-center gap-1">
                    <button
                      type="button"
                      onClick={() => setModelSheetOpen(true)}
                      className="h-8 px-2 rounded-lg flex items-center gap-1 text-[12px] cursor-pointer"
                    >
                      <span className="font-medium" style={{ color: theme.textPrimary }}>
                        {selectedModel.label}
                      </span>
                      <ChevronDown className="size-3" style={{ color: theme.textMuted }} />
                    </button>

                    <button
                      type="button"
                      className="size-8 rounded-lg flex items-center justify-center cursor-pointer"
                      style={{ color: theme.textMuted }}
                      aria-label="Mic"
                    >
                      <Mic className="size-4" />
                    </button>

                    {prompt.trim().length > 0 ? (
                      <button
                        type="button"
                        onClick={onSubmit}
                        className="size-8 rounded-xl flex items-center justify-center cursor-pointer"
                        style={{
                          backgroundColor: theme.accent,
                          color: theme.accentTextOn,
                          boxShadow: theme.accentGlow !== "none" ? theme.accentGlow : undefined,
                        }}
                        aria-label="Send"
                      >
                        <ArrowUp className="size-4" strokeWidth={2.2} />
                      </button>
                    ) : (
                      <button
                        type="button"
                        onClick={() => setComposerMode(composerMode === "Chat" ? "Cowork" : "Chat")}
                        className="size-8 rounded-xl flex items-center justify-center cursor-pointer"
                        style={{
                          backgroundColor: theme.activeNavBg,
                          color: theme.textPrimary,
                        }}
                        aria-label="Voice"
                      >
                        <AudioLines className="size-4" />
                      </button>
                    )}
                  </div>
                </div>
              </div>
            </div>
          </div>
        )}

        {/* ── MOBILE MINI-APP BOTTOM NAVIGATION BAR ───────────────────── */}
        <nav
          className="h-14 px-2 flex items-center justify-around shrink-0 pb-[env(safe-area-inset-bottom)]"
          style={{
            backgroundColor: theme.sidebarBg,
            borderTop: `1px solid ${theme.border}`,
          }}
          aria-label="Mini-App tabs"
        >
          {(
            [
              { id: "chat", label: "Chat", icon: Sparkles },
              { id: "chats", label: "History", icon: MessageSquare },
              { id: "tools", label: "Workspace", icon: Layers },
              { id: "search", label: "Search", icon: Search },
            ] as const
          ).map((item) => {
            const Icon = item.icon;
            const active = miniTab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => setMiniTab(item.id)}
                className="flex-1 h-11 rounded-xl flex flex-col items-center justify-center gap-0.5 text-[11px] font-medium transition-colors cursor-pointer"
                style={{
                  color: active ? theme.accent : theme.textMuted,
                }}
              >
                <Icon className="size-[18px]" strokeWidth={active ? 2 : 1.7} />
                <span>{item.label}</span>
              </button>
            );
          })}
        </nav>

        {/* ── SLIDE-OVER DRAWER ───────────────────────────────────────── */}
        {drawerOpen && (
          <div
            className="absolute inset-0 z-50 bg-black/55 flex"
            onClick={() => setDrawerOpen(false)}
          >
            <div
              className="w-[82%] max-w-[290px] h-full flex flex-col"
              style={{
                backgroundColor: theme.sidebarBg,
                borderRight: `1px solid ${theme.border}`,
              }}
              onClick={(e) => e.stopPropagation()}
            >
              <div className="h-13 px-4 flex items-center justify-between" style={{ borderBottom: `1px solid ${theme.border}` }}>
                <span
                  className="flex items-center gap-2 text-[19px]"
                  style={{
                    color: theme.textPrimary,
                    fontFamily: "var(--font-claude-serif), Georgia, serif",
                  }}
                >
                  <OneRingLogo isLight={theme.isLight} className="size-6" />
                  <span>OneRing</span>
                </span>
                <button
                  type="button"
                  onClick={() => setDrawerOpen(false)}
                  className="size-8 rounded-lg flex items-center justify-center cursor-pointer"
                  style={{ color: theme.textMuted }}
                >
                  <X className="size-4" />
                </button>
              </div>

              <div className="p-3 space-y-1">
                <button
                  type="button"
                  onClick={() => {
                    onNewChat();
                    setMiniTab("chat");
                    setDrawerOpen(false);
                  }}
                  className="w-full h-10 px-3 rounded-xl flex items-center gap-2.5 text-[14px] font-medium cursor-pointer"
                  style={{ backgroundColor: theme.activeNavBg, color: theme.textPrimary }}
                >
                  <Plus className="size-4" />
                  <span>New Chat</span>
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setThemeSheetOpen(true);
                    setDrawerOpen(false);
                  }}
                  className="w-full h-10 px-3 rounded-xl flex items-center justify-between text-[13.5px] cursor-pointer"
                  style={{ color: theme.textSecondary }}
                >
                  <span className="flex items-center gap-2.5">
                    <Palette className="size-4" style={{ color: theme.textMuted }} />
                    <span>Theme</span>
                  </span>
                  <span className="text-[12px]" style={{ color: theme.accent }}>
                    {theme.name}
                  </span>
                </button>
                {onOpenSettings && (
                  <button
                    type="button"
                    onClick={() => {
                      setDrawerOpen(false);
                      onOpenSettings("account");
                    }}
                    className="w-full h-10 px-3 rounded-xl flex items-center gap-2.5 text-[13.5px] cursor-pointer"
                    style={{ color: theme.textSecondary }}
                  >
                    <Settings className="size-4" style={{ color: theme.textMuted }} />
                    <span>Settings</span>
                  </button>
                )}
              </div>

              <div className="px-4 pt-2 pb-1 text-[11.5px] font-medium" style={{ color: theme.textMuted }}>
                Chats and tasks
              </div>
              <div className="flex-1 overflow-y-auto px-2.5 space-y-0.5">
                {threads.map((t) => (
                  <button
                    key={t.id}
                    type="button"
                    onClick={() => {
                      onSelectThread(t.id);
                      setMiniTab("chat");
                      setDrawerOpen(false);
                    }}
                    className="w-full h-9 px-2.5 rounded-lg flex items-center gap-2.5 text-left cursor-pointer"
                    style={{
                      backgroundColor: t.id === activeThreadId ? theme.activeNavBg : "transparent",
                      color: theme.textSecondary,
                    }}
                  >
                    <span className="size-1.5 rounded-full shrink-0" style={{ backgroundColor: theme.textMuted }} />
                    <span dir={t.rtl ? "rtl" : "ltr"} className="truncate text-[13px] flex-1">
                      {t.title}
                    </span>
                  </button>
                ))}
              </div>

              <div className="h-13 px-3.5 flex items-center justify-between" style={{ borderTop: `1px solid ${theme.border}` }}>
                <button
                  type="button"
                  onClick={() => {
                    if (onOpenSettings) {
                      setDrawerOpen(false);
                      onOpenSettings("account");
                    }
                  }}
                  className="flex items-center gap-2 cursor-pointer"
                >
                  <span
                    className="size-6 rounded-full text-white text-[12px] font-semibold flex items-center justify-center"
                    style={{ backgroundColor: profile.avatarColor }}
                  >
                    {(profile.fullName.trim()[0] ?? "J").toUpperCase()}
                  </span>
                  <span className="text-[13px]" style={{ color: theme.textSecondary }}>
                    {profile.callName || "J"} · Free
                  </span>
                </button>
                <button
                  type="button"
                  onClick={() => {
                    if (onOpenSettings) {
                      setDrawerOpen(false);
                      onOpenSettings("upgrade");
                    }
                  }}
                  className="text-[11px] font-medium cursor-pointer"
                  style={{ color: theme.upgradeText }}
                >
                  Upgrade
                </button>
              </div>
            </div>
          </div>
        )}

        {/* ── THEME BOTTOM SHEET ──────────────────────────────────────── */}
        {themeSheetOpen && (
          <div
            className="absolute inset-0 z-50 bg-black/60 flex items-end"
            onClick={() => setThemeSheetOpen(false)}
          >
            <div
              className="w-full rounded-t-2xl p-4 space-y-2"
              style={{
                backgroundColor: theme.composerBg,
                borderTop: `1px solid ${theme.composerBorder}`,
              }}
              onClick={(e) => e.stopPropagation()}
            >
              <div className="flex items-center justify-between pb-1">
                <span className="text-[14px] font-semibold" style={{ color: theme.textPrimary }}>
                  Select Theme
                </span>
                <button
                  type="button"
                  onClick={() => setThemeSheetOpen(false)}
                  className="p-1 cursor-pointer"
                  style={{ color: theme.textMuted }}
                >
                  <X className="size-4" />
                </button>
              </div>
              <div className="grid grid-cols-2 gap-2">
                {THEMES.map((t) => {
                  const active = t.id === theme.id;
                  return (
                    <button
                      key={t.id}
                      type="button"
                      onClick={() => {
                        onSelectTheme(t.id);
                        setThemeSheetOpen(false);
                      }}
                      className="px-3 py-2.5 rounded-xl flex items-center justify-between text-[12.5px] cursor-pointer"
                      style={{
                        backgroundColor: active ? theme.activeNavBg : theme.surfaceBg,
                        border: `1px solid ${active ? theme.accent : theme.border}`,
                        color: theme.textPrimary,
                      }}
                    >
                      <span className="flex items-center gap-2">
                        <span
                          className="size-3 rounded-full shrink-0"
                          style={{
                            backgroundColor: t.swatch,
                            border: t.isLight ? "1px solid rgba(15,23,42,0.25)" : "1px solid rgba(255,255,255,0.25)",
                            boxShadow: t.id === "claude-default" ? undefined : `0 0 8px ${t.swatch}`,
                          }}
                        />
                        <span className="truncate">{t.name}</span>
                      </span>
                      {active && <Check className="size-3.5 shrink-0" style={{ color: theme.accent }} />}
                    </button>
                  );
                })}
              </div>
            </div>
          </div>
        )}

        {/* ── MODEL BOTTOM SHEET ──────────────────────────────────────── */}
        {modelSheetOpen && (
          <div
            className="absolute inset-0 z-50 bg-black/60 flex items-end"
            onClick={() => setModelSheetOpen(false)}
          >
            <div
              className="w-full rounded-t-2xl p-4 space-y-2"
              style={{
                backgroundColor: theme.composerBg,
                borderTop: `1px solid ${theme.composerBorder}`,
              }}
              onClick={(e) => e.stopPropagation()}
            >
              <div className="flex items-center justify-between pb-1">
                <span className="text-[14px] font-semibold" style={{ color: theme.textPrimary }}>
                  Select Model
                </span>
                <button
                  type="button"
                  onClick={() => setModelSheetOpen(false)}
                  className="p-1 cursor-pointer"
                  style={{ color: theme.textMuted }}
                >
                  <X className="size-4" />
                </button>
              </div>
              {MODELS.map((m) => {
                const active = m.id === selectedModel.id;
                return (
                  <button
                    key={m.id}
                    type="button"
                    onClick={() => {
                      setSelectedModel(m);
                      setModelSheetOpen(false);
                    }}
                    className="w-full px-3 py-2.5 rounded-xl flex items-start justify-between text-left cursor-pointer"
                    style={{
                      backgroundColor: active ? theme.activeNavBg : theme.surfaceBg,
                      border: `1px solid ${active ? theme.accent : theme.border}`,
                    }}
                  >
                    <div>
                      <div className="text-[13.5px] font-medium" style={{ color: theme.textPrimary }}>
                        {m.label} <span style={{ color: theme.textMuted }}>{m.badge}</span>
                      </div>
                      <p className="text-[11.5px] mt-0.5" style={{ color: theme.textMuted }}>
                        {m.description}
                      </p>
                    </div>
                    {active && <Check className="size-4 mt-0.5 shrink-0" style={{ color: theme.accent }} />}
                  </button>
                );
              })}
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
