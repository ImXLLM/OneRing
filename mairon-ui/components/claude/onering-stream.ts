export type StreamHistoryMessage = {
  role: "user" | "assistant";
  content: string;
};

export type OneRingStreamOptions = {
  model: string;
  modelId: string;
  extraThinking: boolean;
  skill: string | null;
  files: File[];
  mode: "Chat" | "Cowork" | "Mini";
  ghost: boolean;
  themeName: string;
  signal: AbortSignal;
  sessionId?: string | null;
};

export type OneRingBackendBridge = {
  stream: (
    history: StreamHistoryMessage[],
    opts: OneRingStreamOptions,
  ) => AsyncGenerator<string, void, unknown>;
};

/* ── MAIRON engine transport (Electron preload / Android bridge) ─────────
   window.mairon contract (identical on both platforms):
   - send(payload) -> starts a turn; completion arrives as events
   - onEvent(cb)   -> {type: delta|item|tool_start|tool_result|approval_request|
                       lane|lane_error|step|done|aborted|error, ...}
   - stop() / approve(id, granted)
   The chat turn is driven here and surfaced to the React shell as a plain
   async string stream, so the UI stays transport-agnostic.               */

type MaironApi = {
  send: (payload: Record<string, unknown>) => unknown;
  onEvent: (cb: (ev: Record<string, unknown>) => void) => void;
  stop: () => void;
  approve: (id: number, granted: boolean) => void;
  [key: string]: unknown;
};

function getMairon(): MaironApi | null {
  if (typeof window === "undefined") return null;
  const w = window as unknown as { mairon?: MaironApi };
  return w.mairon && typeof w.mairon.send === "function" ? w.mairon : null;
}

const TEXT_EXT_RE =
  /\.(txt|md|markdown|json|ya?ml|toml|csv|tsv|js|jsx|ts|tsx|py|rs|go|java|c|cpp|h|hpp|css|scss|html|xml|svg|sql|sh|bash|env|log)$/i;

async function buildTurnText(history: StreamHistoryMessage[], opts: OneRingStreamOptions): Promise<string> {
  const lastUser = [...history].reverse().find((m) => m.role === "user");
  let text = lastUser?.content ?? "";

  if (opts.skill) {
    text = `/${opts.skill} ${text}`;
  }

  if (opts.files.length > 0) {
    const parts: string[] = [];
    for (const f of opts.files.slice(0, 6)) {
      const isText =
        f.type.startsWith("text/") ||
        f.type === "application/json" ||
        f.type === "application/javascript" ||
        TEXT_EXT_RE.test(f.name);
      if (!isText || f.size > 256 * 1024) {
        parts.push(`[Attached file: ${f.name}] (${f.type || "file"}, ${f.size} bytes)`);
        continue;
      }
      try {
        const preview = (await f.text()).slice(0, 8000);
        parts.push(`[Attached file: ${f.name}]\n\`\`\`\n${preview}\n\`\`\``);
      } catch {
        parts.push(`[Attached file: ${f.name}] (${f.type || "file"}, ${f.size} bytes)`);
      }
    }
    if (parts.length > 0) text += `\n\n${parts.join("\n\n")}`;
  }

  return text;
}

async function* maironEngineStream(
  history: StreamHistoryMessage[],
  opts: OneRingStreamOptions,
): AsyncGenerator<string, void, unknown> {
  const api = getMairon();
  if (!api) throw new Error("MAIRON bridge not available");

  let finished = false;
  let cancelled = false;
  let streamError: Error | null = null;
  const pendingDeltas: string[] = [];
  const pendingNotice: string[] = [];
  let notify: (() => void) | null = null;

  const pump = () => {
    if (notify) {
      const w = notify;
      notify = null;
      w();
    }
  };

  // NOTE: window.mairon.onEvent returns void on both platforms (no unsubscribe),
  // so stale listeners are neutralized with the cancelled flag instead.
  api.onEvent((ev) => {
    if (cancelled) return;
    const type = ev.type as string;
    if (type === "delta" && typeof ev.text === "string") {
      pendingDeltas.push(ev.text);
      pump();
    } else if (type === "text_done") {
      if (typeof ev.text === "string" && pendingDeltas.length === 0) {
        pendingDeltas.push(ev.text);
        pump();
      }
    } else if (type === "tool_start") {
      const name = String(ev.name ?? "tool");
      pendingNotice.push(`\n\n\u2699\ufe0f **${name}**\n`);
      pump();
    } else if (type === "tool_result") {
      pendingNotice.push(ev.ok === false ? " \u2717\n" : " \u2713\n");
      pump();
    } else if (type === "approval_request") {
      const command = String(ev.command ?? "");
      const w = window as unknown as { confirm?: (m: string) => boolean };
      let granted = false;
      try {
        granted = w.confirm
          ? w.confirm(`MAIRON wants to run:\n\n${command}\n\nAllow?`)
          : true;
      } catch {
        granted = false;
      }
      try {
        api.approve(Number(ev.id), granted);
      } catch {
        /* ignore */
      }
      if (!granted) pendingNotice.push("\n\n*(command declined)*\n\n");
      pump();
    } else if (type === "error") {
      streamError = new Error(String(ev.message ?? "engine error"));
      finished = true;
      pump();
    } else if (type === "done" || type === "aborted") {
      finished = true;
      pump();
    }
  });

  const onAbort = () => {
    try {
      api.stop();
    } catch {
      /* ignore */
    }
  };
  opts.signal.addEventListener("abort", onAbort);

  const text = await buildTurnText(history, opts);
  const transcript = history.map((m) => ({
    t: m.role === "user" ? "user" : "assistant",
    text: m.content,
  }));

  try {
    api.send({
      text,
      yolo: false,
      sessionId: opts.sessionId ? String(opts.sessionId) : undefined,
      history,
      transcript,
      model: opts.modelId,
    });
  } catch (err) {
    cancelled = true;
    throw err;
  }

  try {
    while (true) {
      if (opts.signal.aborted) {
        throw new DOMException("Stopped", "AbortError");
      }
      if (pendingNotice.length > 0) {
        yield pendingNotice.shift()!;
        continue;
      }
      if (pendingDeltas.length > 0) {
        yield pendingDeltas.shift()!;
        continue;
      }
      if (finished) {
        if (streamError) throw streamError;
        return;
      }
      await new Promise<void>((resolve) => {
        notify = resolve;
        // safety timer so aborts / slow pumps never hang forever
        setTimeout(resolve, 150);
      });
    }
  } finally {
    cancelled = true;
    opts.signal.removeEventListener("abort", onAbort);
  }
}

/* ── Dev fallback: Next.js /api/chat route (browser preview only) ──────── */

async function* apiChatStream(
  history: StreamHistoryMessage[],
  opts: OneRingStreamOptions,
): AsyncGenerator<string, void, unknown> {
  const res = await fetch("/api/chat", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    signal: opts.signal,
    body: JSON.stringify({
      history,
      model: opts.modelId || opts.model,
      extraThinking: opts.extraThinking,
      skill: opts.skill,
      mode: opts.mode,
      ghost: opts.ghost,
      files: [],
    }),
  });

  if (!res.ok || !res.body) {
    const errText = await res.text().catch(() => "");
    throw new Error(errText || `HTTP ${res.status}`);
  }

  const reader = res.body.getReader();
  const decoder = new TextDecoder();
  let buffer = "";

  while (true) {
    if (opts.signal.aborted) {
      await reader.cancel().catch(() => {});
      throw new DOMException("Stopped", "AbortError");
    }
    const { value, done } = await reader.read();
    if (done) break;
    buffer += decoder.decode(value, { stream: true });

    const lines = buffer.split("\n");
    buffer = lines.pop() ?? "";

    for (const rawLine of lines) {
      const line = rawLine.trim();
      if (!line || !line.startsWith("data:")) continue;
      const dataStr = line.slice(5).trim();
      if (!dataStr || dataStr === "[DONE]") continue;

      try {
        const payload = JSON.parse(dataStr) as {
          delta?: string;
          error?: string;
        };
        if (payload.error) {
          throw new Error(payload.error);
        }
        if (payload.delta) {
          yield payload.delta;
        }
      } catch (err) {
        if (err instanceof Error && err.message && !err.message.includes("JSON")) {
          throw err;
        }
      }
    }
  }
}

async function* defaultMaironStream(
  history: StreamHistoryMessage[],
  opts: OneRingStreamOptions,
): AsyncGenerator<string, void, unknown> {
  if (getMairon()) {
    yield* maironEngineStream(history, opts);
  } else {
    yield* apiChatStream(history, opts);
  }
}

export function getOneRingBridge(): OneRingBackendBridge {
  if (typeof window !== "undefined") {
    const w = window as unknown as { OneRing?: OneRingBackendBridge };
    if (!w.OneRing) {
      w.OneRing = { stream: defaultMaironStream };
    }
    return w.OneRing;
  }
  return { stream: defaultMaironStream };
}
