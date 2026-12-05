// MAIRON Code — agent engine (mirrors Rust agent.rs) + GUI session persistence
'use strict';
const fs = require('fs');
const path = require('path');
const os = require('os');
const llm = require('./llm');
const tools = require('./tools');
const skills = require('./skills');
const { loadConfig, saveConfig, configDir, ensureMemory } = require('./config');

const SESSIONS_DIR = path.join(configDir(), 'gui-sessions');

function today() {
  const d = new Date();
  const p = n => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

function readIfSmall(p, cap) {
  try {
    let c = fs.readFileSync(p, 'utf8');
    if (c.length > cap) c = Array.from(c).slice(0, cap).join('') + '\n...[truncated]';
    return c;
  } catch (e) { return null; }
}

class Engine {
  constructor(emit) {
    this.emit = emit; // (event) => void
    this.running = false;
    this.abort = null;
    this.approvalWaiters = new Map();
    this.approvalSeq = 0;
    this.state = null; // current run state
  }

  init() {
    const { config, path: cfgPath } = loadConfig();
    this.config = config;
    this.cfgPath = cfgPath;
    const bundled = path.join(__dirname, '..', 'skills-bundle');
    if (fs.existsSync(bundled)) skills.installBundled(bundled);
    ensureMemory(path.join(__dirname, '..', 'MAIRON.md'));
    this.memoryPath = path.join(configDir(), 'MAIRON.md');
    return { configPath: cfgPath, config };
  }

  resolveApproval(id, granted) {
    const w = this.approvalWaiters.get(id);
    if (w) { this.approvalWaiters.delete(id); w(granted); }
  }

  buildSystemPrompt(cwd) {
    const cfg = this.config;
    const osName = process.platform === 'win32' ? 'Windows' : process.platform === 'darwin' ? 'macOS' : 'Linux';
    const list = skills.discover(cwd);
    const skillList = list.length
      ? list.map(s => `- ${s.name} — ${s.desc}`).join('\n')
      : '(none installed)';
    let lang;
    switch (cfg.agent.language) {
      case 'fa': lang = 'Always answer in Persian (Farsi).'; break;
      case 'en': lang = 'Always answer in English.'; break;
      default: lang = "Answer in the user's language (Persian input => fluent Persian).";
    }
    let memory = '';
    const g = readIfSmall(this.memoryPath, 4000);
    if (g != null) memory += `### Global memory (~/.mairon/MAIRON.md)\n${g}\n`;
    const proj = readIfSmall(path.join(cwd, 'MAIRON.md'), 4000);
    if (proj != null) memory += `### Project memory (./MAIRON.md)\n${proj}\n`;
    if (!memory) memory = '(none yet — the user can create MAIRON.md files)';

    return `You are ${cfg.agent.name} — the user's personal coding agent running locally on their machine (a Claude Code style terminal agent).
Your tools REALLY execute on this machine. Never pretend to run a tool, never invent results.

Machine: ${osName} | Working directory: ${cwd} | Today: ${today()}
${lang}
Code, identifiers and file paths stay in English. Keep answers tight and practical.

## Tool protocol (VERY IMPORTANT)
When you need to act, output ONE fenced block and then STOP — no words after it:
\`\`\`tool
{"name":"read_file","args":{"path":"src/main.rs"}}
\`\`\`
The engine executes it and sends back a message starting with [TOOL RESULT].
Then continue: either output one more tool block, or give your final plain-text answer (no tool block inside).
Rules: exactly ONE tool block per message. JSON only inside the block. If no tool is needed, just answer.
If a tool fails, read the error, adjust, and retry differently — do not repeat the same call.

## Tools
${tools.definitions()}

## Skills (reusable instruction packs)
When a task clearly matches a skill below, FIRST load it via {"name":"skill","args":{"name":"<id>"}}, then follow it.
${skillList}

## Memory
${memory}

## Style
- Act, then report briefly: what you did, where, and what the user should do next.
- For multi-file work, start with list_dir/glob to see the project.
- read_file before edit_file; old_string must match exactly and uniquely.
- Never run destructive shell commands. Prefer safe alternatives.
- When the task is complete, stop calling tools and give the final answer.`;
  }

  trimHistory(history) {
    if (history.length > 50) history.splice(0, history.length - 50);
    for (const m of history) {
      if (m.content.length > 24000) m.content = Array.from(m.content).slice(0, 24000).join('') + '\n...[truncated]';
    }
  }

  // session persistence ------------------------------------------------------
  ensureSessionsDir() { try { fs.mkdirSync(SESSIONS_DIR, { recursive: true }); } catch (e) {} }

  saveSession(state) {
    try {
      this.ensureSessionsDir();
      const file = path.join(SESSIONS_DIR, state.sessionId + '.json');
      fs.writeFileSync(file, JSON.stringify({
        id: state.sessionId,
        title: (state.transcript.find(t => t.t === 'user') || {}).text ? String(state.transcript.find(t => t.t === 'user').text).slice(0, 60) : 'گفتگو',
        cwd: state.cwd,
        created: state.created,
        history: state.history,
        transcript: state.transcript,
      }, null, 1), 'utf8');
    } catch (e) {}
  }

  listSessions() {
    this.ensureSessionsDir();
    const out = [];
    try {
      for (const f of fs.readdirSync(SESSIONS_DIR)) {
        if (!f.endsWith('.json')) continue;
        try {
          const j = JSON.parse(fs.readFileSync(path.join(SESSIONS_DIR, f), 'utf8'));
          out.push({ id: j.id, title: j.title || 'گفتگو', cwd: j.cwd, created: j.created });
        } catch (e) {}
      }
    } catch (e) {}
    out.sort((a, b) => String(b.created).localeCompare(String(a.created)));
    return out;
  }

  loadSession(id) {
    try {
      const j = JSON.parse(fs.readFileSync(path.join(SESSIONS_DIR, String(id).replace(/[^a-z0-9_-]/gi, '') + '.json'), 'utf8'));
      return { id: j.id, cwd: j.cwd, history: j.history || [], transcript: j.transcript || [] };
    } catch (e) { return null; }
  }

  deleteSession(id) {
    try { fs.unlinkSync(path.join(SESSIONS_DIR, String(id).replace(/[^a-z0-9_-]/gi, '') + '.json')); } catch (e) {}
    return true;
  }

  // main turn ----------------------------------------------------------------
  async start(payload) {
    if (this.running) throw new Error('a task is already running');
    const { text: userText, cwd, yolo, model } = payload;
    let { history, transcript, sessionId } = payload;
    history = Array.isArray(history) ? history.slice() : [];
    transcript = Array.isArray(transcript) ? transcript.slice() : [];
    if (!sessionId) {
      sessionId = 's' + Date.now().toString(36) + Math.random().toString(36).slice(2, 7);
    }
    this.running = true;
    this.abort = new AbortController();
    const state = {
      sessionId, cwd: cwd || os.homedir(), created: new Date().toISOString(),
      history, transcript,
    };
    this.state = state;

    const emit = ev => this.emit(ev);
    const pushT = item => { state.transcript.push(item); emit({ type: 'item', item }); };

    try {
      this.init();
      const cfg = this.config;
      const lanes = llm.buildLanes(cfg.cascade.order, cfg.provider, model);
      if (!lanes.length) throw new Error('هیچ مسیر مدلی در دسترس نیست — config.toml را بررسی کنید');
      const maxSteps = Number(cfg.agent.max_steps) || 12;
      const maxTokens = Number(cfg.agent.max_tokens) || 4096;
      const confirmBash = cfg.agent.confirm_bash !== false;

      pushT({ t: 'user', text: userText });
      state.history.push({ role: 'user', content: userText });
      this.trimHistory(state.history);
      this.saveSession(state);

      const ctx = {
        cwd: state.cwd,
        confirmBash,
        yolo: !!yolo,
        signal: this.abort.signal,
        requestApproval: async (command) => {
          const id = ++this.approvalSeq;
          emit({ type: 'approval_request', id, command });
          const granted = await new Promise(res => this.approvalWaiters.set(id, res));
          pushT({ t: 'approval', command, granted, id });
          return granted;
        },
      };

      let laneName = null;
      for (let step = 0; step < maxSteps; step++) {
        emit({ type: 'step', n: step + 1, max: maxSteps });
        const system = this.buildSystemPrompt(state.cwd);
        let text;
        try {
          const r = await llm.complete(
            lanes, system, state.history, maxTokens,
            d => emit({ type: 'delta', text: d }),
            msg => emit({ type: 'lane_error', message: msg }),
            this.abort.signal
          );
          text = r.text; laneName = r.lane;
          emit({ type: 'lane', name: laneName });
        } catch (e) {
          if (e.aborted) throw Object.assign(e, { handled: true });
          throw e;
        }
        emit({ type: 'text_done', text });
        state.history.push({ role: 'assistant', content: text });

        const call = tools.parseToolBlock(text);
        if (!call) {
          pushT({ t: 'assistant', text, tools: [] });
          break;
        }
        const [tname, targs] = call;
        pushT({ t: 'assistant', text: '', tools: [{ id: `${step}`, name: tname, args: targs, output: null, ok: null, pending: true }] });
        emit({ type: 'tool_start', id: `${step}`, name: tname, args: targs });
        let payload;
        let ok = true;
        try {
          const res = await tools.execute(tname, targs, ctx);
          payload = res;
        } catch (e) {
          ok = false;
          payload = String(e.message || e);
        }
        emit({ type: 'tool_result', id: `${step}`, ok, output: payload });
        const item = state.transcript[state.transcript.length - 1];
        if (item && item.tools && item.tools[0]) { item.tools[0].output = payload; item.tools[0].ok = ok; item.tools[0].pending = false; }
        state.history.push({ role: 'user', content: ok
          ? `[TOOL RESULT] ${tname}: success\n${payload}\n[/TOOL RESULT]`
          : `[TOOL RESULT] ${tname}: ERROR\n${payload}\n[/TOOL RESULT]` });
        this.saveSession(state);
      }

      if (state.history.length && state.history[state.history.length - 1].role === 'user' &&
          String(state.history[state.history.length - 1].content).startsWith('[TOOL RESULT]')) {
        // steps exhausted — force a final answer (mirrors agent.rs)
        const system = this.buildSystemPrompt(state.cwd) + '\n\nNOTE: step limit reached. Give your final answer NOW without any tool block.';
        emit({ type: 'step', n: maxSteps, max: maxSteps, final: true });
        const r = await llm.complete(
          lanes, system, state.history, maxTokens,
          d => emit({ type: 'delta', text: d }),
          msg => emit({ type: 'lane_error', message: msg }),
          this.abort.signal
        );
        emit({ type: 'text_done', text: r.text });
        state.history.push({ role: 'assistant', content: r.text });
        pushT({ t: 'assistant', text: r.text, tools: [] });
      }

      this.saveSession(state);
      emit({ type: 'done', sessionId });
      return { ok: true, sessionId };
    } catch (e) {
      const aborted = e && e.aborted;
      if (aborted) pushT({ t: 'error', text: '⏹ متوقف شد' });
      else pushT({ t: 'error', text: String(e.message || e) });
      this.saveSession(state);
      emit({ type: aborted ? 'aborted' : 'error', message: String(e.message || e), sessionId });
      return { ok: false, error: String(e.message || e) };
    } finally {
      this.running = false;
      this.abort = null;
      this.state = null;
    }
  }

  stop() {
    if (this.abort) { try { this.abort.abort(); } catch (e) {} }
    for (const [id, w] of this.approvalWaiters) { w(false); this.approvalWaiters.delete(id); }
  }
}

module.exports = { Engine, SESSIONS_DIR };
