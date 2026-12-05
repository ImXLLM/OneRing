package com.mairon.code;

import android.content.Context;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.File;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.HashMap;
import java.util.Iterator;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * MAIRON Code — agent engine (port of engine.js).
 * Runs turns on a background thread, emits events to a Sink, persists sessions to disk.
 * On Android the renderer's JS state cannot be mutated in place through the bridge,
 * so the engine keeps the authoritative per-session history/transcript.
 */
public final class Engine {
    public interface Sink { void emit(JSONObject ev); }

    private final Context ctx;
    private volatile Sink sink;
    private final ExecutorService exec = Executors.newSingleThreadExecutor();
    private final AtomicBoolean running = new AtomicBoolean(false);
    private final AtomicBoolean abortFlag = new AtomicBoolean(false);
    private final AtomicInteger approvalSeq = new AtomicInteger(0);
    private final Map<Integer, CountDownLatch> approvalLatches = new ConcurrentHashMap<>();
    private final Map<Integer, Boolean> approvalResults = new ConcurrentHashMap<>();
    private final Map<String, JSONObject> liveSessions = new HashMap<>(); // sessionId -> {history, transcript, cwd, created}
    private final Object sessionLock = new Object();

    public volatile String currentCwd = null; // last/default working directory
    public volatile MaironConfigHolder cfg;

    public static class MaironConfigHolder {
        public JSONObject config;
        public File path;
        public File memoryPath;
    }

    public Engine(Context ctx) {
        this.ctx = ctx;
        init();
    }

    public void setSink(Sink s) { this.sink = s; }

    public Sink getSink() { return sink; }

    // ------------------------------------------------------------------ init

    public void init() {
        MaironConfigHolder h = new MaironConfigHolder();
        h.config = MaironConfig.loadConfig(ctx);
        h.path = MaironConfig.configFile(ctx);
        Skills.installBundled(ctx);
        h.memoryPath = MaironConfig.ensureMemory(ctx);
        this.cfg = h;
        if (currentCwd == null) currentCwd = defaultWorkspace().getAbsolutePath();
    }

    public File defaultWorkspace() {
        File base = ctx.getExternalFilesDir(null);
        if (base == null) base = ctx.getFilesDir();
        File ws = new File(base, "workspace");
        if (!ws.exists()) ws.mkdirs();
        return ws;
    }

    private void pushItem(JSONArray transcript, JSONObject item) {
        transcript.put(item);
        emit(ev1("item", "item", item));
    }

    private void emit(JSONObject ev) {
        Sink s = sink;
        if (s != null) s.emit(ev);
    }

    private static JSONObject ev(String type) {
        try { return new JSONObject().put("type", type); }
        catch (Exception e) { return new JSONObject(); }
    }

    private static JSONObject ev1(String type, String key, Object value) {
        try { return new JSONObject().put("type", type).put(key, value); }
        catch (Exception e) { return ev(type); }
    }

    private static JSONObject ev2(String type, String k1, Object v1, String k2, Object v2) {
        try { return new JSONObject().put("type", type).put(k1, v1).put(k2, v2); }
        catch (Exception e) { return ev(type); }
    }

    private static JSONObject evDelta(String text) { return ev1("delta", "text", text); }

    // ------------------------------------------------------------------ system prompt

    private static String today() {
        return new SimpleDateFormat("yyyy-MM-dd", Locale.US).format(new Date());
    }

    private static String readIfSmall(File p, int cap) {
        try {
            String c = MaironConfig.readFile(p);
            if (c.length() > cap) return c.substring(0, cap) + "\n...[truncated]";
            return c;
        } catch (Exception e) { return null; }
    }

    public String buildSystemPrompt(String cwd) {
        JSONObject cfgAgent = cfg.config.optJSONObject("agent");
        String lang;
        String language = cfgAgent == null ? "auto" : cfgAgent.optString("language", "auto");
        if ("fa".equals(language)) lang = "Always answer in Persian (Farsi).";
        else if ("en".equals(language)) lang = "Always answer in English.";
        else lang = "Answer in the user's language (Persian input => fluent Persian).";

        List<Skills.Skill> list = Skills.discover(MaironConfig.configDir(ctx), new File(cwd));
        StringBuilder skillList = new StringBuilder();
        if (list.isEmpty()) skillList.append("(none installed)");
        else for (Skills.Skill s : list) {
            skillList.append("- ").append(s.name).append(" — ").append(s.desc).append('\n');
        }

        StringBuilder memory = new StringBuilder();
        String g = readIfSmall(cfg.memoryPath, 4000);
        if (g != null) memory.append("### Global memory (.mairon/MAIRON.md)\n").append(g).append('\n');
        String proj = readIfSmall(new File(cwd, "MAIRON.md"), 4000);
        if (proj != null) memory.append("### Project memory (./MAIRON.md)\n").append(proj).append('\n');
        if (memory.length() == 0) memory.append("(none yet — the user can create MAIRON.md files)");

        String agentName = cfgAgent == null ? "MAIRON Code" : cfgAgent.optString("name", "MAIRON Code");

        return "You are " + agentName + " — the user's personal coding agent running locally on their phone (Android), a Claude Code style agent.\n" +
               "Your tools REALLY execute on this device. Never pretend to run a tool, never invent results.\n" +
               "\n" +
               "Machine: Android | Working directory: " + cwd + " | Today: " + today() + "\n" +
               lang + "\n" +
               "Code, identifiers and file paths stay in English. Keep answers tight and practical.\n" +
               "The shell is Android sh (toybox): ls, cat, grep, find, sed, echo, mkdir, cp, mv work;\n" +
               "python, git, node and package managers are NOT available — rely on the file tools first.\n" +
               "\n" +
               "## Tool protocol (VERY IMPORTANT)\n" +
               "When you need to act, output ONE fenced block and then STOP — no words after it:\n" +
               "```tool\n" +
               "{\"name\":\"read_file\",\"args\":{\"path\":\"src/main.rs\"}}\n" +
               "```\n" +
               "The engine executes it and sends back a message starting with [TOOL RESULT].\n" +
               "Then continue: either output one more tool block, or give your final plain-text answer (no tool block inside).\n" +
               "Rules: exactly ONE tool block per message. JSON only inside the block. If no tool is needed, just answer.\n" +
               "If a tool fails, read the error, adjust, and retry differently — do not repeat the same call.\n" +
               "\n" +
               "## Tools\n" + Tools.definitions() + "\n" +
               "\n" +
               "## Skills (reusable instruction packs)\n" +
               "When a task clearly matches a skill below, FIRST load it via {\"name\":\"skill\",\"args\":{\"name\":\"<id>\"}}, then follow it.\n" +
               skillList + "\n" +
               "## Memory\n" + memory + "\n" +
               "## Style\n" +
               "- Act, then report briefly: what you did, where, and what the user should do next.\n" +
               "- For multi-file work, start with list_dir/glob to see the project.\n" +
               "- read_file before edit_file; old_string must match exactly and uniquely.\n" +
               "- Never run destructive shell commands. Prefer safe alternatives.\n" +
               "- When the task is complete, stop calling tools and give the final answer.";
    }

    private static void trimHistory(JSONArray history) {
        List<JSONObject> keep = new ArrayList<>();
        for (int i = 0; i < history.length(); i++) {
            JSONObject m = history.optJSONObject(i);
            if (m != null) keep.add(m);
        }
        if (keep.size() > 50) keep = new ArrayList<>(keep.subList(keep.size() - 50, keep.size()));
        for (JSONObject m : keep) {
            String content = m.optString("content", "");
            if (content.length() > 24000) {
                try { m.put("content", content.substring(0, 24000) + "\n...[truncated]"); }
                catch (Exception ignored) {}
            }
        }
        JSONArray nh = new JSONArray();
        for (JSONObject m : keep) nh.put(m);
        // replace contents of history in place
        for (int i = history.length() - 1; i >= 0; i--) history.remove(i);
        for (int i = 0; i < nh.length(); i++) history.put(nh.opt(i));
    }

    // ------------------------------------------------------------------ sessions

    private File sessionsDir() { return new File(MaironConfig.configDir(ctx), "gui-sessions"); }

    private static String safeId(String id) {
        return String.valueOf(id).replaceAll("[^a-zA-Z0-9_-]", "");
    }

    private void saveSession(String sessionId, String title, String cwd, String created,
                             JSONArray history, JSONArray transcript) {
        try {
            File d = sessionsDir();
            if (!d.exists()) d.mkdirs();
            JSONObject j = new JSONObject();
            j.put("id", sessionId);
            j.put("title", title == null || title.isEmpty() ? "گفتگو" : title);
            j.put("cwd", cwd);
            j.put("created", created);
            j.put("history", history);
            j.put("transcript", transcript);
            MaironConfig.writeFile(new File(d, safeId(sessionId) + ".json"), j.toString(1));
        } catch (Exception ignored) {}
    }

    public JSONArray listSessions() {
        JSONArray out = new JSONArray();
        try {
            File[] files = sessionsDir().listFiles();
            if (files != null) {
                List<JSONObject> items = new ArrayList<>();
                for (File f : files) {
                    if (!f.getName().endsWith(".json")) continue;
                    try {
                        JSONObject j = new JSONObject(MaironConfig.readFile(f));
                        JSONObject item = new JSONObject();
                        item.put("id", j.optString("id"));
                        item.put("title", j.optString("title", "گفتگو"));
                        item.put("cwd", j.optString("cwd"));
                        item.put("created", j.optString("created"));
                        items.add(item);
                    } catch (Exception ignored) {}
                }
                items.sort((a, b) -> b.optString("created").compareTo(a.optString("created")));
                for (JSONObject it : items) out.put(it);
            }
        } catch (Exception ignored) {}
        return out;
    }

    public JSONObject loadSession(String id) {
        try {
            String txt = MaironConfig.readFile(new File(sessionsDir(), safeId(id) + ".json"));
            JSONObject j = new JSONObject(txt);
            JSONObject out = new JSONObject();
            out.put("id", j.optString("id"));
            out.put("cwd", j.optString("cwd"));
            out.put("history", j.optJSONArray("history") == null ? new JSONArray() : j.optJSONArray("history"));
            out.put("transcript", j.optJSONArray("transcript") == null ? new JSONArray() : j.optJSONArray("transcript"));
            return out;
        } catch (Exception e) { return null; }
    }

    public boolean deleteSession(String id) {
        try {
            new File(sessionsDir(), safeId(id) + ".json").delete();
            synchronized (sessionLock) { liveSessions.remove(id); }
            return true;
        } catch (Exception e) { return true; }
    }

    // ------------------------------------------------------------------ approvals

    public void resolveApproval(int id, boolean granted) {
        CountDownLatch latch = approvalLatches.get(id);
        if (latch != null) {
            approvalResults.put(id, granted);
            latch.countDown();
        }
    }

    public void stop() {
        abortFlag.set(true);
        for (Map.Entry<Integer, CountDownLatch> e : approvalLatches.entrySet()) {
            approvalResults.put(e.getKey(), false);
            e.getValue().countDown();
        }
    }

    public boolean isRunning() { return running.get(); }

    // ------------------------------------------------------------------ turn

    /** Non-blocking; returns false if a task is already running. */
    public boolean submit(JSONObject payload) {
        if (running.get()) return false;
        init();
        running.set(true);
        abortFlag.set(false);
        final JSONObject pl = payload == null ? new JSONObject() : payload;
        exec.execute(() -> {
            try { runTurn(pl); }
            catch (Throwable t) {
                try {
                    emit(ev1("error", "message", String.valueOf(t.getMessage() == null ? t : t.getMessage())));
                } catch (Exception ignored) {}
            } finally { running.set(false); }
        });
        return true;
    }

    private void runTurn(JSONObject payload) {
        String userText = payload.optString("text", "");
        String cwdStr = payload.optString("cwd", "");
        boolean yolo = payload.optBoolean("yolo", false);
        String sessionId = payload.optString("sessionId", "");
        final String prefModel = payload.optString("model", "");

        File cwd = currentCwd != null ? new File(currentCwd) : defaultWorkspace();
        if (!cwdStr.isEmpty()) cwd = new File(cwdStr);

        JSONObject live;
        synchronized (sessionLock) { live = sessionId.isEmpty() ? null : liveSessions.get(sessionId); }
        JSONArray history;
        JSONArray transcript;
        String created;
        if (live != null) {
            history = live.optJSONArray("history");
            transcript = live.optJSONArray("transcript");
            created = live.optString("created");
            if (history == null) { history = new JSONArray(); live.remove("history"); try { live.put("history", history); } catch (Exception ignored) {} }
            if (transcript == null) { transcript = new JSONArray(); }
        } else {
            JSONObject fromDisk = sessionId.isEmpty() ? null : loadSession(sessionId);
            if (fromDisk != null) {
                history = fromDisk.optJSONArray("history");
                transcript = fromDisk.optJSONArray("transcript");
                created = today();
            } else {
                history = new JSONArray();
                transcript = new JSONArray();
                created = new SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss", Locale.US).format(new Date());
                sessionId = "s" + Long.toString(System.currentTimeMillis(), 36) +
                        Integer.toString((int) (Math.random() * 36 * 36 * 36), 36);
            }
        }
        if (history == null) history = new JSONArray();
        if (transcript == null) transcript = new JSONArray();
        currentCwd = cwd.getAbsolutePath();

        final String fSessionId = sessionId;
        final JSONArray fHistory = history;
        final JSONArray fTranscript = transcript;
        final String fCreated = created;
        final String fCwd = cwd.getAbsolutePath();
        final String[] titleRef = {"گفتگو"};

        Runnable saveNow = () -> {
            try {
                for (int i = 0; i < fTranscript.length(); i++) {
                    JSONObject it = fTranscript.optJSONObject(i);
                    if (it != null && "user".equals(it.optString("t"))) {
                        String t = it.optString("text");
                        titleRef[0] = t.isEmpty() ? titleRef[0] : (t.length() > 60 ? t.substring(0, 60) : t);
                        break;
                    }
                }
                saveSession(fSessionId, titleRef[0], fCwd, fCreated, fHistory, fTranscript);
            } catch (Exception ignored) {}
        };

        // transcript item pushes use the pushItem(fTranscript, ...) helper

        Tools.Approver approver = command -> {
            int id = approvalSeq.incrementAndGet();
            emit(ev2("approval_request", "id", id, "command", command));
            CountDownLatch latch = new CountDownLatch(1);
            approvalLatches.put(id, latch);
            try { latch.await(); } catch (InterruptedException ie) { Thread.currentThread().interrupt(); }
            approvalLatches.remove(id);
            boolean granted = approvalResults.containsKey(id) ? approvalResults.remove(id) : false;
            JSONObject it;
            try {
                it = new JSONObject().put("t", "approval").put("command", command).put("granted", granted).put("id", id);
            } catch (Exception e) { it = ev("approval"); }
            pushItem(fTranscript, it);
            return granted;
        };

        try {
            JSONObject agent = cfg.config.optJSONObject("agent");
            JSONObject cascade = cfg.config.optJSONObject("cascade");
            List<Llm.Lane> lanes = Llm.buildLanes(
                    MaironConfig.toStringList(cascade == null ? null : cascade.optJSONArray("order")),
                    cfg.config.optJSONObject("provider"),
                    prefModel);
            if (lanes.isEmpty()) throw new Exception("هیچ مسیر مدلی در دسترس نیست — config.toml را بررسی کنید");
            int maxSteps = Math.max(1, agent == null ? 12 : agent.optInt("max_steps", 12));
            int maxTokens = Math.max(256, agent == null ? 4096 : agent.optInt("max_tokens", 4096));
            boolean confirmBash = agent == null || agent.optBoolean("confirm_bash", true);

            pushItem(fTranscript, new JSONObject().put("t", "user").put("text", userText));
            fHistory.put(new JSONObject().put("role", "user").put("content", userText));
            trimHistory(fHistory);
            saveNow.run();

            Tools.Ctx tctx = new Tools.Ctx(cwd, MaironConfig.configDir(ctx), confirmBash, yolo, abortFlag, approver);

            for (int step = 0; step < maxSteps; step++) {
                emit(ev2("step", "n", step + 1, "max", maxSteps));
                String system = buildSystemPrompt(fCwd);
                String text;
                Llm.CompleteResult r = Llm.complete(lanes, system, fHistory, maxTokens,
                        d -> emit(evDelta(d)),
                        msg -> emit(ev1("lane_error", "message", msg)),
                        abortFlag);
                text = r.text;
                emit(ev1("lane", "name", r.lane));
                emit(ev1("text_done", "text", text));
                fHistory.put(new JSONObject().put("role", "assistant").put("content", text));

                String[] call = Tools.parseToolBlock(text);
                if (call == null) {
                    pushItem(fTranscript, new JSONObject().put("t", "assistant").put("text", text).put("tools", new JSONArray()));
                    break;
                }
                String tname = call[0];
                JSONObject targs;
                try { targs = new JSONObject(call[1]); } catch (Exception e) { targs = new JSONObject(); }

                JSONObject tool = new JSONObject()
                        .put("id", String.valueOf(step)).put("name", tname)
                        .put("args", targs).put("output", JSONObject.NULL)
                        .put("ok", JSONObject.NULL).put("pending", true);
                JSONObject asItem = new JSONObject().put("t", "assistant").put("text", "")
                        .put("tools", new JSONArray().put(tool));
                pushItem(fTranscript, asItem);
                emit(ev2("tool_start", "id", String.valueOf(step), "name", tname));

                String toolOut;
                boolean ok = true;
                try { toolOut = Tools.execute(tname, targs, tctx); }
                catch (Tools.AbortedException e) { throw e; }
                catch (Exception e) { ok = false; toolOut = String.valueOf(e.getMessage() == null ? e : e.getMessage()); }
                emit(ev2("tool_result", "id", String.valueOf(step), "ok", ok)
                        .put("output", toolOut));
                try { tool.put("output", toolOut).put("ok", ok).put("pending", false); } catch (Exception ignored) {}
                fHistory.put(new JSONObject().put("role", "user").put("content", ok
                        ? "[TOOL RESULT] " + tname + ": success\n" + toolOut + "\n[/TOOL RESULT]"
                        : "[TOOL RESULT] " + tname + ": ERROR\n" + toolOut + "\n[/TOOL RESULT]"));
                saveNow.run();
            }

            // steps exhausted → force a final answer (mirrors agent.rs / engine.js)
            if (fHistory.length() > 0) {
                JSONObject last = fHistory.optJSONObject(fHistory.length() - 1);
                if (last != null && "user".equals(last.optString("role"))
                        && last.optString("content").startsWith("[TOOL RESULT]")) {
                    String system = buildSystemPrompt(fCwd)
                            + "\n\nNOTE: step limit reached. Give your final answer NOW without any tool block.";
                    emit(new JSONObject().put("type", "step").put("n", maxSteps).put("max", maxSteps).put("final", true));
                    Llm.CompleteResult r = Llm.complete(lanes, system, fHistory, maxTokens,
                            d -> emit(evDelta(d)),
                            msg -> emit(ev1("lane_error", "message", msg)),
                            abortFlag);
                    emit(ev1("text_done", "text", r.text));
                    fHistory.put(new JSONObject().put("role", "assistant").put("content", r.text));
                    pushItem(fTranscript, new JSONObject().put("t", "assistant").put("text", r.text).put("tools", new JSONArray()));
                }
            }

            saveNow.run();
            JSONObject state;
            try {
                state = new JSONObject().put("id", fSessionId).put("cwd", fCwd).put("created", fCreated)
                        .put("history", fHistory).put("transcript", fTranscript);
            } catch (Exception e) { state = new JSONObject(); }
            synchronized (sessionLock) {
                liveSessions.put(fSessionId, state);
                if (liveSessions.size() > 24) {
                    Iterator<String> it = liveSessions.keySet().iterator();
                    while (liveSessions.size() > 20 && it.hasNext()) { it.next(); it.remove(); }
                }
            }
            emit(ev1("done", "sessionId", fSessionId));
        } catch (Tools.AbortedException e) {
            try { pushItem(fTranscript, new JSONObject().put("t", "error").put("text", "⏹ متوقف شد")); } catch (Exception ignored) {}
            saveNow.run();
            try { emit(ev("aborted").put("sessionId", fSessionId)); } catch (Exception ignored) {}
        } catch (Exception e) {
            String msg = String.valueOf(e.getMessage() == null ? e : e.getMessage());
            try { pushItem(fTranscript, new JSONObject().put("t", "error").put("text", msg)); } catch (Exception ignored) {}
            saveNow.run();
            try { emit(ev1("error", "message", msg).put("sessionId", fSessionId)); } catch (Exception ignored) {}
        }
    }
}
