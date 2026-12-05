// MAIRON Code — config store (mirrors Rust config.rs)
// Minimal TOML read/write for the flat config layout used by ~/.mairon/config.toml
'use strict';
const fs = require('fs');
const path = require('path');
const os = require('os');

const DEFAULT_ORDER = ['ernie-flash', 'nemotron-super', 'gpt-oss-120b', 'qwen-ovh', 'nemotron-ultra'];

const TEMPLATE = `# MAIRON Code configuration
[agent]
name = "MAIRON Code"       # your agent's displayed name
language = "auto"          # auto | fa | en | ...
confirm_bash = true        # ask before running shell commands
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
`;

function configDir() {
  return path.join(os.homedir(), '.mairon');
}

function parseToml(txt) {
  const cfg = {
    agent: { name: 'MAIRON Code', language: 'auto', confirm_bash: true, max_steps: 12, max_tokens: 4096 },
    provider: { base_url: null, api_key: null, model: null },
    cascade: { order: DEFAULT_ORDER.slice() },
  };
  let section = '';
  for (let raw of String(txt || '').split(/\r?\n/)) {
    let line = raw.trim();
    if (!line || line.startsWith('#')) continue;
    const sec = line.match(/^\[([^\]]+)\]$/);
    if (sec) { section = sec[1].trim(); continue; }
    const kv = line.match(/^([A-Za-z0-9_-]+)\s*=\s*(.+?)\s*$/);
    if (!kv) continue;
    const key = kv[1];
    let val = kv[2];
    // strip trailing comment for string values handled below; for bare values strip #
    const target = section === 'agent' ? cfg.agent
      : section === 'provider' ? cfg.provider
      : section === 'cascade' ? cfg.cascade
      : null;
    if (!target) continue;
    if (val.startsWith('[')) {
      const inner = val.slice(1, val.lastIndexOf(']') + 1);
      target[key] = inner.split(',').map(s => s.trim().replace(/^["']|["']$/g, '')).filter(Boolean);
    } else if (/^(true|false)$/i.test(val)) {
      target[key] = /^true$/i.test(val);
    } else if (/^-?\d+$/.test(val)) {
      target[key] = parseInt(val, 10);
    } else {
      const m = val.match(/^"([^"]*)"/) || val.match(/^'([^']*)'/);
      if (m) target[key] = m[1];
      else {
        // unquoted with trailing comment
        target[key] = val.split('#')[0].trim();
      }
    }
  }
  if (!Array.isArray(cfg.cascade.order) || !cfg.cascade.order.length) cfg.cascade.order = DEFAULT_ORDER.slice();
  return cfg;
}

function loadConfig() {
  const p = path.join(configDir(), 'config.toml');
  if (fs.existsSync(p)) {
    try {
      return { config: parseToml(fs.readFileSync(p, 'utf8')), path: p, created: false };
    } catch (e) { /* fall through to defaults */ }
  }
  try { fs.mkdirSync(configDir(), { recursive: true }); fs.writeFileSync(p, TEMPLATE, 'utf8'); } catch (e) {}
  return { config: parseToml(TEMPLATE), path: p, created: true };
}

function saveConfig(cfg) {
  const a = cfg.agent, c = cfg.cascade, pv = cfg.provider;
  const q = s => '"' + String(s == null ? '' : s).replace(/\\/g, '\\\\').replace(/"/g, '\\"') + '"';
  let out = TEMPLATE;
  out = out.replace(/name = "[^"]*"/, 'name = ' + q(a.name));
  out = out.replace(/language = "[^"]*"/, 'language = ' + q(a.language));
  out = out.replace(/confirm_bash = (true|false)/, 'confirm_bash = ' + (a.confirm_bash ? 'true' : 'false'));
  out = out.replace(/max_steps = \d+/, 'max_steps = ' + Number(a.max_steps || 12));
  out = out.replace(/max_tokens = \d+/, 'max_tokens = ' + Number(a.max_tokens || 4096));
  out = out.replace(/order = \[[^\]]*\]/, 'order = [' + (c.order || DEFAULT_ORDER).map(x => q(x)).join(', ') + ']');
  if (pv && pv.base_url && pv.api_key && pv.model) {
    out += `\n[provider]\nbase_url = ${q(pv.base_url)}\napi_key = ${q(pv.api_key)}\nmodel = ${q(pv.model)}\n`;
  }
  fs.mkdirSync(configDir(), { recursive: true });
  fs.writeFileSync(path.join(configDir(), 'config.toml'), out, 'utf8');
}

function ensureMemory(defaultMemoryPath) {
  const mem = path.join(configDir(), 'MAIRON.md');
  if (!fs.existsSync(mem) && defaultMemoryPath && fs.existsSync(defaultMemoryPath)) {
    try { fs.mkdirSync(configDir(), { recursive: true }); fs.copyFileSync(defaultMemoryPath, mem); } catch (e) {}
  }
  return mem;
}

module.exports = { configDir, loadConfig, saveConfig, ensureMemory, parseToml, TEMPLATE };
