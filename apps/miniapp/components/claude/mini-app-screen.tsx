"use client";

import { useEffect, useMemo, useRef, useState } from "react";
import { ClaudeMiniApp } from "./claude-mini-app";
import { ClaudePricingView } from "./claude-pricing-view";
import { ClaudeSettingsModal } from "./claude-settings-modal";
import {
  DEFAULT_USER_PROFILE,
  INITIAL_PLUGINS,
  INITIAL_THREADS,
  MODELS,
  PROFILE_STORAGE_KEY,
  THEME_STORAGE_KEY,
  THEMES,
  type ChatMessage,
  type ChatThread,
  type ComposerMode,
  type NavSection,
  type PluginItem,
  type SettingsTab,
  type ThemeId,
  type UserProfileState,
} from "./claude-themes";
import { getOneRingBridge } from "./onering-stream";

export function MiniAppScreen({
  initialTab = "chat",
  initialTool = "market",
}: {
  initialTab?: "chat" | "chats" | "tools" | "search";
  initialTool?: Exclude<NavSection, "home">;
}) {
  const [themeId, setThemeId] = useState<ThemeId>("claude-default");
  const [threads, setThreads] = useState<ChatThread[]>(INITIAL_THREADS);
  const [activeThreadId, setActiveThreadId] = useState<string | null>(null);
  const [prompt, setPrompt] = useState("");
  const [composerMode, setComposerMode] = useState<ComposerMode>("Chat");
  const [selectedModel, setSelectedModel] = useState<(typeof MODELS)[number]>(MODELS[0]);
  const [incognito, setIncognito] = useState(false);
  const [isMobile, setIsMobile] = useState(false);
  const [profile, setProfile] = useState<UserProfileState>(DEFAULT_USER_PROFILE);
  const [plugins, setPlugins] = useState<PluginItem[]>(INITIAL_PLUGINS);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsTab, setSettingsTab] = useState<SettingsTab>("account");
  const [pricingOpen, setPricingOpen] = useState(false);
  const abortRef = useRef<AbortController | null>(null);

  const theme = useMemo(
    () => THEMES.find((t) => t.id === themeId) ?? THEMES[0],
    [themeId],
  );

  useEffect(() => {
    try {
      const saved = window.localStorage.getItem(THEME_STORAGE_KEY) as ThemeId | null;
      if (saved && THEMES.some((t) => t.id === saved)) {
        setThemeId(saved);
      }
      const savedProfile = window.localStorage.getItem(PROFILE_STORAGE_KEY);
      if (savedProfile) {
        setProfile((prev) => ({ ...prev, ...JSON.parse(savedProfile) }));
      }
    } catch {
      /* ignore */
    }
    getOneRingBridge();
    const update = () =>
      setIsMobile(window.matchMedia("(max-width: 767px)").matches);
    update();
    window.addEventListener("resize", update);
    return () => window.removeEventListener("resize", update);
  }, []);

  function selectTheme(nextId: ThemeId) {
    setThemeId(nextId);
    try {
      window.localStorage.setItem(THEME_STORAGE_KEY, nextId);
    } catch {
      /* ignore */
    }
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

  async function handleSubmit() {
    const trimmed = prompt.trim();
    if (!trimmed) return;
    abortRef.current?.abort();

    const userMsg: ChatMessage = {
      id: `msg-${Date.now()}`,
      role: "user",
      content: trimmed,
      timestamp: "Just now",
    };
    const replyId = `msg-${Date.now() + 1}`;
    const placeholder: ChatMessage = {
      id: replyId,
      role: "assistant",
      content: "",
      timestamp: "Just now",
    };

    const active = threads.find((t) => t.id === activeThreadId);
    let targetId = active?.id ?? "";
    let nextHistory: ChatMessage[] = [];

    if (active) {
      nextHistory = [...active.messages, userMsg];
      targetId = active.id;
      setThreads((prev) =>
        prev.map((t) =>
          t.id === active.id ? { ...t, messages: [...nextHistory, placeholder] } : t,
        ),
      );
    } else {
      const isRtl = /[\u0600-\u06FF]/.test(trimmed);
      targetId = `t-${Date.now()}`;
      nextHistory = [userMsg];
      setThreads((prev) => [
        {
          id: targetId,
          title: trimmed.slice(0, 44),
          rtl: isRtl,
          updated: "Just now",
          ephemeral: incognito,
          messages: [userMsg, placeholder],
        },
        ...prev,
      ]);
      setActiveThreadId(targetId);
    }
    setPrompt("");

    const ctl = new AbortController();
    abortRef.current = ctl;
    let accumulated = "";
    try {
      const bridge = getOneRingBridge();
      for await (const chunk of bridge.stream(
        nextHistory.map((m) => ({ role: m.role, content: m.content })),
        {
          model: `${selectedModel.label} ${selectedModel.badge}`,
          extraThinking: false,
          skill: null,
          files: [],
          mode: "Mini",
          ghost: incognito,
          themeName: theme.name,
          signal: ctl.signal,
        },
      )) {
        accumulated += chunk;
        setThreads((prev) =>
          prev.map((t) =>
            t.id === targetId
              ? {
                  ...t,
                  messages: t.messages.map((m) =>
                    m.id === replyId ? { ...m, content: accumulated } : m,
                  ),
                }
              : t,
          ),
        );
      }
    } catch (err) {
      if ((err as { name?: string })?.name !== "AbortError") {
        accumulated += `\n\nError: ${(err as Error).message}`;
        setThreads((prev) =>
          prev.map((t) =>
            t.id === targetId
              ? {
                  ...t,
                  messages: t.messages.map((m) =>
                    m.id === replyId ? { ...m, content: accumulated } : m,
                  ),
                }
              : t,
          ),
        );
      }
    }
  }

  return (
    <>
      <ClaudeMiniApp
        theme={theme}
        onSelectTheme={selectTheme}
        threads={threads}
        activeThreadId={activeThreadId}
        onSelectThread={setActiveThreadId}
        prompt={prompt}
        setPrompt={setPrompt}
        composerMode={composerMode}
        setComposerMode={setComposerMode}
        selectedModel={selectedModel}
        setSelectedModel={setSelectedModel}
        incognito={incognito}
        setIncognito={setIncognito}
        onSubmit={handleSubmit}
        onNewChat={() => {
          abortRef.current?.abort();
          setActiveThreadId(null);
          setPrompt("");
        }}
        profile={profile}
        onOpenSettings={(tab) => {
          if (tab === "upgrade") {
            setPricingOpen(true);
            return;
          }
          setSettingsTab(tab ?? "account");
          setSettingsOpen(true);
        }}
        framedOnDesktop={!isMobile}
        initialTab={initialTab}
        initialTool={initialTool}
      />

      <ClaudeSettingsModal
        open={settingsOpen}
        onClose={() => setSettingsOpen(false)}
        initialTab={settingsTab}
        theme={theme}
        onSelectTheme={selectTheme}
        profile={profile}
        onUpdateProfile={updateProfile}
        plugins={plugins}
        onTogglePlugin={(id) =>
          setPlugins((prev) =>
            prev.map((p) => (p.id === id ? { ...p, enabled: !p.enabled } : p)),
          )
        }
        onClearAllChats={() => {
          setThreads([]);
          setActiveThreadId(null);
        }}
      />

      <ClaudePricingView
        open={pricingOpen}
        onClose={() => setPricingOpen(false)}
        theme={theme}
        onSelectPlan={() => setPricingOpen(false)}
      />
    </>
  );
}
