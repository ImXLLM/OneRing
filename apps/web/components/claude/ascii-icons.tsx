"use client";

import type { CSSProperties } from "react";

export type AsciiIconName =
  | "panel"
  | "new"
  | "search"
  | "projects"
  | "artifacts"
  | "code"
  | "plugins"
  | "settings"
  | "language"
  | "help"
  | "upgrade"
  | "apps"
  | "logout"
  | "theme"
  | "incognito"
  | "smartphone"
  | "desktop"
  | "filter"
  | "chevron-down"
  | "chevron-right"
  | "close"
  | "check"
  | "copy"
  | "pin"
  | "trash"
  | "mic"
  | "voice"
  | "send"
  | "sparkles"
  | "thumbs-up"
  | "thumbs-down"
  | "regenerate"
  | "write"
  | "learn"
  | "life"
  | "choice"
  | "chat"
  | "history"
  | "menu"
  | "compose"
  | "sort"
  | "grid"
  | "list"
  | "eye"
  | "globe"
  | "dots"
  | "enter"
  | "arrow-left"
  | "arrow-right"
  | "terminal"
  | "account"
  | "notifications"
  | "privacy"
  | "wellbeing"
  | "capabilities"
  | "keyboard"
  | "verified"
  | "docs"
  | "slides"
  | "design";

const GLYPH_MAP: Record<AsciiIconName, string> = {
  panel: "[|]",
  new: "[+]",
  search: "(/)",
  projects: "[#]",
  artifacts: "<◇>",
  code: "</>",
  plugins: ">=:",
  settings: "[*]",
  language: "[文]",
  help: "[?]",
  upgrade: "[^]",
  apps: "[⊞]",
  logout: "[→]",
  theme: "(◈)",
  incognito: "o_o",
  smartphone: "[▄]",
  desktop: "[□]",
  filter: "::=",
  "chevron-down": "v",
  "chevron-right": ">",
  close: "[×]",
  check: "[✓]",
  copy: "[c]",
  pin: "⊤",
  trash: "[×]",
  mic: "(i)",
  voice: "||| ",
  send: "↑",
  sparkles: "<*>",
  "thumbs-up": "+1",
  "thumbs-down": "-1",
  regenerate: "[↻]",
  write: "[/]",
  learn: "[?]",
  life: "[~]",
  choice: "[*]",
  chat: "<*>",
  history: "[≡]",
  menu: "≡",
  compose: "[✎]",
  sort: "↑↓",
  grid: "⊞",
  list: "≡",
  eye: "(o)",
  globe: "(⊕)",
  dots: "···",
  enter: "↵",
  "arrow-left": "←",
  "arrow-right": "→",
  terminal: ">_",
  account: "[@]",
  notifications: "(!)",
  privacy: "[§]",
  wellbeing: "<3",
  capabilities: "[⚙]",
  keyboard: "[⌨]",
  verified: "✓",
  docs: "┌─┐\n│≡│\n└─┘",
  slides: "┌─┐\n│►│\n└─┘",
  design: "╔═╗\n║◈║\n╚═╝",
};

export function AsciiIcon({
  name,
  className = "",
  style,
  size = "sm",
}: {
  name: AsciiIconName;
  className?: string;
  style?: CSSProperties;
  size?: "xs" | "sm" | "md" | "lg";
}) {
  const glyph = GLYPH_MAP[name];
  const isMultiline = glyph.includes("\n");
  const sizeCls =
    size === "xs"
      ? "text-[10.5px]"
      : size === "md"
        ? "text-[13px]"
        : size === "lg"
          ? "text-[15px]"
          : "text-[11.5px]";

  if (isMultiline) {
    return (
      <pre
        aria-hidden="true"
        className={`font-mono leading-[1.08] font-semibold tracking-normal select-none shrink-0 ${sizeCls} ${className}`}
        style={style}
      >
        {glyph}
      </pre>
    );
  }

  return (
    <span
      aria-hidden="true"
      className={`inline-flex items-center justify-center font-mono font-semibold leading-none tracking-[-0.04em] select-none shrink-0 ${sizeCls} ${className}`}
      style={style}
    >
      {glyph.trim()}
    </span>
  );
}

export function AsciiConnectorTile({
  id,
  brandColor,
}: {
  id: string;
  brandColor: string;
}) {
  const artMap: Record<string, string> = {
    "google-drive": " /▲\\ \n/───\\",
    gmail: "┌▼─▼┐\n└───┘",
    "google-calendar": "┌───┐\n│3 1│",
    "microsoft-365": "▛▀ ▀▜\n▙▄ ▄▟",
    "google-sheets": "┼─┼─┼\n┴─┴─┴",
    canva: "╭───╮\n│(C)│",
    slack: "#═#═#\n#═#═#",
    notion: "┌───┐\n│ N │",
  };
  const art = artMap[id] ?? "┌───┐\n│ * │";

  return (
    <pre
      aria-hidden="true"
      className="size-10 rounded-xl flex items-center justify-center font-mono text-[9.5px] leading-[1.1] font-bold select-none shrink-0 text-center"
      style={{
        color: brandColor,
        backgroundColor: "rgba(255,255,255,0.04)",
        border: `1px solid ${brandColor}44`,
        textShadow: `0 0 8px ${brandColor}55`,
      }}
    >
      {art}
    </pre>
  );
}

export function AsciiProjectsBlueprint({ color }: { color: string }) {
  return (
    <pre
      aria-hidden="true"
      className="font-mono text-[13px] leading-[1.2] select-none text-center"
      style={{ color }}
    >
{`  ┌─────┬─────┐
  │ ┌─┐ │ ◈ ◈ │
  ├─┴─┼─┴─────┤
  │ [+] │ /|\\ │
  └─────┴─────┘`}
    </pre>
  );
}

export function AsciiPlanEmblem({
  tier,
  color,
}: {
  tier: "free" | "pro" | "max";
  color: string;
}) {
  const art =
    tier === "free"
      ? `    (◈)
   / | \\
  o  |  o
  ───┴───`
      : tier === "pro"
        ? `   ╔═(◈)═╗
  [■] | [■]
   o──┼──o
   ═══╧═══`
        : `  ◈══(★)══◈
 [■] /|\\ [■]
  o─┼─┼─┼─o
  ══╧═╧═╧══`;

  return (
    <pre
      aria-hidden="true"
      className="font-mono text-[11.5px] leading-[1.2] font-bold select-none"
      style={{ color }}
    >
      {art}
    </pre>
  );
}

export function AsciiDragonBanner({
  color,
  mutedColor,
}: {
  color: string;
  mutedColor: string;
}) {
  return (
    <div className="inline-flex items-center gap-2 font-mono text-[10.5px] tracking-wider uppercase select-none">
      <span style={{ color }}>┌─[</span>
      <span style={{ color: mutedColor }}>ONERING :: ASCII_EDITION</span>
      <span style={{ color }}>]─┐</span>
    </div>
  );
}
