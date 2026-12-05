mod agent;
mod config;
mod llm;
mod skills;
mod tools;

use agent::Agent;
use llm::ChatMessage;
use std::io::{BufRead, IsTerminal, Write};
use std::path::PathBuf;
use tools::ToolCtx;

const VERSION: &str = "0.1.0";

fn print_banner(cfg: &config::Config, lanes: &[llm::Lane]) {
    println!();
    println!("\u{1b}[1;35m  __  __             _  ___ ___ \u{1b}[0m");
    println!("\u{1b}[1;35m |  \\/  | __ _ _ __ /\\|/ _ \\__ |\u{1b}[0m   \u{1b}[1m{} v{}\u{1b}[0m", cfg.agent.name, VERSION);
    println!("\u{1b}[1;35m | |\\/| |/ _` | '__/ _ \\ (_) / /\u{1b}[0m   personal coding agent");
    println!("\u{1b}[1;35m |_|  |_|\\__,_|_|  \\___/\\___/_|\u{1b}[0m   keyless: {} lane(s) ready", lanes.len());
    println!();
    println!("  \u{1b}[90m/help  /skills  /models  /new  /resume  /config  /exit\u{1b}[0m");
    println!("  \u{1b}[90mtype your task in any language. Ctrl+C twice to exit.\u{1b}[0m");
    println!();
}

fn help_text() -> String {
    String::from(
        "Commands:\n  \
        /help            this text\n  \
        /skills          list installed skills\n  \
        /skill <name>    print a skill's full content\n  \
        /models          show LLM lanes and order\n  \
        /new             start a fresh session\n  \
        /resume          restore last session\n  \
        /config          show active configuration\n  \
        /exit            quit (session is saved)\n\n\
        Usage:\n  \
        mairon                     interactive REPL\n  \
        mairon -p \"task\"           one-shot agent run\n  \
        mairon chat \"question\"     quick chat, no tools\n  \
        Flags: --yolo  --cwd <dir>  --model <id>\n\n\
        Personalization:\n  \
        ~/.mairon/config.toml      agent name, language, lanes, own API key\n  \
        ~/.mairon/MAIRON.md        global memory (always in context)\n  \
        ./MAIRON.md                project memory (always in context)\n  \
        ~/.mairon/skills/*/SKILL.md  your skills",
    )
}

fn session_path() -> PathBuf {
    config::config_dir().join("sessions").join("latest.json")
}

fn save_session(history: &[ChatMessage]) {
    let p = session_path();
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string(history) {
        let _ = std::fs::write(&p, json);
    }
}

fn load_session() -> Option<Vec<ChatMessage>> {
    let p = session_path();
    let json = std::fs::read_to_string(p).ok()?;
    serde_json::from_str(&json).ok()
}

struct Args {
    one_shot: Option<String>,
    chat_only: Option<String>,
    yolo: bool,
    cwd: Option<String>,
    model: Option<String>,
    list_skills: bool,
    version: bool,
}

fn parse_args() -> Args {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let mut a = Args {
        one_shot: None,
        chat_only: None,
        yolo: false,
        cwd: None,
        model: None,
        list_skills: false,
        version: false,
    };
    #[derive(PartialEq)]
    enum Mode { None, Prompt, Chat }
    let mut mode = if raw.first().map(|s| s.as_str()) == Some("chat") { Mode::Chat } else { Mode::None };
    let mut prompt_parts: Vec<String> = Vec::new();
    let mut chat_parts: Vec<String> = Vec::new();
    let mut i = 0;
    while i < raw.len() {
        match raw[i].as_str() {
            "-p" | "--prompt" => mode = Mode::Prompt,
            "chat" if i == 0 => mode = Mode::Chat,
            "--yolo" => a.yolo = true,
            "--cwd" => { i += 1; a.cwd = raw.get(i).cloned(); }
            "--model" => { i += 1; a.model = raw.get(i).cloned(); }
            "--skills" => a.list_skills = true,
            "-V" | "--version" => a.version = true,
            other => match mode {
                Mode::Prompt => prompt_parts.push(other.to_string()),
                Mode::Chat => chat_parts.push(other.to_string()),
                Mode::None => {}
            },
        }
        i += 1;
    }
    let join = |v: &[String]| v.join(" ").trim().to_string();
    let used_chat = raw.first().map(|s| s.as_str()) == Some("chat");
    let used_prompt = raw.iter().any(|s| s == "-p" || s == "--prompt");
    a.chat_only = if used_chat { Some(join(&chat_parts)) } else { None };
    a.one_shot = if used_prompt { Some(join(&prompt_parts)) } else { None };
    a
}

#[tokio::main]
async fn main() {
    let args = parse_args();
    if args.version {
        println!("mairon-code v{VERSION}");
        return;
    }

    let mut cfg = config::load_or_create();
    skills::install_bundled();

    if let Some(id) = &args.model {
        if let Some(l) = llm::lane_by_id(id) {
            cfg.cascade.order = vec![id.clone()];
            let _ = l; // validated
        } else {
            eprintln!("unknown lane id \"{id}\". ids: ernie-flash, nemotron-super, nemotron-ultra, gpt-oss-120b, qwen-ovh");
            std::process::exit(1);
        }
    }

    if args.list_skills {
        for s in skills::discover() {
            println!("{:16} — {}", s.name, s.desc);
        }
        return;
    }

    if let Some(dir) = &args.cwd {
        if std::env::set_current_dir(dir).is_err() {
            eprintln!("cannot cd to {dir}");
            std::process::exit(1);
        }
    }

    let agent_cfg_name = cfg.agent.name.clone();
    let lanes = llm::build_lanes(&cfg.cascade.order, &cfg.provider);
    let interactive = std::io::stdin().is_terminal();

    // one-shot chat (no tools)
    if let Some(q) = args.chat_only {
        if q.is_empty() {
            eprintln!("usage: mairon chat \"question\"");
            std::process::exit(1);
        }
        let sys = format!(
            "You are {name}, a helpful assistant. Answer in the user's language. Be concise.",
            name = agent_cfg_name
        );
        let hist = vec![ChatMessage::new("user", &q)];
        let on_delta = |d: &str| {
            print!("{d}");
            std::io::stdout().flush().ok();
        };
        match llm::complete(&reqwest::Client::new(), &lanes, &sys, &hist, cfg.agent.max_tokens, false, &on_delta).await {
            Ok((_, _)) => println!(),
            Err(e) => {
                eprintln!("\n[error] {e}");
                std::process::exit(2);
            }
        }
        return;
    }

    let mut ag = Agent::new(cfg.clone());

    // one-shot agent task
    if let Some(task) = args.one_shot.clone() {
        if task.is_empty() {
            eprintln!("usage: mairon -p \"task\"");
            std::process::exit(1);
        }
        let ctx = ToolCtx {
            cwd: std::env::current_dir().unwrap_or_default(),
            confirm_bash: cfg.agent.confirm_bash,
            yolo: args.yolo,
            interactive,
        };
        if let Err(e) = ag.run_turn(&task, &ctx, true).await {
            eprintln!("\n[error] {e}");
            std::process::exit(2);
        }
        println!();
        return;
    }

    // REPL
    print_banner(&cfg, &lanes);
    let ctx = ToolCtx {
        cwd: std::env::current_dir().unwrap_or_default(),
        confirm_bash: cfg.agent.confirm_bash,
        yolo: args.yolo,
        interactive,
    };

    let stdin = std::io::stdin();
    let mut lines = stdin.lock().lines();
    loop {
        print!("\u{1b}[1;36m{}>\u{1b}[0m ", "mairon");
        std::io::stdout().flush().ok();
        let Some(Ok(line)) = lines.next() else { break };
        let input = line.trim().to_string();
        if input.is_empty() {
            continue;
        }

        if input.starts_with('/') {
            let mut parts = input.splitn(2, ' ');
            let cmd = parts.next().unwrap_or("");
            let rest = parts.next().unwrap_or("").trim().to_string();
            match cmd {
                "/help" => println!("{}", help_text()),
                "/exit" | "/quit" | "/q" => break,
                "/new" => {
                    ag.history.clear();
                    save_session(&ag.history);
                    println!("[new session]");
                }
                "/resume" => match load_session() {
                    Some(h) => {
                        ag.history = h;
                        println!("[restored {} messages]", ag.history.len());
                    }
                    None => println!("[no saved session]"),
                },
                "/skills" => {
                    let sk = skills::discover();
                    if sk.is_empty() {
                        println!("(no skills installed)");
                    }
                    for s in sk {
                        println!("{:16} — {}", s.name, s.desc);
                    }
                }
                "/skill" => {
                    if rest.is_empty() {
                        println!("usage: /skill <name>");
                    } else {
                        let all = skills::discover();
                        match all.iter().find(|s| s.name == rest) {
                            Some(s) => println!("\u{1b}[90m{}\u{1b}[0m", s.body),
                            None => println!("skill \"{rest}\" not found"),
                        }
                    }
                }
                "/models" => {
                    for (i, l) in ag.lanes.iter().enumerate() {
                        println!("{}. {:18} {}", i + 1, l.name, l.model);
                    }
                }
                "/config" => {
                    println!("name: {}", ag.cfg.agent.name);
                    println!("language: {}", ag.cfg.agent.language);
                    println!("confirm_bash: {}", ag.cfg.agent.confirm_bash);
                    println!("max_steps: {}", ag.cfg.agent.max_steps);
                    println!("lanes: {}", ag.lanes.iter().map(|l| l.name.clone()).collect::<Vec<_>>().join(", "));
                }
                other => println!("unknown command {other} — /help"),
            }
            continue;
        }

        match ag.run_turn(&input, &ctx, false).await {
            Ok(()) => {
                println!();
                save_session(&ag.history);
            }
            Err(e) => {
                println!("\u{1b}[31m[error] {e}\u{1b}[0m");
            }
        }
    }
    save_session(&ag.history);
    println!("[session saved — bye]");
}
