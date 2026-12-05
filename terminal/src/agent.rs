use crate::config::Config;
use crate::llm::{self, ChatMessage};
use crate::tools::{self, ToolCtx};

pub struct Agent {
    pub cfg: Config,
    pub lanes: Vec<llm::Lane>,
    pub client: reqwest::Client,
    pub history: Vec<ChatMessage>,
}

/// Days-since-epoch to (y, m, d) — Howard Hinnant's civil_from_days.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (y, m, d) = civil_from_days(secs / 86_400);
    format!("{y:04}-{m:02}-{d:02}")
}

fn read_if_small(path: &std::path::Path, cap: usize) -> Option<String> {
    let content = std::fs::read_to_string(path).ok()?;
    if content.len() > cap {
        return Some(content.chars().take(cap).collect::<String>() + "\n...[truncated]");
    }
    Some(content)
}

impl Agent {
    pub fn new(cfg: Config) -> Self {
        let lanes = llm::build_lanes(&cfg.cascade.order, &cfg.provider);
        let client = reqwest::Client::builder()
            .connect_timeout(std::time::Duration::from_secs(20))
            .build()
            .expect("http client");
        Agent { cfg, lanes, client, history: Vec::new() }
    }

    fn memory_blocks(&self) -> String {
        let mut blocks = String::new();
        if let Some(g) = read_if_small(&crate::config::config_dir().join("MAIRON.md"), 4000) {
            blocks.push_str(&format!("### Global memory (~/.mairon/MAIRON.md)\n{}\n", g));
        }
        if let Some(p) = read_if_small(&std::path::Path::new("MAIRON.md"), 4000) {
            blocks.push_str(&format!("### Project memory ({})\n{}\n", "./MAIRON.md", p));
        }
        if blocks.is_empty() {
            "(none yet — the user can create MAIRON.md files)".into()
        } else {
            blocks
        }
    }

    pub fn build_system_prompt(&self) -> String {
        let cwd = std::env::current_dir()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| ".".into());
        let os = if cfg!(target_os = "windows") {
            "Windows"
        } else if cfg!(target_os = "macos") {
            "macOS"
        } else {
            "Linux"
        };
        let skills = crate::skills::discover();
        let skill_list = if skills.is_empty() {
            "(none installed)".to_string()
        } else {
            skills
                .iter()
                .map(|s| format!("- {} — {}", s.name, s.desc))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let lang = match self.cfg.agent.language.as_str() {
            "fa" => "Always answer in Persian (Farsi).",
            "en" => "Always answer in English.",
            _ => "Answer in the user's language (Persian input => fluent Persian).",
        };

        format!(
r#"You are {name} — the user's personal coding agent running locally on their machine (a Claude Code style terminal agent).
Your tools REALLY execute on this machine. Never pretend to run a tool, never invent results.

Machine: {os} | Working directory: {cwd} | Today: {date}
{lang}
Code, identifiers and file paths stay in English. Keep answers tight and practical.

## Tool protocol (VERY IMPORTANT)
When you need to act, output ONE fenced block and then STOP — no words after it:
```tool
{{"name":"read_file","args":{{"path":"src/main.rs"}}}}
```
The engine executes it and sends back a message starting with [TOOL RESULT].
Then continue: either output one more tool block, or give your final plain-text answer (no tool block inside).
Rules: exactly ONE tool block per message. JSON only inside the block. If no tool is needed, just answer.
If a tool fails, read the error, adjust, and retry differently — do not repeat the same call.

## Tools
{defs}

## Skills (reusable instruction packs)
When a task clearly matches a skill below, FIRST load it via {{"name":"skill","args":{{"name":"<id>"}}}}, then follow it.
{skill_list}

## Memory
{memory}

## Style
- Act, then report briefly: what you did, where, and what the user should do next.
- For multi-file work, start with list_dir/glob to see the project.
- read_file before edit_file; old_string must match exactly and uniquely.
- Never run destructive shell commands. Prefer safe alternatives.
- When the task is complete, stop calling tools and give the final answer."#,
            name = self.cfg.agent.name,
            os = os,
            cwd = cwd,
            date = today(),
            lang = lang,
            defs = tools::definitions(),
            skill_list = skill_list,
            memory = self.memory_blocks(),
        )
    }

    /// One user turn: stream the answer, run the tool loop. Returns nothing (prints live).
    pub async fn run_turn(&mut self, user_input: &str, ctx: &ToolCtx, quiet_lanes: bool) -> Result<(), String> {
        self.history.push(ChatMessage::new("user", user_input));
        self.trim_history();

        for _step in 0..self.cfg.agent.max_steps {
            let system = self.build_system_prompt();
            let history = self.history.clone();
            let print_delta = |d: &str| {
                use std::io::Write;
                print!("{d}");
                std::io::stdout().flush().ok();
            };

            let (text, lane_name) = llm::complete(
                &self.client,
                &self.lanes,
                &system,
                &history,
                self.cfg.agent.max_tokens,
                quiet_lanes,
                &print_delta,
            )
            .await?;
            println!(); // end streamed line
            let _ = &lane_name;

            self.history.push(ChatMessage::new("assistant", &text));

            match tools::parse_tool_block(&text) {
                None => return Ok(()), // final answer
                Some((tname, args)) => {
                    println!(
                        "\u{1b}[36m> tool: {tname} {}\u{1b}[0m",
                        serde_json::to_string(&args).unwrap_or_default().chars().take(120).collect::<String>()
                    );
                    let result = tools::execute(&tname, &args, ctx).await;
                    let payload = match result {
                        Ok(ok) => format!("[TOOL RESULT] {tname}: success\n{ok}\n[/TOOL RESULT]"),
                        Err(e) => format!("[TOOL RESULT] {tname}: ERROR\n{e}\n[/TOOL RESULT]"),
                    };
                    self.history.push(ChatMessage::new(
                        "user",
                        payload,
                    ));
                }
            }
        }
        // max steps reached — one more call, tools disabled by instruction
        let system = format!(
            "{}\n\nNOTE: step limit reached. Give your final answer NOW without any tool block.",
            self.build_system_prompt()
        );
        let history = self.history.clone();
        let print_delta = |d: &str| {
            use std::io::Write;
            print!("{d}");
            std::io::stdout().flush().ok();
        };
        let (text, _) = llm::complete(&self.client, &self.lanes, &system, &history, self.cfg.agent.max_tokens, quiet_lanes, &print_delta).await?;
        println!();
        self.history.push(ChatMessage::new("assistant", &text));
        Ok(())
    }

    fn trim_history(&mut self) {
        // keep system out (system is rebuilt each call); cap at 50 messages
        if self.history.len() > 50 {
            let drop = self.history.len() - 50;
            self.history.drain(0..drop);
        }
        // hard cap single message length
        for m in self.history.iter_mut() {
            if m.content.len() > 24_000 {
                m.content = m.content.chars().take(24_000).collect::<String>() + "\n...[truncated]";
            }
        }
    }
}
