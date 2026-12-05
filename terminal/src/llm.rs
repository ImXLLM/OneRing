use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

impl ChatMessage {
    pub fn new(role: &str, content: impl Into<String>) -> Self {
        ChatMessage { role: role.to_string(), content: content.into() }
    }
}

#[derive(Debug, Clone)]
pub struct Lane {
    pub name: String,
    pub url: String,
    pub model: String,
    pub api_key: Option<String>,
}

fn kilo(model: &str) -> Lane {
    Lane {
        name: model.split('/').next_back().unwrap_or(model).to_string(),
        url: "https://api.kilo.ai/api/gateway/v1/chat/completions".into(),
        model: model.to_string(),
        api_key: None,
    }
}
fn ovh(model: &str) -> Lane {
    Lane {
        name: model.to_string(),
        url: "https://oai.endpoints.kepler.ai.cloud.ovh.net/v1/chat/completions".into(),
        model: model.to_string(),
        api_key: None,
    }
}

/// All known keyless lanes by id.
pub fn lane_by_id(id: &str) -> Option<Lane> {
    match id {
        "ernie-flash" => Some(kilo("baidu/ernie-5.5-flash-preview:free")),
        "nemotron-super" => Some(kilo("nvidia/nemotron-3.5-super-vl:free")),
        "nemotron-ultra" => Some(kilo("nvidia/nemotron-3-ultra-550b-a55b:free")),
        "gpt-oss-120b" => Some(ovh("gpt-oss-120b")),
        "qwen-ovh" => Some(ovh("Qwen3.8-27B")),
        _ => None,
    }
}

pub fn build_lanes(order: &[String], provider: &crate::config::ProviderCfg) -> Vec<Lane> {
    let mut lanes = Vec::new();
    if let (Some(url), Some(key), Some(model)) =
        (&provider.base_url, &provider.api_key, &provider.model)
    {
        lanes.push(Lane {
            name: "custom-provider".into(),
            url: url.trim_end_matches('/').to_string(),
            model: model.clone(),
            api_key: Some(key.clone()),
        });
    }
    for id in order {
        if let Some(l) = lane_by_id(id) {
            lanes.push(l);
        }
    }
    lanes
}

#[derive(Deserialize)]
struct SseChunk {
    #[serde(default)]
    choices: Vec<SseChoice>,
}

#[derive(Deserialize)]
struct SseChoice {
    #[serde(default)]
    delta: Option<Delta>,
    #[serde(default)]
    message: Option<Delta>,
}

#[derive(Deserialize)]
struct Delta {
    #[serde(default)]
    content: Option<String>,
}

fn extract_delta(line: &str) -> Option<String> {
    let parsed: SseChunk = serde_json::from_str(line).ok()?;
    let choice = parsed.choices.into_iter().next()?;
    let d = choice.delta.or(choice.message)?;
    d.content.filter(|s| !s.is_empty())
}

/// Single request to one lane. Streams deltas through `on_delta`.
/// Returns the full assistant text, or an error string.
pub async fn call_lane(
    client: &reqwest::Client,
    lane: &Lane,
    system: &str,
    history: &[ChatMessage],
    max_tokens: u32,
    on_delta: &dyn Fn(&str),
) -> Result<String, String> {
    let mut msgs = vec![serde_json::json!({"role": "system", "content": system})];
    for m in history {
        msgs.push(serde_json::json!({"role": m.role, "content": m.content}));
    }
    let body = serde_json::json!({
        "model": lane.model,
        "stream": true,
        "max_tokens": max_tokens,
        "temperature": 0.2,
        "messages": msgs,
    });

    let mut req = client
        .post(&lane.url)
        .header("Content-Type", "application/json")
        .json(&body);
    if let Some(k) = &lane.api_key {
        req = req.bearer_auth(k);
    }

    let started = std::time::Instant::now();
    let mut resp = req
        .send()
        .await
        .map_err(|e| format!("{}: connect: {}", lane.name, short_err(&e.to_string())))?;

    if !resp.status().is_success() {
        let st = resp.status();
        let txt = resp.text().await.unwrap_or_default();
        return Err(format!(
            "{}: HTTP {} {}",
            lane.name,
            st,
            txt.chars().take(160).collect::<String>()
        ));
    }

    let ct = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();

    let mut full = String::new();

    if ct.contains("text/event-stream") {
        // SSE streaming
        let mut buffer = String::new();
        loop {
            let chunk = match tokio::time::timeout(
                std::time::Duration::from_secs(120),
                resp.chunk(),
            )
            .await
            {
                Ok(inner) => match inner {
                    Ok(Some(bytes)) => bytes,
                    Ok(None) => break,
                    Err(e) => {
                        return Err(format!("{}: stream: {}", lane.name, short_err(&e.to_string())));
                    }
                },
                Err(_) => return Err(format!("{}: stream timeout", lane.name)),
            };
            if started.elapsed() > std::time::Duration::from_secs(180) {
                break;
            }
            buffer.push_str(&String::from_utf8_lossy(&chunk));
            while let Some(pos) = buffer.find('\n') {
                let line: String = buffer.drain(..=pos).collect();
                let line = line.trim();
                if let Some(data) = line.strip_prefix("data:") {
                    let data = data.trim();
                    if std::env::var("MAIRON_DEBUG_SSE").is_ok() {
                        eprintln!("[sse] {}", data.chars().take(200).collect::<String>());
                    }
                    if data == "[DONE]" || data.is_empty() {
                        continue;
                    }
                    if let Some(delta) = extract_delta(data) {
                        on_delta(&delta);
                        full.push_str(&delta);
                    }
                }
            }
        }
    } else {
        // Non-stream JSON fallback
        let txt = resp
            .text()
            .await
            .map_err(|e| format!("{}: body: {}", lane.name, short_err(&e.to_string())))?;
        let v: serde_json::Value = serde_json::from_str(&txt)
            .map_err(|_| format!("{}: non-JSON body", lane.name))?;
        if let Some(c) = v["choices"][0]["message"]["content"].as_str() {
            if !c.is_empty() {
                on_delta(c);
                full.push_str(c);
            }
        }
    }

    if full.trim().is_empty() {
        return Err(format!("{}: empty response", lane.name));
    }
    Ok(full)
}

fn short_err(e: &str) -> String {
    e.chars().take(120).collect()
}

/// Try lanes in order until one produces content. Returns (text, lane_name).
pub async fn complete(
    client: &reqwest::Client,
    lanes: &[Lane],
    system: &str,
    history: &[ChatMessage],
    max_tokens: u32,
    quiet: bool,
    on_delta: &dyn Fn(&str),
) -> Result<(String, String), String> {
    let mut errors = Vec::new();
    for lane in lanes {
        match call_lane(client, lane, system, history, max_tokens, on_delta).await {
            Ok(text) => return Ok((text, lane.name.clone())),
            Err(e) => {
                errors.push(e.clone());
                if !quiet {
                    println!("\u{1b}[90m[lane failed: {e} — trying next]\u{1b}[0m");
                }
            }
        }
    }
    Err(format!(
        "All lanes failed:\n{}",
        errors.join("\n").chars().take(800).collect::<String>()
    ))
}
