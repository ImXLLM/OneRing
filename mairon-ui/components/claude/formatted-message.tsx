"use client";

import type { ThemeSpec } from "./claude-themes";

function renderInline(text: string, theme: ThemeSpec) {
  const parts = text.split(/(`[^`\n]+`|\*\*[^*\n]+\*\*)/g);
  return parts.map((part, idx) => {
    if (part.startsWith("`") && part.endsWith("`") && part.length >= 2) {
      return (
        <code
          key={idx}
          dir="ltr"
          className="font-mono text-[13px] px-1.5 py-0.5 rounded-md mx-0.5"
          style={{
            backgroundColor: theme.surfaceBg,
            border: `1px solid ${theme.border}`,
            color: theme.textPrimary,
          }}
        >
          {part.slice(1, -1)}
        </code>
      );
    }
    if (part.startsWith("**") && part.endsWith("**") && part.length >= 4) {
      return (
        <strong key={idx} className="font-semibold" style={{ color: theme.textPrimary }}>
          {part.slice(2, -2)}
        </strong>
      );
    }
    return <span key={idx}>{part}</span>;
  });
}

export function FormattedMessage({
  content,
  theme,
  isLive = false,
}: {
  content: string;
  theme: ThemeSpec;
  isLive?: boolean;
}) {
  const segments = content.split(/(```[\w-]*\n?[\s\S]*?```)/g);

  return (
    <div className="space-y-2.5 leading-7 break-words">
      {segments.map((seg, i) => {
        if (seg.startsWith("```") && seg.endsWith("```")) {
          const inner = seg.slice(3, -3);
          const firstNewline = inner.indexOf("\n");
          const lang = firstNewline >= 0 ? inner.slice(0, firstNewline).trim() : "";
          const code = firstNewline >= 0 ? inner.slice(firstNewline + 1) : inner;
          return (
            <pre
              key={i}
              dir="ltr"
              className="rounded-xl p-3.5 text-[12.5px] leading-6 font-mono overflow-x-auto text-left"
              style={{
                backgroundColor: theme.sidebarBg,
                border: `1px solid ${theme.composerBorder}`,
                color: theme.textSecondary,
              }}
            >
              {lang && (
                <div
                  className="text-[10.5px] uppercase tracking-wider mb-1.5 select-none"
                  style={{ color: theme.textMuted }}
                >
                  {lang}
                </div>
              )}
              <code>{code}</code>
            </pre>
          );
        }
        return (
          <div key={i} className="whitespace-pre-wrap">
            {renderInline(seg, theme)}
            {isLive && i === segments.length - 1 && (
              <span
                className="inline-block ml-0.5 animate-pulse font-mono"
                style={{ color: theme.accent }}
              >
                ▍
              </span>
            )}
          </div>
        );
      })}
      {!content && isLive && (
        <span className="inline-block animate-pulse font-mono" style={{ color: theme.accent }}>
          ▍
        </span>
      )}
    </div>
  );
}
