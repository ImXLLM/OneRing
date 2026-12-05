"use client";

import { useEffect, useMemo, useState } from "react";
import {
  ArrowUpCircle,
  Bell,
  Check,
  Code2,
  Copy,
  HeartHandshake,
  Palette,
  Plug,
  Search,
  Shield,
  SlidersHorizontal,
  Sparkles,
  User,
  X,
} from "lucide-react";
import {
  THEMES,
  WORK_OPTIONS,
  type PluginItem,
  type SettingsTab,
  type ThemeId,
  type ThemeSpec,
  type UserProfileState,
} from "./claude-themes";

type SettingsModalProps = {
  open: boolean;
  onClose: () => void;
  initialTab?: SettingsTab;
  theme: ThemeSpec;
  onSelectTheme: (id: ThemeId) => void;
  profile: UserProfileState;
  onUpdateProfile: (patch: Partial<UserProfileState>) => void;
  plugins: PluginItem[];
  onTogglePlugin: (id: string) => void;
  onClearAllChats: () => void;
};

const AVATAR_COLORS = [
  "#6366F1",
  "#D97757",
  "#0EA5E9",
  "#10B981",
  "#EC4899",
  "#F59E0B",
];

function ToggleSwitch({
  checked,
  onChange,
  theme,
  label,
}: {
  checked: boolean;
  onChange: (next: boolean) => void;
  theme: ThemeSpec;
  label: string;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      onClick={() => onChange(!checked)}
      className="relative inline-flex h-6 w-11 shrink-0 items-center rounded-full transition-colors cursor-pointer"
      style={{
        backgroundColor: checked ? theme.accent : theme.activeNavBg,
        border: `1px solid ${checked ? theme.accent : theme.border}`,
      }}
    >
      <span
        className={`inline-block size-4 rounded-full transition-transform ${
          checked ? "translate-x-5.5" : "translate-x-1"
        }`}
        style={{
          backgroundColor: checked ? theme.accentTextOn : theme.textMuted,
        }}
      />
    </button>
  );
}

export function ClaudeSettingsModal({
  open,
  onClose,
  initialTab = "account",
  theme,
  onSelectTheme,
  profile,
  onUpdateProfile,
  plugins,
  onTogglePlugin,
  onClearAllChats,
}: SettingsModalProps) {
  const [activeTab, setActiveTab] = useState<SettingsTab>(initialTab);
  const [settingsSearch, setSettingsSearch] = useState("");
  const [copiedOrg, setCopiedOrg] = useState(false);
  const [twoFaModalOpen, setTwoFaModalOpen] = useState(false);
  const [twoFaPhone, setTwoFaPhone] = useState("");
  const [exportedNotice, setExportedNotice] = useState(false);
  const [clearedNotice, setClearedNotice] = useState(false);

  useEffect(() => {
    if (open) setActiveTab(initialTab);
  }, [open, initialTab]);

  const navGroups = useMemo(
    () => [
      {
        group: "top",
        items: [
          { id: "account" as const, label: "Account", icon: User },
          { id: "upgrade" as const, label: "Upgrade plan", icon: ArrowUpCircle },
        ],
      },
      {
        group: "middle",
        items: [
          { id: "appearance" as const, label: "Appearance", icon: Palette },
          { id: "your-onering" as const, label: "Your OneRing", icon: Sparkles },
          { id: "capabilities" as const, label: "Capabilities", icon: SlidersHorizontal },
          { id: "notifications" as const, label: "Notifications", icon: Bell },
          { id: "privacy" as const, label: "Privacy", icon: Shield },
          { id: "wellbeing" as const, label: "Wellbeing", icon: HeartHandshake },
        ],
      },
      {
        group: "bottom",
        items: [
          { id: "plugins" as const, label: "Plugins", icon: Plug },
          { id: "code" as const, label: "Code", icon: Code2 },
        ],
      },
    ],
    [],
  );

  if (!open) return null;

  const q = settingsSearch.trim().toLowerCase();

  function copyOrgId() {
    navigator.clipboard?.writeText(profile.orgId).catch(() => {});
    setCopiedOrg(true);
    setTimeout(() => setCopiedOrg(false), 1800);
  }

  function cycleAvatarColor() {
    const idx = AVATAR_COLORS.indexOf(profile.avatarColor);
    const next = AVATAR_COLORS[(idx + 1) % AVATAR_COLORS.length];
    onUpdateProfile({ avatarColor: next });
  }

  const initialLetter =
    (profile.fullName.trim()[0] ?? profile.callName.trim()[0] ?? "J").toUpperCase();

  return (
    <div
      className="fixed inset-0 z-50 bg-black/65 backdrop-blur-[2px] flex items-center justify-center p-0 sm:p-4"
      onClick={onClose}
    >
      <div
        className="w-full h-full sm:h-[min(660px,90vh)] sm:max-w-[840px] sm:rounded-2xl flex flex-col overflow-hidden shadow-2xl"
        style={{
          backgroundColor: theme.mainBg,
          border: `1px solid ${theme.composerBorder}`,
          color: theme.textPrimary,
        }}
        onClick={(e) => e.stopPropagation()}
        role="dialog"
        aria-modal="true"
        aria-label="Settings"
      >
        {/* Top Modal Header */}
        <div
          className="h-14 px-5 flex items-center justify-between shrink-0"
          style={{ borderBottom: `1px solid ${theme.border}` }}
        >
          <h2 className="text-[18px] font-semibold" style={{ color: theme.textPrimary }}>
            Settings
          </h2>
          <button
            type="button"
            onClick={onClose}
            className="size-8 rounded-lg flex items-center justify-center cursor-pointer hover:opacity-80"
            style={{ color: theme.textMuted }}
            aria-label="Close settings"
          >
            <X className="size-5" />
          </button>
        </div>

        {/* Two-Pane Body */}
        <div className="flex-1 min-h-0 flex flex-col sm:flex-row">
          <aside
            className="w-full sm:w-[235px] shrink-0 flex flex-col overflow-y-auto p-3"
            style={{
              backgroundColor: theme.sidebarBg,
              borderRight: `1px solid ${theme.border}`,
              borderBottom: `1px solid ${theme.border}`,
            }}
          >
            <div
              className="flex items-center gap-2 rounded-xl px-3 h-9 mb-3 shrink-0"
              style={{
                backgroundColor: theme.composerBg,
                border: `1.5px solid ${theme.upgradeText}`,
              }}
            >
              <Search className="size-4 shrink-0" style={{ color: theme.textMuted }} />
              <input
                value={settingsSearch}
                onChange={(e) => setSettingsSearch(e.target.value)}
                placeholder="Search"
                className="flex-1 bg-transparent text-[13.5px] outline-none"
                style={{ color: theme.textPrimary }}
              />
            </div>

            <div className="flex sm:flex-col gap-1 overflow-x-auto sm:overflow-x-visible pb-1 sm:pb-0">
              {navGroups.map((grp, gIdx) => {
                const filtered = grp.items.filter(
                  (it) => !q || it.label.toLowerCase().includes(q),
                );
                if (filtered.length === 0) return null;
                return (
                  <div key={grp.group} className="flex sm:flex-col gap-0.5 shrink-0">
                    {gIdx > 0 && (
                      <div
                        className="hidden sm:block my-2 h-px"
                        style={{ backgroundColor: theme.border }}
                      />
                    )}
                    {filtered.map((item) => {
                      const Icon = item.icon;
                      const active = activeTab === item.id;
                      return (
                        <button
                          key={item.id}
                          type="button"
                          onClick={() => setActiveTab(item.id)}
                          className="h-9 px-3 rounded-lg flex items-center gap-2.5 text-[13.5px] whitespace-nowrap transition-colors cursor-pointer"
                          style={
                            active
                              ? {
                                  backgroundColor: theme.activeNavBg,
                                  color: theme.textPrimary,
                                  fontWeight: 500,
                                }
                              : { color: theme.textSecondary }
                          }
                        >
                          <Icon
                            className="size-4 shrink-0"
                            style={{ color: active ? theme.textPrimary : theme.textMuted }}
                          />
                          <span>{item.label}</span>
                        </button>
                      );
                    })}
                  </div>
                );
              })}
            </div>
          </aside>

          {/* Right Pane */}
          <div className="flex-1 min-w-0 overflow-y-auto px-5 sm:px-8 py-6">
            {activeTab === "account" && (
              <div className="max-w-xl space-y-6">
                <h3 className="text-[16px] font-semibold" style={{ color: theme.textPrimary }}>
                  Profile
                </h3>

                <div className="flex items-center justify-between gap-4">
                  <div>
                    <p className="text-[14px] font-medium" style={{ color: theme.textPrimary }}>
                      Profile photo
                    </p>
                    <p className="text-[12.5px] mt-0.5" style={{ color: theme.textMuted }}>
                      PNG, JPEG, or WebP, up to 10MB.
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={cycleAvatarColor}
                    title="Click to cycle avatar color"
                    className="size-11 rounded-full text-white text-[16px] font-semibold flex items-center justify-center shrink-0 cursor-pointer transition-transform hover:scale-105"
                    style={{ backgroundColor: profile.avatarColor }}
                  >
                    {initialLetter}
                  </button>
                </div>

                <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-2 sm:gap-4">
                  <label
                    htmlFor="settings-full-name"
                    className="text-[14px]"
                    style={{ color: theme.textSecondary }}
                  >
                    Full name
                  </label>
                  <input
                    id="settings-full-name"
                    value={profile.fullName}
                    onChange={(e) => onUpdateProfile({ fullName: e.target.value })}
                    className="w-full sm:w-64 h-9 px-3 rounded-lg text-[13.5px] outline-none"
                    style={{
                      backgroundColor: theme.composerBg,
                      border: `1px solid ${theme.border}`,
                      color: theme.textPrimary,
                    }}
                  />
                </div>

                <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-2 sm:gap-4">
                  <label
                    htmlFor="settings-call-name"
                    className="text-[14px]"
                    style={{ color: theme.textSecondary }}
                  >
                    What should OneRing call you?
                  </label>
                  <input
                    id="settings-call-name"
                    value={profile.callName}
                    onChange={(e) => onUpdateProfile({ callName: e.target.value })}
                    className="w-full sm:w-64 h-9 px-3 rounded-lg text-[13.5px] outline-none"
                    style={{
                      backgroundColor: theme.composerBg,
                      border: `1px solid ${theme.border}`,
                      color: theme.textPrimary,
                    }}
                  />
                </div>

                <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-2 sm:gap-4">
                  <label
                    htmlFor="settings-work"
                    className="text-[14px]"
                    style={{ color: theme.textSecondary }}
                  >
                    What best describes your work?
                  </label>
                  <select
                    id="settings-work"
                    value={profile.workType}
                    onChange={(e) => onUpdateProfile({ workType: e.target.value })}
                    className="w-full sm:w-44 h-9 px-3 rounded-lg text-[13.5px] outline-none cursor-pointer"
                    style={{
                      backgroundColor: theme.composerBg,
                      border: `1px solid ${theme.border}`,
                      color:
                        profile.workType === "Select" ? theme.textMuted : theme.textPrimary,
                    }}
                  >
                    {WORK_OPTIONS.map((opt) => (
                      <option key={opt} value={opt} style={{ backgroundColor: theme.sidebarBg }}>
                        {opt}
                      </option>
                    ))}
                  </select>
                </div>

                <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-2 sm:gap-4">
                  <span className="text-[14px]" style={{ color: theme.textSecondary }}>
                    Organization ID
                  </span>
                  <div className="flex items-center gap-2">
                    <code
                      className="text-[12.5px] font-mono select-all"
                      style={{ color: theme.textMuted }}
                    >
                      {profile.orgId}
                    </code>
                    <button
                      type="button"
                      onClick={copyOrgId}
                      title="Copy Organization ID"
                      className="size-7 rounded-md flex items-center justify-center cursor-pointer hover:opacity-80"
                      style={{ color: copiedOrg ? theme.accent : theme.textMuted }}
                    >
                      {copiedOrg ? (
                        <Check className="size-3.5" />
                      ) : (
                        <Copy className="size-3.5" />
                      )}
                    </button>
                  </div>
                </div>

                <div className="h-px" style={{ backgroundColor: theme.border }} />

                <div className="space-y-4">
                  <div>
                    <h4 className="text-[15px] font-semibold" style={{ color: theme.textPrimary }}>
                      Two-step verification
                    </h4>
                    <p className="text-[13px] mt-1" style={{ color: theme.textMuted }}>
                      We&apos;ll text a code to your phone to confirm it&apos;s you when you sign in.
                    </p>
                  </div>

                  <div className="flex items-center justify-between gap-4">
                    <div>
                      <p className="text-[14px]" style={{ color: theme.textPrimary }}>
                        Text message codes
                      </p>
                      <p className="text-[12.5px]" style={{ color: theme.textMuted }}>
                        {profile.twoFactorEnabled ? "Enabled via SMS" : "Off"}
                      </p>
                    </div>
                    <button
                      type="button"
                      onClick={() => {
                        if (profile.twoFactorEnabled) {
                          onUpdateProfile({ twoFactorEnabled: false });
                        } else {
                          setTwoFaModalOpen((v) => !v);
                        }
                      }}
                      className="px-3.5 py-1.5 rounded-lg text-[13px] font-medium cursor-pointer"
                      style={{
                        backgroundColor: theme.surfaceBg,
                        border: `1px solid ${theme.border}`,
                        color: theme.textPrimary,
                      }}
                    >
                      {profile.twoFactorEnabled ? "Turn off" : "Set up"}
                    </button>
                  </div>

                  {twoFaModalOpen && !profile.twoFactorEnabled && (
                    <div
                      className="rounded-xl p-3.5 flex flex-col sm:flex-row items-stretch sm:items-center gap-2.5"
                      style={{
                        backgroundColor: theme.surfaceBg,
                        border: `1px solid ${theme.composerBorder}`,
                      }}
                    >
                      <input
                        value={twoFaPhone}
                        onChange={(e) => setTwoFaPhone(e.target.value)}
                        placeholder="+1 (555) 010-2030"
                        className="flex-1 h-9 px-3 rounded-lg text-[13px] outline-none"
                        style={{
                          backgroundColor: theme.composerBg,
                          border: `1px solid ${theme.border}`,
                          color: theme.textPrimary,
                        }}
                      />
                      <button
                        type="button"
                        onClick={() => {
                          onUpdateProfile({ twoFactorEnabled: true });
                          setTwoFaModalOpen(false);
                        }}
                        className="h-9 px-3.5 rounded-lg text-[12.5px] font-medium cursor-pointer"
                        style={{
                          backgroundColor: theme.accent,
                          color: theme.accentTextOn,
                        }}
                      >
                        Enable SMS
                      </button>
                    </div>
                  )}
                </div>
              </div>
            )}

            {activeTab === "upgrade" && (
              <div className="space-y-5">
                <div>
                  <h3 className="text-[16px] font-semibold" style={{ color: theme.textPrimary }}>
                    Upgrade your OneRing plan
                  </h3>
                  <p className="text-[13px] mt-1" style={{ color: theme.textMuted }}>
                    Unlock higher usage limits, Opus 4.6 Max reasoning, and OneRing Code CLI.
                  </p>
                </div>

                <div className="grid gap-3.5 sm:grid-cols-3">
                  {[
                    {
                      name: "Free",
                      price: "€0",
                      desc: "Everyday chat, Sonnet 5.5, Projects & Artifacts preview.",
                      current: true,
                    },
                    {
                      name: "Pro",
                      price: "€21.78/mo",
                      desc: "5× more usage, priority speed, OneRing Code, and Google/Slack MCP.",
                      current: false,
                    },
                    {
                      name: "Max",
                      price: "€108.90/mo",
                      desc: "20× higher limits, Opus 4.6 deep research, and team workspaces.",
                      current: false,
                    },
                  ].map((plan) => (
                    <div
                      key={plan.name}
                      className="rounded-xl p-4 flex flex-col justify-between gap-4"
                      style={{
                        backgroundColor: theme.surfaceBg,
                        border: `1px solid ${
                          plan.current ? theme.border : theme.composerBorder
                        }`,
                      }}
                    >
                      <div>
                        <div className="flex items-center justify-between">
                          <span className="text-[15px] font-semibold">{plan.name}</span>
                          <span className="text-[13.5px] font-medium" style={{ color: theme.accent }}>
                            {plan.price}
                          </span>
                        </div>
                        <p className="text-[12.5px] mt-2 leading-relaxed" style={{ color: theme.textMuted }}>
                          {plan.desc}
                        </p>
                      </div>
                      <button
                        type="button"
                        className="w-full h-8 rounded-lg text-[12.5px] font-medium cursor-pointer"
                        style={
                          plan.current
                            ? {
                                backgroundColor: theme.activeNavBg,
                                color: theme.textMuted,
                              }
                            : {
                                backgroundColor: theme.accent,
                                color: theme.accentTextOn,
                              }
                        }
                      >
                        {plan.current ? "Current plan" : `Upgrade to ${plan.name}`}
                      </button>
                    </div>
                  ))}
                </div>
              </div>
            )}

            {activeTab === "appearance" && (
              <div className="max-w-xl space-y-6">
                <div>
                  <h3 className="text-[16px] font-semibold" style={{ color: theme.textPrimary }}>
                    Appearance & Neon Themes
                  </h3>
                  <p className="text-[13px] mt-1" style={{ color: theme.textMuted }}>
                    Choose your workspace theme across both Desktop Web App and Mobile Mini-App.
                  </p>
                </div>

                <div className="grid gap-3 sm:grid-cols-2">
                  {THEMES.map((t) => {
                    const active = t.id === theme.id;
                    return (
                      <button
                        key={t.id}
                        type="button"
                        onClick={() => onSelectTheme(t.id)}
                        className="rounded-xl p-3.5 text-left transition-all cursor-pointer"
                        style={{
                          backgroundColor: active ? theme.activeNavBg : theme.surfaceBg,
                          border: `1.5px solid ${active ? theme.accent : theme.border}`,
                        }}
                      >
                        <div className="flex items-center justify-between mb-2.5">
                          <div className="flex items-center gap-2">
                            <span
                              className="size-4 rounded-full"
                              style={{
                                backgroundColor: t.swatch,
                                border: t.isLight
                                  ? "1px solid rgba(15,23,42,0.25)"
                                  : "1px solid rgba(255,255,255,0.25)",
                                boxShadow:
                                  t.id === "claude-default" ? undefined : `0 0 10px ${t.swatch}`,
                              }}
                            />
                            <span className="text-[13.5px] font-medium">{t.name}</span>
                          </div>
                          {active && <Check className="size-4" style={{ color: theme.accent }} />}
                        </div>
                        <div
                          className="h-9 rounded-lg p-1.5 flex items-center gap-1.5"
                          style={{
                            backgroundColor: t.mainBg,
                            border: `1px solid ${t.border}`,
                          }}
                        >
                          <span
                            className="w-5 h-full rounded"
                            style={{ backgroundColor: t.sidebarBg }}
                          />
                          <span
                            className="flex-1 h-4 rounded"
                            style={{
                              backgroundColor: t.composerBg,
                              border: `1px solid ${t.composerBorder}`,
                            }}
                          />
                          <span
                            className="size-4 rounded"
                            style={{ backgroundColor: t.accent }}
                          />
                        </div>
                      </button>
                    );
                  })}
                </div>
              </div>
            )}

            {activeTab === "your-onering" && (
              <div className="max-w-xl space-y-6">
                <div>
                  <h3 className="text-[16px] font-semibold">Your OneRing</h3>
                  <p className="text-[13px] mt-1" style={{ color: theme.textMuted }}>
                    Personalize how OneRing thinks, formats answers, and remembers your preferences.
                  </p>
                </div>

                <div className="space-y-2">
                  <label className="text-[13.5px] font-medium" style={{ color: theme.textSecondary }}>
                    What personal preferences should OneRing consider in responses?
                  </label>
                  <textarea
                    rows={4}
                    dir="auto"
                    value={profile.customInstructions}
                    onChange={(e) => onUpdateProfile({ customInstructions: e.target.value })}
                    className="w-full rounded-xl p-3 text-[13.5px] leading-relaxed outline-none resize-y"
                    style={{
                      backgroundColor: theme.composerBg,
                      border: `1px solid ${theme.border}`,
                      color: theme.textPrimary,
                    }}
                  />
                </div>

                <div className="space-y-2">
                  <span className="text-[13.5px] font-medium block" style={{ color: theme.textSecondary }}>
                    Default response style
                  </span>
                  <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
                    {(["Concise", "Balanced", "Explanatory", "Formal"] as const).map((style) => {
                      const active = profile.responseStyle === style;
                      return (
                        <button
                          key={style}
                          type="button"
                          onClick={() => onUpdateProfile({ responseStyle: style })}
                          className="h-9 rounded-lg text-[13px] font-medium cursor-pointer"
                          style={{
                            backgroundColor: active ? theme.activeNavBg : theme.surfaceBg,
                            border: `1px solid ${active ? theme.accent : theme.border}`,
                            color: active ? theme.textPrimary : theme.textSecondary,
                          }}
                        >
                          {style}
                        </button>
                      );
                    })}
                  </div>
                </div>
              </div>
            )}

            {activeTab === "capabilities" && (
              <div className="max-w-xl space-y-5">
                <h3 className="text-[16px] font-semibold">Capabilities</h3>
                {[
                  {
                    key: "artifactsEnabled" as const,
                    title: "Artifacts",
                    desc: "Render interactive code, React components, ASCII diagrams, and specs side by side.",
                  },
                  {
                    key: "codeExecutionEnabled" as const,
                    title: "Code execution & file creation",
                    desc: "Run sandboxed scripts and generate downloadable workspace deliverables.",
                  },
                  {
                    key: "webSearchEnabled" as const,
                    title: "Web search",
                    desc: "Allow OneRing to fetch up-to-date information and cite live sources.",
                  },
                  {
                    key: "extendedThinkingDefault" as const,
                    title: "Extended thinking by default",
                    desc: "Use deeper step-by-step reasoning on complex engineering prompts.",
                  },
                ].map((cap) => (
                  <div
                    key={cap.key}
                    className="flex items-center justify-between gap-4 py-2"
                    style={{ borderBottom: `1px solid ${theme.border}` }}
                  >
                    <div>
                      <p className="text-[14px] font-medium">{cap.title}</p>
                      <p className="text-[12.5px] mt-0.5" style={{ color: theme.textMuted }}>
                        {cap.desc}
                      </p>
                    </div>
                    <ToggleSwitch
                      checked={profile[cap.key]}
                      onChange={(next) => onUpdateProfile({ [cap.key]: next })}
                      theme={theme}
                      label={cap.title}
                    />
                  </div>
                ))}
              </div>
            )}

            {activeTab === "notifications" && (
              <div className="max-w-xl space-y-5">
                <h3 className="text-[16px] font-semibold">Notifications</h3>
                <div className="flex items-center justify-between gap-4 py-2">
                  <div>
                    <p className="text-[14px] font-medium">Response completion alerts</p>
                    <p className="text-[12.5px]" style={{ color: theme.textMuted }}>
                      Notify when long Cowork or deep research tasks finish in the background.
                    </p>
                  </div>
                  <ToggleSwitch
                    checked={profile.notifyCompletion}
                    onChange={(next) => onUpdateProfile({ notifyCompletion: next })}
                    theme={theme}
                    label="Response completion alerts"
                  />
                </div>
                <div className="flex items-center justify-between gap-4 py-2">
                  <div>
                    <p className="text-[14px] font-medium">Product updates & release notes</p>
                    <p className="text-[12.5px]" style={{ color: theme.textMuted }}>
                      Occasional email highlights for new OneRing models and features.
                    </p>
                  </div>
                  <ToggleSwitch
                    checked={profile.notifyDigest}
                    onChange={(next) => onUpdateProfile({ notifyDigest: next })}
                    theme={theme}
                    label="Product updates"
                  />
                </div>
              </div>
            )}

            {activeTab === "privacy" && (
              <div className="max-w-xl space-y-5">
                <h3 className="text-[16px] font-semibold">Privacy</h3>
                <div className="flex items-center justify-between gap-4 py-2">
                  <div>
                    <p className="text-[14px] font-medium">Help improve OneRing</p>
                    <p className="text-[12.5px]" style={{ color: theme.textMuted }}>
                      Allow de-identified feedback signals to improve future model quality.
                    </p>
                  </div>
                  <ToggleSwitch
                    checked={profile.improveModelsOptIn}
                    onChange={(next) => onUpdateProfile({ improveModelsOptIn: next })}
                    theme={theme}
                    label="Help improve OneRing"
                  />
                </div>

                <div
                  className="pt-4 space-y-3"
                  style={{ borderTop: `1px solid ${theme.border}` }}
                >
                  <div className="flex items-center justify-between">
                    <div>
                      <p className="text-[14px] font-medium">Export workspace data</p>
                      <p className="text-[12.5px]" style={{ color: theme.textMuted }}>
                        Download a JSON copy of your local conversation history.
                      </p>
                    </div>
                    <button
                      type="button"
                      onClick={() => {
                        setExportedNotice(true);
                        setTimeout(() => setExportedNotice(false), 2000);
                      }}
                      className="px-3.5 py-1.5 rounded-lg text-[13px] cursor-pointer"
                      style={{
                        backgroundColor: theme.surfaceBg,
                        border: `1px solid ${theme.border}`,
                      }}
                    >
                      {exportedNotice ? "Prepared!" : "Export data"}
                    </button>
                  </div>

                  <div className="flex items-center justify-between">
                    <div>
                      <p className="text-[14px] font-medium text-rose-400">
                        Clear conversation list
                      </p>
                      <p className="text-[12.5px]" style={{ color: theme.textMuted }}>
                        Remove all active chats from this local UI shell session.
                      </p>
                    </div>
                    <button
                      type="button"
                      onClick={() => {
                        onClearAllChats();
                        setClearedNotice(true);
                        setTimeout(() => setClearedNotice(false), 2000);
                      }}
                      className="px-3.5 py-1.5 rounded-lg text-[13px] cursor-pointer text-rose-300"
                      style={{
                        backgroundColor: "rgba(244, 63, 94, 0.12)",
                        border: "1px solid rgba(244, 63, 94, 0.35)",
                      }}
                    >
                      {clearedNotice ? "Cleared" : "Delete chats"}
                    </button>
                  </div>
                </div>
              </div>
            )}

            {activeTab === "wellbeing" && (
              <div className="max-w-xl space-y-5">
                <h3 className="text-[16px] font-semibold">Wellbeing</h3>
                <div className="flex items-center justify-between gap-4 py-2">
                  <div>
                    <p className="text-[14px] font-medium">Long session break reminders</p>
                    <p className="text-[12.5px]" style={{ color: theme.textMuted }}>
                      Gentle reminder during extended coding or research marathons.
                    </p>
                  </div>
                  <ToggleSwitch
                    checked={profile.wellbeingBreakReminder}
                    onChange={(next) => onUpdateProfile({ wellbeingBreakReminder: next })}
                    theme={theme}
                    label="Long session break reminders"
                  />
                </div>
              </div>
            )}

            {activeTab === "plugins" && (
              <div className="max-w-xl space-y-4">
                <div>
                  <h3 className="text-[16px] font-semibold">Plugins & Connectors</h3>
                  <p className="text-[13px] mt-1" style={{ color: theme.textMuted }}>
                    Enable or pause Model Context Protocol (MCP) tools inside your chats.
                  </p>
                </div>
                <div className="space-y-2.5">
                  {plugins.map((pl) => (
                    <div
                      key={pl.id}
                      className="rounded-xl p-3.5 flex items-center justify-between gap-3"
                      style={{
                        backgroundColor: theme.surfaceBg,
                        border: `1px solid ${theme.border}`,
                      }}
                    >
                      <div>
                        <div className="flex items-center gap-2">
                          <span className="text-[13.5px] font-medium">{pl.name}</span>
                          <span
                            className="text-[10.5px] px-1.5 py-0.5 rounded font-mono"
                            style={{
                              backgroundColor: theme.activeNavBg,
                              color: theme.textMuted,
                            }}
                          >
                            {pl.category}
                          </span>
                        </div>
                        <p className="text-[12px] mt-0.5" style={{ color: theme.textMuted }}>
                          {pl.description}
                        </p>
                      </div>
                      <ToggleSwitch
                        checked={pl.enabled}
                        onChange={() => onTogglePlugin(pl.id)}
                        theme={theme}
                        label={pl.name}
                      />
                    </div>
                  ))}
                </div>
              </div>
            )}

            {activeTab === "code" && (
              <div className="max-w-xl space-y-5">
                <div>
                  <h3 className="text-[16px] font-semibold">OneRing Code</h3>
                  <p className="text-[13px] mt-1" style={{ color: theme.textMuted }}>
                    Agentic terminal coding assistant for your local repositories and CI checks.
                  </p>
                </div>
                <div
                  className="rounded-xl p-4 font-mono text-[12.5px] space-y-2"
                  style={{
                    backgroundColor: theme.sidebarBg,
                    border: `1px solid ${theme.border}`,
                  }}
                >
                  <p style={{ color: theme.textMuted }}># Install OneRing Code CLI</p>
                  <p style={{ color: theme.accent }}>npm install -g @onering/code</p>
                  <p style={{ color: theme.textSecondary }}>cd your-repo && onering</p>
                </div>
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
