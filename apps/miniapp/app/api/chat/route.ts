import { NextRequest } from "next/server";

export const runtime = "nodejs";
export const dynamic = "force-dynamic";

type IncomingMessage = {
  role: "user" | "assistant";
  content: string;
};

type IncomingFile = {
  name: string;
  type: string;
  size: number;
  textPreview?: string;
};

type ChatPayload = {
  history?: IncomingMessage[];
  model?: string;
  extraThinking?: boolean;
  skill?: string | null;
  mode?: "Chat" | "Cowork" | "Mini";
  files?: IncomingFile[];
};

type ProviderLane = {
  name: string;
  url: string;
  model: string;
  apiKey?: string;
  extraHeaders?: Record<string, string>;
};

const SKILL_PROMPTS: Record<string, string> = {
  code: "Skill /code active: Focus on clean, production-grade code with concise technical explanation and runnable examples.",
  summarize: "Skill /summarize active: Produce a crisp executive summary with clear bullet points and key takeaways.",
  ui: "Skill /ui active: Focus on UI/UX architecture, layout hierarchy, accessibility, and clean component code.",
  explain: "Skill /explain active: Explain the topic clearly step-by-step from fundamentals to practical examples.",
  fix: "Skill /fix active: Identify bugs, edge cases, and root causes first, then provide the exact corrected version.",
  plan: "Skill /plan active: Break the goal down into structured milestones, dependencies, and actionable next steps.",
  debug: "Skill /debug active: Analyze logs, symptoms, and failure modes systematically and propose concrete fixes.",
  translate: "Skill /translate active: Translate accurately while preserving technical terms, tone, and formatting.",
};

function buildSystemPrompt(payload: ChatPayload): string {
  const parts = [
    "You are OneRing AI, a fast, precise, helpful assistant inside the OneRing workspace.",
    "Match the user's language naturally (if they write in Persian/Farsi, respond in fluent Persian; if English, respond in English).",
    "Use clean Markdown formatting. Use fenced code blocks with language tags for code.",
  ];

  if (payload.mode === "Cowork") {
    parts.push("Mode: Cowork — collaborate proactively, propose structured steps, and offer concrete edits.");
  } else if (payload.mode === "Mini") {
    parts.push("Mode: Mini — keep responses crisp, scannable, and mobile-friendly unless detail is requested.");
  }

  if (payload.extraThinking) {
    parts.push("Extra Thinking enabled — verify edge cases carefully and give thorough, well-reasoned answers.");
  }

  if (payload.skill && SKILL_PROMPTS[payload.skill]) {
    parts.push(SKILL_PROMPTS[payload.skill]);
  } else if (payload.skill) {
    parts.push(`Skill /${payload.skill} is active — tailor your response accordingly.`);
  }

  return parts.join("\n");
}

function buildLanes(extraThinking: boolean): ProviderLane[] {
  const lanes: ProviderLane[] = [];

  // 1. Optional user-configured env override (if keys are provided later)
  const customUrl = process.env.KIAN_AI_BASE_URL || process.env.OPENAI_BASE_URL;
  const customKey =
    process.env.KIAN_AI_API_KEY ||
    process.env.OPENROUTER_API_KEY ||
    process.env.OPENAI_API_KEY;
  const customModel = process.env.KIAN_AI_MODEL || process.env.OPENAI_MODEL;

  if (customKey) {
    const resolvedUrl =
      customUrl ||
      (process.env.OPENROUTER_API_KEY
        ? "https://openrouter.ai/api/v1"
        : "https://api.openai.com/v1");
    lanes.push({
      name: "configured-env",
      url: `${resolvedUrl.replace(/\/+$/, "")}/chat/completions`,
      model:
        customModel ||
        (process.env.OPENROUTER_API_KEY
          ? "deepseek/deepseek-chat-v3-0324:free"
          : "gpt-4o-mini"),
      apiKey: customKey,
    });
  }

  // 2. Zero-card keyless free cascade (works out of the box with no API keys)
  const kiloUrl = "https://api.kilo.ai/api/gateway/v1/chat/completions";
  const ovhUrl = "https://oai.endpoints.kepler.ai.cloud.ovh.net/v1/chat/completions";

  if (extraThinking) {
    lanes.push(
      { name: "kilo-ultra-550b", url: kiloUrl, model: "nvidia/nemotron-3-ultra-550b-a55b:free" },
      { name: "kilo-super-vl", url: kiloUrl, model: "nvidia/nemotron-3.5-super-vl:free" },
      { name: "kilo-ernie-flash", url: kiloUrl, model: "baidu/ernie-5.5-flash-preview:free" },
      { name: "ovh-gpt-oss-120b", url: ovhUrl, model: "gpt-oss-120b" },
    );
  } else {
    lanes.push(
      { name: "kilo-ernie-flash", url: kiloUrl, model: "baidu/ernie-5.5-flash-preview:free" },
      { name: "kilo-super-vl", url: kiloUrl, model: "nvidia/nemotron-3.5-super-vl:free" },
      { name: "kilo-ultra-550b", url: kiloUrl, model: "nvidia/nemotron-3-ultra-550b-a55b:free" },
      { name: "ovh-qwen3-27b", url: ovhUrl, model: "Qwen3.8-27B" },
    );
  }

  return lanes;
}

function formatMessages(payload: ChatPayload) {
  const history = Array.isArray(payload.history) ? payload.history.slice(-20) : [];
  const cleaned = history
    .filter((m) => m && (m.role === "user" || m.role === "assistant") && typeof m.content === "string")
    .map((m) => ({
      role: m.role,
      content: m.content.slice(0, 12000),
    }));

  if (payload.files && payload.files.length > 0 && cleaned.length > 0) {
    const lastIdx = cleaned.length - 1;
    if (cleaned[lastIdx].role === "user") {
      const fileBlocks = payload.files.slice(0, 6).map((f) => {
        const sizeKb = Math.max(1, Math.round((f.size || 0) / 1024));
        if (f.textPreview) {
          return `\n\n[Attached file: ${f.name} (${sizeKb} KB)]\n\`\`\`\n${f.textPreview.slice(0, 8000)}\n\`\`\``;
        }
        return `\n\n[Attached file: ${f.name} (${f.type || "binary"}, ${sizeKb} KB)]`;
      });
      cleaned[lastIdx] = {
        ...cleaned[lastIdx],
        content: cleaned[lastIdx].content + fileBlocks.join(""),
      };
    }
  }

  return [
    { role: "system" as const, content: buildSystemPrompt(payload) },
    ...cleaned,
  ];
}

export async function GET() {
  return Response.json({
    ok: true,
    endpoint: "/api/chat",
    mode: "free-keyless-cascade",
    streaming: true,
  });
}

export async function POST(req: NextRequest) {
  let payload: ChatPayload;
  try {
    payload = (await req.json()) as ChatPayload;
  } catch {
    return Response.json({ error: "Invalid JSON body" }, { status: 400 });
  }

  const messages = formatMessages(payload);
  if (messages.length < 2) {
    return Response.json({ error: "At least one user message is required" }, { status: 400 });
  }

  const lanes = buildLanes(Boolean(payload.extraThinking));
  const encoder = new TextEncoder();

  const stream = new ReadableStream({
    async start(controller) {
      const sendEvent = (obj: Record<string, unknown>) => {
        controller.enqueue(encoder.encode(`data: ${JSON.stringify(obj)}\n\n`));
      };

      const errors: string[] = [];

      for (const lane of lanes) {
        if (req.signal.aborted) break;

        const timeoutCtrl = new AbortController();
        const timer = setTimeout(() => timeoutCtrl.abort(), 35_000);
        const onClientAbort = () => timeoutCtrl.abort();
        req.signal.addEventListener("abort", onClientAbort, { once: true });

        try {
          const headers: Record<string, string> = {
            "Content-Type": "application/json",
            ...(lane.extraHeaders ?? {}),
          };
          if (lane.apiKey) {
            headers.Authorization = `Bearer ${lane.apiKey}`;
          }

          const upstream = await fetch(lane.url, {
            method: "POST",
            headers,
            signal: timeoutCtrl.signal,
            body: JSON.stringify({
              model: lane.model,
              stream: true,
              max_tokens: payload.extraThinking ? 2048 : 1200,
              temperature: 0.7,
              messages,
            }),
          });

          if (!upstream.ok || !upstream.body) {
            const errTxt = await upstream.text().catch(() => "");
            errors.push(`${lane.name}:${upstream.status}:${errTxt.slice(0, 100)}`);
            continue;
          }

          const reader = upstream.body.getReader();
          const decoder = new TextDecoder();
          let buffer = "";
          let emittedAnyContent = false;
          let metaSent = false;

          while (true) {
            const { value, done } = await reader.read();
            if (done) break;
            buffer += decoder.decode(value, { stream: true });

            const lines = buffer.split("\n");
            buffer = lines.pop() ?? "";

            for (const rawLine of lines) {
              const line = rawLine.trim();
              if (!line || line.startsWith(":")) continue;
              if (line === "data: [DONE]") continue;
              if (!line.startsWith("data:")) continue;

              const jsonStr = line.slice(5).trim();
              if (!jsonStr || jsonStr === "[DONE]") continue;

              try {
                const parsed = JSON.parse(jsonStr) as {
                  choices?: Array<{
                    delta?: { content?: string | null };
                    message?: { content?: string | null };
                  }>;
                };
                const delta =
                  parsed.choices?.[0]?.delta?.content ??
                  parsed.choices?.[0]?.message?.content ??
                  "";
                if (delta) {
                  if (!metaSent) {
                    sendEvent({ meta: { lane: lane.name, model: lane.model } });
                    metaSent = true;
                  }
                  sendEvent({ delta });
                  emittedAnyContent = true;
                }
              } catch {
                // Ignore partial/malformed SSE frames
              }
            }
          }

          if (emittedAnyContent) {
            controller.enqueue(encoder.encode("data: [DONE]\n\n"));
            controller.close();
            return;
          }
          errors.push(`${lane.name}:empty_stream`);
        } catch (err) {
          if (req.signal.aborted) {
            controller.close();
            return;
          }
          const msg = err instanceof Error ? err.message : String(err);
          errors.push(`${lane.name}:${msg.slice(0, 100)}`);
        } finally {
          clearTimeout(timer);
          req.signal.removeEventListener("abort", onClientAbort);
        }
      }

      if (!req.signal.aborted) {
        sendEvent({
          error: `All free inference lanes failed (${errors.join(" | ").slice(0, 240)})`,
        });
        controller.enqueue(encoder.encode("data: [DONE]\n\n"));
      }
      controller.close();
    },
  });

  return new Response(stream, {
    status: 200,
    headers: {
      "Content-Type": "text/event-stream; charset=utf-8",
      "Cache-Control": "no-cache, no-transform",
      Connection: "keep-alive",
      "X-Accel-Buffering": "no",
    },
  });
}
