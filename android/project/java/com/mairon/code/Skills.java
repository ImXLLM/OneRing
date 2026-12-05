package com.mairon.code;

import android.content.Context;
import android.content.res.AssetManager;

import java.io.File;
import java.io.InputStream;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.List;

/** MAIRON Code — skills system (port of skills.js): configDir/skills/<name>/SKILL.md + cwd/.mairon/skills/<name>/SKILL.md */
public final class Skills {
    public static class Skill {
        public final String name, desc, body, path;
        public Skill(String name, String desc, String body, String path) {
            this.name = name; this.desc = desc; this.body = body; this.path = path;
        }
    }

    private Skills() {}

    public static Skill parseSkillFile(File p) {
        String content;
        try { content = MaironConfig.readFile(p); } catch (Exception e) { return null; }
        String name = "", desc = "";
        int bodyStart = 0;
        if (content.startsWith("---")) {
            int end = content.substring(3).indexOf("---");
            if (end >= 0) {
                String front = content.substring(3, 3 + end);
                for (String raw : front.split("\r?\n")) {
                    String line = raw.trim();
                    if (line.startsWith("name:")) {
                        name = unq(line.substring(5).trim());
                    } else if (line.startsWith("description:")) {
                        desc = unq(line.substring(12).trim());
                    }
                }
                bodyStart = 3 + end + 3;
            }
        }
        if (name.isEmpty()) {
            File parent = p.getParentFile();
            name = parent == null ? "" : parent.getName();
        }
        if (name.isEmpty()) return null;
        if (desc.isEmpty()) desc = "(no description)";
        String body = content.length() > bodyStart ? content.substring(bodyStart).trim() : "";
        return new Skill(name, desc, body, p.getAbsolutePath());
    }

    private static String unq(String s) {
        if (s.length() >= 2 && ((s.startsWith("\"") && s.endsWith("\"")) || (s.startsWith("'") && s.endsWith("'")))) {
            return s.substring(1, s.length() - 1);
        }
        return s;
    }

    /** global ~/.mairon/skills first, then project <cwd>/.mairon/skills (project wins). */
    public static List<Skill> discover(File configDir, File cwd) {
        List<File> roots = new ArrayList<>();
        File global = new File(configDir, "skills");
        if (global.exists()) roots.add(global);
        if (cwd != null) {
            File proj = new File(cwd, ".mairon/skills");
            if (proj.exists()) roots.add(proj);
        }
        List<Skill> out = new ArrayList<>();
        for (File root : roots) {
            File[] entries = root.listFiles();
            if (entries == null) continue;
            for (File e : entries) {
                if (!e.isDirectory()) continue;
                File f = new File(e, "SKILL.md");
                if (!f.exists()) continue;
                Skill s = parseSkillFile(f);
                if (s == null) continue;
                for (int i = 0; i < out.size(); i++) {
                    if (out.get(i).name.equals(s.name)) { out.remove(i); break; }
                }
                out.add(s);
            }
        }
        Collections.sort(out, new Comparator<Skill>() {
            @Override public int compare(Skill a, Skill b) { return a.name.compareTo(b.name); }
        });
        return out;
    }

    /** Copy bundled skills from APK assets to .mairon/skills/ on first run (never overwrites). */
    public static void installBundled(Context ctx) {
        try {
            AssetManager am = ctx.getAssets();
            File base = new File(MaironConfig.configDir(ctx), "skills");
            String[] names = am.list("skills-bundle");
            if (names == null) return;
            for (String name : names) {
                String assetPath = "skills-bundle/" + name + "/SKILL.md";
                try {
                    InputStream is = am.open(assetPath);
                    File target = new File(base, name + "/SKILL.md");
                    if (target.exists()) { try { is.close(); } catch (Exception ignored) {} continue; }
                    MaironConfig.copy(is, target);
                } catch (Exception ignored) {}
            }
        } catch (Exception ignored) { /* non-fatal */ }
    }
}
