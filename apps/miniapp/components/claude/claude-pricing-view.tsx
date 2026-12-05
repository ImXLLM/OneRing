"use client";

import { useState } from "react";
import { ArrowLeft, Check } from "lucide-react";
import type { ThemeSpec } from "./claude-themes";

function PlanEmblem({ tier, color }: { tier: "free" | "pro" | "max"; color: string }) {
  if (tier === "free") {
    return (
      <svg viewBox="0 0 40 40" fill="none" stroke={color} strokeWidth="1.6" className="size-10">
        <circle cx="20" cy="14" r="4" />
        <path d="M12 28c0-4.4 3.6-8 8-8s8 3.6 8 8" strokeLinecap="round" />
        <circle cx="10" cy="18" r="2.2" />
        <circle cx="30" cy="18" r="2.2" />
      </svg>
    );
  }
  if (tier === "pro") {
    return (
      <svg viewBox="0 0 40 40" fill="none" stroke={color} strokeWidth="1.6" className="size-10">
        <rect x="8" y="8" width="24" height="24" rx="6" />
        <path d="M14 20h12M20 14v12" strokeLinecap="round" />
        <circle cx="20" cy="20" r="3" fill={color} />
      </svg>
    );
  }
  return (
    <svg viewBox="0 0 40 40" fill="none" stroke={color} strokeWidth="1.6" className="size-10">
      <polygon points="20,5 34,13 34,27 20,35 6,27 6,13" />
      <polygon points="20,12 27,16 27,24 20,28 13,24 13,16" />
      <circle cx="20" cy="20" r="2.5" fill={color} />
    </svg>
  );
}

export function ClaudePricingView({
  open,
  onClose,
  theme,
  onSelectPlan,
}: {
  open: boolean;
  onClose: () => void;
  theme: ThemeSpec;
  onSelectPlan: (planName: string) => void;
}) {
  const [billing, setBilling] = useState<"monthly" | "yearly">("monthly");

  if (!open) return null;

  const proPrice = billing === "yearly" ? "€18.00" : "€21.78";
  const maxPrice = billing === "yearly" ? "From €90.00" : "From €108.90";

  return (
    <div
      className="fixed inset-0 z-50 overflow-y-auto flex flex-col"
      style={{
        backgroundColor: theme.sidebarBg,
        color: theme.textPrimary,
      }}
    >
      {/* Top Back Bar */}
      <div className="h-14 px-5 flex items-center justify-between shrink-0">
        <button
          type="button"
          onClick={onClose}
          className="size-9 rounded-lg flex items-center justify-center cursor-pointer hover:opacity-80"
          style={{ color: theme.textSecondary }}
          aria-label="Back"
        >
          <ArrowLeft className="size-5" />
        </button>
      </div>

      {/* Main Content */}
      <div className="flex-1 px-4 sm:px-8 pb-14 pt-2 max-w-[1160px] w-full mx-auto">
        <h1
          className="text-center text-[30px] sm:text-[36px] font-normal tracking-[-0.02em] mb-8"
          style={{
            color: theme.textPrimary,
            fontFamily: "var(--font-claude-serif), Georgia, serif",
          }}
        >
          Plans that grow with you
        </h1>

        <div className="grid gap-5 lg:grid-cols-3 items-stretch">
          {/* FREE CARD */}
          <div
            className="rounded-2xl p-6 sm:p-7 flex flex-col"
            style={{
              backgroundColor: theme.surfaceBg,
              border: `1px solid ${theme.border}`,
            }}
          >
            <div className="mb-5">
              <PlanEmblem tier="free" color={theme.textSecondary} />
            </div>
            <h2 className="text-[24px] font-medium" style={{ color: theme.textPrimary }}>
              Free
            </h2>
            <p className="text-[13.5px] mt-1" style={{ color: theme.textMuted }}>
              Meet OneRing
            </p>

            <div className="mt-7 mb-5">
              <span className="text-[34px] font-semibold tracking-tight">€0</span>
            </div>

            <button
              type="button"
              onClick={() => onSelectPlan("Free")}
              className="w-full h-11 rounded-xl text-[14px] font-medium cursor-pointer transition-opacity hover:opacity-90"
              style={{
                backgroundColor: theme.activeNavBg,
                color: theme.textPrimary,
              }}
            >
              Use OneRing for free
            </button>

            <div className="mt-7 pt-5 space-y-3 text-[13.5px]" style={{ borderTop: `1px solid ${theme.border}` }}>
              {[
                "Chat on web, iOS, Android, and desktop",
                "Generate code and visualize data",
                "Connect Slack and Google Workspace",
                "Extended thinking for complex work",
                "Built-in web search",
                "OneRing Design, Slides, and Docs",
              ].map((feat) => (
                <div key={feat} className="flex items-start gap-2.5">
                  <Check className="size-4 mt-0.5 shrink-0" style={{ color: theme.textSecondary }} />
                  <span style={{ color: theme.textSecondary }}>{feat}</span>
                </div>
              ))}
            </div>
          </div>

          {/* PRO CARD */}
          <div
            className="rounded-2xl p-6 sm:p-7 flex flex-col"
            style={{
              backgroundColor: theme.surfaceBg,
              border: `1px solid ${theme.composerBorder}`,
              boxShadow: theme.composerGlow,
            }}
          >
            <div className="flex items-start justify-between gap-2 mb-5">
              <PlanEmblem tier="pro" color={theme.accent} />
              <div
                className="inline-flex items-center rounded-lg p-0.5 text-[12px]"
                style={{
                  backgroundColor: theme.sidebarBg,
                  border: `1px solid ${theme.border}`,
                }}
              >
                <button
                  type="button"
                  onClick={() => setBilling("monthly")}
                  className="px-2.5 py-1 rounded-[6px] cursor-pointer font-medium"
                  style={
                    billing === "monthly"
                      ? { backgroundColor: theme.activeNavBg, color: theme.textPrimary }
                      : { color: theme.textMuted }
                  }
                >
                  Monthly
                </button>
                <button
                  type="button"
                  onClick={() => setBilling("yearly")}
                  className="px-2.5 py-1 rounded-[6px] cursor-pointer flex items-center gap-1 font-medium"
                  style={
                    billing === "yearly"
                      ? { backgroundColor: theme.activeNavBg, color: theme.textPrimary }
                      : { color: theme.textMuted }
                  }
                >
                  <span>Yearly</span>
                  <span style={{ color: theme.upgradeText }}>· Save 17%</span>
                </button>
              </div>
            </div>

            <h2 className="text-[24px] font-medium" style={{ color: theme.textPrimary }}>
              Pro
            </h2>
            <p className="text-[13.5px] mt-1" style={{ color: theme.textMuted }}>
              Research, code, and organize
            </p>

            <div className="mt-7 mb-5 flex items-baseline gap-2.5">
              <span className="text-[34px] font-semibold tracking-tight">{proPrice}</span>
              <span className="text-[11.5px] leading-tight" style={{ color: theme.textMuted }}>
                EUR / month
                <br />
                billed {billing} (includes VAT)
              </span>
            </div>

            <button
              type="button"
              onClick={() => onSelectPlan(`Pro (${billing})`)}
              className="w-full h-11 rounded-xl text-[14px] font-semibold cursor-pointer transition-opacity hover:opacity-90"
              style={{
                backgroundColor: theme.isLight ? theme.accent : "#ECEAE4",
                color: theme.isLight ? theme.accentTextOn : "#18181B",
              }}
            >
              Get Pro plan
            </button>
            <p className="text-center text-[11.5px] mt-2" style={{ color: theme.textMuted }}>
              No commitment · Cancel anytime
            </p>

            <div className="mt-5 pt-5 space-y-3 text-[13.5px]" style={{ borderTop: `1px solid ${theme.border}` }}>
              <p className="font-medium" style={{ color: theme.textSecondary }}>
                Everything in Free and:
              </p>
              {[
                "OneRing Code directly in your codebase",
                "Power through tasks with OneRing",
                "OneRing Data",
                "Higher usage limits",
                "Access to more OneRing models",
              ].map((feat) => (
                <div key={feat} className="flex items-start gap-2.5">
                  <Check className="size-4 mt-0.5 shrink-0" style={{ color: theme.accent }} />
                  <span style={{ color: theme.textSecondary }}>{feat}</span>
                </div>
              ))}
            </div>
          </div>

          {/* MAX AND ULTRA CARD */}
          <div
            className="rounded-2xl p-6 sm:p-7 flex flex-col"
            style={{
              backgroundColor: theme.surfaceBg,
              border: `1px solid ${theme.border}`,
            }}
          >
            <div className="mb-5">
              <PlanEmblem tier="max" color={theme.textPrimary} />
            </div>
            <h2 className="text-[24px] font-medium" style={{ color: theme.textPrimary }}>
              Max and Ultra
            </h2>
            <p className="text-[13.5px] mt-1" style={{ color: theme.textMuted }}>
              Higher limits, priority access
            </p>

            <div className="mt-7 mb-5">
              <span className="text-[30px] sm:text-[34px] font-semibold tracking-tight block leading-none">
                {maxPrice}
              </span>
              <span className="text-[11.5px] mt-1.5 block leading-tight" style={{ color: theme.textMuted }}>
                EUR / month · billed {billing} (includes VAT)
              </span>
            </div>

            <button
              type="button"
              onClick={() => onSelectPlan(`Max (${billing})`)}
              className="w-full h-11 rounded-xl text-[14px] font-semibold cursor-pointer transition-opacity hover:opacity-90"
              style={{
                backgroundColor: theme.isLight ? theme.accent : "#ECEAE4",
                color: theme.isLight ? theme.accentTextOn : "#18181B",
              }}
            >
              Get Max or Ultra plan
            </button>
            <p className="text-center text-[11.5px] mt-2" style={{ color: theme.textMuted }}>
              No commitment · Cancel anytime
            </p>

            <div className="mt-5 pt-5 space-y-3 text-[13.5px]" style={{ borderTop: `1px solid ${theme.border}` }}>
              <p className="font-medium" style={{ color: theme.textSecondary }}>
                Everything in Pro, plus:
              </p>
              {[
                "Up to 10x Pro usage every week*",
                "Recommended for OneRing Code and long-running tasks",
                "Early access to advanced OneRing features",
                "Priority access at high traffic times",
              ].map((feat) => (
                <div key={feat} className="flex items-start gap-2.5">
                  <Check className="size-4 mt-0.5 shrink-0" style={{ color: theme.textSecondary }} />
                  <span style={{ color: theme.textSecondary }}>{feat}</span>
                </div>
              ))}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
