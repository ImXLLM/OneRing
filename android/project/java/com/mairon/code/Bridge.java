package com.mairon.code;

import android.app.Activity;
import android.content.Intent;
import android.net.Uri;
import android.os.Handler;
import android.os.Looper;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.File;

/**
 * MAIRON Code — JS bridge (replaces preload.js + Electron IPC).
 * Exposed to the renderer as window.MaironBridge; bridge.js implements window.mairon on top.
 */
public final class Bridge {
    private final Activity activity;
    private final Engine engine;
    private final MainActivity.UISink sink;
    private final Handler ui = new Handler(Looper.getMainLooper());
    public static final String VERSION = "0.2.0-android";

    public Bridge(Activity activity, Engine engine, MainActivity.UISink sink) {
        this.activity = activity;
        this.engine = engine;
        this.sink = sink;
    }

    /** All bridge calls funnel through here (synchronous on the JS-bridge thread). */
    @android.webkit.JavascriptInterface
    public String call(String name, String argJson) {
        try {
            if ("send".equals(name)) {
                JSONObject payload = parse(argJson);
                boolean accepted = engine.submit(payload);
                if (!accepted) {
                    // resolve immediately via an error event (desktop: engine.start throws)
                    sink.emit(new JSONObject()
                            .put("type", "error").put("message", "a task is already running"));
                }
                return null; // JS promise resolves on done/aborted/error events
            }
            if ("stop".equals(name)) { engine.stop(); return "true"; }
            if ("approve".equals(name)) {
                JSONObject a = parse(argJson);
                engine.resolveApproval(a.optInt("id", 0), a.optBoolean("granted", false));
                return "true";
            }
            if ("sessions_list".equals(name)) return engine.listSessions().toString();
            if ("session_load".equals(name)) {
                JSONObject a = parse(argJson);
                JSONObject s = engine.loadSession(a.optString("id", ""));
                return s == null ? "null" : s.toString();
            }
            if ("session_delete".equals(name)) {
                JSONObject a = parse(argJson);
                engine.deleteSession(a.optString("id", ""));
                return "true";
            }
            if ("skills".equals(name)) {
                JSONArray arr = new JSONArray();
                File cwd = engine.currentCwd != null ? new File(engine.currentCwd) : engine.defaultWorkspace();
                for (Skills.Skill s : Skills.discover(MaironConfig.configDir(activity), cwd)) {
                    arr.put(new JSONObject().put("name", s.name).put("desc", s.desc));
                }
                return arr.toString();
            }
            if ("skill_read".equals(name)) {
                JSONObject a = parse(argJson);
                String want = a.optString("name", "");
                File cwd = engine.currentCwd != null ? new File(engine.currentCwd) : engine.defaultWorkspace();
                for (Skills.Skill s : Skills.discover(MaironConfig.configDir(activity), cwd)) {
                    if (s.name.equals(want)) return JSONObject.quote(s.body);
                }
                return "null";
            }
            if ("config_get".equals(name)) {
                engine.init();
                JSONObject out = new JSONObject();
                out.put("configPath", cfgPath());
                out.put("memoryPath", engine.cfg.memoryPath.getAbsolutePath());
                out.put("defaultCwd", engine.defaultWorkspace().getAbsolutePath());
                out.put("version", VERSION);
                out.put("cli", false);
                out.put("config", engine.cfg.config);
                return out.toString();
            }
            if ("config_set".equals(name)) {
                JSONObject partial = parse(argJson);
                JSONObject cfg = engine.cfg.config;
                JSONObject agentIn = partial.optJSONObject("agent");
                JSONObject a = cfg.optJSONObject("agent");
                if (agentIn != null && a != null) {
                    String nm = agentIn.optString("name", "").trim();
                    if (!nm.isEmpty()) a.put("name", nm);
                    if (agentIn.has("language")) a.put("language", agentIn.optString("language", "auto"));
                    a.put("confirm_bash", agentIn.optBoolean("confirm_bash", true));
                    int steps = agentIn.optInt("max_steps", 12);
                    if (steps > 0) a.put("max_steps", steps);
                    int tokens = agentIn.optInt("max_tokens", 4096);
                    if (tokens > 0) a.put("max_tokens", tokens);
                }
                if (partial.has("order")) {
                    JSONArray orderIn = partial.optJSONArray("order");
                    JSONArray order = new JSONArray();
                    if (orderIn != null) {
                        for (int i = 0; i < orderIn.length(); i++) {
                            String s = orderIn.optString(i, "").trim();
                            if (!s.isEmpty()) order.put(s);
                        }
                    }
                    if (order.length() > 0) cfg.optJSONObject("cascade").put("order", order);
                }
                JSONObject pvIn = partial.optJSONObject("provider");
                if (pvIn != null) {
                    JSONObject pv = new JSONObject();
                    String bu = pvIn.optString("base_url", "").trim();
                    String ak = pvIn.optString("api_key", "").trim();
                    String mo = pvIn.optString("model", "").trim();
                    pv.put("base_url", bu.isEmpty() ? JSONObject.NULL : bu);
                    pv.put("api_key", ak.isEmpty() ? JSONObject.NULL : ak);
                    pv.put("model", mo.isEmpty() ? JSONObject.NULL : mo);
                    cfg.put("provider", pv);
                }
                MaironConfig.saveConfig(activity, cfg);
                engine.init();
                return new JSONObject().put("ok", true).toString();
            }
            if ("workspace_info".equals(name)) {
                JSONObject out = new JSONObject();
                out.put("cwd", engine.currentCwd == null ? "" : engine.currentCwd);
                out.put("defaultCwd", engine.defaultWorkspace().getAbsolutePath());
                return out.toString();
            }
            if ("versions".equals(name)) {
                return new JSONObject().put("version", VERSION).put("electron", "android-webview").toString();
            }
            if ("open_external".equals(name)) {
                JSONObject a = parse(argJson);
                final String url = a.optString("url", "");
                if (url.startsWith("http://") || url.startsWith("https://")) {
                    ui.post(() -> {
                        try { activity.startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url))); }
                        catch (Exception ignored) {}
                    });
                }
                return "true";
            }
            if ("open_terminal".equals(name)) {
                return new JSONObject().put("ok", false)
                        .put("error", "ترمینال CLI روی اندروید در دسترس نیست").toString();
            }
            return "null";
        } catch (Exception e) {
            try {
                return new JSONObject().put("ok", false)
                        .put("error", String.valueOf(e.getMessage() == null ? e : e.getMessage())).toString();
            } catch (Exception e2) { return "null"; }
        }
    }

    private static JSONObject parse(String s) {
        try {
            if (s == null || s.isEmpty()) return new JSONObject();
            return new JSONObject(s);
        } catch (Exception e) { return new JSONObject(); }
    }

    private String cfgPath() { return MaironConfig.configFile(activity).getAbsolutePath(); }
}
