use serde_json::Value;
use std::io::Write as _;
use std::path::{Path, PathBuf};

pub struct ToolCtx {
    pub cwd: PathBuf,
    pub confirm_bash: bool,
    pub yolo: bool,
    pub interactive: bool,
}

pub const MAX_RESULT: usize = 8000;

/// Extract a tool call from a model reply.
/// Recognized forms:
///   ```tool\n{"name":"x","args":{...}}\n```
///   ```tool json\n{...}\n```
///   bare JSON object starting with { and containing "name"
pub fn parse_tool_block(text: &str) -> Option<(String, Value)> {
    let find_json = |raw: &str| -> Option<(String, Value)> {
        let trimmed = raw.trim();
        let v: Value = serde_json::from_str(trimmed).ok()?;
        let name = v.get("name")?.as_str()?.to_string();
        if name.is_empty() {
            return None;
        }
        let args = v.get("args").cloned().unwrap_or(serde_json::json!({}));
        Some((name, args))
    };

    // fenced ```tool block (first occurrence)
    if let Some(start) = text.find("```tool") {
        let after = &text[start + 7..];
        let after = after.strip_prefix("json").unwrap_or(after);
        let after = after.strip_prefix("jsonc").unwrap_or(after);
        if let Some(end) = after.find("```") {
            if let Some(found) = find_json(&after[..end]) {
                return Some(found);
            }
        }
    }
    // fenced ```json block containing a tool call
    if let Some(start) = text.find("```json") {
        let after = &text[start + 7..];
        if let Some(end) = after.find("```") {
            let raw = after[..end].trim();
            if raw.contains("\"name\"") {
                if let Some(found) = find_json(raw) {
                    return Some(found);
                }
            }
        }
    }
    // bare JSON object as the whole reply
    let t = text.trim();
    if t.starts_with('{') && t.ends_with('}') && t.contains("\"name\"") {
        return find_json(t);
    }
    None
}

pub fn definitions() -> &'static str {
    r#"- read_file {"path":string,"offset"?:int,"limit"?:int} — read a text file (150KB max); offset/limit are 1-based line numbers
- write_file {"path":string,"content":string} — create or overwrite a file (parent dirs auto-created)
- edit_file {"path":string,"old_string":string,"new_string":string} — replace an exact, unique old_string in a file
- list_dir {"path"?:string} — list one directory level with sizes and dir markers
- glob {"pattern":string} — e.g. "src/**/*.rs" or "*.md"
- grep {"pattern":string,"path"?:string} — case-insensitive text search, recursive, skips .git/node_modules/target/.next
- bash {"command":string} — run a shell command (PowerShell on Windows); the user may be asked to confirm
- fetch_url {"url":string} — GET a URL, returns readable text (HTML stripped, 300KB max)
- skill {"name":string} — load a skill's full instructions into context"#
}

fn trunc(s: String) -> String {
    if s.len() <= MAX_RESULT {
        s
    } else {
        let mut out: String = s.chars().take(MAX_RESULT).collect();
        out.push_str("\n...[truncated]");
        out
    }
}

fn resolve(cwd: &Path, p: &str) -> PathBuf {
    let path = Path::new(p);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        cwd.join(path)
    }
}

pub async fn execute(name: &str, args: &Value, ctx: &ToolCtx) -> Result<String, String> {
    let arg = |k: &str| -> String {
        args.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string()
    };
    match name {
        "read_file" => {
            let path = resolve(&ctx.cwd, &arg("path"));
            if !path.exists() {
                return Err(format!("file not found: {}", path.display()));
            }
            let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
            if meta.len() > 150_000 {
                return Err(format!("file too large ({} bytes) — use offset/limit", meta.len()));
            }
            let content = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
            let lines: Vec<&str> = content.lines().collect();
            let total = lines.len();
            let offset = args.get("offset").and_then(|v| v.as_u64()).unwrap_or(1).max(1) as usize;
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(600).max(1) as usize;
            if offset > total {
                return Err(format!(
                    "offset {} beyond file ({} lines) — file has {} lines",
                    offset, total, total
                ));
            }
            let end = ((offset + limit - 1).min(total)).max(offset);
            let mut out = String::new();
            for (i, l) in lines[offset - 1..end].iter().enumerate() {
                out.push_str(&format!("{:>5} | {}\n", offset + i, l));
            }
            Ok(trunc(format!(
                "{} (showing lines {}-{} of {}):\n{}",
                path.display(),
                offset,
                end,
                total,
                out
            )))
        }
        "write_file" => {
            let path = resolve(&ctx.cwd, &arg("path"));
            let content = arg("content");
            if content.len() > 800_000 {
                return Err("content too large (>800KB)".into());
            }
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::write(&path, &content).map_err(|e| e.to_string())?;
            Ok(format!("wrote {} ({} bytes)", path.display(), content.len()))
        }
        "edit_file" => {
            let path = resolve(&ctx.cwd, &arg("path"));
            let old = arg("old_string");
            let new = arg("new_string");
            if old.is_empty() {
                return Err("old_string is empty".into());
            }
            let content = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
            let hits = content.matches(&old).count();
            if hits == 0 {
                return Err("old_string not found in file — read the file again and copy the exact text".into());
            }
            if hits > 1 {
                return Err(format!(
                    "old_string matches {} places — provide a longer, unique old_string",
                    hits
                ));
            }
            let updated = content.replacen(&old, &new, 1);
            std::fs::write(&path, &updated).map_err(|e| e.to_string())?;
            Ok(format!("edited {}", path.display()))
        }
        "list_dir" => {
            let p = arg("path");
            let path = if p.is_empty() { ctx.cwd.clone() } else { resolve(&ctx.cwd, &p) };
            let mut entries: Vec<_> = std::fs::read_dir(&path)
                .map_err(|e| format!("{}: {}", path.display(), e))?
                .filter_map(|e| e.ok())
                .collect();
            entries.sort_by_key(|e| e.file_name());
            let mut out = String::new();
            for e in &entries {
                let name = e.file_name().to_string_lossy().to_string();
                if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    out.push_str(&format!("{name}/\n"));
                } else {
                    let sz = e.metadata().map(|m| m.len()).unwrap_or(0);
                    out.push_str(&format!("{name} ({sz} B)\n"));
                }
            }
            if out.is_empty() {
                out.push_str("(empty directory)");
            }
            Ok(trunc(format!("{}:\n{}", path.display(), out)))
        }
        "glob" => {
            let pattern = arg("pattern");
            if pattern.is_empty() {
                return Err("pattern is empty".into());
            }
            let full = if Path::new(&pattern).is_absolute() {
                pattern.clone()
            } else {
                format!("{}/{}", ctx.cwd.display(), pattern)
            };
            let mut out = Vec::new();
            for entry in glob::glob(&full).map_err(|e| e.to_string())? {
                match entry {
                    Ok(p) => out.push(p.display().to_string()),
                    Err(_) => continue,
                }
                if out.len() >= 100 {
                    out.push("...[more than 100 matches]".into());
                    break;
                }
            }
            if out.is_empty() {
                Ok(format!("no matches for {pattern}"))
            } else {
                Ok(trunc(out.join("\n")))
            }
        }
        "grep" => {
            let pattern = arg("pattern").to_lowercase();
            if pattern.is_empty() {
                return Err("pattern is empty".into());
            }
            let p = arg("path");
            let root = if p.is_empty() { ctx.cwd.clone() } else { resolve(&ctx.cwd, &p) };
            let mut results = Vec::new();
            let mut visited = 0usize;
            walk_grep(&root, &pattern, &mut results, &mut visited);
            if results.is_empty() {
                Ok(format!("no matches for \"{pattern}\""))
            } else {
                Ok(trunc(format!("{} matches:\n{}", results.len(), results.join("\n"))))
            }
        }
        "bash" => {
            let command = arg("command");
            if command.trim().is_empty() {
                return Err("command is empty".into());
            }
            let lowered = command.to_lowercase();
            for bad in ["rm -rf /", "mkfs", "format c:", "del /f /s /q c:", "shutdown", "diskpart"] {
                if lowered.contains(bad) {
                    return Err(format!("blocked destructive command ({bad})"));
                }
            }
            if ctx.confirm_bash && !ctx.yolo {
                if !ctx.interactive {
                    return Err(
                        "non-interactive session: shell commands need --yolo. Use file tools instead."
                            .into(),
                    );
                }
                print!("\u{1b}[33m[confirm] run: {command} ? (y/N) \u{1b}[0m");
                std::io::stdout().flush().ok();
                let mut ans = String::new();
                std::io::stdin().read_line(&mut ans).map_err(|e| e.to_string())?;
                let ans = ans.trim().to_lowercase();
                if ans != "y" && ans != "yes" {
                    return Err("user declined this command — find another way".into());
                }
            }
            #[cfg(target_os = "windows")]
            let mut cmd = {
                let mut c = tokio::process::Command::new("powershell");
                c.args(["-NoProfile", "-NonInteractive", "-Command", &command]);
                c
            };
            #[cfg(not(target_os = "windows"))]
            let mut cmd = {
                let mut c = tokio::process::Command::new("sh");
                c.arg("-c").arg(&command);
                c
            };
            cmd.current_dir(&ctx.cwd).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
            let out = tokio::time::timeout(std::time::Duration::from_secs(120), cmd.output())
                .await
                .map_err(|_| "command timed out after 120s".to_string())?
                .map_err(|e| e.to_string())?;
            let mut text = String::new();
            if !out.stdout.is_empty() {
                text.push_str(&String::from_utf8_lossy(&out.stdout));
            }
            if !out.stderr.is_empty() {
                text.push_str(&format!("\n[stderr]\n{}", String::from_utf8_lossy(&out.stderr)));
            }
            text.push_str(&format!("\n[exit code: {}]", out.status.code().unwrap_or(-1)));
            Ok(trunc(text.trim().to_string()))
        }
        "fetch_url" => {
            let url = arg("url");
            if !url.starts_with("http://") && !url.starts_with("https://") {
                return Err("url must start with http:// or https://".into());
            }
            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(25))
                .build()
                .map_err(|e| e.to_string())?;
            let resp = client.get(&url).send().await.map_err(|e| e.to_string())?;
            let status = resp.status();
            let ct = resp
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_string();
            let body = resp.bytes().await.map_err(|e| e.to_string())?;
            let mut raw = String::from_utf8_lossy(&body).to_string();
            if raw.len() > 300_000 {
                raw = raw.chars().take(300_000).collect();
            }
            if ct.contains("html") {
                Ok(trunc(format!("[HTTP {status}]\n{}", html_to_text(&raw))))
            } else {
                Ok(trunc(format!("[HTTP {status}]\n{raw}")))
            }
        }
        "skill" => {
            let sname = arg("name");
            let skills = crate::skills::discover();
            match skills.iter().find(|s| s.name == sname) {
                Some(s) => Ok(trunc(format!(
                    "[SKILL: {}]\n{}\n[/SKILL]",
                    s.name, s.body
                ))),
                None => Err(format!(
                    "skill \"{sname}\" not found. Available: {}",
                    skills.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(", ")
                )),
            }
        }
        other => Err(format!("unknown tool \"{other}\"")),
    }
}

fn walk_grep(root: &Path, pattern: &str, results: &mut Vec<String>, visited: &mut usize) {
    if *visited > 20_000 || results.len() >= 40 {
        return;
    }
    let skip = [
        ".git", "node_modules", "target", ".next", "dist", "build",
        "__pycache__", ".venv", "venv", ".mairon",
    ];
    let Ok(rd) = std::fs::read_dir(root) else { return };
    for e in rd.filter_map(|e| e.ok()) {
        *visited += 1;
        let path = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            if name.starts_with('.') || skip.contains(&name.as_str()) {
                continue;
            }
            walk_grep(&path, pattern, results, visited);
        } else if ft.is_file() {
            if name.starts_with('.') {
                continue;
            }
            let sz = e.metadata().map(|m| m.len()).unwrap_or(0);
            if sz > 1_000_000 {
                continue;
            }
            if let Ok(content) = std::fs::read_to_string(&path) {
                for (i, line) in content.lines().enumerate() {
                    if line.to_lowercase().contains(pattern) {
                        results.push(format!(
                            "{}:{}: {}",
                            path.display(),
                            i + 1,
                            line.trim().chars().take(160).collect::<String>()
                        ));
                        if results.len() >= 40 {
                            return;
                        }
                    }
                }
            }
        }
    }
}

fn html_to_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len() / 2);
    let bytes = html.as_bytes();
    let mut i = 0;
    // strip <script>/<style> blocks first
    let mut work = html.to_string();
    for tag in ["script", "style"] {
        while let Some(start) = work.to_lowercase().find(&format!("<{tag}")) {
            let Some(end_rel) = work[start..].to_lowercase().find(&format!("</{tag}>")) else {
                break;
            };
            let end = start + end_rel + format!("</{tag}>").len();
            work.replace_range(start..end, " ");
        }
    }
    let lower = work.to_lowercase();
    let wb = work.as_bytes();
    let lb = lower.as_bytes();
    while i < wb.len() {
        if wb[i] == b'<' {
            if let Some(close) = lower[i..].find('>') {
                i += close + 1;
                out.push(' ');
                continue;
            }
            break;
        }
        let _ = bytes;
        out.push(wb[i] as char);
        i += 1;
    }
    let _ = lb;
    // collapse whitespace
    let mut clean = String::with_capacity(out.len());
    let mut prev_space = false;
    for ch in out.chars() {
        if ch.is_whitespace() {
            if !prev_space {
                clean.push(if ch == '\n' { '\n' } else { ' ' });
            }
            prev_space = true;
        } else {
            clean.push(ch);
            prev_space = false;
        }
    }
    clean.trim().to_string()
}
