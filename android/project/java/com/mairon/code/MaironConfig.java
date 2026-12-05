package com.mairon.code;

import android.content.Context;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;

/** MAIRON Code — config store (port of config.js / config.rs). Minimal TOML for ~/.mairon/config.toml */
public final class MaironConfig {
    public static final String[] DEFAULT_ORDER =
            {"ernie-flash", "nemotron-super", "gpt-oss-120b", "qwen-ovh", "nemotron-ultra"};

    public static final String TEMPLATE =
            "# MAIRON Code configuration\n" +
            "[agent]\n" +
            "name = \"MAIRON Code\"       # your agent's displayed name\n" +
            "language = \"auto\"          # auto | fa | en | ...\n" +
            "confirm_bash = true        # ask before running shell commands\n" +
            "max_steps = 12             # max tool steps per task\n" +
            "max_tokens = 4096\n" +
            "\n" +
            "[cascade]\n" +
            "# free keyless lanes, tried in order.\n" +
            "# ids: ernie-flash, nemotron-super, nemotron-ultra, gpt-oss-120b, qwen-ovh\n" +
            "order = [\"ernie-flash\", \"nemotron-super\", \"gpt-oss-120b\", \"qwen-ovh\", \"nemotron-ultra\"]\n" +
            "\n" +
            "# Optional: your own OpenAI-compatible provider (overrides the free cascade).\n" +
            "# Uncomment and fill all three lines:\n" +
            "# [provider]\n" +
            "# base_url = \"https://openrouter.ai/api/v1/chat/completions\"\n" +
            "# api_key = \"sk-or-...\"\n" +
            "# model = \"anthropic/claude-3.5-sonnet\"\n";

    private MaironConfig() {}

    public static File configDir(Context ctx) {
        return new File(ctx.getFilesDir(), ".mairon");
    }

    public static File configFile(Context ctx) {
        return new File(configDir(ctx), "config.toml");
    }

    // ------------------------------------------------------------------ load/save

    public static JSONObject loadConfig(Context ctx) {
        File p = configFile(ctx);
        if (p.exists()) {
            try {
                String txt = readFile(p);
                return parseToml(txt);
            } catch (Exception ignored) { /* fall through */ }
        }
        try {
            File d = configDir(ctx);
            if (!d.exists()) d.mkdirs();
            writeFile(p, TEMPLATE);
        } catch (Exception ignored) {}
        return parseToml(TEMPLATE);
    }

    public static void saveConfig(Context ctx, JSONObject cfg) {
        try {
            JSONObject a = cfg.optJSONObject("agent");
            JSONObject c = cfg.optJSONObject("cascade");
            JSONObject pv = cfg.optJSONObject("provider");
            String out = TEMPLATE;
            out = replaceFirst(out, "name = \"[^\"]*\"", "name = " + q(a == null ? null : a.optString("name", "MAIRON Code")));
            out = replaceFirst(out, "language = \"[^\"]*\"", "language = " + q(a == null ? "auto" : a.optString("language", "auto")));
            boolean confirm = a == null || a.optBoolean("confirm_bash", true);
            out = replaceFirst(out, "confirm_bash = (true|false)", "confirm_bash = " + (confirm ? "true" : "false"));
            int steps = a == null ? 12 : a.optInt("max_steps", 12);
            out = replaceFirst(out, "max_steps = \\d+", "max_steps = " + Math.max(1, steps));
            int tokens = a == null ? 4096 : a.optInt("max_tokens", 4096);
            out = replaceFirst(out, "max_tokens = \\d+", "max_tokens = " + Math.max(256, tokens));
            JSONArray order = c == null ? null : c.optJSONArray("order");
            StringBuilder sb = new StringBuilder("order = [");
            if (order != null && order.length() > 0) {
                for (int i = 0; i < order.length(); i++) {
                    if (i > 0) sb.append(", ");
                    sb.append(q(order.optString(i)));
                }
            } else {
                for (int i = 0; i < DEFAULT_ORDER.length; i++) {
                    if (i > 0) sb.append(", ");
                    sb.append(q(DEFAULT_ORDER[i]));
                }
            }
            sb.append("]");
            out = replaceFirst(out, "order = \\[[^\\]]*\\]", sb.toString());
            if (pv != null) {
                String bu = pv.optString("base_url", ""), ak = pv.optString("api_key", ""), mo = pv.optString("model", "");
                if (!bu.trim().isEmpty() && !ak.trim().isEmpty() && !mo.trim().isEmpty()) {
                    out += "\n[provider]\nbase_url = " + q(bu) + "\napi_key = " + q(ak) + "\nmodel = " + q(mo) + "\n";
                }
            }
            File d = configDir(ctx);
            if (!d.exists()) d.mkdirs();
            writeFile(configFile(ctx), out);
        } catch (Exception ignored) {}
    }

    /** Copy assets/MAIRON.md to .mairon/MAIRON.md on first run (never overwrites). */
    public static File ensureMemory(Context ctx) {
        File mem = new File(configDir(ctx), "MAIRON.md");
        if (!mem.exists()) {
            try {
                InputStream is = ctx.getAssets().open("MAIRON.md");
                File d = configDir(ctx);
                if (!d.exists()) d.mkdirs();
                copy(is, mem);
            } catch (Exception ignored) {}
        }
        return mem;
    }

    // ------------------------------------------------------------------ TOML parse

    public static JSONObject parseToml(String txt) {
        try {
            JSONObject cfg = new JSONObject();
            JSONObject agent = new JSONObject();
            agent.put("name", "MAIRON Code");
            agent.put("language", "auto");
            agent.put("confirm_bash", true);
            agent.put("max_steps", 12);
            agent.put("max_tokens", 4096);
            JSONObject provider = new JSONObject();
            provider.put("base_url", JSONObject.NULL);
            provider.put("api_key", JSONObject.NULL);
            provider.put("model", JSONObject.NULL);
            JSONArray orderArr = new JSONArray();
            for (String s : DEFAULT_ORDER) orderArr.put(s);
            JSONObject cascade = new JSONObject();
            cascade.put("order", orderArr);
            cfg.put("agent", agent);
            cfg.put("provider", provider);
            cfg.put("cascade", cascade);

            String section = "";
            for (String raw : String.valueOf(txt == null ? "" : txt).split("\r?\n")) {
                String line = raw.trim();
                if (line.isEmpty() || line.startsWith("#")) continue;
                if (line.startsWith("[") && line.endsWith("]") && line.length() > 2) {
                    section = line.substring(1, line.length() - 1).trim();
                    continue;
                }
                int eq = indexOfAssign(line);
                if (eq <= 0) continue;
                String key = line.substring(0, eq).trim();
                String val = line.substring(eq + 1).trim();
                JSONObject target;
                if ("agent".equals(section)) target = agent;
                else if ("provider".equals(section)) target = provider;
                else if ("cascade".equals(section)) target = cascade;
                else continue;
                if (key.isEmpty()) continue;
                try {
                    if (val.startsWith("[")) {
                        int close = val.lastIndexOf(']');
                        String inner = close > 0 ? val.substring(1, close) : val.substring(1);
                        JSONArray arr = new JSONArray();
                        for (String s : inner.split(",")) {
                            String t = s.trim();
                            if (t.length() >= 2 && (t.startsWith("\"") || t.startsWith("'"))) {
                                t = t.substring(1, t.length() - 1);
                            }
                            if (!t.isEmpty()) arr.put(t);
                        }
                        target.put(key, arr);
                    } else if (val.equalsIgnoreCase("true") || val.equalsIgnoreCase("false")) {
                        target.put(key, val.equalsIgnoreCase("true"));
                    } else if (val.matches("-?\\d+")) {
                        try { target.put(key, Integer.parseInt(val)); }
                        catch (Exception e) { target.put(key, val); }
                    } else {
                        String m = matchQuoted(val);
                        if (m != null) target.put(key, m);
                        else {
                            int hash = val.indexOf('#');
                            target.put(key, (hash >= 0 ? val.substring(0, hash) : val).trim());
                        }
                    }
                } catch (Exception ignored) {}
            }
            JSONArray o = cascade.optJSONArray("order");
            if (o == null || o.length() == 0) {
                JSONArray arr = new JSONArray();
                for (String s : DEFAULT_ORDER) arr.put(s);
                cascade.put("order", arr);
            }
            return cfg;
        } catch (Exception e) {
            // absolute fallback
            try {
                JSONObject cfg = new JSONObject();
                cfg.put("agent", new JSONObject().put("name", "MAIRON Code").put("language", "auto")
                        .put("confirm_bash", true).put("max_steps", 12).put("max_tokens", 4096));
                cfg.put("provider", new JSONObject().put("base_url", JSONObject.NULL)
                        .put("api_key", JSONObject.NULL).put("model", JSONObject.NULL));
                JSONArray arr = new JSONArray();
                for (String s : DEFAULT_ORDER) arr.put(s);
                cfg.put("cascade", new JSONObject().put("order", arr));
                return cfg;
            } catch (Exception fatal) {
                throw new RuntimeException(fatal);
            }
        }
    }

    // ------------------------------------------------------------------ helpers

    private static int indexOfAssign(String line) {
        boolean inQ = false;
        char qc = 0;
        for (int i = 0; i < line.length(); i++) {
            char c = line.charAt(i);
            if (inQ) { if (c == qc) inQ = false; }
            else if (c == '"' || c == '\'') { inQ = true; qc = c; }
            else if (c == '=') return i;
        }
        return -1;
    }

    private static String matchQuoted(String val) {
        if (val.length() >= 2 && (val.startsWith("\"") || val.startsWith("'"))) {
            char q = val.charAt(0);
            int end = val.indexOf(q, 1);
            if (end > 0) return val.substring(1, end);
        }
        return null;
    }

    private static String q(String s) {
        if (s == null) s = "";
        StringBuilder sb = new StringBuilder("\"");
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c == '\\') sb.append("\\\\");
            else if (c == '"') sb.append("\\\"");
            else sb.append(c);
        }
        return sb.append('"').toString();
    }

    private static String replaceFirst(String text, String regex, String replacement) {
        try {
            return text.replaceFirst(regex, java.util.regex.Matcher.quoteReplacement(replacement));
        } catch (Exception e) { return text; }
    }

    public static String readFile(File f) throws Exception {
        FileInputStream in = new FileInputStream(f);
        try { return readAll(in); } finally { try { in.close(); } catch (Exception ignored) {} }
    }

    public static String readAll(InputStream in) throws Exception {
        java.io.ByteArrayOutputStream bo = new java.io.ByteArrayOutputStream();
        byte[] buf = new byte[8192];
        int n;
        while ((n = in.read(buf)) > 0) bo.write(buf, 0, n);
        return new String(bo.toByteArray(), StandardCharsets.UTF_8);
    }

    public static void writeFile(File f, String content) throws Exception {
        File parent = f.getParentFile();
        if (parent != null && !parent.exists()) parent.mkdirs();
        FileOutputStream out = new FileOutputStream(f);
        try { out.write(content.getBytes(StandardCharsets.UTF_8)); }
        finally { try { out.close(); } catch (Exception ignored) {} }
    }

    public static void copy(InputStream in, File target) throws Exception {
        File parent = target.getParentFile();
        if (parent != null && !parent.exists()) parent.mkdirs();
        FileOutputStream out = new FileOutputStream(target);
        byte[] buf = new byte[8192];
        int n;
        try {
            while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
        } finally {
            try { in.close(); } catch (Exception ignored) {}
            try { out.close(); } catch (Exception ignored) {}
        }
    }

    public static List<String> toStringList(JSONArray arr) {
        List<String> out = new ArrayList<>();
        if (arr != null) for (int i = 0; i < arr.length(); i++) {
            String s = arr.optString(i, "");
            if (!s.isEmpty()) out.add(s);
        }
        return out;
    }
}
