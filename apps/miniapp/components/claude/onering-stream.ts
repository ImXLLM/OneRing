export type StreamHistoryMessage = {
  role: "user" | "assistant";
  content: string;
};

export type OneRingStreamOptions = {
  model: string;
  extraThinking: boolean;
  skill: string | null;
  files: File[];
  mode: "Chat" | "Cowork" | "Mini";
  ghost: boolean;
  themeName: string;
  signal: AbortSignal;
};

export type OneRingBackendBridge = {
  stream: (
    history: StreamHistoryMessage[],
    opts: OneRingStreamOptions,
  ) => AsyncGenerator<string, void, unknown>;
};

const TEXT_EXT_RE =
  /\.(txt|md|markdown|json|ya?ml|toml|csv|tsv|js|jsx|ts|tsx|py|rs|go|java|c|cpp|h|hpp|css|scss|html|xml|svg|sql|sh|bash|env|log)$/i;

async function serializeFiles(files: File[]) {
  return Promise.all(
    files.slice(0, 6).map(async (f) => {
      const isText =
        f.type.startsWith("text/") ||
        f.type === "application/json" ||
        f.type === "application/javascript" ||
        TEXT_EXT_RE.test(f.name);
      let textPreview: string | undefined;
      if (isText && f.size <= 256 * 1024) {
        try {
          textPreview = (await f.text()).slice(0, 8000);
        } catch {
          textPreview = undefined;
        }
      }
      return {
        name: f.name,
        type: f.type || "application/octet-stream",
        size: f.size,
        textPreview,
      };
    }),
  );
}

/**
 * Live streaming bridge calling `/api/chat` (zero-card free cascade + optional env override).
 * You can still override `window.OneRing.stream = async function*(history, opts) { ... }` at runtime.
 */
export async function* defaultOneRingStream(
  history: StreamHistoryMessage[],
  opts: OneRingStreamOptions,
): AsyncGenerator<string, void, unknown> {
  const files = opts.files.length > 0 ? await serializeFiles(opts.files) : [];

  const res = await fetch("/api/chat", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    signal: opts.signal,
    body: JSON.stringify({
      history,
      model: opts.model,
      extraThinking: opts.extraThinking,
      skill: opts.skill,
      mode: opts.mode,
      ghost: opts.ghost,
      files,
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

export function getOneRingBridge(): OneRingBackendBridge {
  if (typeof window !== "undefined") {
    const w = window as unknown as { OneRing?: OneRingBackendBridge };
    if (!w.OneRing) {
      w.OneRing = { stream: defaultOneRingStream };
    }
    return w.OneRing;
  }
  return { stream: defaultOneRingStream };
}
