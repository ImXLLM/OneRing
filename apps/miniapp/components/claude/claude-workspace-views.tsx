"use client";

import { useMemo, useState } from "react";
import {
  ArrowRight,
  ArrowUpDown,
  BadgeCheck,
  Check,
  ChevronDown,
  Copy,
  Eye,
  FileText,
  Globe,
  Keyboard,
  LayoutGrid,
  List,
  Monitor,
  MoreHorizontal,
  Plus,
  Presentation,
  Search,
  SlidersHorizontal,
  Smartphone,
  Sparkles,
  Terminal,
  X,
} from "lucide-react";
import { AsciiProjectsBlueprint } from "./ascii-icons";
import {
  SAMPLE_ARTIFACTS,
  SAMPLE_PROJECTS,
  type ArtifactItem,
  type PluginItem,
  type ThemeSpec,
} from "./claude-themes";
import { oneRingKernel } from "./onering-kernel";

function ConnectorIcon({ id, brandColor }: { id: string; brandColor: string }) {
  if (id === "google-drive") {
    return (
      <div className="size-10 rounded-xl bg-white/95 flex items-center justify-center shrink-0">
        <svg viewBox="0 0 24 24" className="size-6">
          <polygon points="8,3 16,3 22,14 14,14" fill="#F4B400" />
          <polygon points="2,14 8,3 12,10 6,21" fill="#0F9D58" />
          <polygon points="6,21 10,14 22,14 18,21" fill="#4285F4" />
        </svg>
      </div>
    );
  }
  if (id === "gmail") {
    return (
      <div className="size-10 rounded-xl bg-white/95 flex items-center justify-center shrink-0">
        <svg viewBox="0 0 24 24" className="size-6">
          <path d="M3 6.5V18h4V10.5l5 3.8 5-3.8V18h4V6.5L17 9.5 12 13.3 7 9.5z" fill="#EA4335" />
          <path d="M3 6.5L7 9.5V18H3z" fill="#4285F4" />
          <path d="M21 6.5l-4 3V18h4z" fill="#34A853" />
        </svg>
      </div>
    );
  }
  if (id === "google-calendar") {
    return (
      <div className="size-10 rounded-xl bg-white/95 flex items-center justify-center shrink-0">
        <div className="size-6 rounded bg-[#4285F4] text-white text-[11px] font-bold flex items-center justify-center">
          31
        </div>
      </div>
    );
  }
  if (id === "microsoft-365") {
    return (
      <div className="size-10 rounded-xl bg-white/95 flex items-center justify-center shrink-0">
        <svg viewBox="0 0 24 24" className="size-6">
          <path d="M12 3l8 4.5v9L12 21l-8-4.5v-9z" fill="#7C3AED" />
          <path d="M12 7l4.5 2.5v5L12 17l-4.5-2.5v-5z" fill="#EC4899" />
        </svg>
      </div>
    );
  }
  if (id === "google-sheets") {
    return (
      <div className="size-10 rounded-xl bg-white/95 flex items-center justify-center shrink-0">
        <svg viewBox="0 0 24 24" className="size-6">
          <rect x="5" y="3" width="14" height="18" rx="2" fill="#0F9D58" />
          <path d="M8 9h8M8 13h8M12 9v8" stroke="#fff" strokeWidth="1.5" />
        </svg>
      </div>
    );
  }
  if (id === "canva") {
    return (
      <div
        className="size-10 rounded-xl flex items-center justify-center shrink-0 text-white font-serif italic font-bold text-[12px]"
        style={{ background: "linear-gradient(135deg, #00C4CC 0%, #7D2AE8 100%)" }}
      >
        Canva
      </div>
    );
  }
  if (id === "slack") {
    return (
      <div className="size-10 rounded-xl bg-white/95 flex items-center justify-center shrink-0">
        <svg viewBox="0 0 24 24" className="size-6">
          <circle cx="9" cy="6" r="2" fill="#E01E5A" />
          <circle cx="15" cy="6" r="2" fill="#36C5F0" />
          <circle cx="9" cy="18" r="2" fill="#2EB67D" />
          <circle cx="15" cy="18" r="2" fill="#ECB22E" />
          <rect x="7" y="10" width="10" height="4" rx="2" fill="#36C5F0" />
        </svg>
      </div>
    );
  }
  return (
    <div
      className="size-10 rounded-xl bg-white/95 flex items-center justify-center shrink-0 font-serif font-bold text-[16px]"
      style={{ color: brandColor === "#ECEAE4" ? "#111827" : brandColor }}
    >
      N
    </div>
  );
}

export function WorkspaceSectionView({
  section,
  theme,
  plugins,
  onTogglePlugin,
  onStartChatWithPrompt,
  onOpenUpgrade,
  onOpenArtifactPreview,
  onToast,
}: {
  section: "projects" | "artifacts" | "code" | "plugins";
  theme: ThemeSpec;
  plugins: PluginItem[];
  onTogglePlugin: (id: string) => void;
  onBackToChat: () => void;
  onStartChatWithPrompt: (prompt: string) => void;
  onOpenUpgrade: () => void;
  onOpenArtifactPreview?: (title: string, html: string) => void;
  onToast?: (msg: string) => void;
}) {
  const [projects, setProjects] = useState<typeof SAMPLE_PROJECTS>([]);
  const [projectSearchOpen, setProjectSearchOpen] = useState(false);
  const [projectQuery, setProjectQuery] = useState("");
  const [newProjModalOpen, setNewProjModalOpen] = useState(false);
  const [newProjName, setNewProjName] = useState("");
  const [newProjDesc, setNewProjDesc] = useState("");
  const [studioPrompt, setStudioPrompt] = useState("");
  const [studioTier, setStudioTier] = useState<"ToySpark" | "CreatorStudio" | "ProTerminal">("CreatorStudio");
  const [studioBusy, setStudioBusy] = useState(false);
  const [forgedOutput, setForgedOutput] = useState<{
    title: string;
    html: string;
    reaScore: number;
  } | null>(null);
  const [sweArtifactInput, setSweArtifactInput] = useState("<!DOCTYPE html><html><body><h1>OneRing App</h1></body></html>");
  const [sweResult, setSweResult] = useState<{ verified: boolean; reaScore: number; sealId?: string } | null>(null);
  const [sweBusy, setSweBusy] = useState(false);

  const [artifactTab, setArtifactTab] = useState<"All" | "Yours" | "Shared with you">("All");
  const [artifactViewMode, setArtifactViewMode] = useState<"grid" | "list">("grid");
  const [inspectedArtifact, setInspectedArtifact] = useState<ArtifactItem | null>(null);
  const [copiedArt, setCopiedArt] = useState(false);

  const [pluginSearch, setPluginSearch] = useState("");
  const [pluginFilter, setPluginFilter] = useState<"All" | "Connectors" | "Skills">("All");

  const filteredProjects = useMemo(() => {
    if (!projectQuery.trim()) return projects;
    const q = projectQuery.toLowerCase();
    return projects.filter(
      (p) => p.name.toLowerCase().includes(q) || p.description.toLowerCase().includes(q),
    );
  }, [projects, projectQuery]);

  const filteredArtifacts = useMemo(() => {
    if (artifactTab === "Shared with you") {
      return SAMPLE_ARTIFACTS.filter((a) => a.isPublic);
    }
    if (artifactTab === "Yours") {
      return SAMPLE_ARTIFACTS.filter((a) => !a.isPublic);
    }
    return SAMPLE_ARTIFACTS;
  }, [artifactTab]);

  const filteredPlugins = useMemo(() => {
    return plugins.filter((p) => {
      if (pluginFilter === "Connectors" && p.kind !== "Connector") return false;
      if (pluginFilter === "Skills" && p.kind !== "Skill") return false;
      if (pluginSearch.trim()) {
        const q = pluginSearch.toLowerCase();
        return (
          p.name.toLowerCase().includes(q) ||
          p.description.toLowerCase().includes(q) ||
          p.author.toLowerCase().includes(q)
        );
      }
      return true;
    });
  }, [plugins, pluginFilter, pluginSearch]);

  function createProject() {
    if (!newProjName.trim()) return;
    setProjects((prev) => [
      {
        id: `p-${Date.now()}`,
        name: newProjName.trim(),
        description:
          newProjDesc.trim() || "Custom instructions, materials, and conversations.",
        knowledgePct: 15,
        files: 1,
        updated: "Just now",
      },
      ...prev,
    ]);
    setNewProjName("");
    setNewProjDesc("");
    setNewProjModalOpen(false);
  }

  async function handleStudioForge(useTrinity = false) {
    const p = studioPrompt.trim();
    if (!p) return;
    setStudioBusy(true);
    try {
      if (useTrinity) {
        const res = await oneRingKernel.trinityOrchestrate(p);
        setForgedOutput({
          title: `Trinity: ${p.slice(0, 42)}`,
          html: res.html,
          reaScore: res.maironScore ?? 96,
        });
        onToast?.(`Trinity forged artifact (Score ${res.maironScore ?? 96})`);
      } else {
        const res = await oneRingKernel.studioGenerate({
          prompt: p,
          cognitiveTier: studioTier,
          modality: "workspace",
        });
        setForgedOutput({
          title: res.title,
          html: res.artifactHtml,
          reaScore: res.reaScore ?? 94,
        });
        onToast?.(`Super-Studio forged "${res.title}" (REA ${res.reaScore ?? 94})`);
      }
      setProjects((prev) => [
        {
          id: `forge-${Date.now()}`,
          name: p.slice(0, 38),
          description: `${useTrinity ? "Trinity CommandCenter" : studioTier} forged artifact`,
          knowledgePct: 100,
          files: 3,
          updated: "Just now",
        },
        ...prev,
      ]);
    } catch (err) {
      onToast?.(err instanceof Error ? err.message : "Forge failed");
    } finally {
      setStudioBusy(false);
    }
  }

  async function handleSweVerify() {
    setSweBusy(true);
    try {
      const res = await oneRingKernel.sweVerify(sweArtifactInput);
      setSweResult({
        verified: res.verified,
        reaScore: res.reaScore,
        sealId: res.seal?.sealId,
      });
      onToast?.(`SWE Verify: ${res.verified ? "PASSED" : "FAILED"} (REA ${res.reaScore})`);
    } catch (err) {
      onToast?.(err instanceof Error ? err.message : "SWE Verify failed");
    } finally {
      setSweBusy(false);
    }
  }

  /* ── PROJECTS VIEW ─────────────────────────────────────────────────── */
  if (section === "projects") {
    return (
      <div className="flex-1 flex flex-col overflow-y-auto px-6 sm:px-10 py-6">
        <div className="flex items-center justify-between gap-3 mb-5">
          <h1
            className="text-[28px] font-normal tracking-[-0.02em]"
            style={{
              color: theme.textPrimary,
              fontFamily: "var(--font-claude-serif), Georgia, serif",
            }}
          >
            Projects & Super-Studio
          </h1>

          <div className="flex items-center gap-2">
            {projectSearchOpen && (
              <input
                autoFocus
                value={projectQuery}
                onChange={(e) => setProjectQuery(e.target.value)}
                placeholder="Search projects..."
                className="h-9 px-3 rounded-lg text-[13px] outline-none w-44 sm:w-56"
                style={{
                  backgroundColor: theme.composerBg,
                  border: `1px solid ${theme.composerBorder}`,
                  color: theme.textPrimary,
                }}
              />
            )}
            <button
              type="button"
              onClick={() => setProjectSearchOpen((v) => !v)}
              className="size-9 rounded-lg flex items-center justify-center cursor-pointer hover:opacity-80"
              style={{ color: theme.textSecondary }}
              aria-label="Search projects"
            >
              <Search className="size-4" />
            </button>
            <button
              type="button"
              onClick={() => setProjects((prev) => [...prev].reverse())}
              className="size-9 rounded-lg flex items-center justify-center cursor-pointer hover:opacity-80"
              style={{ color: theme.textSecondary }}
              aria-label="Sort projects"
            >
              <ArrowUpDown className="size-4" />
            </button>
            <button
              type="button"
              onClick={() => setNewProjModalOpen(true)}
              className="h-9 px-3.5 rounded-lg text-[13px] font-semibold cursor-pointer transition-opacity hover:opacity-90"
              style={{
                backgroundColor: theme.isLight ? theme.accent : "#ECEAE4",
                color: theme.isLight ? theme.accentTextOn : "#18181B",
              }}
            >
              New project
            </button>
          </div>
        </div>

        {/* OneRing Super-Studio & Trinity Forge Bar */}
        <div
          className="mb-6 rounded-2xl p-4 max-w-5xl"
          style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}` }}
        >
          <div className="flex flex-wrap items-center justify-between gap-2 mb-3">
            <div className="flex items-center gap-2">
              <Sparkles className="size-4" style={{ color: theme.accent }} />
              <span className="text-[13.5px] font-semibold" style={{ color: theme.textPrimary }}>
                OneRing Super-Studio & Trinity Forge
              </span>
            </div>
            <div className="flex items-center gap-1.5">
              {(["ToySpark", "CreatorStudio", "ProTerminal"] as const).map((tier) => (
                <button
                  key={tier}
                  type="button"
                  onClick={() => setStudioTier(tier)}
                  className="px-2.5 py-1 rounded-lg text-[11.5px] font-medium cursor-pointer"
                  style={{
                    backgroundColor: studioTier === tier ? theme.accentSoftBg : theme.pillBg,
                    color: studioTier === tier ? theme.accent : theme.textMuted,
                    border: `1px solid ${studioTier === tier ? theme.accent : theme.border}`,
                  }}
                >
                  {tier}
                </button>
              ))}
            </div>
          </div>
          <div className="flex flex-wrap items-center gap-2.5">
            <input
              value={studioPrompt}
              onChange={(e) => setStudioPrompt(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && void handleStudioForge(false)}
              placeholder="Describe an app, mini-game, or dashboard to synthesize..."
              className="flex-1 min-w-[220px] h-10 rounded-xl px-3.5 text-[13.5px] outline-none"
              style={{
                backgroundColor: theme.composerBg,
                border: `1px solid ${theme.border}`,
                color: theme.textPrimary,
              }}
            />
            <button
              type="button"
              onClick={() => void handleStudioForge(false)}
              disabled={studioBusy || !studioPrompt.trim()}
              className="h-10 px-4 rounded-xl text-[13px] font-semibold cursor-pointer disabled:opacity-40"
              style={{ backgroundColor: theme.accent, color: theme.accentTextOn }}
            >
              {studioBusy ? "Forging..." : "Forge Studio"}
            </button>
            <button
              type="button"
              onClick={() => void handleStudioForge(true)}
              disabled={studioBusy || !studioPrompt.trim()}
              className="h-10 px-3.5 rounded-xl text-[13px] font-medium cursor-pointer disabled:opacity-40"
              style={{
                backgroundColor: theme.pillBg,
                border: `1px solid ${theme.border}`,
                color: theme.textPrimary,
              }}
            >
              Trinity 3×9
            </button>
          </div>
          {forgedOutput && (
            <div
              className="mt-3 flex flex-wrap items-center justify-between gap-2 rounded-xl px-3.5 py-2.5 text-[12.5px]"
              style={{ backgroundColor: theme.accentSoftBg, border: `1px solid ${theme.accent}` }}
            >
              <span style={{ color: theme.textPrimary }}>
                <strong>{forgedOutput.title}</strong> · REA {forgedOutput.reaScore}
              </span>
              {onOpenArtifactPreview && (
                <button
                  type="button"
                  onClick={() => onOpenArtifactPreview(forgedOutput.title, forgedOutput.html)}
                  className="inline-flex items-center gap-1 font-semibold cursor-pointer"
                  style={{ color: theme.accent }}
                >
                  <Eye className="size-3.5" /> Open Live Preview
                </button>
              )}
            </div>
          )}
        </div>

        {filteredProjects.length === 0 ? (
          <div className="flex-1 flex flex-col items-center justify-center text-center pb-16">
            {/* Special ASCII Art Blueprint Emblem */}
            <div
              className="rounded-2xl px-6 py-4"
              style={{
                backgroundColor: theme.surfaceBg,
                border: `1px solid ${theme.border}`,
              }}
            >
              <AsciiProjectsBlueprint color={theme.accent} />
            </div>
            <h2
              className="mt-5 text-[16px] font-medium"
              style={{ color: theme.textSecondary }}
            >
              Looking to start a project?
            </h2>
            <p
              className="mt-2 max-w-[360px] text-[13.5px] leading-relaxed"
              style={{ color: theme.textMuted }}
            >
              Upload materials, set custom instructions, and organize conversations in one space.
            </p>
            <button
              type="button"
              onClick={() => setNewProjModalOpen(true)}
              className="mt-5 h-9 px-4 rounded-lg text-[13px] font-medium cursor-pointer transition-opacity hover:opacity-90"
              style={{
                backgroundColor: theme.activeNavBg,
                border: `1px solid ${theme.border}`,
                color: theme.textPrimary,
              }}
            >
              New project
            </button>
            <button
              type="button"
              onClick={() => setProjects(SAMPLE_PROJECTS)}
              className="mt-3 text-[12px] hover:underline cursor-pointer"
              style={{ color: theme.textMuted }}
            >
              Load sample projects
            </button>
          </div>
        ) : (
          <div className="grid gap-3.5 sm:grid-cols-2 lg:grid-cols-3 max-w-5xl">
            {filteredProjects.map((proj) => (
              <button
                key={proj.id}
                type="button"
                onClick={() =>
                  onStartChatWithPrompt(`Continue working on project "${proj.name}": `)
                }
                className="rounded-xl p-4 text-left transition-all cursor-pointer hover:opacity-95"
                style={{
                  backgroundColor: theme.surfaceBg,
                  border: `1px solid ${theme.border}`,
                }}
              >
                <div className="flex items-start justify-between gap-2">
                  <p className="text-[14.5px] font-medium" style={{ color: theme.textPrimary }}>
                    {proj.name}
                  </p>
                  <span className="text-[11px] shrink-0" style={{ color: theme.textMuted }}>
                    {proj.files} files
                  </span>
                </div>
                <p className="mt-1.5 text-[12.5px] leading-relaxed" style={{ color: theme.textMuted }}>
                  {proj.description}
                </p>
                <div className="mt-3.5 space-y-1">
                  <div className="flex justify-between text-[11px]" style={{ color: theme.textMuted }}>
                    <span>Knowledge</span>
                    <span>{proj.knowledgePct}%</span>
                  </div>
                  <div
                    className="h-1.5 rounded-full overflow-hidden"
                    style={{ backgroundColor: theme.activeNavBg }}
                  >
                    <div
                      className="h-full rounded-full"
                      style={{ width: `${proj.knowledgePct}%`, backgroundColor: theme.accent }}
                    />
                  </div>
                </div>
              </button>
            ))}
          </div>
        )}

        {newProjModalOpen && (
          <div
            className="fixed inset-0 z-50 bg-black/60 backdrop-blur-[2px] flex items-center justify-center p-4"
            onClick={() => setNewProjModalOpen(false)}
          >
            <div
              className="w-full max-w-md rounded-2xl p-5 space-y-4 shadow-2xl"
              style={{
                backgroundColor: theme.composerBg,
                border: `1px solid ${theme.composerBorder}`,
              }}
              onClick={(e) => e.stopPropagation()}
            >
              <div className="flex items-center justify-between">
                <h3 className="text-[16px] font-semibold">Create a personal project</h3>
                <button type="button" onClick={() => setNewProjModalOpen(false)} className="cursor-pointer" style={{ color: theme.textMuted }}>
                  <X className="size-4" />
                </button>
              </div>
              <div className="space-y-3">
                <input
                  autoFocus
                  value={newProjName}
                  onChange={(e) => setNewProjName(e.target.value)}
                  placeholder="Name your project"
                  className="w-full h-10 px-3 rounded-lg text-[13.5px] outline-none"
                  style={{
                    backgroundColor: theme.surfaceBg,
                    border: `1px solid ${theme.border}`,
                    color: theme.textPrimary,
                  }}
                />
                <textarea
                  rows={3}
                  value={newProjDesc}
                  onChange={(e) => setNewProjDesc(e.target.value)}
                  placeholder="What are you trying to achieve?"
                  className="w-full p-3 rounded-lg text-[13.5px] outline-none resize-none"
                  style={{
                    backgroundColor: theme.surfaceBg,
                    border: `1px solid ${theme.border}`,
                    color: theme.textPrimary,
                  }}
                />
              </div>
              <div className="flex justify-end gap-2">
                <button
                  type="button"
                  onClick={() => setNewProjModalOpen(false)}
                  className="px-3.5 py-2 rounded-lg text-[13px] cursor-pointer"
                  style={{ color: theme.textMuted }}
                >
                  Cancel
                </button>
                <button
                  type="button"
                  onClick={createProject}
                  className="px-4 py-2 rounded-lg text-[13px] font-medium cursor-pointer"
                  style={{ backgroundColor: theme.accent, color: theme.accentTextOn }}
                >
                  Create project
                </button>
              </div>
            </div>
          </div>
        )}
      </div>
    );
  }

  /* ── ARTIFACTS VIEW ────────────────────────────────────────────────── */
  if (section === "artifacts") {
    return (
      <div className="flex-1 overflow-y-auto px-6 sm:px-10 py-6">
        <div className="max-w-5xl">
          <div className="flex items-center justify-between gap-3 mb-4">
            <h1
              className="text-[28px] font-normal tracking-[-0.02em]"
              style={{
                color: theme.textPrimary,
                fontFamily: "var(--font-claude-serif), Georgia, serif",
              }}
            >
              Artifacts
            </h1>

            <div className="flex items-center gap-1.5" style={{ color: theme.textSecondary }}>
              <button type="button" className="size-8 rounded-lg flex items-center justify-center cursor-pointer hover:opacity-80" aria-label="Search artifacts">
                <Search className="size-4" />
              </button>
              <button type="button" className="size-8 rounded-lg flex items-center justify-center cursor-pointer hover:opacity-80" aria-label="Filter artifacts">
                <SlidersHorizontal className="size-4" />
              </button>
              <button
                type="button"
                onClick={() =>
                  setArtifactViewMode((m) => (m === "grid" ? "list" : "grid"))
                }
                className="size-8 rounded-lg flex items-center justify-center cursor-pointer hover:opacity-80"
                aria-label="Toggle view"
              >
                {artifactViewMode === "grid" ? (
                  <List className="size-4" />
                ) : (
                  <LayoutGrid className="size-4" />
                )}
              </button>
              <button
                type="button"
                onClick={() => onStartChatWithPrompt("/artifact Create an interactive ")}
                className="size-8 rounded-lg flex items-center justify-center cursor-pointer hover:opacity-80"
                aria-label="New artifact"
              >
                <Plus className="size-4" />
              </button>
            </div>
          </div>

          <div
            className="flex items-center gap-6 mb-7 text-[13.5px]"
            style={{ borderBottom: `1px solid ${theme.border}` }}
          >
            {(["All", "Yours", "Shared with you"] as const).map((tab) => {
              const active = artifactTab === tab;
              return (
                <button
                  key={tab}
                  type="button"
                  onClick={() => setArtifactTab(tab)}
                  className="pb-2.5 relative cursor-pointer transition-colors"
                  style={{
                    color: active ? theme.textPrimary : theme.textMuted,
                    fontWeight: active ? 500 : 400,
                  }}
                >
                  {tab}
                  {active && (
                    <span
                      className="absolute bottom-0 left-0 right-0 h-[2px] rounded-full"
                      style={{ backgroundColor: theme.textPrimary }}
                    />
                  )}
                </button>
              );
            })}
          </div>

          <p className="text-[12.5px] font-medium mb-3" style={{ color: theme.textMuted }}>
            Make something new
          </p>
          <div className="flex flex-wrap gap-3.5 mb-8">
            {[
              {
                label: "Docs",
                bg: "linear-gradient(135deg, #1E56A0 0%, #163B70 100%)",
                iconBg: "rgba(59, 130, 246, 0.28)",
                iconColor: "#93C5FD",
                icon: FileText,
                asciiBg: "≡ ≡ ≡\n─────",
                starter: "/artifact Create a clean structured specification document for ",
              },
              {
                label: "Slides",
                bg: "linear-gradient(135deg, #92401E 0%, #6B2D13 100%)",
                iconBg: "rgba(249, 115, 22, 0.28)",
                iconColor: "#FDBA74",
                icon: Presentation,
                asciiBg: "[►]─┐\n└───┘",
                starter: "/artifact Build an executive presentation slide deck about ",
              },
              {
                label: "Design",
                bg: "linear-gradient(135deg, #4C2B91 0%, #371F6B 100%)",
                iconBg: "rgba(167, 139, 250, 0.25)",
                iconColor: "#C4B5FD",
                icon: Sparkles,
                asciiBg: "◈ ┼ ◈\n┼ ◈ ┼",
                starter: "/artifact Design an interactive React UI component for ",
              },
            ].map((card) => {
              const Icon = card.icon;
              return (
                <button
                  key={card.label}
                  type="button"
                  onClick={() => onStartChatWithPrompt(card.starter)}
                  className="w-[118px] text-left group cursor-pointer"
                >
                  <div
                    className="relative h-[88px] rounded-xl flex items-center justify-center overflow-hidden transition-transform group-hover:scale-[1.02]"
                    style={{
                      background: card.bg,
                      border: `1px solid ${theme.border}`,
                    }}
                  >
                    <pre
                      aria-hidden="true"
                      className="absolute inset-0 flex items-center justify-center font-mono text-[11px] leading-4 text-white/10 select-none pointer-events-none"
                    >
                      {card.asciiBg}
                    </pre>
                    <div
                      className="relative size-10 rounded-xl flex items-center justify-center"
                      style={{ backgroundColor: card.iconBg }}
                    >
                      <Icon className="size-5" style={{ color: card.iconColor }} />
                    </div>
                  </div>
                  <p className="mt-2 text-[13px]" style={{ color: theme.textSecondary }}>
                    {card.label}
                  </p>
                </button>
              );
            })}
          </div>

          <div
            className={
              artifactViewMode === "grid"
                ? "grid gap-4 sm:grid-cols-2 lg:grid-cols-3"
                : "space-y-2.5"
            }
          >
            {filteredArtifacts.map((art) => (
              <button
                key={art.id}
                type="button"
                onClick={() => setInspectedArtifact(art)}
                className="rounded-xl overflow-hidden text-left transition-all cursor-pointer hover:opacity-95"
                style={{
                  backgroundColor: theme.surfaceBg,
                  border: `1px solid ${theme.border}`,
                }}
              >
                {artifactViewMode === "grid" && (
                  <div
                    className="h-36 p-3.5 flex items-center justify-center"
                    style={{ backgroundColor: theme.composerBg }}
                  >
                    {art.previewKind === "light-canvas" ? (
                      <div className="w-full h-full rounded-lg bg-[#D6D6D3] flex items-center justify-center font-mono text-[10.5px] text-black/25 select-none">
                        ┌──[ ONERING CANVAS ]──┐
                      </div>
                    ) : art.previewKind === "dark-grid" ? (
                      <div className="w-full h-full rounded-lg bg-[#1F1F1D] p-3 grid grid-cols-3 gap-2">
                        {[1, 2, 3, 4, 5, 6].map((c) => (
                          <div key={c} className="rounded bg-[#2C2C2A]" />
                        ))}
                      </div>
                    ) : (
                      <pre className="w-full h-full rounded-lg p-2.5 text-[10px] font-mono overflow-hidden bg-black/30" style={{ color: theme.textMuted }}>
                        {art.code}
                      </pre>
                    )}
                  </div>
                )}

                <div className="px-4 py-3 flex items-center justify-between gap-2">
                  <div className="min-w-0">
                    <p
                      dir={art.rtl ? "rtl" : "ltr"}
                      className="text-[13.5px] font-medium truncate"
                      style={{ color: theme.textPrimary }}
                    >
                      {art.title}
                    </p>
                    <div className="mt-0.5 flex items-center gap-2 text-[11.5px]" style={{ color: theme.textMuted }}>
                      <span>{art.dateLabel}</span>
                      {art.viewsLabel && (
                        <>
                          <span>·</span>
                          <span className="inline-flex items-center gap-1">
                            <Eye className="size-3" />
                            <span>{art.viewsLabel}</span>
                          </span>
                        </>
                      )}
                    </div>
                  </div>
                  {art.isPublic && (
                    <Globe className="size-4 shrink-0" style={{ color: theme.textMuted }} />
                  )}
                </div>
              </button>
            ))}
          </div>
        </div>

        {inspectedArtifact && (
          <div
            className="fixed inset-0 z-50 bg-black/65 backdrop-blur-[2px] flex items-center justify-center p-4"
            onClick={() => setInspectedArtifact(null)}
          >
            <div
              className="w-full max-w-xl rounded-2xl overflow-hidden shadow-2xl"
              style={{
                backgroundColor: theme.sidebarBg,
                border: `1px solid ${theme.composerBorder}`,
              }}
              onClick={(e) => e.stopPropagation()}
            >
              <div
                className="h-12 px-4 flex items-center justify-between"
                style={{ borderBottom: `1px solid ${theme.border}` }}
              >
                <span dir={inspectedArtifact.rtl ? "rtl" : "ltr"} className="text-[14px] font-medium">
                  {inspectedArtifact.title}
                </span>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={() => {
                      navigator.clipboard?.writeText(inspectedArtifact.code).catch(() => {});
                      setCopiedArt(true);
                      setTimeout(() => setCopiedArt(false), 1600);
                    }}
                    className="h-7 px-2.5 rounded-md flex items-center gap-1 text-[12px] cursor-pointer"
                    style={{ backgroundColor: theme.surfaceBg, color: theme.textSecondary }}
                  >
                    {copiedArt ? <Check className="size-3.5" /> : <Copy className="size-3.5" />}
                    <span>{copiedArt ? "Copied" : "Copy"}</span>
                  </button>
                  <button type="button" onClick={() => setInspectedArtifact(null)} className="p-1 cursor-pointer" style={{ color: theme.textMuted }}>
                    <X className="size-4" />
                  </button>
                </div>
              </div>
              <pre className="p-4 text-[12.5px] leading-6 font-mono overflow-x-auto select-text" style={{ color: theme.textSecondary }}>
                <code>{inspectedArtifact.code}</code>
              </pre>
            </div>
          </div>
        )}
      </div>
    );
  }

  /* ── PLUGINS VIEW ──────────────────────────────────────────────────── */
  if (section === "plugins") {
    return (
      <div className="flex-1 overflow-y-auto px-6 sm:px-10 py-6">
        <div className="max-w-5xl">
          <div className="flex items-center justify-between mb-5">
            <h1
              className="text-[28px] font-normal tracking-[-0.02em]"
              style={{
                color: theme.textPrimary,
                fontFamily: "var(--font-claude-serif), Georgia, serif",
              }}
            >
              Plugins
            </h1>
            <button type="button" className="size-8 rounded-lg flex items-center justify-center cursor-pointer" style={{ color: theme.textMuted }}>
              <MoreHorizontal className="size-4" />
            </button>
          </div>

          <div className="flex flex-wrap items-center gap-2.5 mb-7">
            <div
              className="flex-1 min-w-[200px] h-9 px-3 rounded-lg flex items-center gap-2"
              style={{
                backgroundColor: theme.composerBg,
                border: `1px solid ${theme.border}`,
              }}
            >
              <Search className="size-4" style={{ color: theme.textMuted }} />
              <input
                value={pluginSearch}
                onChange={(e) => setPluginSearch(e.target.value)}
                placeholder="Search"
                className="flex-1 bg-transparent text-[13.5px] outline-none"
                style={{ color: theme.textPrimary }}
              />
            </div>

            <div
              className="inline-flex items-center rounded-lg p-0.5 text-[12.5px]"
              style={{
                backgroundColor: theme.sidebarBg,
                border: `1px solid ${theme.border}`,
              }}
            >
              {(["All", "Connectors", "Skills"] as const).map((tab) => {
                const active = pluginFilter === tab;
                return (
                  <button
                    key={tab}
                    type="button"
                    onClick={() => setPluginFilter(tab)}
                    className="px-2.5 py-1 rounded-[6px] cursor-pointer"
                    style={
                      active
                        ? { backgroundColor: theme.activeNavBg, color: theme.textPrimary, fontWeight: 500 }
                        : { color: theme.textMuted }
                    }
                  >
                    {tab}
                  </button>
                );
              })}
            </div>

            <button
              type="button"
              className="size-9 rounded-lg flex items-center justify-center cursor-pointer"
              style={{ color: theme.textMuted }}
              aria-label="Filter plugins"
            >
              <SlidersHorizontal className="size-4" />
            </button>

            <button
              type="button"
              onClick={() => onTogglePlugin(plugins[0]?.id ?? "google-drive")}
              className="h-9 px-3 rounded-lg flex items-center gap-1.5 text-[13px] font-medium cursor-pointer"
              style={{
                backgroundColor: theme.isLight ? theme.accent : "#ECEAE4",
                color: theme.isLight ? theme.accentTextOn : "#18181B",
              }}
            >
              <span>Add</span>
              <ChevronDown className="size-3.5" />
            </button>
          </div>

          <div className="mb-8">
            <div className="flex items-center justify-between mb-2">
              <h2 className="text-[14px] font-medium" style={{ color: theme.textPrimary }}>
                Your plugins
              </h2>
              <button
                type="button"
                onClick={() => setPluginFilter("All")}
                className="text-[12.5px] flex items-center gap-1 cursor-pointer hover:opacity-80"
                style={{ color: theme.textSecondary }}
              >
                <span>Show all</span>
                <ArrowRight className="size-3.5" />
              </button>
            </div>
            <p className="text-[13px]" style={{ color: theme.textMuted }}>
              Included: google-workspace, import-memory, morning and 1 more
            </p>
          </div>

          <div>
            <div className="flex items-center justify-between mb-4">
              <h2 className="text-[14px] font-medium" style={{ color: theme.textPrimary }}>
                Most used
              </h2>
              <button
                type="button"
                className="text-[12.5px] flex items-center gap-1 cursor-pointer hover:opacity-80"
                style={{ color: theme.textSecondary }}
              >
                <span>Show all</span>
                <ArrowRight className="size-3.5" />
              </button>
            </div>

            <div className="grid gap-x-8 gap-y-5 sm:grid-cols-2">
              {filteredPlugins.map((pl) => (
                <button
                  key={pl.id}
                  type="button"
                  onClick={() => onTogglePlugin(pl.id)}
                  className="flex items-start gap-3.5 p-2.5 -mx-2.5 rounded-xl text-left transition-colors cursor-pointer hover:bg-white/[0.03]"
                >
                  <ConnectorIcon id={pl.id} brandColor={pl.brandColor} />
                  <div className="flex-1 min-w-0">
                    <div className="flex items-center justify-between gap-2">
                      <div className="flex items-center gap-1.5">
                        <span className="text-[14px] font-medium" style={{ color: theme.textPrimary }}>
                          {pl.name}
                        </span>
                        {pl.verified && (
                          <BadgeCheck className="size-3.5 shrink-0" style={{ color: theme.textMuted }} />
                        )}
                      </div>
                      {pl.enabled && (
                        <span
                          className="text-[10.5px] px-2 py-0.5 rounded-full font-medium"
                          style={{
                            backgroundColor: theme.accentSoftBg,
                            color: theme.accent,
                          }}
                        >
                          Connected
                        </span>
                      )}
                    </div>
                    <p className="text-[12.5px] mt-0.5 truncate" style={{ color: theme.textSecondary }}>
                      {pl.description}
                    </p>
                    <p className="text-[11.5px] mt-0.5" style={{ color: theme.textMuted }}>
                      {pl.kind} · {pl.author}
                    </p>
                  </div>
                </button>
              ))}
            </div>
          </div>
        </div>
      </div>
    );
  }

  /* ── CODE VIEW (Special ASCII Art Terminal Section) ─────────────────── */
  return (
    <div className="flex-1 overflow-y-auto px-6 sm:px-10 py-6">
      <div className="max-w-4xl space-y-5">
        <h1
          className="text-[28px] font-normal tracking-[-0.02em]"
          style={{
            color: theme.textPrimary,
            fontFamily: "var(--font-claude-serif), Georgia, serif",
          }}
        >
          Code
        </h1>

        <div
          className="rounded-xl p-5 flex flex-col sm:flex-row sm:items-center justify-between gap-4"
          style={{
            backgroundColor: theme.surfaceBg,
            border: `1px solid ${theme.composerBorder}`,
          }}
        >
          <div className="space-y-1">
            <div className="flex items-center gap-2">
              <Terminal className="size-4" style={{ color: theme.accent }} />
              <h2 className="text-[15px] font-semibold">OneRing Code CLI & Agent</h2>
            </div>
            <p className="text-[13px]" style={{ color: theme.textMuted }}>
              Autonomous repository editing, typechecking, and test execution right from your terminal.
            </p>
          </div>
          <button
            type="button"
            onClick={onOpenUpgrade}
            className="px-4 py-2 rounded-lg text-[13px] font-medium shrink-0 cursor-pointer"
            style={{
              backgroundColor: theme.upgradeBg,
              border: `1px solid ${theme.upgradeBorder}`,
              color: theme.upgradeText,
            }}
          >
            Upgrade to unlock
          </button>
        </div>

        {/* Special ASCII Art Terminal Banner & Status Block */}
        <pre
          className="rounded-xl p-5 font-mono text-[12px] leading-6 overflow-x-auto select-text"
          style={{
            backgroundColor: theme.sidebarBg,
            border: `1px solid ${theme.border}`,
            color: theme.textSecondary,
          }}
        >
{`   ____             ____  _
  / __ \\____  ___  / __ \\(_)___  ____ _
 / / / / __ \\/ _ \\/ /_/ / / __ \\/ __ \`/
/ /_/ / / / /  __/ _, _/ / / / / /_/ /
\\____/_/ /_/\\___/_/ |_/_/_/ /_/\\__, /
                              /____/   CODE TERMINAL

┌─[ WORKSPACE SESSION ]─────────────────────────────────┐
│ $ onering status                                      │
│ Repository : OneRing/apps/web  Branch: main           │
│ Typecheck  : PASS  ·  Themes: 6 Active                │
│ Endpoints  : Desktop (:3000) · Mini-App (:3001)       │
└───────────────────────────────────────────────────────┘`}
        </pre>

        {/* Supremacy SWE Self-Heal Gate */}
        <div
          className="rounded-xl p-5 space-y-3"
          style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}` }}
        >
          <div className="flex items-center justify-between gap-2">
            <span className="text-[14px] font-semibold" style={{ color: theme.textPrimary }}>
              Supremacy SWE Self-Heal Verifier (REA ≥ 85)
            </span>
            <button
              type="button"
              onClick={() => void handleSweVerify()}
              disabled={sweBusy}
              className="px-3.5 py-1.5 rounded-lg text-[12.5px] font-semibold cursor-pointer"
              style={{ backgroundColor: theme.accent, color: theme.accentTextOn }}
            >
              {sweBusy ? "Verifying..." : "Run SWE Verify"}
            </button>
          </div>
          <textarea
            value={sweArtifactInput}
            onChange={(e) => setSweArtifactInput(e.target.value)}
            rows={4}
            className="w-full rounded-xl p-3 font-mono text-[12px] outline-none"
            style={{
              backgroundColor: theme.sidebarBg,
              border: `1px solid ${theme.border}`,
              color: theme.textPrimary,
            }}
            dir="ltr"
          />
          {sweResult && (
            <div
              className="rounded-lg px-3.5 py-2 text-[12.5px]"
              style={{
                backgroundColor: theme.accentSoftBg,
                border: `1px solid ${theme.accent}`,
                color: theme.textPrimary,
              }}
            >
              Result: <strong>{sweResult.verified ? "VERIFIED" : "REJECTED"}</strong> · REA Score:{" "}
              <strong>{sweResult.reaScore}</strong>
              {sweResult.sealId ? ` · Seal: ${sweResult.sealId}` : ""}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

export function HelpShortcutsModal({
  open,
  onClose,
  theme,
}: {
  open: boolean;
  onClose: () => void;
  theme: ThemeSpec;
}) {
  if (!open) return null;
  const shortcuts = [
    { keys: "Ctrl / ⌘ + K", action: "Search chats and tasks" },
    { keys: "Ctrl + Shift + ,", action: "Open Settings" },
    { keys: "Ctrl / ⌘ + Shift + O", action: "Start New Chat" },
    { keys: "/", action: "Open Skills command menu" },
    { keys: "Enter", action: "Send prompt" },
    { keys: "Shift + Enter", action: "Insert new line" },
  ];

  return (
    <div
      className="fixed inset-0 z-50 bg-black/60 backdrop-blur-[2px] flex items-center justify-center p-4"
      onClick={onClose}
    >
      <div
        className="w-full max-w-md rounded-2xl p-5 shadow-2xl space-y-4"
        style={{
          backgroundColor: theme.composerBg,
          border: `1px solid ${theme.composerBorder}`,
          color: theme.textPrimary,
        }}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Keyboard className="size-4" style={{ color: theme.accent }} />
            <h3 className="text-[15.5px] font-semibold">Help & Keyboard Shortcuts</h3>
          </div>
          <button type="button" onClick={onClose} className="p-1 cursor-pointer" style={{ color: theme.textMuted }}>
            <X className="size-4" />
          </button>
        </div>

        <div className="space-y-2">
          {shortcuts.map((s) => (
            <div
              key={s.keys}
              className="flex items-center justify-between py-1.5 text-[13px]"
              style={{ borderBottom: `1px solid ${theme.border}` }}
            >
              <span style={{ color: theme.textSecondary }}>{s.action}</span>
              <kbd
                className="px-2 py-0.5 rounded text-[11.5px] font-mono"
                style={{
                  backgroundColor: theme.surfaceBg,
                  border: `1px solid ${theme.border}`,
                  color: theme.textPrimary,
                }}
              >
                {s.keys}
              </kbd>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}

export function GetAppsModal({
  open,
  onClose,
  theme,
  onOpenMiniApp,
}: {
  open: boolean;
  onClose: () => void;
  theme: ThemeSpec;
  onOpenMiniApp?: () => void;
}) {
  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-50 bg-black/60 backdrop-blur-[2px] flex items-center justify-center p-4"
      onClick={onClose}
    >
      <div
        className="w-full max-w-md rounded-2xl p-5 shadow-2xl space-y-4"
        style={{
          backgroundColor: theme.composerBg,
          border: `1px solid ${theme.composerBorder}`,
          color: theme.textPrimary,
        }}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between">
          <h3 className="text-[15.5px] font-semibold">Get apps and extensions</h3>
          <button type="button" onClick={onClose} className="p-1 cursor-pointer" style={{ color: theme.textMuted }}>
            <X className="size-4" />
          </button>
        </div>

        <div className="space-y-2.5">
          <div
            className="rounded-xl p-3.5 flex items-center justify-between"
            style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}` }}
          >
            <div className="flex items-center gap-3">
              <Monitor className="size-5" style={{ color: theme.accent }} />
              <div>
                <p className="text-[13.5px] font-medium">OneRing Desktop</p>
                <p className="text-[12px]" style={{ color: theme.textMuted }}>macOS & Windows native workspace</p>
              </div>
            </div>
            <span className="text-[11.5px]" style={{ color: theme.upgradeText }}>Active</span>
          </div>

          <div
            className="rounded-xl p-3.5 flex items-center justify-between"
            style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}` }}
          >
            <div className="flex items-center gap-3">
              <Smartphone className="size-5" style={{ color: theme.accent }} />
              <div>
                <p className="text-[13.5px] font-medium">OneRing Mobile Mini-App</p>
                <p className="text-[12px]" style={{ color: theme.textMuted }}>Adaptive mobile & Telegram WebApp</p>
              </div>
            </div>
            {onOpenMiniApp && (
              <button
                type="button"
                onClick={() => {
                  onClose();
                  onOpenMiniApp();
                }}
                className="px-2.5 py-1 rounded-lg text-[12px] font-medium cursor-pointer"
                style={{ backgroundColor: theme.accent, color: theme.accentTextOn }}
              >
                Launch
              </button>
            )}
          </div>

          <div
            className="rounded-xl p-3.5 flex items-center justify-between"
            style={{ backgroundColor: theme.surfaceBg, border: `1px solid ${theme.border}` }}
          >
            <div className="flex items-center gap-3">
              <Globe className="size-5" style={{ color: theme.accent }} />
              <div>
                <p className="text-[13.5px] font-medium">OneRing Browser Extension</p>
                <p className="text-[12px]" style={{ color: theme.textMuted }}>Chrome & Edge side-panel companion</p>
              </div>
            </div>
            <span className="text-[11.5px]" style={{ color: theme.textMuted }}>Soon</span>
          </div>
        </div>
      </div>
    </div>
  );
}
