use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentCfg {
    #[serde(default = "d_name")]
    pub name: String,
    #[serde(default = "d_language")]
    pub language: String,
    #[serde(default = "d_true")]
    pub confirm_bash: bool,
    #[serde(default = "d_steps")]
    pub max_steps: usize,
    #[serde(default = "d_tokens")]
    pub max_tokens: u32,
}

fn d_name() -> String { "MAIRON Code".into() }
fn d_language() -> String { "auto".into() }
fn d_true() -> bool { true }
fn d_steps() -> usize { 12 }
fn d_tokens() -> u32 { 4096 }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProviderCfg {
    pub base_url: Option<String>,
    pub api_key: Option<String>,
    pub model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CascadeCfg {
    #[serde(default = "d_order")]
    pub order: Vec<String>,
}

fn d_order() -> Vec<String> {
    vec![
        "ernie-flash".into(),
        "nemotron-super".into(),
        "gpt-oss-120b".into(),
        "qwen-ovh".into(),
        "nemotron-ultra".into(),
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default = "d_agent")]
    pub agent: AgentCfg,
    #[serde(default)]
    pub provider: ProviderCfg,
    #[serde(default = "d_cascade")]
    pub cascade: CascadeCfg,
}

fn d_agent() -> AgentCfg {
    AgentCfg {
        name: d_name(),
        language: d_language(),
        confirm_bash: d_true(),
        max_steps: d_steps(),
        max_tokens: d_tokens(),
    }
}
fn d_cascade() -> CascadeCfg { CascadeCfg { order: d_order() } }

impl Default for Config {
    fn default() -> Self {
        Config {
            agent: d_agent(),
            provider: ProviderCfg::default(),
            cascade: d_cascade(),
        }
    }
}

pub fn config_dir() -> std::path::PathBuf {
    let base = dirs::home_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    base.join(".mairon")
}

pub fn load_or_create() -> Config {
    let dir = config_dir();
    let path = dir.join("config.toml");
    if path.exists() {
        match std::fs::read_to_string(&path) {
            Ok(txt) => match toml::from_str::<Config>(&txt) {
                Ok(c) => return c,
                Err(e) => println!("[config] parse warning: {e} — using defaults"),
            },
            Err(e) => println!("[config] read warning: {e}"),
        }
    }
    let cfg = Config::default();
    let _ = std::fs::create_dir_all(&dir);
    let example = r#"# MAIRON Code configuration
[agent]
name = "MAIRON Code"       # your agent's displayed name
language = "auto"          # auto | fa | en | ...
confirm_bash = true        # ask y/n before running shell commands
max_steps = 12             # max tool steps per task
max_tokens = 4096

[cascade]
# free keyless lanes, tried in order.
# ids: ernie-flash, nemotron-super, nemotron-ultra, gpt-oss-120b, qwen-ovh
order = ["ernie-flash", "nemotron-super", "gpt-oss-120b", "qwen-ovh", "nemotron-ultra"]

# Optional: your own OpenAI-compatible provider (overrides the free cascade).
# Uncomment and fill all three lines:
# [provider]
# base_url = "https://openrouter.ai/api/v1/chat/completions"
# api_key = "sk-or-..."
# model = "anthropic/claude-3.5-sonnet"
"#;
    let _ = std::fs::write(&path, example);
    println!("[config] created {}", path.display());
    cfg
}
