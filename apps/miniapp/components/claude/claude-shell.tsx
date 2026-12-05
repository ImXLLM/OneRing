"use client";

import { useEffect, useMemo, useRef, useState } from "react";
import {
  ArrowUp,
  ArrowUpCircle,
  AudioLines,
  Check,
  ChevronDown,
  ChevronRight,
  Code2,
  Copy,
  CornerDownLeft,
  Cpu,
  Download,
  FileCode2,
  Flame,
  FolderKanban,
  Globe,
  HelpCircle,
  Layers,
  ListFilter,
  LogOut,
  MessageCircle,
  Mic,
  MonitorSmartphone,
  MoreHorizontal,
  Palette,
  PanelLeft,
  Pin,
  Plug,
  Plus,
  RotateCcw,
  Search,
  Settings,
  ShoppingBag,
  Smartphone,
  Sparkles,
  Square,
  ThumbsDown,
  ThumbsUp,
  Trash2,
  TrendingUp,
  Wallet,
  X,
} from "lucide-react";
import { ClaudeMiniApp } from "./claude-mini-app";
import { ClaudePricingView } from "./claude-pricing-view";
import { ClaudeSettingsModal } from "./claude-settings-modal";
import {
  GetAppsModal,
  HelpShortcutsModal,
  WorkspaceSectionView,
} from "./claude-workspace-views";
import {
  DRAGON_DARK_128_URI,
  DRAGON_DARK_512_URI,
  DRAGON_LIGHT_128_URI,
  DRAGON_LIGHT_512_URI,
} from "./dragon-logo-data";
import {
  CHATS_STORAGE_KEY,
  DEFAULT_THEME_STUDIO,
  DEFAULT_USER_PROFILE,
  INITIAL_PLUGINS,
  INITIAL_THREADS,
  LANGUAGE_OPTIONS,
  MODELS,
  PROFILE_STORAGE_KEY,
  QUICK_CHIPS,
  SLASH_SKILLS,
  STUDIO_SWATCHES,
  THEME_STORAGE_KEY,
  THEME_STUDIO_STORAGE_KEY,
  THEMES,
  resolveThemeWithStudio,
  type ChatMessage,
  type ChatThread,
  type ComposerMode,
  type NavSection,
  type PluginItem,
  type SettingsTab,
  type ThemeId,
  type ThemeSpec,
  type ThemeStudioState,
  type UserProfileState,
} from "./claude-themes";
import { FormattedMessage } from "./formatted-message";
import {
  formatDinCompact,
  getStoredToken,
  oneRingKernel,
  type KernelMeResponse,
} from "./onering-kernel";
import { getOneRingBridge } from "./onering-stream";
import {
  OneRingMarketView,
  OneRingNeuralHudView,
  OneRingQuantView,
  OneRingWalletView,
  OneRingWarRoomView,
} from "./onering-views";

type DeviceOverride = "auto" | "desktop" | "mini";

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

function detectMobileDevice(): boolean {
  if (typeof window === "undefined") return false;
  const smallViewport = window.matchMedia("(max-width: 767px)").matches;
  const mobileUa = /Android|webOS|iPhone|iPad|iPod|BlackBerry|IEMobile|Opera Mini/i.test(
    navigator.userAgent,
  );
  return smallViewport || mobileUa;
}

const CHOICE_PROMPTS = [
  "Plan a calm weekend in Amsterdam with coffee spots and canals.",
  "Explain JavaScript event loops like I'm new to concurrency.",
  "Draft a concise, polite follow-up email after a product demo.",
  "Design a clean distributed rate limiter in TypeScript.",
];

export function ClaudeShell({
  forceMiniApp = false,
  initialNav = "home",
}: {
  forceMiniApp?: boolean;
  initialNav?: NavSection;
}) {
  const [themeId, setThemeId] = useState<ThemeId>("claude-default");
  const [studio, setStudio] = useState<ThemeStudioState>(DEFAULT_THEME_STUDIO);
  const [themeMenuOpen, setThemeMenuOpen] = useState(false);

  const [isMobileViewport, setIsMobileViewport] = useState(false);
  const [deviceOverride, setDeviceOverride] = useState<DeviceOverride>(
    forceMiniApp ? "mini" : "auto",
  );

  const [sidebarOpen, setSidebarOpen] = useState(true);
  const [chatsExpanded, setChatsExpanded] = useState(true);
  const [activeNav, setActiveNav] = useState<NavSection>(initialNav);
  const [sessionMe, setSessionMe] = useState<KernelMeResponse | null>(null);
  const [threads, setThreads] = useState<ChatThread[]>(INITIAL_THREADS);
  const [activeThreadId, setActiveThreadId] = useState<string | null>(null);

  const [prompt, setPrompt] = useState("");
  const [activeSkill, setActiveSkill] = useState<string | null>(null);
  const [attachedFiles, setAttachedFiles] = useState<File[]>([]);
  const [composerMode, setComposerMode] = useState<ComposerMode>("Chat");
  const [selectedModel, setSelectedModel] = useState<(typeof MODELS)[number]>(MODELS[0]);
  const [extraThinking, setExtraThinking] = useState(true);
  const [modelMenuOpen, setModelMenuOpen] = useState(false);
  const [attachMenuOpen, setAttachMenuOpen] = useState(false);
  const [userMenuOpen, setUserMenuOpen] = useState(false);
  const [languageMenuOpen, setLanguageMenuOpen] = useState(false);
  const [incognito, setIncognito] = useState(false);
  const [searchOpen, setSearchOpen] = useState(false);
  const [searchQuery, setSearchQuery] = useState("");
  const [searchCategory, setSearchCategory] = useState<
    "All" | "Artifacts" | "Chats" | "Projects" | "Sessions" | "Tasks" | "Scheduled"
  >("All");
  const [searchHighlightIdx, setSearchHighlightIdx] = useState(0);
  const [chatFilterOnlyRtl, setChatFilterOnlyRtl] = useState(false);

  const [isStreaming, setIsStreaming] = useState(false);
  const [streamingMsgId, setStreamingMsgId] = useState<string | null>(null);
  const abortRef = useRef<AbortController | null>(null);

  const [dictationLang, setDictationLang] = useState<"en-US" | "fa-IR">("en-US");
  const [isRecording, setIsRecording] = useState(false);
  const recognitionRef = useRef<{ stop: () => void } | null>(null);

  const [profile, setProfile] = useState<UserProfileState>(DEFAULT_USER_PROFILE);
  const [plugins, setPlugins] = useState<PluginItem[]>(INITIAL_PLUGINS);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsTab, setSettingsTab] = useState<SettingsTab>("account");
  const [pricingOpen, setPricingOpen] = useState(false);
  const [helpOpen, setHelpOpen] = useState(false);
  const [getAppsOpen, setGetAppsOpen] = useState(false);
  const [toastText, setToastText] = useState<string | null>(null);

  const [copiedMsgId, setCopiedMsgId] = useState<string | null>(null);
  const [likedMsgs, setLikedMsgs] = useState<Record<string, "up" | "down" | undefined>>({});
  const [openArtifact, setOpenArtifact] = useState<{ title: string; code: string } | null>(
    null,
  );

  const textareaRef = useRef<HTMLTextAreaElement | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const threadScrollRef = useRef<HTMLDivElement | null>(null);

  const baseTheme = useMemo(
    () => THEMES.find((t) => t.id === themeId) ?? THEMES[0],
    [themeId],
  );
  const theme = useMemo(
    () => resolveThemeWithStudio(baseTheme, studio),
    [baseTheme, studio],
  );

  function showToast(msg: string) {
    setToastText(msg);
    setTimeout(() => setToastText(null), 2400);
  }

  async function refreshKernelSession() {
    try {
      const tok = getStoredToken();
      if (!tok) {
        setSessionMe(null);
        return;
      }
      const me = await oneRingKernel.me(tok);
      setSessionMe(me);
    } catch {
      setSessionMe(null);
    }
  }

  useEffect(() => {
    try {
      const saved = window.localStorage.getItem(THEME_STORAGE_KEY) as ThemeId | null;
      if (saved && THEMES.some((t) => t.id === saved)) {
        setThemeId(saved);
      }
      const savedStudio = window.localStorage.getItem(THEME_STUDIO_STORAGE_KEY);
      if (savedStudio) {
        setStudio((prev) => ({ ...prev, ...JSON.parse(savedStudio) }));
      }
      const savedProfile = window.localStorage.getItem(PROFILE_STORAGE_KEY);
      if (savedProfile) {
        setProfile((prev) => ({ ...prev, ...JSON.parse(savedProfile) }));
      }
      const savedChats = window.localStorage.getItem(CHATS_STORAGE_KEY);
      if (savedChats) {
        const parsed = JSON.parse(savedChats) as ChatThread[];
        if (Array.isArray(parsed) && parsed.length > 0) {
          setThreads(parsed);
        }
      }
      if ((navigator.language || "").startsWith("fa")) {
        setDictationLang("fa-IR");
      }
      const viewParam = new URLSearchParams(window.location.search).get("view");
      if (viewParam === "mini") setDeviceOverride("mini");
      else if (viewParam === "desktop") setDeviceOverride("desktop");
    } catch {
      /* ignore */
    }

    // Initialize window.OneRing bridge & check Telegram / saved Kernel session
    getOneRingBridge();
    void (async () => {
      const w = window as unknown as { Telegram?: { WebApp?: { initData?: string } } };
      const initData = w.Telegram?.WebApp?.initData;
      if (initData && !getStoredToken()) {
        try {
          await oneRingKernel.telegramAuth(initData);
        } catch {
          /* ignore */
        }
      }
      await refreshKernelSession();
    })();

    const update = () => setIsMobileViewport(detectMobileDevice());
    update();
    window.addEventListener("resize", update);
    return () => window.removeEventListener("resize", update);
  }, []);

  useEffect(() => {
    try {
      const persistable = threads.filter((t) => !t.ephemeral);
      window.localStorage.setItem(CHATS_STORAGE_KEY, JSON.stringify(persistable));
    } catch {
      /* ignore */
    }
  }, [threads]);

  function selectTheme(nextId: ThemeId) {
    setThemeId(nextId);
    setStudio((prev) => {
      const next = { ...prev, customAccent: null };
      try {
        window.localStorage.setItem(THEME_STUDIO_STORAGE_KEY, JSON.stringify(next));
      } catch {
        /* ignore */
      }
      return next;
    });
    try {
      window.localStorage.setItem(THEME_STORAGE_KEY, nextId);
    } catch {
      /* ignore */
    }
  }

  function updateStudio(patch: Partial<ThemeStudioState>) {
    setStudio((prev) => {
      const next = { ...prev, ...patch };
      try {
        window.localStorage.setItem(THEME_STUDIO_STORAGE_KEY, JSON.stringify(next));
      } catch {
        /* ignore */
      }
      return next;
    });
  }

  function resetStudio() {
    setThemeId("claude-default");
    setStudio(DEFAULT_THEME_STUDIO);
    try {
      window.localStorage.setItem(THEME_STORAGE_KEY, "claude-default");
      window.localStorage.setItem(
        THEME_STUDIO_STORAGE_KEY,
        JSON.stringify(DEFAULT_THEME_STUDIO),
      );
    } catch {
      /* ignore */
    }
    showToast("Theme reset to OneRing Dark");
  }

  function updateProfile(patch: Partial<UserProfileState>) {
    setProfile((prev) => {
      const next = { ...prev, ...patch };
      try {
        window.localStorage.setItem(PROFILE_STORAGE_KEY, JSON.stringify(next));
      } catch {
        /* ignore */
      }
      return next;
    });
  }

  function openSettings(tab: SettingsTab = "account") {
    setSettingsTab(tab);
    setSettingsOpen(true);
    setUserMenuOpen(false);
    setLanguageMenuOpen(false);
  }

  function togglePlugin(id: string) {
    setPlugins((prev) =>
      prev.map((p) => (p.id === id ? { ...p, enabled: !p.enabled } : p)),
    );
  }

  const activeThread = useMemo(
    () => threads.find((t) => t.id === activeThreadId) ?? null,
    [threads, activeThreadId],
  );

  const visibleThreads = useMemo(() => {
    const base = chatFilterOnlyRtl ? threads.filter((t) => t.rtl) : threads;
    const sorted = [...base].sort((a, b) => Number(!!b.pinned) - Number(!!a.pinned));
    if (!searchQuery.trim()) return sorted;
    const q = searchQuery.toLowerCase();
    return sorted.filter((t) => t.title.toLowerCase().includes(q));
  }, [threads, chatFilterOnlyRtl, searchQuery]);

  const sidebarThreads = useMemo(
    () => visibleThreads.filter((t) => !t.ephemeral),
    [visibleThreads],
  );

  const slashMatches = useMemo(() => {
    if (!prompt.startsWith("/") || prompt.includes(" ")) return [];
    const q = prompt.slice(1).toLowerCase();
    return SLASH_SKILLS.filter(
      (s) =>
        s.cmd.slice(1).includes(q) ||
        s.name.toLowerCase().replace(/\s+/g, "").includes(q),
    );
  }, [prompt]);

  const showSlashMenu = slashMatches.length > 0 && prompt.startsWith("/") && !prompt.includes(" ");

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setSearchOpen((prev) => !prev);
      }
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "b") {
        e.preventDefault();
        setSidebarOpen((v) => !v);
      }
      if (e.altKey && e.key.toLowerCase() === "n") {
        e.preventDefault();
        handleNewChat();
      }
      if (e.ctrlKey && e.shiftKey && e.key === ",") {
        e.preventDefault();
        openSettings("account");
      }
      if ((e.metaKey || e.ctrlKey) && e.shiftKey && e.key.toLowerCase() === "o") {
        e.preventDefault();
        handleNewChat();
      }
      if (e.key === "Escape") {
        setSearchOpen(false);
        setModelMenuOpen(false);
        setAttachMenuOpen(false);
        setUserMenuOpen(false);
        setLanguageMenuOpen(false);
        setThemeMenuOpen(false);
        setSettingsOpen(false);
        setHelpOpen(false);
        setGetAppsOpen(false);
        setPricingOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  useEffect(() => {
    const el = textareaRef.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = `${Math.min(el.scrollHeight, 220)}px`;
  }, [prompt]);

  function stopStreaming() {
    abortRef.current?.abort();
  }

  function handleNewChat() {
    if (isStreaming) stopStreaming();
    setActiveNav("home");
    setActiveThreadId(null);
    setOpenArtifact(null);
    setPrompt("");
    setTimeout(() => textareaRef.current?.focus(), 0);
  }

  function toggleIncognito() {
    setIncognito((prev) => {
      const next = !prev;
      if (next) {
        if (isStreaming) stopStreaming();
        setActiveThreadId(null);
        setActiveNav("home");
        showToast("Incognito on: new chats aren't saved");
      } else {
        setThreads((list) => list.filter((t) => !t.ephemeral));
        setActiveThreadId(null);
        showToast("Incognito off");
      }
      return next;
    });
  }

  function exportActiveChat() {
    if (!activeThread) {
      showToast("Open a chat first to export Markdown");
      return;
    }
    const md = activeThread.messages
      .map((m) => `**${m.role === "user" ? "You" : "OneRing"}**\n\n${m.content}`)
      .join("\n\n---\n\n");
    const blob = new Blob([md], { type: "text/markdown" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `${activeThread.title.replace(/[\\/:*?"<>|]/g, "") || "onering-chat"}.md`;
    a.click();
    URL.revokeObjectURL(url);
    showToast("Exported chat as Markdown (.md)");
  }

  function toggleDictation() {
    type SpeechRecCtor = new () => {
      lang: string;
      interimResults: boolean;
      continuous: boolean;
      onresult: ((e: { results: ArrayLike<ArrayLike<{ transcript: string }>> }) => void) | null;
      onend: (() => void) | null;
      onerror: (() => void) | null;
      start: () => void;
      stop: () => void;
    };
    const w = window as unknown as {
      SpeechRecognition?: SpeechRecCtor;
      webkitSpeechRecognition?: SpeechRecCtor;
    };
    const SR = w.SpeechRecognition ?? w.webkitSpeechRecognition;
    if (!SR) {
      showToast("Dictation isn't supported in this browser");
      return;
    }
    if (isRecording && recognitionRef.current) {
      recognitionRef.current.stop();
      return;
    }
    const base = prompt ? `${prompt} ` : "";
    const rec = new SR();
    rec.lang = dictationLang;
    rec.interimResults = true;
    rec.continuous = true;
    rec.onresult = (e) => {
      let transcript = "";
      for (let i = 0; i < e.results.length; i += 1) {
        transcript += e.results[i][0]?.transcript ?? "";
      }
      setPrompt(base + transcript);
    };
    rec.onend = () => {
      setIsRecording(false);
      recognitionRef.current = null;
    };
    rec.onerror = () => {
      setIsRecording(false);
      recognitionRef.current = null;
      showToast("Dictation stopped");
    };
    recognitionRef.current = rec;
    setIsRecording(true);
    rec.start();
  }

  async function streamAssistantTurn(
    threadId: string,
    history: ChatMessage[],
    skillUsed: string | null,
    filesUsed: File[],
  ) {
    const replyId = `msg-${Date.now() + 1}`;
    const placeholder: ChatMessage = {
      id: replyId,
      role: "assistant",
      content: "",
      timestamp: "Just now",
    };

    setThreads((prev) =>
      prev.map((t) =>
        t.id === threadId ? { ...t, messages: [...t.messages, placeholder] } : t,
      ),
    );

    const ctl = new AbortController();
    abortRef.current = ctl;
    setIsStreaming(true);
    setStreamingMsgId(replyId);

    let accumulated = "";
    try {
      const bridge = getOneRingBridge();
      const stream = bridge.stream(
        history.map((m) => ({ role: m.role, content: m.content })),
        {
          model: `${selectedModel.label} ${selectedModel.badge}`,
          extraThinking,
          skill: skillUsed,
          files: filesUsed,
          mode: composerMode,
          ghost: incognito,
          themeName: theme.name,
          signal: ctl.signal,
        },
      );

      for await (const chunk of stream) {
        accumulated += chunk;
        setThreads((prev) =>
          prev.map((t) =>
            t.id === threadId
              ? {
                  ...t,
                  messages: t.messages.map((m) =>
                    m.id === replyId ? { ...m, content: accumulated } : m,
                  ),
                }
              : t,
          ),
        );
        if (threadScrollRef.current) {
          threadScrollRef.current.scrollTop = threadScrollRef.current.scrollHeight;
        }
      }
    } catch (err) {
      if ((err as { name?: string })?.name !== "AbortError") {
        accumulated += `\n\nError: ${(err as Error).message}`;
      }
      setThreads((prev) =>
        prev.map((t) =>
          t.id === threadId
            ? {
                ...t,
                messages: t.messages.map((m) =>
                  m.id === replyId ? { ...m, content: accumulated || "…" } : m,
                ),
              }
            : t,
        ),
      );
    } finally {
      setIsStreaming(false);
      setStreamingMsgId(null);
      abortRef.current = null;
    }
  }

  async function handleSubmit() {
    if (isStreaming) {
      stopStreaming();
      return;
    }
    const trimmed = prompt.trim();
    if (!trimmed) return;

    const skillUsed = activeSkill;
    const filesUsed = [...attachedFiles];

    const displayContent =
      (skillUsed ? `/${skillUsed} ` : "") +
      trimmed +
      (filesUsed.length > 0
        ? `\n\n(attached: ${filesUsed.map((f) => f.name).join(", ")})`
        : "");

    const userMsg: ChatMessage = {
      id: `msg-${Date.now()}`,
      role: "user",
      content: displayContent,
      skill: skillUsed,
      timestamp: "Just now",
    };

    setPrompt("");
    setActiveSkill(null);
    setAttachedFiles([]);
    setActiveNav("home");

    if (activeThread) {
      const nextHistory = [...activeThread.messages, userMsg];
      setThreads((prev) =>
        prev.map((t) =>
          t.id === activeThread.id ? { ...t, messages: nextHistory } : t,
        ),
      );
      await streamAssistantTurn(activeThread.id, nextHistory, skillUsed, filesUsed);
    } else {
      const isRtl = /[\u0600-\u06FF]/.test(trimmed);
      const newThread: ChatThread = {
        id: `thread-${Date.now()}`,
        title: trimmed.length > 38 ? `${trimmed.slice(0, 38)}...` : trimmed,
        rtl: isRtl,
        ephemeral: incognito,
        messages: [userMsg],
      };
      setThreads((prev) => [newThread, ...prev]);
      setActiveThreadId(newThread.id);
      await streamAssistantTurn(newThread.id, [userMsg], skillUsed, filesUsed);
    }
  }

  async function handleRegenerate(threadId: string) {
    if (isStreaming) return;
    const target = threads.find((t) => t.id === threadId);
    if (!target || target.messages.length === 0) return;

    const trimmedMsgs =
      target.messages[target.messages.length - 1]?.role === "assistant"
        ? target.messages.slice(0, -1)
        : target.messages;
    const lastUser = [...trimmedMsgs].reverse().find((m) => m.role === "user");

    setThreads((prev) =>
      prev.map((t) => (t.id === threadId ? { ...t, messages: trimmedMsgs } : t)),
    );

    await streamAssistantTurn(threadId, trimmedMsgs, lastUser?.skill ?? null, []);
  }

  function handleSelectQuickChip(chip: (typeof QUICK_CHIPS)[number]) {
    setActiveNav("home");
    if (chip.skill) {
      setActiveSkill(chip.skill);
    } else {
      const choice = CHOICE_PROMPTS[Math.floor(Math.random() * CHOICE_PROMPTS.length)];
      setPrompt(choice);
    }
    setTimeout(() => textareaRef.current?.focus(), 0);
  }

  const initialLetter =
    (profile.fullName.trim()[0] ?? profile.callName.trim()[0] ?? "J").toUpperCase();

  const showMiniApp =
    forceMiniApp ||
    deviceOverride === "mini" ||
    (deviceOverride === "auto" && isMobileViewport);

  const headlineFontFamily =
    studio.headlineFont === "sans"
      ? "var(--font-inter), var(--font-vazirmatn), system-ui, sans-serif"
      : "var(--font-claude-serif), Georgia, serif";

  const radialBackdrop =
    studio.glowPct > 0
      ? `radial-gradient(880px 420px at 50% 18%, ${theme.accentSoftBg}, transparent 70%), ${theme.mainBg}`
      : theme.mainBg;

  return (
    <>
      <input
        ref={fileInputRef}
        type="file"
        multiple
        className="hidden"
        onChange={(e) => {
          const files = e.target.files ? Array.from(e.target.files) : [];
          if (files.length > 0) {
            setAttachedFiles((prev) => [...prev, ...files]);
          }
          e.target.value = "";
        }}
      />

      {showMiniApp ? (
        <ClaudeMiniApp
          theme={theme}
          onSelectTheme={selectTheme}
          threads={sidebarThreads}
          activeThreadId={activeThreadId}
          onSelectThread={(id) => {
            setActiveThreadId(id);
            setActiveNav("home");
          }}
          prompt={prompt}
          setPrompt={setPrompt}
          composerMode={composerMode}
          setComposerMode={setComposerMode}
          selectedModel={selectedModel}
          setSelectedModel={setSelectedModel}
          incognito={incognito}
          setIncognito={toggleIncognito}
          onSubmit={handleSubmit}
          onNewChat={handleNewChat}
          profile={profile}
          onOpenSettings={(tab) => openSettings(tab ?? "account")}
          framedOnDesktop={!isMobileViewport}
          onSwitchToDesktop={
            forceMiniApp ? undefined : () => setDeviceOverride("desktop")
          }
        />
      ) : (
        <div
          className="flex h-screen w-screen overflow-hidden select-none transition-colors duration-200"
          style={{
            backgroundColor: theme.mainBg,
            color: theme.textPrimary,
            fontFamily:
              "var(--font-inter), var(--font-vazirmatn), system-ui, -apple-system, sans-serif",
          }}
        >
          {/* ── LEFT SIDEBAR (Desktop Web App) ────────────────────────── */}
          <aside
            className={`${
              sidebarOpen ? "w-[260px]" : "w-0"
            } shrink-0 flex flex-col transition-all duration-200 overflow-hidden`}
            style={{
              backgroundColor: theme.sidebarBg,
              borderRight: sidebarOpen ? `1px solid ${theme.border}` : "none",
            }}
          >
            <div className="w-[260px] h-full flex flex-col">
              {/* Top Brand Row */}
              <div className="h-12 px-3 flex items-center gap-2 shrink-0">
                <button
                  type="button"
                  onClick={() => setSidebarOpen(false)}
                  className="size-8 rounded-lg flex items-center justify-center transition-colors cursor-pointer hover:opacity-80"
                  style={{ color: theme.textMuted }}
                  aria-label="Collapse sidebar"
                >
                  <PanelLeft className="size-[17px]" strokeWidth={1.75} />
                </button>
                <button
                  type="button"
                  onClick={handleNewChat}
                  className="flex items-center gap-2 text-[20px] font-normal tracking-[-0.02em] hover:opacity-90 transition-opacity cursor-pointer"
                  style={{
                    color: theme.textPrimary,
                    fontFamily: headlineFontFamily,
                  }}
                >
                  <OneRingLogo isLight={theme.isLight} className="size-7" />
                  <span>OneRing</span>
                </button>
              </div>

              {/* Primary Navigation */}
              <nav className="px-2.5 pt-1 space-y-0.5 shrink-0" aria-label="Workspace navigation">
                <button
                  type="button"
                  onClick={handleNewChat}
                  className="w-full h-9 px-2.5 rounded-lg flex items-center gap-2.5 text-[13.5px] font-medium transition-colors cursor-pointer"
                  style={
                    activeNav === "home" && activeThreadId === null
                      ? { backgroundColor: theme.activeNavBg, color: theme.textPrimary }
                      : { color: theme.textSecondary }
                  }
                >
                  <Plus className="size-[16px]" style={{ color: theme.textMuted }} strokeWidth={1.8} />
                  <span>New</span>
                </button>

                <button
                  type="button"
                  onClick={() => setSearchOpen(true)}
                  className="w-full h-9 px-2.5 rounded-lg flex items-center gap-2.5 text-[13.5px] transition-colors cursor-pointer hover:opacity-90"
                  style={{ color: theme.textSecondary }}
                >
                  <Search className="size-[15px]" style={{ color: theme.textMuted }} strokeWidth={1.75} />
                  <span>Search</span>
                </button>

                <button
                  type="button"
                  onClick={() => {
                    setActiveNav("projects");
                    setActiveThreadId(null);
                    setOpenArtifact(null);
                  }}
                  className="w-full h-9 px-2.5 rounded-lg flex items-center gap-2.5 text-[13.5px] transition-colors cursor-pointer"
                  style={
                    activeNav === "projects"
                      ? { backgroundColor: theme.activeNavBg, color: theme.textPrimary }
                      : { color: theme.textSecondary }
                  }
                >
                  <FolderKanban className="size-[15px]" style={{ color: theme.textMuted }} strokeWidth={1.75} />
                  <span>Projects</span>
                </button>

                <button
                  type="button"
                  onClick={() => {
                    setActiveNav("artifacts");
                    setActiveThreadId(null);
                    setOpenArtifact(null);
                  }}
                  className="w-full h-9 px-2.5 rounded-lg flex items-center gap-2.5 text-[13.5px] transition-colors cursor-pointer"
                  style={
                    activeNav === "artifacts"
                      ? { backgroundColor: theme.activeNavBg, color: theme.textPrimary }
                      : { color: theme.textSecondary }
                  }
                >
                  <Layers className="size-[15px]" style={{ color: theme.textMuted }} strokeWidth={1.75} />
                  <span>Artifacts</span>
                </button>

                <button
                  type="button"
                  onClick={() => {
                    setActiveNav("code");
                    setActiveThreadId(null);
                    setOpenArtifact(null);
                  }}
                  className="w-full h-9 px-2.5 rounded-lg flex items-center justify-between text-[13.5px] transition-colors cursor-pointer"
                  style={
                    activeNav === "code"
                      ? { backgroundColor: theme.activeNavBg, color: theme.textPrimary }
                      : { color: theme.textSecondary }
                  }
                >
                  <span className="flex items-center gap-2.5">
                    <Code2 className="size-[15px]" style={{ color: theme.textMuted }} strokeWidth={1.75} />
                    <span>Code</span>
                  </span>
                  <span
                    className="rounded-[5px] px-1.5 py-[1px] text-[10.5px] font-medium"
                    style={{
                      border: `1px solid ${theme.upgradeBorder}`,
                      backgroundColor: theme.upgradeBg,
                      color: theme.upgradeText,
                    }}
                  >
                    Upgrade
                  </span>
                </button>

                <button
                  type="button"
                  onClick={() => {
                    setActiveNav("plugins");
                    setActiveThreadId(null);
                    setOpenArtifact(null);
                  }}
                  className="w-full h-9 px-2.5 rounded-lg flex items-center gap-2.5 text-[13.5px] transition-colors cursor-pointer"
                  style={
                    activeNav === "plugins"
                      ? { backgroundColor: theme.activeNavBg, color: theme.textPrimary }
                      : { color: theme.textSecondary }
                  }
                >
                  <Plug className="size-[15px]" style={{ color: theme.textMuted }} strokeWidth={1.75} />
                  <span>Plugins</span>
                </button>

                {/* OneRing OS Modules */}
                <div className="pt-2.5 pb-1 px-2.5 text-[11px] font-medium uppercase tracking-wider" style={{ color: theme.textMuted }}>
                  OneRing OS
                </div>
                {(
                  [
                    { id: "market", label: "Market", icon: ShoppingBag },
                    { id: "wallet", label: "Wallet & Base", icon: Wallet },
                    { id: "quant", label: "Quant Desk", icon: TrendingUp },
                    { id: "war-room", label: "War Room", icon: Flame },
                    { id: "neural-hud", label: "Neural HUD", icon: Cpu },
                  ] as const
                ).map((item) => {
                  const Icon = item.icon;
                  const active = activeNav === item.id;
                  return (
                    <button
                      key={item.id}
                      type="button"
                      onClick={() => {
                        setActiveNav(item.id);
                        setActiveThreadId(null);
                        setOpenArtifact(null);
                      }}
                      className="w-full h-8 px-2.5 rounded-lg flex items-center justify-between text-[13px] transition-colors cursor-pointer"
                      style={
                        active
                          ? { backgroundColor: theme.activeNavBg, color: theme.textPrimary }
                          : { color: theme.textSecondary }
                      }
                    >
                      <span className="flex items-center gap-2.5">
                        <Icon
                          className="size-[14.5px]"
                          style={{ color: active ? theme.accent : theme.textMuted }}
                          strokeWidth={1.75}
                        />
                        <span>{item.label}</span>
                      </span>
                      {item.id === "wallet" && sessionMe && (
                        <span className="text-[11px] font-medium" style={{ color: theme.accent }}>
                          {formatDinCompact(sessionMe.balance)}
                        </span>
                      )}
                    </button>
                  );
                })}
              </nav>

              {/* Chats and tasks */}
              <div className="mt-5 flex-1 min-h-0 flex flex-col">
                <div className="px-3.5 py-1.5 flex items-center justify-between shrink-0">
                  <button
                    type="button"
                    onClick={() => setChatsExpanded((v) => !v)}
                    className="flex items-center gap-1 text-[12px] font-medium transition-colors cursor-pointer"
                    style={{ color: theme.textMuted }}
                  >
                    <span>Chats and tasks</span>
                    <ChevronDown
                      className={`size-3.5 transition-transform ${chatsExpanded ? "" : "-rotate-90"}`}
                    />
                  </button>
                  <button
                    type="button"
                    onClick={() => setChatFilterOnlyRtl((v) => !v)}
                    title={chatFilterOnlyRtl ? "Show all chats" : "Filter Persian chats"}
                    className="p-1 rounded transition-colors cursor-pointer"
                    style={{ color: chatFilterOnlyRtl ? theme.accent : theme.textMuted }}
                  >
                    <ListFilter className="size-3.5" />
                  </button>
                </div>

                {chatsExpanded && (
                  <div className="flex-1 overflow-y-auto px-2 py-0.5 space-y-0.5">
                    {sidebarThreads.map((thread) => {
                      const isActive = activeThreadId === thread.id;
                      return (
                        <div
                          key={thread.id}
                          className="group w-full h-8 px-2.5 rounded-lg flex items-center gap-2 text-left transition-colors"
                          style={
                            isActive
                              ? { backgroundColor: theme.activeNavBg, color: theme.textPrimary }
                              : { color: theme.textSecondary }
                          }
                        >
                          <button
                            type="button"
                            onClick={() => {
                              if (isStreaming) stopStreaming();
                              setActiveThreadId(thread.id);
                              setActiveNav("home");
                              setOpenArtifact(null);
                            }}
                            className="flex-1 min-w-0 flex items-center gap-2.5 text-left cursor-pointer"
                          >
                            <span
                              className="size-[7px] rounded-full shrink-0"
                              style={{
                                backgroundColor: thread.pinned ? theme.accent : "transparent",
                                border: `1px solid ${
                                  isActive || thread.pinned ? theme.accent : theme.textMuted
                                }`,
                              }}
                              aria-hidden="true"
                            />
                            <span
                              dir={thread.rtl ? "rtl" : "ltr"}
                              className="flex-1 text-[13px] whitespace-nowrap overflow-hidden"
                              style={{
                                WebkitMaskImage:
                                  "linear-gradient(to right, black 78%, transparent 100%)",
                                maskImage:
                                  "linear-gradient(to right, black 78%, transparent 100%)",
                              }}
                            >
                              {thread.title}
                            </span>
                          </button>
                          <div className="hidden group-hover:flex items-center gap-0.5 shrink-0">
                            <button
                              type="button"
                              onClick={() =>
                                setThreads((prev) =>
                                  prev.map((t) =>
                                    t.id === thread.id ? { ...t, pinned: !t.pinned } : t,
                                  ),
                                )
                              }
                              title={thread.pinned ? "Unpin" : "Pin chat"}
                              className="p-1 rounded hover:opacity-80 cursor-pointer"
                              style={{ color: thread.pinned ? theme.accent : theme.textMuted }}
                            >
                              <Pin className="size-3" />
                            </button>
                            <button
                              type="button"
                              onClick={() => {
                                setThreads((prev) => prev.filter((t) => t.id !== thread.id));
                                if (activeThreadId === thread.id) setActiveThreadId(null);
                              }}
                              title="Delete chat"
                              className="p-1 rounded hover:text-rose-400 cursor-pointer"
                              style={{ color: theme.textMuted }}
                            >
                              <Trash2 className="size-3" />
                            </button>
                          </div>
                        </div>
                      );
                    })}
                  </div>
                )}
              </div>

              {/* Bottom User Bar + Popover Menu */}
              <div
                className="relative h-12 px-3 flex items-center justify-between shrink-0"
                style={{ borderTop: `1px solid ${theme.border}` }}
              >
                <button
                  type="button"
                  onClick={() => {
                    setUserMenuOpen((v) => !v);
                    setLanguageMenuOpen(false);
                  }}
                  className="flex items-center gap-2 rounded-lg px-2 py-1 transition-colors cursor-pointer"
                  style={{
                    backgroundColor: userMenuOpen ? theme.activeNavBg : "transparent",
                  }}
                >
                  <span
                    className="size-6 rounded-full text-white text-[12px] font-semibold flex items-center justify-center"
                    style={{ backgroundColor: profile.avatarColor }}
                  >
                    {initialLetter}
                  </span>
                  <span className="text-[13px]" style={{ color: theme.textSecondary }}>
                    {profile.callName || "J"} · Free
                  </span>
                  <ChevronDown className="size-3.5" style={{ color: theme.textMuted }} />
                </button>

                <button
                  type="button"
                  onClick={() => setGetAppsOpen(true)}
                  className="size-8 rounded-lg flex items-center justify-center transition-colors cursor-pointer hover:opacity-80"
                  style={{ color: theme.textMuted }}
                  title="Get apps and extensions"
                  aria-label="Get apps and extensions"
                >
                  <MonitorSmartphone className="size-[16px]" strokeWidth={1.7} />
                </button>

                {userMenuOpen && (
                  <div
                    className="absolute bottom-13 left-2.5 w-[250px] rounded-xl p-1.5 shadow-2xl text-[13px] z-50"
                    style={{
                      backgroundColor: theme.composerBg,
                      border: `1px solid ${theme.composerBorder}`,
                      boxShadow: theme.composerGlow,
                    }}
                  >
                    <div
                      className="px-2.5 py-2 text-[12.5px] truncate"
                      style={{ color: theme.textMuted }}
                    >
                      {profile.email}
                    </div>

                    <button
                      type="button"
                      onClick={() => openSettings("account")}
                      className="w-full px-2.5 py-2 rounded-lg flex items-center justify-between cursor-pointer hover:opacity-90"
                      style={{ color: theme.textPrimary }}
                    >
                      <span className="flex items-center gap-2.5">
                        <Settings className="size-4" style={{ color: theme.textMuted }} />
                        <span>Settings</span>
                      </span>
                      <span className="text-[11.5px]" style={{ color: theme.textMuted }}>
                        Ctrl+Shift+,
                      </span>
                    </button>

                    <div className="relative">
                      <button
                        type="button"
                        onClick={() => setLanguageMenuOpen((v) => !v)}
                        className="w-full px-2.5 py-2 rounded-lg flex items-center justify-between cursor-pointer hover:opacity-90"
                        style={{ color: theme.textPrimary }}
                      >
                        <span className="flex items-center gap-2.5">
                          <Globe className="size-4" style={{ color: theme.textMuted }} />
                          <span>Language</span>
                        </span>
                        <span className="text-[11.5px]" style={{ color: theme.textMuted }}>
                          {profile.language.split(" ")[0]}
                        </span>
                      </button>

                      {languageMenuOpen && (
                        <div
                          className="absolute left-full bottom-0 ml-1.5 w-48 rounded-xl p-1.5 shadow-2xl z-50"
                          style={{
                            backgroundColor: theme.composerBg,
                            border: `1px solid ${theme.composerBorder}`,
                          }}
                        >
                          {LANGUAGE_OPTIONS.map((lang) => (
                            <button
                              key={lang}
                              type="button"
                              onClick={() => {
                                updateProfile({ language: lang });
                                setLanguageMenuOpen(false);
                                setUserMenuOpen(false);
                                showToast(`Language set to ${lang}`);
                              }}
                              className="w-full px-2.5 py-1.5 rounded-lg flex items-center justify-between text-[12.5px] cursor-pointer"
                              style={{ color: theme.textPrimary }}
                            >
                              <span>{lang}</span>
                              {profile.language === lang && (
                                <Check className="size-3.5" style={{ color: theme.accent }} />
                              )}
                            </button>
                          ))}
                        </div>
                      )}
                    </div>

                    <button
                      type="button"
                      onClick={() => {
                        setUserMenuOpen(false);
                        setHelpOpen(true);
                      }}
                      className="w-full px-2.5 py-2 rounded-lg flex items-center justify-between cursor-pointer hover:opacity-90"
                      style={{ color: theme.textPrimary }}
                    >
                      <span className="flex items-center gap-2.5">
                        <HelpCircle className="size-4" style={{ color: theme.textMuted }} />
                        <span>Help</span>
                      </span>
                      <ChevronRight className="size-3.5" style={{ color: theme.textMuted }} />
                    </button>

                    <div className="my-1.5 h-px" style={{ backgroundColor: theme.border }} />

                    <button
                      type="button"
                      onClick={() => {
                        setUserMenuOpen(false);
                        setPricingOpen(true);
                      }}
                      className="w-full px-2.5 py-2 rounded-lg flex items-center gap-2.5 cursor-pointer hover:opacity-90"
                      style={{ color: theme.textPrimary }}
                    >
                      <ArrowUpCircle className="size-4" style={{ color: theme.textMuted }} />
                      <span>Upgrade plan</span>
                    </button>

                    <button
                      type="button"
                      onClick={() => {
                        setUserMenuOpen(false);
                        setGetAppsOpen(true);
                      }}
                      className="w-full px-2.5 py-2 rounded-lg flex items-center gap-2.5 cursor-pointer hover:opacity-90"
                      style={{ color: theme.textPrimary }}
                    >
                      <MonitorSmartphone className="size-4" style={{ color: theme.textMuted }} />
                      <span>Get apps and extensions</span>
                    </button>

                    <div className="my-1.5 h-px" style={{ backgroundColor: theme.border }} />

                    <button
                      type="button"
                      onClick={() => {
                        setUserMenuOpen(false);
                        handleNewChat();
                        showToast("Signed out of local preview session");
                      }}
                      className="w-full px-2.5 py-2 rounded-lg flex items-center gap-2.5 cursor-pointer hover:opacity-90"
                      style={{ color: theme.textSecondary }}
                    >
                      <LogOut className="size-4" style={{ color: theme.textMuted }} />
                      <span>Log out</span>
                    </button>
                  </div>
                )}
              </div>
            </div>
          </aside>

          {/* ── MAIN WORKSPACE ────────────────────────────────────────── */}
          <main
            className="flex-1 min-w-0 relative flex flex-col transition-colors duration-200"
            style={{ background: radialBackdrop }}
          >
            {/* Top Header */}
            <header className="h-12 px-4 flex items-center justify-between shrink-0">
              <div className="flex items-center gap-2 min-w-[76px]">
                {!sidebarOpen && (
                  <button
                    type="button"
                    onClick={() => setSidebarOpen(true)}
                    className="size-8 rounded-lg flex items-center justify-center transition-colors cursor-pointer"
                    style={{ color: theme.textMuted }}
                    aria-label="Open sidebar"
                  >
                    <PanelLeft className="size-[17px]" strokeWidth={1.75} />
                  </button>
                )}
              </div>

              <div
                className="inline-flex items-center gap-1.5 rounded-full px-3.5 py-1 text-[12.5px]"
                style={{
                  backgroundColor: theme.surfaceBg,
                  border: `1px solid ${theme.border}`,
                  color: theme.textMuted,
                }}
              >
                <span>{incognito ? "Incognito mode" : "Free plan"}</span>
                <span>·</span>
                <button
                  type="button"
                  onClick={() => setPricingOpen(true)}
                  className="hover:underline underline-offset-2 cursor-pointer"
                  style={{ color: theme.upgradeText }}
                >
                  Upgrade
                </button>
              </div>

              {/* Right Controls: Mini-App Preview + Theme Studio + Incognito Ghost */}
              <div className="relative flex items-center gap-1.5 min-w-[76px] justify-end">
                <button
                  type="button"
                  onClick={() => setDeviceOverride("mini")}
                  title="Open Mobile Mini Web App view"
                  aria-label="Open Mobile Mini Web App view"
                  className="h-8 px-2.5 rounded-lg hidden md:flex items-center gap-1.5 text-[12px] font-medium transition-colors cursor-pointer"
                  style={{
                    backgroundColor: theme.surfaceBg,
                    border: `1px solid ${theme.border}`,
                    color: theme.textSecondary,
                  }}
                >
                  <Smartphone className="size-3.5" style={{ color: theme.textMuted }} />
                  <span>Mini-App</span>
                </button>

                <button
                  type="button"
                  onClick={() => setThemeMenuOpen((v) => !v)}
                  title="Theme Studio"
                  aria-label="Theme Studio"
                  className="h-8 px-2.5 rounded-lg flex items-center gap-1.5 text-[12px] font-medium transition-all cursor-pointer"
                  style={{
                    backgroundColor: theme.surfaceBg,
                    border: `1px solid ${theme.border}`,
                    color: theme.textSecondary,
                    boxShadow:
                      theme.accentGlow !== "none"
                        ? theme.accentGlow
                        : undefined,
                  }}
                >
                  <span
                    className="size-2.5 rounded-full shrink-0"
                    style={{
                      backgroundColor: theme.swatch,
                      border: theme.isLight
                        ? "1px solid rgba(15,23,42,0.25)"
                        : "1px solid rgba(255,255,255,0.25)",
                      boxShadow: `0 0 8px ${theme.swatch}`,
                    }}
                  />
                  <Palette className="size-3.5" style={{ color: theme.textMuted }} />
                  <span className="hidden lg:inline">{theme.name}</span>
                </button>

                {/* ── UPGRADED THEME STUDIO POPOVER (v3 + 6 Core Themes) ── */}
                {themeMenuOpen && (
                  <div
                    className="absolute top-10 right-0 w-72 rounded-2xl p-3.5 shadow-2xl z-50 space-y-3.5"
                    style={{
                      backgroundColor: theme.composerBg,
                      border: `1px solid ${theme.composerBorder}`,
                      boxShadow: theme.composerGlow,
                    }}
                  >
                    <div className="flex items-center justify-between">
                      <span
                        className="text-[15px] font-medium"
                        style={{
                          color: theme.textPrimary,
                          fontFamily: headlineFontFamily,
                        }}
                      >
                        Theme studio
                      </span>
                      <button
                        type="button"
                        onClick={resetStudio}
                        className="text-[11.5px] underline cursor-pointer"
                        style={{ color: theme.textMuted }}
                      >
                        Reset theme
                      </button>
                    </div>

                    {/* 6 Core Presets */}
                    <div className="space-y-1">
                      {THEMES.map((t) => {
                        const active = t.id === theme.id && !studio.customAccent;
                        return (
                          <button
                            key={t.id}
                            type="button"
                            onClick={() => selectTheme(t.id)}
                            className="w-full px-2.5 py-1.5 rounded-lg flex items-center justify-between text-[12.5px] transition-colors cursor-pointer"
                            style={
                              active
                                ? { backgroundColor: theme.activeNavBg, color: theme.textPrimary }
                                : { color: theme.textSecondary }
                            }
                          >
                            <span className="flex items-center gap-2">
                              <span
                                className="size-3 rounded-full shrink-0"
                                style={{
                                  backgroundColor: t.swatch,
                                  border: t.isLight
                                    ? "1px solid rgba(15,23,42,0.25)"
                                    : "1px solid rgba(255,255,255,0.25)",
                                  boxShadow:
                                    t.id === "claude-default" ? undefined : `0 0 8px ${t.swatch}`,
                                }}
                              />
                              <span>{t.name}</span>
                            </span>
                            {active && <Check className="size-3.5" style={{ color: theme.accent }} />}
                          </button>
                        );
                      })}
                    </div>

                    {/* Studio Accent Swatches + Custom Color Picker */}
                    <div className="pt-2 space-y-2" style={{ borderTop: `1px solid ${theme.border}` }}>
                      <span className="text-[11.5px] block" style={{ color: theme.textMuted }}>
                        Accent color
                      </span>
                      <div className="flex items-center gap-2 flex-wrap">
                        {STUDIO_SWATCHES.map((sw) => {
                          const selected = studio.customAccent === sw.hex;
                          return (
                            <button
                              key={sw.name}
                              type="button"
                              title={sw.name}
                              aria-label={sw.name}
                              onClick={() => updateStudio({ customAccent: sw.hex })}
                              className="size-6 rounded-full cursor-pointer transition-transform hover:scale-110"
                              style={{
                                backgroundColor: sw.hex,
                                outline: selected ? `2px solid ${theme.textPrimary}` : undefined,
                                outlineOffset: "2px",
                              }}
                            />
                          );
                        })}
                        <label
                          title="Custom accent color"
                          className="size-6 rounded-full cursor-pointer overflow-hidden relative border"
                          style={{
                            borderColor: theme.border,
                            background:
                              "conic-gradient(red, yellow, lime, cyan, blue, magenta, red)",
                          }}
                        >
                          <input
                            type="color"
                            value={theme.accent}
                            onChange={(e) => updateStudio({ customAccent: e.target.value })}
                            className="absolute inset-0 opacity-0 cursor-pointer"
                            aria-label="Custom accent color"
                          />
                        </label>
                      </div>
                    </div>

                    {/* Glow Intensity Slider */}
                    <div className="space-y-1">
                      <div className="flex items-center justify-between text-[11.5px]" style={{ color: theme.textMuted }}>
                        <span>Glow</span>
                        <span>{studio.glowPct}%</span>
                      </div>
                      <input
                        type="range"
                        min={0}
                        max={45}
                        value={studio.glowPct}
                        onChange={(e) => updateStudio({ glowPct: Number(e.target.value) })}
                        className="w-full cursor-pointer"
                        style={{ accentColor: theme.accent }}
                      />
                    </div>

                    {/* Headline Font Toggle */}
                    <div className="space-y-1.5">
                      <span className="text-[11.5px] block" style={{ color: theme.textMuted }}>
                        Headline font
                      </span>
                      <div
                        className="grid grid-cols-2 rounded-lg p-0.5 text-[12px]"
                        style={{ backgroundColor: theme.mainBg, border: `1px solid ${theme.border}` }}
                      >
                        {(["serif", "sans"] as const).map((f) => {
                          const active = studio.headlineFont === f;
                          return (
                            <button
                              key={f}
                              type="button"
                              onClick={() => updateStudio({ headlineFont: f })}
                              className="py-1 rounded-[6px] capitalize cursor-pointer font-medium"
                              style={
                                active
                                  ? { backgroundColor: theme.activeNavBg, color: theme.textPrimary }
                                  : { color: theme.textMuted }
                              }
                            >
                              {f}
                            </button>
                          );
                        })}
                      </div>
                    </div>
                  </div>
                )}

                <button
                  type="button"
                  onClick={toggleIncognito}
                  title={incognito ? "Exit incognito" : "Incognito chat"}
                  aria-label="Toggle incognito mode"
                  className="size-8 rounded-lg flex items-center justify-center transition-colors cursor-pointer"
                  style={{
                    backgroundColor: incognito ? theme.activeNavBg : "transparent",
                    color: incognito ? theme.accent : theme.textMuted,
                    boxShadow: incognito ? theme.accentGlow : undefined,
                  }}
                >
                  <GhostIcon className="size-[18px]" />
                </button>
              </div>
            </header>

            {/* Secondary Sidebar Section Views */}
            {activeNav === "market" ||
            activeNav === "wallet" ||
            activeNav === "quant" ||
            activeNav === "war-room" ||
            activeNav === "neural-hud" ? (
              <div className="flex-1 min-h-0 overflow-y-auto">
                {activeNav === "market" && (
                  <OneRingMarketView
                    theme={theme}
                    onToast={showToast}
                    sessionMe={sessionMe}
                    onRefreshSession={refreshKernelSession}
                    onOpenArtifactPreview={(title, html) => {
                      setOpenArtifact({ title, code: html });
                    }}
                  />
                )}
                {activeNav === "wallet" && (
                  <OneRingWalletView
                    theme={theme}
                    onToast={showToast}
                    sessionMe={sessionMe}
                    onRefreshSession={refreshKernelSession}
                  />
                )}
                {activeNav === "quant" && (
                  <OneRingQuantView
                    theme={theme}
                    onToast={showToast}
                    sessionMe={sessionMe}
                    onRefreshSession={refreshKernelSession}
                  />
                )}
                {activeNav === "war-room" && (
                  <OneRingWarRoomView
                    theme={theme}
                    onToast={showToast}
                    sessionMe={sessionMe}
                    onRefreshSession={refreshKernelSession}
                  />
                )}
                {activeNav === "neural-hud" && (
                  <OneRingNeuralHudView
                    theme={theme}
                    onToast={showToast}
                    sessionMe={sessionMe}
                    onRefreshSession={refreshKernelSession}
                  />
                )}
              </div>
            ) : activeNav !== "home" ? (
              <WorkspaceSectionView
                section={activeNav}
                theme={theme}
                plugins={plugins}
                onTogglePlugin={togglePlugin}
                onBackToChat={handleNewChat}
                onStartChatWithPrompt={(p) => {
                  setPrompt(p);
                  setActiveNav("home");
                  setTimeout(() => textareaRef.current?.focus(), 0);
                }}
                onOpenUpgrade={() => setPricingOpen(true)}
                onToast={showToast}
                onOpenArtifactPreview={(title, html) => {
                  setOpenArtifact({ title, code: html });
                }}
              />
            ) : activeThread ? (
              /* Active Conversation Thread + Optional Artifact Side Pane */
              <div className="flex-1 min-h-0 flex">
                <div className="flex-1 flex flex-col min-w-0 min-h-0">
                  <div ref={threadScrollRef} className="flex-1 overflow-y-auto px-4 py-6">
                    <div className="mx-auto max-w-[700px] space-y-6 select-text">
                      {activeThread.messages.map((msg, idx) => {
                        const isLastMsg = idx === activeThread.messages.length - 1;
                        const isLive = isStreaming && msg.id === streamingMsgId;
                        return (
                          <div
                            key={msg.id}
                            className={`group flex gap-3 ${
                              msg.role === "user" ? "justify-end" : "justify-start"
                            }`}
                          >
                            {msg.role === "assistant" && (
                              <div className="mt-0.5 shrink-0">
                                <OneRingLogo isLight={theme.isLight} className="size-6" />
                              </div>
                            )}
                            <div className={msg.role === "user" ? "max-w-[82%]" : "flex-1 min-w-0"}>
                              <div
                                dir="auto"
                                className={
                                  msg.role === "user"
                                    ? "rounded-2xl px-4 py-2.5 text-[14.5px] leading-relaxed whitespace-pre-wrap"
                                    : "text-[15.5px]"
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
                                  <FormattedMessage
                                    content={msg.content}
                                    theme={theme}
                                    isLive={isLive}
                                  />
                                ) : (
                                  msg.content
                                )}
                              </div>

                              {msg.artifactTitle && msg.artifactCode && (
                                <button
                                  type="button"
                                  onClick={() =>
                                    setOpenArtifact({
                                      title: msg.artifactTitle!,
                                      code: msg.artifactCode!,
                                    })
                                  }
                                  className="mt-3 rounded-xl px-3.5 py-2.5 flex items-center gap-3 text-left cursor-pointer transition-all hover:opacity-90"
                                  style={{
                                    backgroundColor: theme.surfaceBg,
                                    border: `1px solid ${theme.composerBorder}`,
                                  }}
                                >
                                  <FileCode2 className="size-4 shrink-0" style={{ color: theme.accent }} />
                                  <div>
                                    <p className="text-[13px] font-medium" style={{ color: theme.textPrimary }}>
                                      {msg.artifactTitle}
                                    </p>
                                    <p className="text-[11px]" style={{ color: theme.textMuted }}>
                                      Click to open artifact
                                    </p>
                                  </div>
                                </button>
                              )}

                              {msg.role === "assistant" && !isLive && (
                                <div className="mt-2 flex items-center gap-1 opacity-70 group-hover:opacity-100 transition-opacity">
                                  <button
                                    type="button"
                                    onClick={() => {
                                      navigator.clipboard?.writeText(msg.content).catch(() => {});
                                      setCopiedMsgId(msg.id);
                                      setTimeout(() => setCopiedMsgId(null), 1600);
                                    }}
                                    title="Copy"
                                    className="size-7 rounded-md flex items-center justify-center cursor-pointer"
                                    style={{
                                      color: copiedMsgId === msg.id ? theme.accent : theme.textMuted,
                                    }}
                                  >
                                    {copiedMsgId === msg.id ? (
                                      <Check className="size-3.5" />
                                    ) : (
                                      <Copy className="size-3.5" />
                                    )}
                                  </button>
                                  <button
                                    type="button"
                                    onClick={() =>
                                      setLikedMsgs((prev) => ({
                                        ...prev,
                                        [msg.id]: prev[msg.id] === "up" ? undefined : "up",
                                      }))
                                    }
                                    title="Helpful"
                                    className="size-7 rounded-md flex items-center justify-center cursor-pointer"
                                    style={{
                                      color:
                                        likedMsgs[msg.id] === "up" ? theme.accent : theme.textMuted,
                                    }}
                                  >
                                    <ThumbsUp className="size-3.5" />
                                  </button>
                                  <button
                                    type="button"
                                    onClick={() =>
                                      setLikedMsgs((prev) => ({
                                        ...prev,
                                        [msg.id]: prev[msg.id] === "down" ? undefined : "down",
                                      }))
                                    }
                                    title="Not helpful"
                                    className="size-7 rounded-md flex items-center justify-center cursor-pointer"
                                    style={{
                                      color:
                                        likedMsgs[msg.id] === "down" ? theme.accent : theme.textMuted,
                                    }}
                                  >
                                    <ThumbsDown className="size-3.5" />
                                  </button>
                                  {isLastMsg && (
                                    <button
                                      type="button"
                                      onClick={() => handleRegenerate(activeThread.id)}
                                      title="Regenerate"
                                      className="size-7 rounded-md flex items-center justify-center cursor-pointer"
                                      style={{ color: theme.textMuted }}
                                    >
                                      <RotateCcw className="size-3.5" />
                                    </button>
                                  )}
                                </div>
                              )}
                            </div>
                          </div>
                        );
                      })}
                    </div>
                  </div>

                  <div className="px-4 pb-3 pt-2 shrink-0">
                    <div className="mx-auto w-full max-w-[700px]">
                      <ComposerBox
                        theme={theme}
                        prompt={prompt}
                        setPrompt={setPrompt}
                        activeSkill={activeSkill}
                        setActiveSkill={setActiveSkill}
                        attachedFiles={attachedFiles}
                        setAttachedFiles={setAttachedFiles}
                        onPickFiles={() => fileInputRef.current?.click()}
                        textareaRef={textareaRef}
                        composerMode={composerMode}
                        setComposerMode={setComposerMode}
                        selectedModel={selectedModel}
                        setSelectedModel={setSelectedModel}
                        extraThinking={extraThinking}
                        setExtraThinking={setExtraThinking}
                        modelMenuOpen={modelMenuOpen}
                        setModelMenuOpen={setModelMenuOpen}
                        attachMenuOpen={attachMenuOpen}
                        setAttachMenuOpen={setAttachMenuOpen}
                        showSlashMenu={showSlashMenu}
                        slashMatches={slashMatches}
                        isStreaming={isStreaming}
                        dictationLang={dictationLang}
                        onToggleDictationLang={() => {
                          const next = dictationLang === "fa-IR" ? "en-US" : "fa-IR";
                          setDictationLang(next);
                          showToast(`Dictation language: ${next}`);
                        }}
                        isRecording={isRecording}
                        onToggleDictation={toggleDictation}
                        onSubmit={handleSubmit}
                      />
                      <p className="mt-2 text-center text-[11px]" style={{ color: theme.textMuted }}>
                        OneRing is AI and can make mistakes. Please double-check responses.
                      </p>
                    </div>
                  </div>
                </div>

                {/* Artifact Side Panel */}
                {openArtifact && (
                  <aside
                    className="hidden lg:flex w-[420px] shrink-0 flex-col"
                    style={{
                      backgroundColor: theme.sidebarBg,
                      borderLeft: `1px solid ${theme.border}`,
                    }}
                  >
                    <div
                      className="h-12 px-4 flex items-center justify-between shrink-0"
                      style={{ borderBottom: `1px solid ${theme.border}` }}
                    >
                      <span className="text-[13px] font-medium truncate">
                        {openArtifact.title}
                      </span>
                      <button
                        type="button"
                        onClick={() => setOpenArtifact(null)}
                        className="p-1 rounded cursor-pointer"
                        style={{ color: theme.textMuted }}
                      >
                        <X className="size-4" />
                      </button>
                    </div>
                    <pre
                      className="flex-1 p-4 text-[12.5px] leading-6 overflow-auto font-mono select-text"
                      style={{ color: theme.textSecondary }}
                    >
                      <code>{openArtifact.code}</code>
                    </pre>
                  </aside>
                )}
              </div>
            ) : (
              /* Default Centered OneRing Home Screen */
              <div className="flex-1 flex flex-col items-center justify-center px-4 pb-16">
                <div className="flex items-center justify-center gap-4 mb-7 text-center">
                  <OneRingLogo
                    isLight={theme.isLight}
                    variant="hero"
                    className="size-14 sm:size-16 shrink-0"
                  />
                  <h1
                    className="text-[28px] sm:text-[38px] font-normal tracking-[-0.018em] leading-tight"
                    style={{
                      color: theme.textPrimary,
                      fontFamily: headlineFontFamily,
                    }}
                  >
                    {incognito ? "Off the record." : "What shall we think through?"}
                  </h1>
                </div>

                <div className="w-full max-w-[700px]">
                  <ComposerBox
                    theme={theme}
                    prompt={prompt}
                    setPrompt={setPrompt}
                    activeSkill={activeSkill}
                    setActiveSkill={setActiveSkill}
                    attachedFiles={attachedFiles}
                    setAttachedFiles={setAttachedFiles}
                    onPickFiles={() => fileInputRef.current?.click()}
                    textareaRef={textareaRef}
                    composerMode={composerMode}
                    setComposerMode={setComposerMode}
                    selectedModel={selectedModel}
                    setSelectedModel={setSelectedModel}
                    extraThinking={extraThinking}
                    setExtraThinking={setExtraThinking}
                    modelMenuOpen={modelMenuOpen}
                    setModelMenuOpen={setModelMenuOpen}
                    attachMenuOpen={attachMenuOpen}
                    setAttachMenuOpen={setAttachMenuOpen}
                    showSlashMenu={showSlashMenu}
                    slashMatches={slashMatches}
                    isStreaming={isStreaming}
                    dictationLang={dictationLang}
                    onToggleDictationLang={() => {
                      const next = dictationLang === "fa-IR" ? "en-US" : "fa-IR";
                      setDictationLang(next);
                      showToast(`Dictation language: ${next}`);
                    }}
                    isRecording={isRecording}
                    onToggleDictation={toggleDictation}
                    onSubmit={handleSubmit}
                  />
                </div>

                <div className="mt-4 flex flex-wrap items-center justify-center gap-2">
                  {QUICK_CHIPS.map((chip) => {
                    const Icon = chip.icon;
                    return (
                      <button
                        key={chip.id}
                        type="button"
                        onClick={() => handleSelectQuickChip(chip)}
                        className="h-8 px-3.5 rounded-[10px] flex items-center gap-2 text-[13px] transition-all cursor-pointer hover:opacity-90"
                        style={{
                          backgroundColor: theme.pillBg,
                          border: `1px solid ${theme.border}`,
                          color: theme.textSecondary,
                        }}
                      >
                        <Icon
                          className="size-[14px]"
                          style={{ color: theme.textMuted }}
                          strokeWidth={1.75}
                        />
                        <span>{chip.label}</span>
                      </button>
                    );
                  })}
                </div>
              </div>
            )}

            {openArtifact && (activeNav !== "home" || !activeThread) && (
              <div
                className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm"
                onClick={() => setOpenArtifact(null)}
              >
                <div
                  className="flex h-[80vh] w-full max-w-4xl flex-col overflow-hidden rounded-2xl shadow-2xl"
                  style={{
                    backgroundColor: theme.mainBg,
                    border: `1px solid ${theme.composerBorder}`,
                  }}
                  onClick={(e) => e.stopPropagation()}
                >
                  <div
                    className="flex items-center justify-between px-4 py-3"
                    style={{ borderBottom: `1px solid ${theme.border}` }}
                  >
                    <div className="flex items-center gap-2">
                      <FileCode2 className="size-4" style={{ color: theme.accent }} />
                      <span className="text-[14px] font-medium" style={{ color: theme.textPrimary }}>
                        {openArtifact.title}
                      </span>
                    </div>
                    <button
                      type="button"
                      onClick={() => setOpenArtifact(null)}
                      className="p-1 cursor-pointer"
                      style={{ color: theme.textMuted }}
                    >
                      <X className="size-4" />
                    </button>
                  </div>
                  <iframe
                    title={openArtifact.title}
                    srcDoc={openArtifact.code}
                    sandbox=""
                    className="h-full w-full flex-1 bg-white"
                  />
                </div>
              </div>
            )}
          </main>

          {/* ── COMMAND SEARCH MODAL ──────────────────────────────────── */}
          {searchOpen && (
            <div
              className="fixed inset-0 z-50 bg-black/60 backdrop-blur-[2px] flex items-start justify-center pt-16 sm:pt-20 px-4"
              onClick={() => setSearchOpen(false)}
            >
              <div
                className="w-full max-w-[660px] rounded-2xl shadow-2xl overflow-hidden flex flex-col"
                style={{
                  backgroundColor: theme.composerBg,
                  border: `1px solid ${theme.composerBorder}`,
                  boxShadow: theme.composerGlow,
                }}
                onClick={(e) => e.stopPropagation()}
              >
                {/* Search input + Filter Pills */}
                <div
                  className="px-4 pt-3.5 pb-3 space-y-3"
                  style={{ borderBottom: `1px solid ${theme.border}` }}
                >
                  <div className="flex items-center gap-2.5">
                    <input
                      autoFocus
                      value={searchQuery}
                      onChange={(e) => {
                        setSearchQuery(e.target.value);
                        setSearchHighlightIdx(0);
                      }}
                      onKeyDown={(e) => {
                        const categories = [
                          "All",
                          "Artifacts",
                          "Chats",
                          "Projects",
                          "Sessions",
                          "Tasks",
                          "Scheduled",
                        ] as const;
                        if (e.key === "ArrowDown") {
                          e.preventDefault();
                          setSearchHighlightIdx((i) =>
                            Math.min(i + 1, Math.max(0, sidebarThreads.length - 1)),
                          );
                        } else if (e.key === "ArrowUp") {
                          e.preventDefault();
                          setSearchHighlightIdx((i) => Math.max(i - 1, 0));
                        } else if (e.key === "ArrowRight") {
                          const idx = categories.indexOf(searchCategory);
                          setSearchCategory(categories[(idx + 1) % categories.length]);
                        } else if (e.key === "ArrowLeft") {
                          const idx = categories.indexOf(searchCategory);
                          setSearchCategory(
                            categories[(idx - 1 + categories.length) % categories.length],
                          );
                        } else if (e.key === "Enter" && sidebarThreads[searchHighlightIdx]) {
                          e.preventDefault();
                          setActiveThreadId(sidebarThreads[searchHighlightIdx].id);
                          setActiveNav("home");
                          setSearchOpen(false);
                        }
                      }}
                      placeholder="Search chats and actions..."
                      className="flex-1 bg-transparent text-[15px] outline-none"
                      style={{ color: theme.textPrimary }}
                    />
                    <button
                      type="button"
                      onClick={() => setSearchOpen(false)}
                      className="p-1 rounded-md cursor-pointer"
                      style={{ color: theme.textMuted }}
                    >
                      <X className="size-4" />
                    </button>
                  </div>

                  {/* Category Filter Pills */}
                  <div className="flex items-center gap-1.5 overflow-x-auto no-scrollbar">
                    {(
                      [
                        "All",
                        "Artifacts",
                        "Chats",
                        "Projects",
                        "Sessions",
                        "Tasks",
                        "Scheduled",
                      ] as const
                    ).map((cat) => {
                      const active = searchCategory === cat;
                      return (
                        <button
                          key={cat}
                          type="button"
                          onClick={() => setSearchCategory(cat)}
                          className="h-7 px-3 rounded-lg text-[12.5px] shrink-0 transition-colors cursor-pointer"
                          style={
                            active
                              ? {
                                  backgroundColor: theme.activeNavBg,
                                  border: `1px solid ${theme.composerBorder}`,
                                  color: theme.textPrimary,
                                  fontWeight: 500,
                                }
                              : { color: theme.textMuted }
                          }
                        >
                          {cat}
                        </button>
                      );
                    })}
                  </div>
                </div>

                {/* Recents + Actions */}
                <div className="max-h-[380px] overflow-y-auto px-2.5 py-3 space-y-4">
                  <div>
                    <p
                      className="px-2.5 pb-1.5 text-[11.5px] font-medium"
                      style={{ color: theme.textMuted }}
                    >
                      Recents
                    </p>
                    {sidebarThreads.length === 0 ? (
                      <p className="py-6 text-center text-[13px]" style={{ color: theme.textMuted }}>
                        No matching items in {searchCategory}.
                      </p>
                    ) : (
                      <div className="space-y-0.5">
                        {sidebarThreads.map((t, idx) => {
                          const highlighted = idx === searchHighlightIdx;
                          return (
                            <button
                              key={t.id}
                              type="button"
                              onMouseEnter={() => setSearchHighlightIdx(idx)}
                              onClick={() => {
                                setActiveThreadId(t.id);
                                setActiveNav("home");
                                setSearchOpen(false);
                              }}
                              className="w-full h-10 px-3 rounded-xl text-left text-[13.5px] flex items-center gap-3 transition-colors cursor-pointer"
                              style={
                                highlighted
                                  ? {
                                      backgroundColor: theme.activeNavBg,
                                      color: theme.textPrimary,
                                    }
                                  : { color: theme.textSecondary }
                              }
                            >
                              <MessageCircle
                                className="size-4 shrink-0"
                                style={{ color: theme.textMuted }}
                              />
                              <span
                                dir={t.rtl ? "rtl" : "ltr"}
                                className="truncate flex-1"
                              >
                                {t.title}
                              </span>
                              {highlighted && (
                                <span className="flex items-center gap-1.5 shrink-0">
                                  <MoreHorizontal
                                    className="size-4"
                                    style={{ color: theme.textMuted }}
                                  />
                                  <span
                                    className="size-6 rounded-md flex items-center justify-center"
                                    style={{
                                      backgroundColor: theme.isLight ? theme.accent : "#ECEAE4",
                                      color: theme.isLight ? theme.accentTextOn : "#18181B",
                                    }}
                                  >
                                    <CornerDownLeft className="size-3.5" />
                                  </span>
                                </span>
                              )}
                            </button>
                          );
                        })}
                      </div>
                    )}
                  </div>

                  <div>
                    <p
                      className="px-2.5 pb-1.5 text-[11.5px] font-medium"
                      style={{ color: theme.textMuted }}
                    >
                      Actions
                    </p>
                    <button
                      type="button"
                      onClick={() => {
                        handleNewChat();
                        setSearchOpen(false);
                      }}
                      className="w-full h-9 px-3 rounded-xl flex items-center justify-between text-[13.5px] cursor-pointer hover:opacity-90"
                      style={{ color: theme.textSecondary }}
                    >
                      <span className="flex items-center gap-3">
                        <Plus className="size-4" style={{ color: theme.textMuted }} />
                        <span>New chat</span>
                      </span>
                      <span className="text-[11px]" style={{ color: theme.textMuted }}>Alt N</span>
                    </button>

                    <button
                      type="button"
                      onClick={() => {
                        setSearchOpen(false);
                        exportActiveChat();
                      }}
                      className="w-full h-9 px-3 rounded-xl flex items-center justify-between text-[13.5px] cursor-pointer hover:opacity-90"
                      style={{ color: theme.textSecondary }}
                    >
                      <span className="flex items-center gap-3">
                        <Download className="size-4" style={{ color: theme.textMuted }} />
                        <span>Export chat as Markdown</span>
                      </span>
                      <span className="text-[11px]" style={{ color: theme.textMuted }}>.md</span>
                    </button>

                    <button
                      type="button"
                      onClick={() => {
                        setSearchOpen(false);
                        setThemeMenuOpen(true);
                      }}
                      className="w-full h-9 px-3 rounded-xl flex items-center gap-3 text-[13.5px] cursor-pointer hover:opacity-90"
                      style={{ color: theme.textSecondary }}
                    >
                      <Palette className="size-4" style={{ color: theme.textMuted }} />
                      <span>Theme studio</span>
                    </button>

                    <button
                      type="button"
                      onClick={() => {
                        setSearchOpen(false);
                        toggleIncognito();
                      }}
                      className="w-full h-9 px-3 rounded-xl flex items-center gap-3 text-[13.5px] cursor-pointer hover:opacity-90"
                      style={{ color: theme.textSecondary }}
                    >
                      <GhostIcon className="size-4" />
                      <span>Toggle incognito</span>
                    </button>

                    <button
                      type="button"
                      onClick={() => {
                        setSearchOpen(false);
                        setSidebarOpen((v) => !v);
                      }}
                      className="w-full h-9 px-3 rounded-xl flex items-center justify-between text-[13.5px] cursor-pointer hover:opacity-90"
                      style={{ color: theme.textSecondary }}
                    >
                      <span className="flex items-center gap-3">
                        <PanelLeft className="size-4" style={{ color: theme.textMuted }} />
                        <span>Toggle sidebar</span>
                      </span>
                      <span className="text-[11px]" style={{ color: theme.textMuted }}>Ctrl B</span>
                    </button>
                  </div>
                </div>

                {/* Bottom Keyboard Hints Footer */}
                <div
                  className="px-4 py-2.5 flex flex-wrap items-center justify-between gap-2 text-[11.5px]"
                  style={{
                    backgroundColor: theme.sidebarBg,
                    borderTop: `1px solid ${theme.border}`,
                    color: theme.textMuted,
                  }}
                >
                  <div className="flex flex-wrap items-center gap-3.5">
                    <span className="flex items-center gap-1.5">
                      <span>Close</span>
                      <kbd className="px-1.5 py-0.5 rounded text-[10.5px]" style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}` }}>Esc</kbd>
                    </span>
                    <span className="flex items-center gap-1.5">
                      <span>Change type</span>
                      <kbd className="px-1.5 py-0.5 rounded text-[10.5px]" style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}` }}>←</kbd>
                      <kbd className="px-1.5 py-0.5 rounded text-[10.5px]" style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}` }}>→</kbd>
                    </span>
                    <span className="flex items-center gap-1.5">
                      <span>Filters</span>
                      <kbd className="px-1.5 py-0.5 rounded text-[10.5px]" style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}` }}>/</kbd>
                    </span>
                    <span className="flex items-center gap-1.5">
                      <span>Actions</span>
                      <kbd className="px-1.5 py-0.5 rounded text-[10.5px]" style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}` }}>Alt</kbd>
                      <kbd className="px-1.5 py-0.5 rounded text-[10.5px]" style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}` }}>↵</kbd>
                    </span>
                  </div>
                  <span className="flex items-center gap-1.5">
                    <span>Compose</span>
                    <kbd className="px-1.5 py-0.5 rounded text-[10.5px]" style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}` }}>Tab</kbd>
                  </span>
                </div>
              </div>
            </div>
          )}
        </div>
      )}

      {/* Shared Modals available on both Desktop & Mobile Mini-App */}
      <ClaudeSettingsModal
        open={settingsOpen}
        onClose={() => setSettingsOpen(false)}
        initialTab={settingsTab}
        theme={theme}
        onSelectTheme={selectTheme}
        profile={profile}
        onUpdateProfile={updateProfile}
        plugins={plugins}
        onTogglePlugin={togglePlugin}
        onClearAllChats={() => {
          setThreads([]);
          setActiveThreadId(null);
        }}
      />

      <HelpShortcutsModal
        open={helpOpen}
        onClose={() => setHelpOpen(false)}
        theme={theme}
      />

      <GetAppsModal
        open={getAppsOpen}
        onClose={() => setGetAppsOpen(false)}
        theme={theme}
        onOpenMiniApp={forceMiniApp ? undefined : () => setDeviceOverride("mini")}
      />

      <ClaudePricingView
        open={pricingOpen}
        onClose={() => setPricingOpen(false)}
        theme={theme}
        onSelectPlan={(planName) => {
          setPricingOpen(false);
          showToast(`Selected ${planName} plan (UI preview)`);
        }}
      />

      {toastText && (
        <div
          className="fixed bottom-5 right-5 z-[60] rounded-xl px-4 py-2.5 text-[13px] shadow-2xl"
          style={{
            backgroundColor: theme.composerBg,
            border: `1px solid ${theme.composerBorder}`,
            color: theme.textPrimary,
          }}
        >
          {toastText}
        </div>
      )}
    </>
  );
}

/* ── COMPOSER CARD COMPONENT ───────────────────────────────────────────── */

type ComposerBoxProps = {
  theme: ThemeSpec;
  prompt: string;
  setPrompt: (val: string) => void;
  activeSkill: string | null;
  setActiveSkill: (s: string | null) => void;
  attachedFiles: File[];
  setAttachedFiles: React.Dispatch<React.SetStateAction<File[]>>;
  onPickFiles: () => void;
  textareaRef: React.RefObject<HTMLTextAreaElement | null>;
  composerMode: ComposerMode;
  setComposerMode: (m: ComposerMode) => void;
  selectedModel: (typeof MODELS)[number];
  setSelectedModel: (m: (typeof MODELS)[number]) => void;
  extraThinking: boolean;
  setExtraThinking: (v: boolean | ((p: boolean) => boolean)) => void;
  modelMenuOpen: boolean;
  setModelMenuOpen: (v: boolean | ((p: boolean) => boolean)) => void;
  attachMenuOpen: boolean;
  setAttachMenuOpen: (v: boolean | ((p: boolean) => boolean)) => void;
  showSlashMenu: boolean;
  slashMatches: typeof SLASH_SKILLS;
  isStreaming: boolean;
  dictationLang: "en-US" | "fa-IR";
  onToggleDictationLang: () => void;
  isRecording: boolean;
  onToggleDictation: () => void;
  onSubmit: () => void;
};

function ComposerBox({
  theme,
  prompt,
  setPrompt,
  activeSkill,
  setActiveSkill,
  attachedFiles,
  setAttachedFiles,
  onPickFiles,
  textareaRef,
  composerMode,
  setComposerMode,
  selectedModel,
  setSelectedModel,
  extraThinking,
  setExtraThinking,
  modelMenuOpen,
  setModelMenuOpen,
  attachMenuOpen,
  setAttachMenuOpen,
  showSlashMenu,
  slashMatches,
  isStreaming,
  dictationLang,
  onToggleDictationLang,
  isRecording,
  onToggleDictation,
  onSubmit,
}: ComposerBoxProps) {
  const hasText = prompt.trim().length > 0;
  const [slashIdx, setSlashIdx] = useState(0);

  return (
    <div
      className="relative w-full rounded-[20px] px-4 pt-3.5 pb-2.5 transition-all"
      style={{
        backgroundColor: theme.composerBg,
        border: `1px solid ${theme.composerBorder}`,
        boxShadow: theme.composerGlow,
      }}
    >
      {showSlashMenu && (
        <div
          className="absolute bottom-full left-0 mb-2 w-72 rounded-xl p-1.5 shadow-2xl z-40"
          style={{
            backgroundColor: theme.surfaceBg,
            border: `1px solid ${theme.composerBorder}`,
          }}
        >
          <div
            className="px-2.5 py-1 text-[11px] font-medium flex items-center gap-1.5"
            style={{ color: theme.textMuted }}
          >
            <Sparkles className="size-3" style={{ color: theme.accent }} />
            <span>Skills</span>
          </div>
          {slashMatches.map((skill, idx) => (
            <button
              key={skill.cmd}
              type="button"
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => {
                setActiveSkill(skill.name);
                setPrompt("");
                textareaRef.current?.focus();
              }}
              className="w-full px-2.5 py-1.5 rounded-lg text-left flex items-center justify-between cursor-pointer"
              style={idx === slashIdx ? { backgroundColor: theme.activeNavBg } : undefined}
            >
              <span className="text-[12.5px] font-medium" style={{ color: theme.textPrimary }}>
                {skill.cmd}
              </span>
              <span className="text-[11px] truncate ml-3" style={{ color: theme.textMuted }}>
                {skill.desc}
              </span>
            </button>
          ))}
        </div>
      )}

      {/* Skill & Attachment Pill Tags */}
      {(activeSkill || attachedFiles.length > 0) && (
        <div className="flex flex-wrap gap-1.5 mb-2">
          {activeSkill && (
            <span
              className="inline-flex items-center gap-1.5 rounded-lg px-2.5 py-0.5 text-[12.5px] font-medium"
              style={{
                backgroundColor: theme.activeNavBg,
                border: `1px solid ${theme.composerBorder}`,
                color: theme.accent,
              }}
            >
              <span>/{activeSkill}</span>
              <button
                type="button"
                onClick={() => setActiveSkill(null)}
                className="cursor-pointer opacity-80 hover:opacity-100"
                aria-label="Remove skill"
              >
                <X className="size-3.5" />
              </button>
            </span>
          )}
          {attachedFiles.map((file, idx) => (
            <span
              key={`${file.name}-${idx}`}
              dir="auto"
              className="inline-flex items-center gap-1.5 rounded-lg px-2.5 py-0.5 text-[12.5px]"
              style={{
                backgroundColor: theme.surfaceBg,
                border: `1px solid ${theme.border}`,
                color: theme.textSecondary,
              }}
            >
              <span className="truncate max-w-[180px]">{file.name}</span>
              <button
                type="button"
                onClick={() =>
                  setAttachedFiles((prev) => prev.filter((_, i) => i !== idx))
                }
                className="cursor-pointer opacity-80 hover:opacity-100"
                aria-label="Remove file"
              >
                <X className="size-3.5" />
              </button>
            </span>
          ))}
        </div>
      )}

      <textarea
        ref={textareaRef}
        rows={2}
        dir="auto"
        value={prompt}
        onChange={(e) => {
          setPrompt(e.target.value);
          setSlashIdx(0);
        }}
        onKeyDown={(e) => {
          if (showSlashMenu) {
            if (e.key === "ArrowDown") {
              e.preventDefault();
              setSlashIdx((i) => (i + 1) % slashMatches.length);
              return;
            }
            if (e.key === "ArrowUp") {
              e.preventDefault();
              setSlashIdx((i) => (i - 1 + slashMatches.length) % slashMatches.length);
              return;
            }
            if (e.key === "Enter" || e.key === "Tab") {
              e.preventDefault();
              const chosen = slashMatches[slashIdx];
              if (chosen) {
                setActiveSkill(chosen.name);
                setPrompt("");
              }
              return;
            }
          }
          if (e.key === "Backspace" && !prompt && activeSkill) {
            setActiveSkill(null);
            return;
          }
          if (e.key === "Enter" && !e.shiftKey) {
            e.preventDefault();
            onSubmit();
          }
        }}
        placeholder={
          composerMode === "Cowork"
            ? "Describe a task and OneRing will work through it"
            : "Type / for skills"
        }
        className="w-full resize-none bg-transparent text-[15.5px] leading-6 outline-none select-text min-h-[46px] max-h-[220px]"
        style={{ color: theme.textPrimary }}
      />

      <div className="flex items-center justify-between pt-2">
        <div className="relative flex items-center gap-2">
          <button
            type="button"
            onClick={() => {
              setAttachMenuOpen((v) => !v);
              setModelMenuOpen(false);
            }}
            className="size-7 rounded-lg flex items-center justify-center transition-colors cursor-pointer"
            style={{ color: theme.textMuted }}
            aria-label="Add attachment"
          >
            <Plus className="size-[18px]" strokeWidth={1.8} />
          </button>

          {attachMenuOpen && (
            <div
              className="absolute bottom-10 left-0 w-52 rounded-xl p-1.5 shadow-xl text-[12.5px] z-40"
              style={{
                backgroundColor: theme.surfaceBg,
                border: `1px solid ${theme.border}`,
              }}
            >
              <button
                type="button"
                onClick={() => {
                  setAttachMenuOpen(false);
                  onPickFiles();
                }}
                className="w-full text-left px-2.5 py-1.5 rounded-lg cursor-pointer hover:opacity-80"
                style={{ color: theme.textPrimary }}
              >
                Upload a file
              </button>
              <button
                type="button"
                onClick={() => setAttachMenuOpen(false)}
                className="w-full text-left px-2.5 py-1.5 rounded-lg cursor-pointer hover:opacity-80"
                style={{ color: theme.textPrimary }}
              >
                Add from Projects
              </button>
              <button
                type="button"
                onClick={() => setAttachMenuOpen(false)}
                className="w-full text-left px-2.5 py-1.5 rounded-lg cursor-pointer hover:opacity-80"
                style={{ color: theme.textPrimary }}
              >
                Connect GitHub repo
              </button>
            </div>
          )}

          <div
            className="inline-flex items-center rounded-lg p-0.5"
            style={{ backgroundColor: theme.mainBg }}
            role="tablist"
            aria-label="Composer mode"
          >
            {(["Chat", "Cowork"] as const).map((mode) => {
              const active = composerMode === mode;
              return (
                <button
                  key={mode}
                  type="button"
                  role="tab"
                  aria-selected={active}
                  onClick={() => setComposerMode(mode)}
                  className="px-2.5 py-1 rounded-[6px] text-[12.5px] font-medium transition-colors cursor-pointer"
                  style={
                    active
                      ? { backgroundColor: theme.activeNavBg, color: theme.textPrimary }
                      : { color: theme.textMuted }
                  }
                >
                  {mode}
                </button>
              );
            })}
          </div>
        </div>

        <div className="relative flex items-center gap-1.5">
          <button
            type="button"
            onClick={() => {
              setModelMenuOpen((v) => !v);
              setAttachMenuOpen(false);
            }}
            className="h-7 px-2 rounded-lg flex items-center gap-1.5 text-[12.5px] transition-colors cursor-pointer"
          >
            <span className="font-medium" style={{ color: theme.textPrimary }}>
              {selectedModel.label}
            </span>
            <span style={{ color: theme.textMuted }}>
              {extraThinking ? "Extra" : selectedModel.badge}
            </span>
          </button>

          {modelMenuOpen && (
            <div
              className="absolute bottom-10 right-0 w-72 rounded-xl p-1.5 shadow-2xl z-40"
              style={{
                backgroundColor: theme.surfaceBg,
                border: `1px solid ${theme.composerBorder}`,
              }}
            >
              {MODELS.map((m) => {
                const isSelected = m.id === selectedModel.id;
                return (
                  <button
                    key={m.id}
                    type="button"
                    onClick={() => {
                      setSelectedModel(m);
                      setModelMenuOpen(false);
                    }}
                    className="w-full px-2.5 py-2 rounded-lg text-left flex items-start justify-between gap-2 transition-colors cursor-pointer"
                    style={isSelected ? { backgroundColor: theme.activeNavBg } : undefined}
                  >
                    <div>
                      <div className="flex items-center gap-1.5 text-[13px]">
                        <span className="font-medium" style={{ color: theme.textPrimary }}>
                          {m.label}
                        </span>
                        <span className="text-[12px]" style={{ color: theme.textMuted }}>
                          {m.badge}
                        </span>
                      </div>
                      <p className="text-[11.5px] mt-0.5" style={{ color: theme.textMuted }}>
                        {m.description}
                      </p>
                    </div>
                    {isSelected && (
                      <Check className="size-4 mt-0.5 shrink-0" style={{ color: theme.accent }} />
                    )}
                  </button>
                );
              })}

              <div className="my-1 h-px" style={{ backgroundColor: theme.border }} />

              <button
                type="button"
                onClick={() => setExtraThinking((v) => !v)}
                className="w-full px-2.5 py-2 rounded-lg flex items-center justify-between text-[13px] cursor-pointer"
                style={{ color: theme.textPrimary }}
              >
                <span className="font-medium">Extra thinking</span>
                <span
                  className="relative inline-flex h-5 w-9 items-center rounded-full transition-colors"
                  style={{
                    backgroundColor: extraThinking ? theme.accent : theme.activeNavBg,
                  }}
                >
                  <span
                    className={`inline-block size-3.5 rounded-full transition-transform ${
                      extraThinking ? "translate-x-4.5" : "translate-x-1"
                    }`}
                    style={{ backgroundColor: extraThinking ? theme.accentTextOn : theme.textMuted }}
                  />
                </span>
              </button>
            </div>
          )}

          <div className="flex items-center gap-1">
            <button
              type="button"
              onClick={onToggleDictation}
              className="size-7 rounded-lg flex items-center justify-center transition-colors cursor-pointer"
              style={{
                color: isRecording ? theme.accent : theme.textMuted,
                filter: isRecording ? `drop-shadow(0 0 6px ${theme.accent})` : undefined,
              }}
              aria-label="Dictation microphone"
              title="Voice dictation"
            >
              <Mic className="size-[15px]" strokeWidth={1.75} />
            </button>
            <button
              type="button"
              onClick={onToggleDictationLang}
              className="h-6 px-1.5 rounded-md text-[10.5px] font-semibold cursor-pointer"
              style={{
                color: theme.textSecondary,
                border: `1px solid ${theme.border}`,
              }}
              title="Switch dictation language (EN / FA)"
            >
              {dictationLang.slice(0, 2).toUpperCase()}
            </button>
          </div>

          {isStreaming ? (
            <button
              type="button"
              onClick={onSubmit}
              className="size-8 rounded-lg flex items-center justify-center transition-all cursor-pointer"
              style={{
                backgroundColor: theme.accent,
                color: theme.accentTextOn,
                boxShadow: theme.accentGlow !== "none" ? theme.accentGlow : undefined,
              }}
              aria-label="Stop response"
              title="Stop generating"
            >
              <Square className="size-3.5 fill-current" />
            </button>
          ) : hasText ? (
            <button
              type="button"
              onClick={onSubmit}
              className="size-8 rounded-lg flex items-center justify-center transition-all cursor-pointer"
              style={{
                backgroundColor: theme.accent,
                color: theme.accentTextOn,
                boxShadow: theme.accentGlow !== "none" ? theme.accentGlow : undefined,
              }}
              aria-label="Send message"
            >
              <ArrowUp className="size-4" strokeWidth={2.2} />
            </button>
          ) : (
            <button
              type="button"
              onClick={() => setComposerMode(composerMode === "Chat" ? "Cowork" : "Chat")}
              className="size-8 rounded-lg flex items-center justify-center transition-colors cursor-pointer"
              style={{
                backgroundColor: theme.activeNavBg,
                color: theme.textPrimary,
              }}
              aria-label="Voice mode"
            >
              <AudioLines className="size-4" strokeWidth={1.8} />
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
