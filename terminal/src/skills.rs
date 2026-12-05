use serde::{Deserialize};
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Skill {
    pub name: String,
    pub desc: String,
    pub body: String,
}

#[derive(Deserialize, Default)]
struct Frontmatter {
    #[serde(default)]
    name: String,
    #[serde(default)]
    description: String,
}

fn parse_skill_file(path: &PathBuf) -> Option<Skill> {
    let content = std::fs::read_to_string(path).ok()?;
    let mut fm = Frontmatter::default();
    let mut body_start = 0;
    if content.starts_with("---") {
        if let Some(end) = content[3..].find("---") {
            let front = &content[3..3 + end];
            for line in front.lines() {
                let line = line.trim();
                if let Some(v) = line.strip_prefix("name:") {
                    fm.name = v.trim().trim_matches('"').to_string();
                } else if let Some(v) = line.strip_prefix("description:") {
                    fm.description = v.trim().trim_matches('"').to_string();
                }
            }
            body_start = 3 + end + 3;
        }
    }
    if fm.name.is_empty() {
        fm.name = path
            .parent()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
    }
    if fm.name.is_empty() {
        return None;
    }
    if fm.description.is_empty() {
        fm.description = "(no description)".into();
    }
    Some(Skill {
        name: fm.name,
        desc: fm.description,
        body: content[body_start..].trim().to_string(),
    })
}

/// Discover skills: global ~/.mairon/skills/*/SKILL.md + project ./.mairon/skills/*/SKILL.md
pub fn discover() -> Vec<Skill> {
    let mut out: Vec<Skill> = Vec::new();
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(d) = crate::config::config_dir().join("skills").canonicalize().ok() {
        roots.push(d);
    }
    let proj = PathBuf::from(".mairon").join("skills");
    if proj.exists() {
        if let Ok(d) = proj.canonicalize() {
            roots.push(d);
        }
    }
    for root in roots {
        if let Ok(rd) = std::fs::read_dir(&root) {
            for e in rd.filter_map(|e| e.ok()) {
                let f = e.path().join("SKILL.md");
                if f.exists() {
                    if let Some(s) = parse_skill_file(&f) {
                        out.retain(|x| x.name != s.name);
                        out.push(s);
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Bundled skills shipped inside the binary (embedded at compile time).
pub const BUNDLED: &[(&str, &str)] = &[
    ("docx-report", include_str!("../skills/docx-report/SKILL.md")),
    ("xlsx-data", include_str!("../skills/xlsx-data/SKILL.md")),
    ("pdf-doc", include_str!("../skills/pdf-doc/SKILL.md")),
    ("pptx-deck", include_str!("../skills/pptx-deck/SKILL.md")),
    ("charts", include_str!("../skills/charts/SKILL.md")),
    ("web-research", include_str!("../skills/web-research/SKILL.md")),
    ("skill-template", include_str!("../skills/skill-template/SKILL.md")),
];

/// Write bundled skills to ~/.mairon/skills/ on first run (never overwrites).
pub fn install_bundled() {
    let base = crate::config::config_dir().join("skills");
    for (dir, content) in BUNDLED {
        let target = base.join(dir).join("SKILL.md");
        if !target.exists() {
            if let Some(parent) = target.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(&target, content);
        }
    }
    // default global memory
    let memory = crate::config::config_dir().join("MAIRON.md");
    if !memory.exists() {
        let _ = std::fs::write(&memory, include_str!("../MAIRON.md"));
    }
}
