// MAIRON Code — tools (mirrors Rust tools.rs 1:1)
'use strict';
const fs = require('fs');
const path = require('path');
const { spawn, spawnSync } = require('child_process');
const { discover } = require('./skills');

const MAX_RESULT = 8000;

function trunc(s) {
  s = String(s);
  if (s.length <= MAX_RESULT) return s;
  return Array.from(s).slice(0, MAX_RESULT).join('') + '\n...[truncated]';
}

// Extract a tool call from a model reply (same forms as the Rust CLI).
function parseToolBlock(text) {
  const findJson = (raw) => {
    try {
      const v = JSON.parse(String(raw).trim());
      const name = v && typeof v.name === 'string' ? v.name : null;
      if (!name || !name.length) return null;
      const args = v.args && typeof v.args === 'object' ? v.args : {};
      return [name, args];
    } catch (e) { return null; }
  };

  const t = String(text);
  let start = t.indexOf('```tool');
  if (start >= 0) {
    let after = t.slice(start + 7);
    if (after.startsWith('json')) after = after.slice(4);
    else if (after.startsWith('jsonc')) after = after.slice(5);
    const end = after.indexOf('```');
    if (end >= 0) {
      const found = findJson(after.slice(0, end));
      if (found) return found;
    }
  }
  start = t.indexOf('```json');
  if (start >= 0) {
    const after = t.slice(start + 7);
    const end = after.indexOf('```');
    if (end >= 0) {
      const raw = after.slice(0, end).trim();
      if (raw.includes('"name"')) {
        const found = findJson(raw);
        if (found) return found;
      }
    }
  }
  const tt = t.trim();
  if (tt.startsWith('{') && tt.endsWith('}') && tt.includes('"name"')) {
    const found = findJson(tt);
    if (found) return found;
  }
  return null;
}

function definitions() {
  return `- read_file {"path":string,"offset"?:int,"limit"?:int} — read a text file (150KB max); offset/limit are 1-based line numbers
- write_file {"path":string,"content":string} — create or overwrite a file (parent dirs auto-created)
- edit_file {"path":string,"old_string":string,"new_string":string} — replace an exact, unique old_string in a file
- list_dir {"path"?:string} — list one directory level with sizes and dir markers
- glob {"pattern":string} — e.g. "src/**/*.rs" or "*.md"
- grep {"pattern":string,"path"?:string} — case-insensitive text search, recursive, skips .git/node_modules/target/.next
- bash {"command":string} — run a shell command (PowerShell on Windows); the user may be asked to confirm
- fetch_url {"url":string} — GET a URL, returns readable text (HTML stripped, 300KB max)
- skill {"name":string} — load a skill's full instructions into context`;
}

function resolvePath(cwd, p) {
  const pp = path.isAbsolute(p) ? p : path.join(cwd, p);
  return path.resolve(pp);
}

function walk(root, cb, state) {
  if (state.visited > 20000) return;
  const skip = ['.git', 'node_modules', 'target', '.next', 'dist', 'build', '__pycache__', '.venv', 'venv', '.mairon'];
  let entries;
  try { entries = fs.readdirSync(root, { withFileTypes: true }); } catch (e) { return; }
  for (const e of entries) {
    state.visited++;
    if (state.visited > 20000) return;
    const full = path.join(root, e.name);
    if (e.isDirectory()) {
      if (e.name.startsWith('.') || skip.includes(e.name)) continue;
      walk(full, cb, state);
    } else if (e.isFile()) {
      if (e.name.startsWith('.')) continue;
      cb(full, e);
    }
  }
}

function globToRegex(pattern) {
  // supports **, *, ? — path-separator aware
  let re = '';
  for (let i = 0; i < pattern.length; i++) {
    const c = pattern[i];
    if (c === '*') {
      if (pattern[i + 1] === '*') { re += '.*'; i++; if (pattern[i + 1] === '/') i++; }
      else re += '[^/\\\\]*';
    } else if (c === '?') re += '[^/\\\\]';
    else if ('\\^$.|+()[]{}'.includes(c)) re += '\\' + c;
    else if (c === '/') re += '[/\\\\]';
    else re += c;
  }
  return new RegExp('^' + re + '$', 'i');
}

function collectGlob(root, pattern) {
  const fullPattern = path.isAbsolute(pattern) ? pattern : root + '/' + pattern;
  const regex = globToRegex(fullPattern.split(path.sep).join('/'));
  const out = [];
  const state = { visited: 0 };
  walk(root, (full) => {
    if (out.length >= 100) return;
    const norm = full.split(path.sep).join('/');
    if (regex.test(norm)) out.push(full);
  }, state);
  return out;
}

function htmlToText(html) {
  let work = String(html);
  for (const tag of ['script', 'style']) {
    const lowerRe = new RegExp('<' + tag + '[\\s\\S]*?</' + tag + '>', 'gi');
    work = work.replace(lowerRe, ' ');
    // unterminated tag block
    const openIdx = work.toLowerCase().indexOf('<' + tag);
    if (openIdx >= 0 && work.toLowerCase().indexOf('</' + tag + '>', openIdx) < 0) {
      work = work.slice(0, openIdx);
    }
  }
  let out = '';
  for (let i = 0; i < work.length; i++) {
    if (work[i] === '<') {
      const close = work.indexOf('>', i);
      if (close < 0) break;
      i = close;
      out += ' ';
      continue;
    }
    out += work[i];
  }
  return out.replace(/\s+/g, ch => ch === '\n' ? '\n' : ' ').trim();
}

function sleep(ms) { return new Promise(r => setTimeout(r, ms)); }

function runShell(command, cwd, signal) {
  return new Promise((resolve) => {
    const isWin = process.platform === 'win32';
    const bin = isWin ? 'powershell' : 'sh';
    const args = isWin ? ['-NoProfile', '-NonInteractive', '-Command', command] : ['-c', command];
    let child;
    try {
      child = spawn(bin, args, { cwd, windowsHide: true, signal });
    } catch (e) { return resolve({ code: -1, out: '', err: String(e.message || e) }); }
    let out = '', err = '';
    const killer = setTimeout(() => {
      try {
        if (isWin && child.pid) spawnSync('taskkill', ['/PID', String(child.pid), '/T', '/F']);
        else child.kill('SIGKILL');
      } catch (e) {}
    }, 120000);
    const timer = setTimeout(() => resolve({ code: -2, out, err: err + '\ncommand timed out after 120s', timedOut: true }), 121000);
    child.stdout.on('data', d => { out += d; if (out.length > 400000) out = out.slice(0, 400000); });
    child.stderr.on('data', d => { err += d; if (err.length > 200000) err = err.slice(0, 200000); });
    child.on('error', e => { clearTimeout(killer); clearTimeout(timer); resolve({ code: -1, out, err: String(e.message || e) }); });
    child.on('close', code => { clearTimeout(killer); clearTimeout(timer); resolve({ code: code == null ? -1 : code, out, err }); });
  });
}

// ctx: { cwd, confirmBash, yolo, requestApproval: async (command) => bool }
async function execute(name, args, ctx) {
  const arg = k => (args && typeof args[k] === 'string' ? args[k] : '');
  switch (name) {
    case 'read_file': {
      const p = resolvePath(ctx.cwd, arg('path'));
      if (!fs.existsSync(p)) throw new Error('file not found: ' + p);
      const st = fs.statSync(p);
      if (st.size > 150000) throw new Error(`file too large (${st.size} bytes) — use offset/limit`);
      let content;
      try { content = fs.readFileSync(p, 'utf8'); } catch (e) { throw new Error(String(e.message || e)); }
      const lines = content.split('\n');
      // strip trailing empty from final newline split artifact
      if (lines.length && lines[lines.length - 1] === '') lines.pop();
      const total = lines.length;
      const offset = Math.max(1, Number(args && args.offset) || 1);
      const limit = Math.max(1, Number(args && args.limit) || 600);
      if (offset > total) throw new Error(`offset ${offset} beyond file (${total} lines)`);
      const end = Math.max(offset, Math.min(offset + limit - 1, total));
      let outBuf = '';
      for (let i = offset - 1; i < end; i++) {
        outBuf += String(offset + i).padStart(5) + ' | ' + lines[i] + '\n';
      }
      return trunc(`${p} (showing lines ${offset}-${end} of ${total}):\n${outBuf}`);
    }
    case 'write_file': {
      const p = resolvePath(ctx.cwd, arg('path'));
      const content = arg('content');
      if (content.length > 800000) throw new Error('content too large (>800KB)');
      fs.mkdirSync(path.dirname(p), { recursive: true });
      fs.writeFileSync(p, content, 'utf8');
      return `wrote ${p} (${Buffer.byteLength(content, 'utf8')} bytes)`;
    }
    case 'edit_file': {
      const p = resolvePath(ctx.cwd, arg('path'));
      const oldS = arg('old_string'), newS = arg('new_string');
      if (!oldS) throw new Error('old_string is empty');
      let content;
      try { content = fs.readFileSync(p, 'utf8'); } catch (e) { throw new Error(String(e.message || e)); }
      const hits = content.split(oldS).length - 1;
      if (hits === 0) throw new Error('old_string not found in file — read the file again and copy the exact text');
      if (hits > 1) throw new Error(`old_string matches ${hits} places — provide a longer, unique old_string`);
      fs.writeFileSync(p, content.replace(oldS, newS), 'utf8');
      return 'edited ' + p;
    }
    case 'list_dir': {
      const p = arg('path');
      const dir = p ? resolvePath(ctx.cwd, p) : ctx.cwd;
      let entries;
      try { entries = fs.readdirSync(dir, { withFileTypes: true }); } catch (e) { throw new Error(`${dir}: ${e.message}`); }
      entries.sort((a, b) => a.name.localeCompare(b.name));
      let outBuf = '';
      for (const e of entries) {
        if (e.isDirectory()) outBuf += e.name + '/\n';
        else {
          let sz = 0;
          try { sz = fs.statSync(path.join(dir, e.name)).size; } catch (err) {}
          outBuf += `${e.name} (${sz} B)\n`;
        }
      }
      if (!outBuf) outBuf = '(empty directory)';
      return trunc(`${dir}:\n${outBuf}`);
    }
    case 'glob': {
      const pattern = arg('pattern');
      if (!pattern) throw new Error('pattern is empty');
      const out = collectGlob(ctx.cwd, pattern);
      if (!out.length) return `no matches for ${pattern}`;
      return trunc(out.join('\n') + (out.length >= 100 ? '\n...[more than 100 matches]' : ''));
    }
    case 'grep': {
      const pattern = arg('pattern').toLowerCase();
      if (!pattern) throw new Error('pattern is empty');
      const p = arg('path');
      const root = p ? resolvePath(ctx.cwd, p) : ctx.cwd;
      const results = [];
      const state = { visited: 0 };
      walk(root, (full) => {
        if (results.length >= 40) return;
        let sz = 0;
        try { sz = fs.statSync(full).size; } catch (e) { return; }
        if (sz > 1000000) return;
        let content;
        try { content = fs.readFileSync(full, 'utf8'); } catch (e) { return; }
        const lines = content.split('\n');
        for (let i = 0; i < lines.length; i++) {
          if (results.length >= 40) return;
          if (lines[i].toLowerCase().includes(pattern)) {
            results.push(`${full}:${i + 1}: ${lines[i].trim().slice(0, 160)}`);
          }
        }
      }, state);
      if (!results.length) return `no matches for "${pattern}"`;
      return trunc(`${results.length} matches:\n` + results.join('\n'));
    }
    case 'bash': {
      const command = arg('command');
      if (!command.trim()) throw new Error('command is empty');
      const lowered = command.toLowerCase();
      for (const bad of ['rm -rf /', 'mkfs', 'format c:', 'del /f /s /q c:', 'shutdown', 'diskpart']) {
        if (lowered.includes(bad)) throw new Error(`blocked destructive command (${bad})`);
      }
      if (ctx.confirmBash && !ctx.yolo) {
        const ok = await ctx.requestApproval(command);
        if (!ok) throw new Error('user declined this command — find another way');
      }
      const r = await runShell(command, ctx.cwd, ctx.signal);
      let text = r.out;
      if (r.err) text += '\n[stderr]\n' + r.err;
      text += `\n[exit code: ${r.code}]`;
      return trunc(text.trim());
    }
    case 'fetch_url': {
      const url = arg('url');
      if (!/^https?:\/\//.test(url)) throw new Error('url must start with http:// or https://');
      const ctrl = new AbortController();
      const kill = setTimeout(() => ctrl.abort(), 25000);
      try {
        const res = await fetch(url, { signal: ctrl.signal });
        const status = res.status;
        const ct = res.headers.get('content-type') || '';
        let raw = await res.text();
        if (raw.length > 300000) raw = Array.from(raw).slice(0, 300000).join('');
        if (ct.includes('html')) return trunc(`[HTTP ${status}]\n` + htmlToText(raw));
        return trunc(`[HTTP ${status}]\n` + raw);
      } catch (e) {
        throw new Error(short(String(e.message || e)));
      } finally {
        clearTimeout(kill);
      }
    }
    case 'skill': {
      const sname = arg('name');
      const skills = discover(ctx.cwd);
      const s = skills.find(x => x.name === sname);
      if (!s) throw new Error(`skill "${sname}" not found. Available: ` + skills.map(x => x.name).join(', '));
      return trunc(`[SKILL: ${s.name}]\n${s.body}\n[/SKILL]`);
    }
    default:
      throw new Error(`unknown tool "${name}"`);
  }
}

function short(s) { return String(s).slice(0, 120); }

module.exports = { parseToolBlock, definitions, execute, MAX_RESULT };
