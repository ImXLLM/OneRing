import {
  Code2,
  GraduationCap,
  PenLine,
  Sparkles,
  Utensils,
} from "lucide-react";

export type NavSection =
  | "home"
  | "projects"
  | "artifacts"
  | "code"
  | "plugins"
  | "market"
  | "wallet"
  | "quant"
  | "war-room"
  | "neural-hud";
export type ComposerMode = "Chat" | "Cowork";
export type ThemeId =
  | "claude-default"
  | "neon-black"
  | "neon-green"
  | "neon-red"
  | "neon-blue"
  | "neon-light-white";

export type SettingsTab =
  | "account"
  | "upgrade"
  | "appearance"
  | "your-onering"
  | "capabilities"
  | "notifications"
  | "privacy"
  | "wellbeing"
  | "plugins"
  | "code";

export type ThemeSpec = {
  id: ThemeId;
  name: string;
  swatch: string;
  isLight?: boolean;
  mainBg: string;
  sidebarBg: string;
  composerBg: string;
  surfaceBg: string;
  surfaceHoverBg: string;
  activeNavBg: string;
  pillBg: string;
  pillHoverBg: string;
  border: string;
  composerBorder: string;
  composerGlow: string;
  textPrimary: string;
  textSecondary: string;
  textMuted: string;
  accent: string;
  accentTextOn: string;
  accentSoftBg: string;
  accentGlow: string;
  upgradeText: string;
  upgradeBorder: string;
  upgradeBg: string;
  userMessageBg: string;
};

export const THEMES: readonly ThemeSpec[] = [
  {
    id: "claude-default",
    name: "OneRing Dark",
    swatch: "#F59E0B",
    mainBg: "#262624",
    sidebarBg: "#1E1E1C",
    composerBg: "#30302E",
    surfaceBg: "#2B2B29",
    surfaceHoverBg: "#323230",
    activeNavBg: "#363634",
    pillBg: "#282826",
    pillHoverBg: "#323230",
    border: "rgba(255, 255, 255, 0.08)",
    composerBorder: "rgba(255, 255, 255, 0.11)",
    composerGlow: "0 6px 28px rgba(0, 0, 0, 0.28)",
    textPrimary: "#ECEAE4",
    textSecondary: "#C8C5BC",
    textMuted: "#9C9A92",
    accent: "#D97757",
    accentTextOn: "#FFFFFF",
    accentSoftBg: "rgba(217, 119, 87, 0.14)",
    accentGlow: "none",
    upgradeText: "#709BF3",
    upgradeBorder: "rgba(59, 89, 152, 0.7)",
    upgradeBg: "rgba(35, 51, 84, 0.45)",
    userMessageBg: "#343432",
  },
  {
    id: "neon-black",
    name: "Neon Black",
    swatch: "#F8FAFC",
    mainBg: "#050507",
    sidebarBg: "#000000",
    composerBg: "#0C0C10",
    surfaceBg: "#101015",
    surfaceHoverBg: "#181820",
    activeNavBg: "#1B1B22",
    pillBg: "#0B0B0E",
    pillHoverBg: "#16161C",
    border: "rgba(255, 255, 255, 0.14)",
    composerBorder: "rgba(255, 255, 255, 0.26)",
    composerGlow:
      "0 0 28px rgba(255, 255, 255, 0.11), 0 8px 32px rgba(0, 0, 0, 0.75)",
    textPrimary: "#F8FAFC",
    textSecondary: "#CBD5E1",
    textMuted: "#7E8796",
    accent: "#F8FAFC",
    accentTextOn: "#050507",
    accentSoftBg: "rgba(248, 250, 252, 0.14)",
    accentGlow: "0 0 14px rgba(255, 255, 255, 0.45)",
    upgradeText: "#E2E8F0",
    upgradeBorder: "rgba(255, 255, 255, 0.3)",
    upgradeBg: "rgba(255, 255, 255, 0.08)",
    userMessageBg: "#14141A",
  },
  {
    id: "neon-green",
    name: "Neon Green",
    swatch: "#00FF88",
    mainBg: "#040B07",
    sidebarBg: "#020704",
    composerBg: "#08140D",
    surfaceBg: "#0B1B12",
    surfaceHoverBg: "#10281B",
    activeNavBg: "#102C1C",
    pillBg: "#07130C",
    pillHoverBg: "#0E2417",
    border: "rgba(0, 255, 136, 0.18)",
    composerBorder: "rgba(0, 255, 136, 0.36)",
    composerGlow:
      "0 0 28px rgba(0, 255, 136, 0.16), 0 8px 30px rgba(0, 0, 0, 0.65)",
    textPrimary: "#E8FFF3",
    textSecondary: "#A7F3D0",
    textMuted: "#5EB88A",
    accent: "#00FF88",
    accentTextOn: "#031209",
    accentSoftBg: "rgba(0, 255, 136, 0.14)",
    accentGlow: "0 0 14px rgba(0, 255, 136, 0.55)",
    upgradeText: "#34FF9E",
    upgradeBorder: "rgba(0, 255, 136, 0.4)",
    upgradeBg: "rgba(0, 255, 136, 0.1)",
    userMessageBg: "#0D2016",
  },
  {
    id: "neon-red",
    name: "Neon Red",
    swatch: "#FF2A55",
    mainBg: "#0B0406",
    sidebarBg: "#070203",
    composerBg: "#15090D",
    surfaceBg: "#1C0C12",
    surfaceHoverBg: "#281119",
    activeNavBg: "#2C121B",
    pillBg: "#13080B",
    pillHoverBg: "#240E15",
    border: "rgba(255, 42, 85, 0.2)",
    composerBorder: "rgba(255, 42, 85, 0.38)",
    composerGlow:
      "0 0 28px rgba(255, 42, 85, 0.18), 0 8px 30px rgba(0, 0, 0, 0.65)",
    textPrimary: "#FFF0F3",
    textSecondary: "#FECDD3",
    textMuted: "#C46B7E",
    accent: "#FF2A55",
    accentTextOn: "#FFFFFF",
    accentSoftBg: "rgba(255, 42, 85, 0.16)",
    accentGlow: "0 0 14px rgba(255, 42, 85, 0.6)",
    upgradeText: "#FF5C7C",
    upgradeBorder: "rgba(255, 42, 85, 0.42)",
    upgradeBg: "rgba(255, 42, 85, 0.1)",
    userMessageBg: "#220D14",
  },
  {
    id: "neon-blue",
    name: "Neon Blue",
    swatch: "#00D4FF",
    mainBg: "#040812",
    sidebarBg: "#02050C",
    composerBg: "#091224",
    surfaceBg: "#0D1830",
    surfaceHoverBg: "#122242",
    activeNavBg: "#13264A",
    pillBg: "#081020",
    pillHoverBg: "#101E3A",
    border: "rgba(0, 212, 255, 0.2)",
    composerBorder: "rgba(0, 212, 255, 0.38)",
    composerGlow:
      "0 0 28px rgba(0, 212, 255, 0.18), 0 8px 30px rgba(0, 0, 0, 0.65)",
    textPrimary: "#ECF8FF",
    textSecondary: "#BAE6FD",
    textMuted: "#60A5CC",
    accent: "#00D4FF",
    accentTextOn: "#03101F",
    accentSoftBg: "rgba(0, 212, 255, 0.15)",
    accentGlow: "0 0 14px rgba(0, 212, 255, 0.58)",
    upgradeText: "#38BDF8",
    upgradeBorder: "rgba(0, 212, 255, 0.42)",
    upgradeBg: "rgba(0, 212, 255, 0.1)",
    userMessageBg: "#0F1D38",
  },
  {
    id: "neon-light-white",
    name: "Neon Light White",
    swatch: "#FFFFFF",
    isLight: true,
    mainBg: "#F8FAFC",
    sidebarBg: "#FFFFFF",
    composerBg: "#FFFFFF",
    surfaceBg: "#F1F5F9",
    surfaceHoverBg: "#E2E8F0",
    activeNavBg: "#EEF2FF",
    pillBg: "#FFFFFF",
    pillHoverBg: "#F1F5F9",
    border: "rgba(15, 23, 42, 0.1)",
    composerBorder: "rgba(14, 165, 233, 0.42)",
    composerGlow:
      "0 0 28px rgba(56, 189, 248, 0.22), 0 10px 30px rgba(15, 23, 42, 0.08)",
    textPrimary: "#0F172A",
    textSecondary: "#334155",
    textMuted: "#64748B",
    accent: "#0EA5E9",
    accentTextOn: "#FFFFFF",
    accentSoftBg: "rgba(14, 165, 233, 0.12)",
    accentGlow: "0 0 14px rgba(14, 165, 233, 0.45)",
    upgradeText: "#0284C7",
    upgradeBorder: "rgba(14, 165, 233, 0.45)",
    upgradeBg: "rgba(14, 165, 233, 0.08)",
    userMessageBg: "#E2E8F0",
  },
];

export type ChatMessage = {
  id: string;
  role: "user" | "assistant";
  content: string;
  timestamp: string;
  skill?: string | null;
  artifactTitle?: string;
  artifactCode?: string;
};

export type ChatThread = {
  id: string;
  title: string;
  rtl?: boolean;
  pinned?: boolean;
  ephemeral?: boolean;
  messages: ChatMessage[];
};

export type ThemeStudioState = {
  customAccent: string | null;
  glowPct: number;
  headlineFont: "serif" | "sans";
};

export const DEFAULT_THEME_STUDIO: ThemeStudioState = {
  customAccent: null,
  glowPct: 24,
  headlineFont: "serif",
};

export const STUDIO_SWATCHES = [
  { name: "Wine", hex: "#ff5470" },
  { name: "Ember", hex: "#ff8a3d" },
  { name: "Violet", hex: "#9b6bff" },
  { name: "Emerald", hex: "#2fd39b" },
  { name: "Ice", hex: "#5cc4ff" },
] as const;

export function resolveThemeWithStudio(
  base: ThemeSpec,
  studio: ThemeStudioState,
): ThemeSpec {
  const accent = studio.customAccent ?? base.accent;
  const g = Math.max(0, Math.min(45, studio.glowPct));
  const glowAlpha = (g / 100).toFixed(2);
  const softAlpha = Math.max(0.08, g / 160).toFixed(2);
  const borderAlpha = Math.max(0.18, g / 95).toFixed(2);

  if (!studio.customAccent && g === DEFAULT_THEME_STUDIO.glowPct) {
    return base;
  }

  const hexToRgb = (hex: string) => {
    const clean = hex.replace("#", "");
    const full =
      clean.length === 3
        ? clean
            .split("")
            .map((c) => c + c)
            .join("")
        : clean;
    const num = parseInt(full, 16);
    if (Number.isNaN(num)) return "217, 119, 87";
    return `${(num >> 16) & 255}, ${(num >> 8) & 255}, ${num & 255}`;
  };

  const rgb = hexToRgb(accent);
  const lum = (() => {
    const [r, gr, b] = rgb.split(",").map((v) => Number(v.trim()));
    return (0.299 * r + 0.587 * gr + 0.114 * b) / 255;
  })();

  return {
    ...base,
    swatch: accent,
    accent,
    accentTextOn: lum > 0.68 ? "#0B0F17" : "#FFFFFF",
    accentSoftBg: `rgba(${rgb}, ${softAlpha})`,
    accentGlow: g === 0 ? "none" : `0 0 18px rgba(${rgb}, ${glowAlpha})`,
    composerBorder: `rgba(${rgb}, ${borderAlpha})`,
    composerGlow:
      g === 0
        ? "0 6px 24px rgba(0,0,0,0.28)"
        : `0 0 42px rgba(${rgb}, ${glowAlpha}), 0 8px 30px rgba(0,0,0,0.45)`,
  };
}

export type UserProfileState = {
  fullName: string;
  callName: string;
  email: string;
  workType: string;
  orgId: string;
  avatarColor: string;
  twoFactorEnabled: boolean;
  language: string;
  customInstructions: string;
  responseStyle: "Concise" | "Balanced" | "Explanatory" | "Formal";
  artifactsEnabled: boolean;
  codeExecutionEnabled: boolean;
  webSearchEnabled: boolean;
  extendedThinkingDefault: boolean;
  notifyCompletion: boolean;
  notifyDigest: boolean;
  improveModelsOptIn: boolean;
  wellbeingBreakReminder: boolean;
};

export const DEFAULT_USER_PROFILE: UserProfileState = {
  fullName: "J",
  callName: "J",
  email: "kiamadmax2030@gmail.com",
  workType: "Select",
  orgId: "130c9b0c-6bbc-4e30-bb34-ba9a37bcbddc",
  avatarColor: "#6366F1",
  twoFactorEnabled: false,
  language: "English (US)",
  customInstructions:
    "Respond directly with clean TypeScript examples, concise architecture notes, and support Persian RTL naturally.",
  responseStyle: "Balanced",
  artifactsEnabled: true,
  codeExecutionEnabled: true,
  webSearchEnabled: true,
  extendedThinkingDefault: false,
  notifyCompletion: true,
  notifyDigest: false,
  improveModelsOptIn: false,
  wellbeingBreakReminder: true,
};

export const WORK_OPTIONS = [
  "Select",
  "Software Engineering",
  "Product & Design",
  "AI & Data Research",
  "Strategy & Operations",
  "Writing & Content",
  "Education",
  "Other",
] as const;

export const LANGUAGE_OPTIONS = [
  "English (US)",
  "English (UK)",
  "فارسی (Persian)",
  "Deutsch",
  "Français",
  "Español",
  "日本語",
] as const;

export const INITIAL_THREADS: ChatThread[] = [
  {
    id: "t1",
    title: "GitHub repository search for open...",
    messages: [
      {
        id: "m1",
        role: "user",
        content:
          "GitHub repository search for open-source agentic workspace shells",
        timestamp: "Today",
      },
      {
        id: "m2",
        role: "assistant",
        content:
          "Here is a structured overview of modern open-source workspace patterns: collapsible left navigation, command-driven composer with `/` skills, and stateful artifact panes.",
        timestamp: "Today",
        artifactTitle: "workspace-shell-spec.tsx",
        artifactCode: `export interface WorkspaceShell {\n  sidebar: "collapsible" | "drawer";\n  composerMode: "Chat" | "Cowork";\n  themes: string[];\n  adaptiveMobile: boolean;\n}`,
      },
    ],
  },
  {
    id: "t2",
    title: "ویژگی‌های یک پرامپت عالی برای ...",
    rtl: true,
    messages: [
      {
        id: "m3",
        role: "user",
        content: "ویژگی‌های یک پرامپت عالی برای طراحی رابط کاربری چیست؟",
        timestamp: "Yesterday",
      },
      {
        id: "m4",
        role: "assistant",
        content:
          "یک پرامپت دقیق باید شامل نقش، کانتکست فنی، ساختار خروجی مورد انتظار و محدودیت‌های طراحی (رنگ، تایپوگرافی و ریسپانسیو بودن) باشد.",
        timestamp: "Yesterday",
      },
    ],
  },
  {
    id: "t3",
    title: "افزودن بخش فروشگاه سه‌بعدی ...",
    rtl: true,
    messages: [
      {
        id: "m5",
        role: "user",
        content: "افزودن بخش فروشگاه سه‌بعدی با WebGL به صفحه محصولات",
        timestamp: "2d ago",
      },
    ],
  },
  {
    id: "t4",
    title: "معرفی رقبای اوپن سورس gent",
    rtl: true,
    messages: [
      {
        id: "m6",
        role: "user",
        content: "معرفی رقبای اوپن سورس agent frameworks و مقایسه معماری آن‌ها",
        timestamp: "3d ago",
      },
    ],
  },
  {
    id: "t5",
    title: "Execute EXTRACT_DNA.md end-to...",
    messages: [
      {
        id: "m7",
        role: "user",
        content: "Execute EXTRACT_DNA.md end-to-end verification checklist",
        timestamp: "4d ago",
      },
    ],
  },
  {
    id: "t6",
    title: "ابزارهای تست بار با کاربران مجاز...",
    rtl: true,
    messages: [
      {
        id: "m8",
        role: "user",
        content: "ابزارهای تست بار با کاربران مجازی همزمان مثل k6 و Locust",
        timestamp: "5d ago",
      },
    ],
  },
  {
    id: "t7",
    title: "Imperium: Grand strategy game de...",
    messages: [
      {
        id: "m9",
        role: "user",
        content: "Imperium: Grand strategy game design loop & economy balancing",
        timestamp: "1w ago",
      },
    ],
  },
  {
    id: "t8",
    title: "AI ecosystem genome: code archit...",
    messages: [
      {
        id: "m10",
        role: "user",
        content: "AI ecosystem genome: code architecture & routing matrix",
        timestamp: "1w ago",
      },
    ],
  },
];

export const SAMPLE_PROJECTS = [
  {
    id: "p1",
    name: "OneRing OS Architecture",
    description:
      "Core monorepo architecture, agentic runtime, and multi-surface UI shell.",
    knowledgePct: 68,
    files: 14,
    updated: "Updated 2h ago",
  },
  {
    id: "p2",
    name: "Neon Theme System",
    description:
      "Design tokens for OneRing Dark, Neon Black, Green, Red, Blue, and Light White.",
    knowledgePct: 42,
    files: 6,
    updated: "Updated yesterday",
  },
  {
    id: "p3",
    name: "Persian Prompt Engineering",
    description:
      "RTL prompt patterns, bilingual typography, and structured evaluation rubrics.",
    knowledgePct: 31,
    files: 9,
    updated: "Updated 3d ago",
  },
  {
    id: "p4",
    name: "WebGL 3D Storefront",
    description:
      "Interactive product showcase shaders and responsive mobile mini-app views.",
    knowledgePct: 54,
    files: 11,
    updated: "Updated 5d ago",
  },
];

export type ArtifactItem = {
  id: string;
  title: string;
  rtl?: boolean;
  dateLabel: string;
  viewsLabel?: string;
  isPublic?: boolean;
  previewKind: "light-canvas" | "dark-grid" | "code";
  type: string;
  code: string;
};

export const SAMPLE_ARTIFACTS: ArtifactItem[] = [
  {
    id: "a-battle",
    title: "نبرد بزرگ — نسخه ۱",
    rtl: true,
    dateLabel: "Nov 22",
    previewKind: "light-canvas",
    type: "Interactive Design",
    code: `// نبرد بزرگ — نسخه ۱\nexport const sceneConfig = {\n  title: "نبرد بزرگ — نسخه ۱",\n  canvas: "16:9",\n  rtl: true,\n  layers: ["terrain", "units", "hud"],\n};`,
  },
  {
    id: "a-saltline",
    title: "Saltline",
    dateLabel: "Nov 16",
    viewsLabel: "737.3K",
    isPublic: true,
    previewKind: "dark-grid",
    type: "React Grid App",
    code: `export function SaltlineGrid() {\n  return Array.from({ length: 9 }, (_, i) => ({\n    tileId: i + 1,\n    status: "active",\n  }));\n}`,
  },
  {
    id: "a1",
    title: "OneRing Adaptive Shell Matrix",
    dateLabel: "Today",
    previewKind: "code",
    type: "React / TypeScript",
    code: `export function useAdaptiveSurface() {\n  const isMobile = typeof window !== "undefined" && window.innerWidth < 768;\n  return isMobile ? "mini-app" : "desktop-web";\n}`,
  },
  {
    id: "a2",
    title: "Neon Theme Token Palette",
    dateLabel: "Yesterday",
    previewKind: "code",
    type: "JSON / Design Tokens",
    code: `{\n  "themes": [\n    "OneRing Dark",\n    "Neon Black",\n    "Neon Green",\n    "Neon Red",\n    "Neon Blue",\n    "Neon Light White"\n  ]\n}`,
  },
];

export type PluginItem = {
  id: string;
  name: string;
  author: string;
  kind: "Connector" | "Skill";
  category: string;
  description: string;
  enabled: boolean;
  verified?: boolean;
  brandColor: string;
};

export const INITIAL_PLUGINS: PluginItem[] = [
  {
    id: "google-drive",
    name: "Google Drive",
    author: "By Google",
    kind: "Connector",
    category: "Files",
    description: "Search, read, and upload files instantly",
    enabled: false,
    verified: true,
    brandColor: "#0F9D58",
  },
  {
    id: "gmail",
    name: "Gmail",
    author: "By Google",
    kind: "Connector",
    category: "Mail",
    description: "Draft replies, summarize threads, & search your inbox",
    enabled: false,
    verified: true,
    brandColor: "#EA4335",
  },
  {
    id: "google-calendar",
    name: "Google Calendar",
    author: "By Google",
    kind: "Connector",
    category: "Schedule",
    description: "Manage your schedule and coordinate meetings...",
    enabled: false,
    verified: true,
    brandColor: "#4285F4",
  },
  {
    id: "microsoft-365",
    name: "Microsoft 365",
    author: "By OneRing",
    kind: "Connector",
    category: "Suite",
    description: "Connect your Outlook mail, calendar, and files to OneRing",
    enabled: false,
    verified: true,
    brandColor: "#F25022",
  },
  {
    id: "google-sheets",
    name: "Google Sheets",
    author: "By Google",
    kind: "Connector",
    category: "Data",
    description: "Read, analyze, and update your spreadsheets",
    enabled: false,
    verified: true,
    brandColor: "#34A853",
  },
  {
    id: "canva",
    name: "Canva",
    author: "By Canva",
    kind: "Connector",
    category: "Design",
    description: "Search, create, autofill, and export Canva designs",
    enabled: false,
    verified: true,
    brandColor: "#00C4CC",
  },
  {
    id: "slack",
    name: "Slack",
    author: "By Slack",
    kind: "Connector",
    category: "Team",
    description: "Send messages, create canvases, and fetch Slack data",
    enabled: true,
    verified: true,
    brandColor: "#E01E5A",
  },
  {
    id: "notion",
    name: "Notion",
    author: "By Notion",
    kind: "Connector",
    category: "Knowledge",
    description: "Connect your Notion workspace to search, update, and...",
    enabled: false,
    verified: true,
    brandColor: "#FFFFFF",
  },
];

export const MODELS = [
  {
    id: "sonnet-5.5-extra",
    label: "Sonnet 5.5",
    badge: "Extra",
    description: "Our smartest everyday model for reasoning and code",
  },
  {
    id: "opus-4.6",
    label: "Opus 4.6",
    badge: "Max",
    description: "Deepest analysis for complex architecture & research",
  },
  {
    id: "haiku-4.5",
    label: "Haiku 4.5",
    badge: "Fast",
    description: "Instant lightweight responses for quick drafts",
  },
] as const;

export const SLASH_SKILLS = [
  { cmd: "/write", name: "Write", desc: "Draft or polish text" },
  { cmd: "/research", name: "Research", desc: "Dig into a topic" },
  { cmd: "/code-review", name: "Code review", desc: "Audit code for bugs, types, and edge cases" },
  { cmd: "/translate", name: "Translate", desc: "Translate naturally between English & Persian" },
  { cmd: "/summarize", name: "Summarize", desc: "Distill long notes into crisp bullet points" },
  { cmd: "/brainstorm", name: "Brainstorm", desc: "Explore angles and structure an idea" },
  { cmd: "/artifact", name: "Artifact", desc: "Generate an interactive UI or diagram preview" },
];

export const QUICK_CHIPS = [
  {
    id: "write",
    label: "Write",
    skill: "Write",
    icon: PenLine,
    prompt: "Help me write a crisp product announcement for ",
  },
  {
    id: "learn",
    label: "Learn",
    skill: "Research",
    icon: GraduationCap,
    prompt: "Explain the core mental models behind ",
  },
  {
    id: "code",
    label: "Code",
    skill: "Code review",
    icon: Code2,
    prompt: "Write clean TypeScript code to ",
  },
  {
    id: "life",
    label: "Life stuff",
    skill: "Brainstorm",
    icon: Utensils,
    prompt: "Help me plan a balanced weekly routine for ",
  },
  {
    id: "choice",
    label: "OneRing's choice",
    skill: null,
    icon: Sparkles,
    prompt: "Surprise me with a thought-provoking question about systems design.",
  },
] as const;

export const THEME_STORAGE_KEY = "claude.shell.theme";
export const THEME_STUDIO_STORAGE_KEY = "onering.shell.studio";
export const CHATS_STORAGE_KEY = "onering.shell.chats";
export const PROFILE_STORAGE_KEY = "onering.shell.profile";
