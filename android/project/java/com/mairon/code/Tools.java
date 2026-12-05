package com.mairon.code;

import org.json.JSONObject;

import java.io.File;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** MAIRON Code — tools (port of tools.js 1:1): read/write/edit/list/glob/grep/bash/fetch_url/skill */
public final class Tools {
    public static final int MAX_RESULT = 8000;

    /** Approval callback for dangerous shell commands (mirrors ctx.requestApproval). */
    public interface Approver { boolean requestApproval(String command) throws Exception; }

    public static class Ctx {
        public final File cwd;
        public final File configDir;
        public final boolean confirmBash;
        public final boolean yolo;
        public final AtomicBoolean abort;
        public final Approver approver;

        public Ctx(File cwd, File configDir, boolean confirmBash, boolean yolo, AtomicBoolean abort, Approver approver) {
            this.cwd = cwd; this.configDir = configDir; this.confirmBash = confirmBash; this.yolo = yolo;
            this.abort = abort; this.approver = approver;
        }
    }

    private Tools() {}

    public static String trunc(String s) {
        if (s == null) return "";
        if (s.length() <= MAX_RESULT) return s;
        return s.substring(0, MAX_RESULT) + "\n...[truncated]";
    }

    // ------------------------------------------------------------------ parse tool block

    /** Extract a tool call from a model reply (same forms as the Rust CLI / desktop). */
    public static String[] parseToolBlock(String text) { // returns [name, argsJson] or null
        if (text == null) return null;
        String t = text;
        int start = t.indexOf("```tool");
        if (start >= 0) {
            String after = t.substring(start + 7);
            if (after.startsWith("json")) after = after.substring(4);
            else if (after.startsWith("jsonc")) after = after.substring(5);
            int end = after.indexOf("```");
            if (end >= 0) {
                String[] found = findJson(after.substring(0, end));
                if (found != null) return found;
            }
        }
        start = t.indexOf("```json");
        if (start >= 0) {
            String after = t.substring(start + 7);
            int end = after.indexOf("```");
            if (end >= 0) {
                String raw = after.substring(0, end).trim();
                if (raw.contains("\"name\"")) {
                    String[] found = findJson(raw);
                    if (found != null) return found;
                }
            }
        }
        String tt = t.trim();
        if (tt.startsWith("{") && tt.endsWith("}") && tt.contains("\"name\"")) {
            String[] found = findJson(tt);
            if (found != null) return found;
        }
        return null;
    }

    private static String[] findJson(String raw) {
        try {
            JSONObject v = new JSONObject(raw.trim());
            String name = v.optString("name", "");
            if (name.isEmpty()) return null;
            JSONObject args = v.optJSONObject("args");
            return new String[]{name, args == null ? "{}" : args.toString()};
        } catch (Exception e) { return null; }
    }

    public static String definitions() {
        return "- read_file {\"path\":string,\"offset\"?:int,\"limit\"?:int} — read a text file (150KB max); offset/limit are 1-based line numbers\n" +
               "- write_file {\"path\":string,\"content\":string} — create or overwrite a file (parent dirs auto-created)\n" +
               "- edit_file {\"path\":string,\"old_string\":string,\"new_string\":string} — replace an exact, unique old_string in a file\n" +
               "- list_dir {\"path\"?:string} — list one directory level with sizes and dir markers\n" +
               "- glob {\"pattern\":string} — e.g. \"src/**/*.rs\" or \"*.md\"\n" +
               "- grep {\"pattern\":string,\"path\"?:string} — case-insensitive text search, recursive, skips .git/node_modules/target/.next\n" +
               "- bash {\"command\":string} — run a shell command (Android sh/toybox); the user may be asked to confirm\n" +
               "- fetch_url {\"url\":string} — GET a URL, returns readable text (HTML stripped, 300KB max)\n" +
               "- skill {\"name\":string} — load a skill's full instructions into context";
    }

    private static String arg(JSONObject args, String k) {
        return args == null ? "" : args.optString(k, "");
    }

    private static File resolvePath(File cwd, String p) {
        File f = new File(p);
        return f.isAbsolute() ? f.getAbsoluteFile() : new File(cwd, p).getAbsoluteFile();
    }

    // ------------------------------------------------------------------ execute

    public static String execute(String name, JSONObject args, Ctx ctx) throws Exception {
        if ("read_file".equals(name)) {
            String p = resolvePath(ctx.cwd, arg(args, "path")).getAbsolutePath();
            File f = new File(p);
            if (!f.exists()) throw new Exception("file not found: " + p);
            long size = f.length();
            if (size > 150000) throw new Exception("file too large (" + size + " bytes) — use offset/limit");
            String content = MaironConfig.readFile(f);
            List<String> lines = new ArrayList<>(Arrays.asList(content.split("\n", -1)));
            if (!lines.isEmpty() && lines.get(lines.size() - 1).isEmpty()) lines.remove(lines.size() - 1);
            int total = lines.size();
            int offset = Math.max(1, args == null ? 1 : args.optInt("offset", 1));
            int limit = Math.max(1, args == null ? 600 : args.optInt("limit", 600));
            if (offset > total) throw new Exception("offset " + offset + " beyond file (" + total + " lines)");
            int end = Math.max(offset, Math.min(offset + limit - 1, total));
            StringBuilder outBuf = new StringBuilder();
            for (int i = offset - 1; i < end; i++) {
                outBuf.append(String.format("%5d", i + 1)).append(" | ").append(lines.get(i)).append('\n');
            }
            return trunc(p + " (showing lines " + offset + "-" + end + " of " + total + "):\n" + outBuf);
        }
        if ("write_file".equals(name)) {
            File p = resolvePath(ctx.cwd, arg(args, "path"));
            String content = arg(args, "content");
            if (content.length() > 800000) throw new Exception("content too large (>800KB)");
            MaironConfig.writeFile(p, content);
            return "wrote " + p.getAbsolutePath() + " (" + content.getBytes(StandardCharsets.UTF_8).length + " bytes)";
        }
        if ("edit_file".equals(name)) {
            File p = resolvePath(ctx.cwd, arg(args, "path"));
            String oldS = arg(args, "old_string"), newS = arg(args, "new_string");
            if (oldS.isEmpty()) throw new Exception("old_string is empty");
            String content;
            try { content = MaironConfig.readFile(p); }
            catch (Exception e) { throw new Exception("cannot read " + p + ": " + e.getMessage()); }
            int hits = countOccurrences(content, oldS);
            if (hits == 0) throw new Exception("old_string not found in file — read the file again and copy the exact text");
            if (hits > 1) throw new Exception("old_string matches " + hits + " places — provide a longer, unique old_string");
            String replaced = content.replaceFirst(Pattern.quote(oldS), Matcher.quoteReplacement(newS));
            MaironConfig.writeFile(p, replaced);
            return "edited " + p.getAbsolutePath();
        }
        if ("list_dir".equals(name)) {
            String p = arg(args, "path");
            File dir = p.isEmpty() ? ctx.cwd : resolvePath(ctx.cwd, p);
            File[] entries = dir.listFiles();
            if (entries == null) throw new Exception(dir.getAbsolutePath() + ": cannot list directory");
            Arrays.sort(entries, (a, b) -> a.getName().compareToIgnoreCase(b.getName()));
            StringBuilder outBuf = new StringBuilder();
            for (File e : entries) {
                if (e.isDirectory()) outBuf.append(e.getName()).append("/\n");
                else outBuf.append(e.getName()).append(" (").append(e.length()).append(" B)\n");
            }
            if (outBuf.length() == 0) outBuf.append("(empty directory)");
            return trunc(dir.getAbsolutePath() + ":\n" + outBuf);
        }
        if ("glob".equals(name)) {
            String pattern = arg(args, "pattern");
            if (pattern.isEmpty()) throw new Exception("pattern is empty");
            List<File> out = collectGlob(ctx.cwd, pattern);
            if (out.isEmpty()) return "no matches for " + pattern;
            StringBuilder sb = new StringBuilder();
            for (int i = 0; i < out.size(); i++) {
                if (i > 0) sb.append('\n');
                sb.append(out.get(i).getAbsolutePath());
            }
            if (out.size() >= 100) sb.append("\n...[more than 100 matches]");
            return trunc(sb.toString());
        }
        if ("grep".equals(name)) {
            String pattern = arg(args, "pattern").toLowerCase();
            if (pattern.isEmpty()) throw new Exception("pattern is empty");
            String p = arg(args, "path");
            File root = p.isEmpty() ? ctx.cwd : resolvePath(ctx.cwd, p);
            List<String> results = new ArrayList<>();
            int[] visited = {0};
            walk(root, visited, new WalkCb() {
                @Override public void onFile(File full) {
                    if (results.size() >= 40) return;
                    long sz = full.length();
                    if (sz > 1000000) return;
                    String content;
                    try { content = MaironConfig.readFile(full); } catch (Exception e) { return; }
                    String[] lines = content.split("\n", -1);
                    for (int i = 0; i < lines.length && results.size() < 40; i++) {
                        if (lines[i].toLowerCase().contains(pattern)) {
                            String line = lines[i].trim();
                            results.add(full.getAbsolutePath() + ":" + (i + 1) + ": " +
                                    (line.length() > 160 ? line.substring(0, 160) : line));
                        }
                    }
                }
            });
            if (results.isEmpty()) return "no matches for \"" + pattern + "\"";
            return trunc(results.size() + " matches:\n" + join(results, "\n"));
        }
        if ("bash".equals(name)) {
            String command = arg(args, "command");
            if (command.trim().isEmpty()) throw new Exception("command is empty");
            String lowered = command.toLowerCase();
            String[] bad = {"rm -rf /", "mkfs", "format c:", "del /f /s /q c:", "shutdown", "diskpart"};
            for (String b : bad) {
                if (lowered.contains(b)) throw new Exception("blocked destructive command (" + b + ")");
            }
            if (ctx.confirmBash && !ctx.yolo && ctx.approver != null) {
                boolean ok = ctx.approver.requestApproval(command);
                if (!ok) throw new Exception("user declined this command — find another way");
            }
            if (ctx.abort.get()) throw new AbortedException();
            ShellResult r = runShell(command, ctx.cwd, ctx.abort);
            String text = r.out;
            if (!r.err.isEmpty()) text += "\n[stderr]\n" + r.err;
            text += "\n[exit code: " + r.code + "]";
            return trunc(text.trim());
        }
        if ("fetch_url".equals(name)) {
            String url = arg(args, "url");
            if (!url.startsWith("http://") && !url.startsWith("https://")) {
                throw new Exception("url must start with http:// or https://");
            }
            HttpURLConnection conn = null;
            try {
                conn = (HttpURLConnection) new URL(url).openConnection();
                conn.setConnectTimeout(25000);
                conn.setReadTimeout(25000);
                conn.setRequestProperty("User-Agent", "Mozilla/5.0 (Android) MAIRON-Code/0.2.0");
                conn.setRequestProperty("Accept", "*/*");
                int status = conn.getResponseCode();
                String ct = conn.getContentType() == null ? "" : conn.getContentType();
                java.io.InputStream in = status >= 400 ? conn.getErrorStream() : conn.getInputStream();
                String raw = in == null ? "" : MaironConfig.readAll(in);
                if (raw.length() > 300000) raw = raw.substring(0, 300000);
                if (ct.contains("html")) return trunc("[HTTP " + status + "]\n" + htmlToText(raw));
                return trunc("[HTTP " + status + "]\n" + raw);
            } catch (Exception e) {
                String m = String.valueOf(e.getMessage() == null ? e : e.getMessage());
                throw new Exception(m.length() > 120 ? m.substring(0, 120) : m);
            } finally {
                if (conn != null) conn.disconnect();
            }
        }
        if ("skill".equals(name)) {
            String sname = arg(args, "name");
            List<Skills.Skill> skills = Skills.discover(ctx.configDir, ctx.cwd);
            Skills.Skill found = null;
            for (Skills.Skill s : skills) if (s.name.equals(sname)) { found = s; break; }
            if (found == null) {
                StringBuilder names = new StringBuilder();
                for (Skills.Skill s : skills) {
                    if (names.length() > 0) names.append(", ");
                    names.append(s.name);
                }
                throw new Exception("skill \"" + sname + "\" not found. Available: " + names);
            }
            return trunc("[SKILL: " + found.name + "]\n" + found.body + "\n[/SKILL]");
        }
        throw new Exception("unknown tool \"" + name + "\"");
    }

    // ------------------------------------------------------------------ shell

    public static class AbortedException extends Exception {
        public AbortedException() { super("aborted"); }
    }

    public static class ShellResult { public int code = -1; public String out = ""; public String err = ""; }

    public static ShellResult runShell(String command, File cwd, AtomicBoolean abort) throws Exception {
        final ShellResult res = new ShellResult();
        ProcessBuilder pb = new ProcessBuilder("/system/bin/sh", "-c", command);
        pb.directory(cwd != null && cwd.exists() ? cwd : null);
        pb.redirectErrorStream(false);
        final Process proc;
        try { proc = pb.start(); }
        catch (Exception e) { res.code = -1; res.err = String.valueOf(e.getMessage()); return res; }
        Thread outT = new Thread(() -> res.out = cap(readStream(proc.getInputStream()), 400000));
        Thread errT = new Thread(() -> res.err = cap(readStream(proc.getErrorStream()), 200000));
        outT.start(); errT.start();
        long start = System.currentTimeMillis();
        boolean killed = false;
        Integer code = null;
        while (true) {
            try {
                code = proc.exitValue();
                break;
            } catch (IllegalThreadStateException stillRunning) {
                if (abort != null && abort.get() && !killed) { proc.destroyForcibly(); killed = true; }
                if (System.currentTimeMillis() - start > 120000) {
                    proc.destroyForcibly();
                    res.code = -2;
                    res.err += "\ncommand timed out after 120s";
                    outT.join(1000); errT.join(1000);
                    return res;
                }
                Thread.sleep(60);
            }
        }
        res.code = code == null ? -1 : code;
        outT.join(2000); errT.join(2000);
        return res;
    }

    private static String cap(String s, int n) {
        return s.length() > n ? s.substring(0, n) : s;
    }

    private static String readStream(java.io.InputStream in) {
        if (in == null) return "";
        try { return MaironConfig.readAll(in); }
        catch (Exception e) { return ""; }
    }

    private static int countOccurrences(String hay, String needle) {
        int count = 0, idx = 0;
        while ((idx = hay.indexOf(needle, idx)) >= 0) { count++; idx += needle.length(); }
        return count;
    }

    private static String join(List<String> list, String sep) {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < list.size(); i++) {
            if (i > 0) sb.append(sep);
            sb.append(list.get(i));
        }
        return sb.toString();
    }

    // ------------------------------------------------------------------ walk / glob

    public interface WalkCb { void onFile(File full); }

    private static final String[] SKIP_DIRS =
            {".git", "node_modules", "target", ".next", "dist", "build", "__pycache__", ".venv", "venv", ".mairon"};

    private static void walk(File root, int[] visited, WalkCb cb) {
        if (visited[0] > 20000) return;
        File[] entries = root.listFiles();
        if (entries == null) return;
        for (File e : entries) {
            visited[0]++;
            if (visited[0] > 20000) return;
            if (e.isDirectory()) {
                String n = e.getName();
                if (n.startsWith(".") || inArray(n, SKIP_DIRS)) continue;
                walk(e, visited, cb);
            } else if (e.isFile()) {
                if (e.getName().startsWith(".")) continue;
                cb.onFile(e);
            }
        }
    }

    private static boolean inArray(String s, String[] arr) {
        for (String a : arr) if (a.equals(s)) return true;
        return false;
    }

    private static List<File> collectGlob(File root, String pattern) {
        String fullPattern = new File(pattern).isAbsolute() ? pattern : root.getAbsolutePath() + "/" + pattern;
        final Pattern regex = globToRegex(fullPattern.replace('\\', '/'));
        final List<File> acc = new ArrayList<>();
        int[] visited = {0};
        walk(root, visited, new WalkCb() {
            @Override public void onFile(File full) {
                if (acc.size() >= 100) return;
                String norm = full.getAbsolutePath().replace('\\', '/');
                if (regex.matcher(norm).matches()) acc.add(full);
            }
        });
        return acc;
    }

    /** supports **, *, ? — case-insensitive like the desktop version */
    static Pattern globToRegex(String pattern) {
        StringBuilder re = new StringBuilder();
        int i = 0;
        while (i < pattern.length()) {
            char c = pattern.charAt(i);
            if (c == '*') {
                if (i + 1 < pattern.length() && pattern.charAt(i + 1) == '*') {
                    re.append(".*");
                    i++;
                    if (i + 1 < pattern.length() && pattern.charAt(i + 1) == '/') i++;
                } else {
                    re.append("[^/\\\\]*");
                }
            } else if (c == '?') {
                re.append("[^/\\\\]");
            } else if ("\\^$.|+()[]{}".indexOf(c) >= 0) {
                re.append('\\').append(c);
            } else if (c == '/') {
                re.append("[/\\\\]");
            } else {
                re.append(c);
            }
            i++;
        }
        return Pattern.compile("^" + re, Pattern.CASE_INSENSITIVE);
    }

    // ------------------------------------------------------------------ html

    public static String htmlToText(String html) {
        String work = String.valueOf(html);
        for (String tag : new String[]{"script", "style"}) {
            try {
                work = work.replaceAll("(?i)<" + tag + "[\\s\\S]*?</" + tag + ">", " ");
                int openIdx = indexIgnoreCase(work, "<" + tag);
                if (openIdx >= 0 && indexIgnoreCase(work.substring(openIdx), "</" + tag) < 0) {
                    work = work.substring(0, openIdx);
                }
            } catch (Exception ignored) {}
        }
        StringBuilder out = new StringBuilder();
        for (int i = 0; i < work.length(); i++) {
            char ch = work.charAt(i);
            if (ch == '<') {
                int close = work.indexOf('>', i);
                if (close < 0) break;
                i = close;
                out.append(' ');
                continue;
            }
            out.append(ch);
        }
        // collapse whitespace (newlines preserved)
        String s = out.toString();
        s = s.replaceAll("[ \\t\\x0B\\f\\r]+", " ").replaceAll(" ?\\n ?", "\n").replaceAll("\n{2,}", "\n");
        return s.trim();
    }

    private static int indexIgnoreCase(String hay, String needle) {
        return hay.toLowerCase().indexOf(needle.toLowerCase());
    }
}
