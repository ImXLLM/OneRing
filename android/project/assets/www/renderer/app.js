// MAIRON Code — renderer (Claude-inspired chat UI, RTL Persian)
'use strict';

/* ═══════════════ demo API fallback (lets the UI run without preload) ═════════ */
const demoAPI = () => {
  const evs = [];
  const listeners = [];
  const fire = ev => listeners.forEach(cb => setTimeout(() => cb(ev), 0));
  const M = {
    send: async payload => {
      fire({ type: 'item', item: { t: 'user', text: payload.text } });
      let buf = '';
      const words = 'سلام! من MAIRON هستم — این نسخه نمایشی است. در اپ واقعی، مدل‌ها به‌صورت استریم پاسخ می‌دهند و ابزارها واقعاً اجرا می‌شوند. برای نمونه، این متن تدریجاً تایپ می‌شود و بعد یک کارت ابزار نمایش داده می‌شود.';
      for (const w of words.split(' ')) {
        buf += w + ' ';
        fire({ type: 'delta', text: w + ' ' });
        await new Promise(r => setTimeout(r, 30));
      }
      fire({ type: 'text_done', text: buf + '\n\n```tool\n{"name":"list_dir","args":{"path":"."}}\n```' });
      fire({ type: 'item', item: { t: 'assistant', text: buf, tools: [{ id: 'd1', name: 'list_dir', args: { path: '.' }, output: 'src/\nREADME.md (2 KB)\npackage.json (1 KB)', ok: true, pending: false }] } });
      fire({ type: 'done', sessionId: 'demo' });
      return { ok: true, sessionId: 'demo' };
    },
    stop: async () => {},
    approve: async () => {},
    listSessions: async () => [{ id: 'demo', title: 'گفتگوی نمونه', created: '2025', cwd: 'C:\\Users\\you' }],
    loadSession: async id => ({ id, cwd: 'C:\\Users\\you', history: [], transcript: [{ t: 'user', text: 'سلام' }, { t: 'assistant', text: 'درود! چطور می‌توانم کمک کنم؟', tools: [] }] }),
    deleteSession: async () => true,
    skills: async () => [{ name: 'charts', desc: 'نمودار حرفه‌ای' }, { name: 'docx-report', desc: 'گزارش Word' }, { name: 'xlsx-data', desc: 'اکسل' }, { name: 'pdf-doc', desc: 'PDF' }, { name: 'pptx-deck', desc: 'اسلاید' }, { name: 'web-research', desc: 'جستجوی وب' }, { name: 'skill-template', desc: 'قالب مهارت' }],
    skillRead: async () => '---\nname: charts\ndescription: chart skill (demo)\n---\n# Charts\n...',
    getConfig: async () => ({ configPath: 'C:\\Users\\you\\.mairon\\config.toml', memoryPath: 'C:\\Users\\you\\.mairon\\MAIRON.md', defaultCwd: 'C:\\Users\\you', version: '0.2.0', cli: true, config: { agent: { name: 'MAIRON Code', language: 'auto', confirm_bash: true, max_steps: 12, max_tokens: 4096 }, cascade: { order: ['ernie-flash', 'nemotron-super', 'gpt-oss-120b', 'qwen-ovh', 'nemotron-ultra'] }, provider: { base_url: null, api_key: null, model: null } } }),
    setConfig: async () => ({ ok: true }),
    openFolder: async () => null,
    openTerminal: async () => ({ ok: true }),
    versions: async () => ({ version: '0.2.0', electron: 'demo' }),
    onEvent: cb => listeners.push(cb),
  };
  return M;
};

const M = window.mairon || demoAPI();
const IS_DEMO = !window.mairon;

/* ═══════════════ state ═══════════════ */
const S = {
  running: false,
  sessionId: null,
  cwd: null,
  yolo: false,
  history: [],
  transcript: [],
  liveBuf: '',
  pendingApprovalEl: null,
};

/* ═══════════════ helpers ═══════════════ */
const $ = id => document.getElementById(id);
const esc = s => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

function toast(msg, ms = 2200) {
  let t = document.getElementById('toast');
  if (!t) {
    t = document.createElement('div');
    t.id = 'toast';
    t.style.cssText = 'position:fixed;bottom:110px;left:50%;transform:translateX(-50%);background:#1c1c28;border:1px solid #34344a;color:#d9dde6;padding:8px 18px;border-radius:10px;font-size:12.5px;z-index:99;box-shadow:0 8px 30px rgba(0,0,0,.4);transition:opacity .25s;';
    document.body.appendChild(t);
  }
  t.textContent = msg;
  t.style.opacity = '1';
  clearTimeout(t._h);
  t._h = setTimeout(() => { t.style.opacity = '0'; }, ms);
}

function copyText(text) {
  if (navigator.clipboard && navigator.clipboard.writeText) {
    navigator.clipboard.writeText(text).then(() => toast('کپی شد ✓')).catch(() => fallbackCopy(text));
  } else fallbackCopy(text);
}
function fallbackCopy(text) {
  const ta = document.createElement('textarea');
  ta.value = text; ta.style.position = 'fixed'; ta.style.opacity = '0';
  document.body.appendChild(ta); ta.select();
  try { document.execCommand('copy'); toast('کپی شد ✓'); } catch (e) {}
  ta.remove();
}

/* ═══════════════ mini markdown renderer (safe by construction) ═══════════════ */
const KEYWORDS = new Set(('function return if else for while class import from const let var def print println fn pub struct impl match use async await try catch except raise new extends super this self type interface enum package func chan defer switch case break continue default do in not and or None True False nil null true false echo cd ls rm cp mv mkdir grep sed awk git npm npx node python pip cargo rustc select insert update delete where from group order by join int str float bool void byte char long short double public private protected static final throws throw finally yield as with is typeof instanceof').split(' '));

function highlight(code, lang) {
  const l = (lang || '').toLowerCase();
  const hashComment = ['py', 'python', 'sh', 'bash', 'shell', 'yaml', 'yml', 'toml', 'rb', 'ruby', 'r', 'perl', 'ini', 'conf', 'ps1', 'powershell'].includes(l);
  // one-pass tokenizer: strings | comments | numbers | keywords
  const parts = [
    /("(?:[^"\\\n]|\\.)*"?|'(?:[^'\\\n]|\\.)*'?|`(?:[^`\\]|\\.)*`)/.source, // 1 string
    hashComment ? '(#[^\\n]*)' : '(\\/\\/[^\\n]*|\\/\\*[\\s\\S]*?\\*\\/)', // 2 comment
    '(\\b\\d+(?:\\.\\d+)?\\b)',                                            // 3 number
    '([A-Za-z_][A-Za-z0-9_]*)',                                            // 4 word
  ].join('|');
  const re = new RegExp(parts, 'g');
  let out = '', last = 0, m;
  while ((m = re.exec(code))) {
    out += esc(code.slice(last, m.index));
    if (m[1]) out += '<span class="tok-str">' + esc(m[1]) + '</span>';
    else if (m[2]) out += '<span class="tok-com">' + esc(m[2]) + '</span>';
    else if (m[3]) out += '<span class="tok-num">' + esc(m[3]) + '</span>';
    else if (m[4]) {
      const after = code[m.index + m[4].length];
      if (KEYWORDS.has(m[4])) out += '<span class="tok-key">' + esc(m[4]) + '</span>';
      else if (after === '(') out += '<span class="tok-fn">' + esc(m[4]) + '</span>';
      else out += esc(m[4]);
    }
    last = m.index + m[0].length;
  }
  out += esc(code.slice(last));
  return out;
}

function inlineMd(s) {
  let h = esc(s);
  h = h.replace(/`([^`]+)`/g, (_, c) => '<code class="inline">' + c + '</code>');
  h = h.replace(/\*\*\*([^*]+)\*\*\*/g, '<b><i>$1</i></b>');
  h = h.replace(/\*\*([^*]+)\*\*/g, '<b>$1</b>');
  h = h.replace(/(^|[\s(])\*([^*\n]+)\*(?=[\s).,!?:;]|$)/g, '$1<i>$2</i>');
  h = h.replace(/\[([^\]]+)\]\((https?:\/\/[^)\s]+)\)/g, '<a href="$2" class="ext-link" data-href="$2">$1</a>');
  return h;
}

// strip complete/pending ```tool fences from assistant text for display
function stripToolFences(text) {
  let t = String(text).replace(/```tool[\s\S]*?```/g, '').replace(/```tool\s*json[\s\S]*?```/gi, '');
  t = t.replace(/```tool[\s\S]*$/i, ''); // unterminated (streaming)
  return t;
}

function renderMarkdown(text) {
  const src = stripToolFences(text);
  const lines = src.split('\n');
  let html = '';
  let i = 0;
  let para = [];
  const flushPara = () => {
    if (para.length) { html += '<p>' + inlineMd(para.join(' ')) + '</p>'; para = []; }
  };
  while (i < lines.length) {
    const line = lines[i];
    const fence = line.match(/^\s*```(\w*)/);
    if (fence) {
      flushPara();
      const lang = fence[1] || '';
      const buf = [];
      i++;
      while (i < lines.length && !/^\s*```/.test(lines[i])) { buf.push(lines[i]); i++; }
      i++; // skip closing fence
      const code = buf.join('\n');
      const id = 'cb' + Math.random().toString(36).slice(2, 9);
      html += `<div class="codeblock"><div class="cb-head"><span>${esc(lang || 'code')}</span>` +
        `<button class="cb-copy" data-copy-id="${id}">کپی</button></div>` +
        `<pre><code id="${id}">${highlight(code, lang)}</code></pre></div>`;
      // stash raw code for copy
      rawCodeMap.set(id, code);
      continue;
    }
    const h = line.match(/^(#{1,4})\s+(.*)$/);
    if (h) { flushPara(); html += `<h${h[1].length + 1}>` + inlineMd(h[2]) + `</h${h[1].length + 1}>`; i++; continue; }
    if (/^\s*(-{3,}|\*{3,})\s*$/.test(line)) { flushPara(); html += '<hr>'; i++; continue; }
    if (/^\s*>\s?/.test(line)) {
      flushPara();
      const buf = [];
      while (i < lines.length && /^\s*>\s?/.test(lines[i])) { buf.push(lines[i].replace(/^\s*>\s?/, '')); i++; }
      html += '<blockquote>' + inlineMd(buf.join(' ')) + '</blockquote>';
      continue;
    }
    if (/^\s*[-*•]\s+/.test(line)) {
      flushPara();
      const buf = [];
      while (i < lines.length && /^\s*[-*•]\s+/.test(lines[i])) { buf.push(lines[i].replace(/^\s*[-*•]\s+/, '')); i++; }
      html += '<ul>' + buf.map(x => '<li>' + inlineMd(x) + '</li>').join('') + '</ul>';
      continue;
    }
    if (/^\s*\d+[.)]\s+/.test(line)) {
      flushPara();
      const buf = [];
      while (i < lines.length && /^\s*\d+[.)]\s+/.test(lines[i])) { buf.push(lines[i].replace(/^\s*\d+[.)]\s+/, '')); i++; }
      html += '<ol>' + buf.map(x => '<li>' + inlineMd(x) + '</li>').join('') + '</ol>';
      continue;
    }
    if (/^\s*(\|[^\n]*\|)/.test(line)) {
      flushPara();
      const rows = [];
      while (i < lines.length && /^\s*\|/.test(lines[i])) {
        const cells = lines[i].trim().replace(/^\||\|$/g, '').split('|').map(c => c.trim());
        if (!cells.every(c => /^:?-{2,}:?$/.test(c) || c === '')) rows.push(cells);
        i++;
      }
      if (rows.length) {
        html += '<table><tr>' + rows[0].map(c => '<th>' + inlineMd(c) + '</th>').join('') + '</tr>' +
          rows.slice(1).map(r => '<tr>' + r.map(c => '<td>' + inlineMd(c) + '</td>').join('') + '</tr>').join('') + '</table>';
      }
      continue;
    }
    if (!line.trim()) { flushPara(); i++; continue; }
    para.push(line.trim());
    i++;
  }
  flushPara();
  return html;
}
const rawCodeMap = new Map();

/* ═══════════════ transcript rendering ═══════════════ */
const TOOL_ICONS = {
  read_file: '📖', write_file: '✍️', edit_file: '✏️', list_dir: '📂', glob: '🔎',
  grep: '🔍', bash: '⌨️', fetch_url: '🌐', skill: '🧩',
};

function toolArgsPreview(args) {
  try {
    const j = JSON.stringify(args);
    return j.length > 90 ? j.slice(0, 90) + '…' : j;
  } catch (e) { return ''; }
}

function renderToolCard(tool) {
  const icon = TOOL_ICONS[tool.name] || '🛠';
  let stateHtml;
  if (tool.pending) stateHtml = '<span class="tool-state"><span class="spin"></span></span>';
  else if (tool.ok) stateHtml = '<span class="tool-state tool-ok">✓</span>';
  else stateHtml = '<span class="tool-state tool-fail">✕</span>';
  const open = tool.pending ? '' : 'open';
  let bodyHtml = '';
  if (tool.output != null) {
    bodyHtml = `<div class="tool-body"><pre>${esc(tool.output)}</pre></div>`;
  }
  return `<div class="tool-card ${open}" data-tool-id="${esc(tool.id || '')}">
    <div class="tool-head">
      <span class="tool-icon">${icon}</span>
      <span class="tool-name">${esc(tool.name)}</span>
      <span class="tool-args">${esc(toolArgsPreview(tool.args))}</span>
      ${stateHtml}
    </div>${tool.pending ? '' : bodyHtml}</div>`;
}

function itemNode(item) {
  const div = document.createElement('div');
  if (item.t === 'user') {
    div.className = 'msg msg-user';
    div.innerHTML = `<div class="bubble-user" dir="auto">${esc(item.text)}</div>`;
  } else if (item.t === 'assistant') {
    div.className = 'msg msg-assistant';
    let inner = `<div class="content" dir="auto">${renderMarkdown(item.text)}</div>`;
    if (item.tools && item.tools.length) inner += item.tools.map(renderToolCard).join('');
    div.innerHTML = inner;
  } else if (item.t === 'error') {
    div.className = 'msg';
    div.innerHTML = `<div class="msg-error" dir="auto">${esc(item.text)}</div>`;
  } else if (item.t === 'approval') {
    div.className = 'msg';
    const done = item.granted
      ? '<span class="approval-done">✓ اجازه داده شد</span>'
      : '<span class="approval-done">✕ رد شد — ایجنت باید راه دیگری پیدا کند</span>';
    div.innerHTML = `<div class="approval-card"><div class="approval-title">⌨ اجرای دستور ترمینال</div>` +
      `<div class="approval-cmd">${esc(item.command)}</div>${done}</div>`;
  }
  return div;
}

function renderFullTranscript() {
  const tr = $('transcript');
  tr.innerHTML = '';
  for (const it of S.transcript) tr.appendChild(itemNode(it));
  renderLive();
  scrollBottom(true);
}

let liveEl = null;
function renderLive() {
  if (S.liveBuf) {
    if (!liveEl) {
      liveEl = document.createElement('div');
      liveEl.className = 'msg msg-assistant';
      $('transcript').appendChild(liveEl);
    }
    liveEl.innerHTML = `<div class="content" dir="auto">${renderMarkdown(S.liveBuf)}<span class="caret"></span></div>`;
    scrollBottom();
  } else if (liveEl) { liveEl.remove(); liveEl = null; }
}

function clearLive() {
  S.liveBuf = '';
  if (liveEl) { liveEl.remove(); liveEl = null; }
}

function scrollBottom(force) {
  const sc = $('chat-scroll');
  if (force || sc.scrollHeight - sc.scrollTop - sc.clientHeight < 220) {
    sc.scrollTop = sc.scrollHeight;
  }
}

function welcome(show) { $('welcome').style.display = show ? '' : 'none'; }

/* ═══════════════ event wiring ═══════════════ */
M.onEvent(ev => {
  switch (ev.type) {
    case 'item': {
      welcome(false);
      S.transcript.push(ev.item);
      $('transcript').appendChild(itemNode(ev.item));
      scrollBottom();
      break;
    }
    case 'delta': {
      welcome(false);
      S.liveBuf += ev.text;
      renderLive();
      break;
    }
    case 'text_done': clearLive(); break;
    case 'tool_result': {
      // find tool by id walking backwards
      for (let i = S.transcript.length - 1; i >= 0; i--) {
        const it = S.transcript[i];
        if (it.t === 'assistant' && it.tools) {
          const tl = it.tools.find(t => (t.id || '') === (ev.id || ''));
          if (tl) {
            tl.output = ev.output; tl.ok = ev.ok; tl.pending = false;
            const nodes = $('transcript').querySelectorAll(`[data-tool-id="${CSS.escape(ev.id || '')}"]`);
            const node = nodes.length ? nodes[nodes.length - 1] : null;
            if (node) {
              const tmp = document.createElement('div');
              tmp.innerHTML = renderToolCard(tl);
              node.replaceWith(tmp.firstElementChild);
              scrollBottom();
            }
            break;
          }
        }
      }
      break;
    }
    case 'approval_request': {
      welcome(false);
      const div = document.createElement('div');
      div.className = 'msg';
      div.innerHTML = `<div class="approval-card"><div class="approval-title">⌨ ایجنت می‌خواهد این دستور را اجرا کند — اجازه می‌دهی؟</div>` +
        `<div class="approval-cmd">${esc(ev.command)}</div>` +
        `<div class="approval-btns"><button class="btn primary" data-appr="1" data-id="${ev.id}">✓ اجازه بده</button>` +
        `<button class="btn ghost" data-appr="0" data-id="${ev.id}">✕ رد کن</button></div></div>`;
      $('transcript').appendChild(div);
      S.pendingApprovalEl = div;
      scrollBottom(true);
      break;
    }
    case 'lane': setLane(ev.name); break;
    case 'lane_error': toast('⚠ ' + ev.message, 4000); break;
    case 'step': {
      const b = $('step-badge');
      b.textContent = ev.final ? `گام نهایی (${ev.n}/${ev.max})` : `گام ${ev.n}/${ev.max}`;
      b.classList.remove('hidden');
      break;
    }
    case 'done': {
      S.sessionId = ev.sessionId;
      finishRun();
      refreshSessions();
      toast('انجام شد ✓');
      break;
    }
    case 'aborted': finishRun(); refreshSessions(); break;
    case 'error': {
      finishRun();
      refreshSessions();
      toast('⚠ ' + ev.message, 5000);
      break;
    }
  }
});

function setLane(name) {
  const b = $('lane-badge');
  b.textContent = 'مدل: ' + name;
  b.classList.remove('hidden');
}

function finishRun() {
  S.running = false;
  clearLive();
  if (S.pendingApprovalEl) { S.pendingApprovalEl.remove(); S.pendingApprovalEl = null; }
  $('btn-send').disabled = false;
  $('btn-stop').classList.add('hidden');
  $('hint').textContent = '';
}

/* ═══════════════ send ═══════════════ */
async function sendMessage() {
  const input = $('input');
  const text = input.value.trim();
  if (!text || S.running) return;
  input.value = '';
  autosize();
  S.running = true;
  welcome(false);
  $('btn-send').disabled = true;
  $('btn-stop').classList.remove('hidden');
  $('hint').textContent = 'MAIRON در حال کار است…';
  $('step-badge').classList.add('hidden');
  await M.send({ text, cwd: S.cwd, yolo: S.yolo, sessionId: S.sessionId, history: S.history, transcript: S.transcript });
}

/* ═══════════════ sessions ═══════════════ */
async function refreshSessions() {
  const list = await M.listSessions();
  const box = $('sessions');
  box.innerHTML = '';
  if (!list.length) { box.innerHTML = '<div class="empty">هنوز گفتگویی نیست</div>'; return; }
  for (const s of list) {
    const d = document.createElement('div');
    d.className = 'session-item' + (s.id === S.sessionId ? ' active' : '');
    d.innerHTML = `<span class="session-title" title="${esc(s.title)}">${esc(s.title)}</span><button class="session-del" title="حذف">🗑</button>`;
    d.querySelector('.session-title').addEventListener('click', () => openSession(s.id));
    d.querySelector('.session-del').addEventListener('click', async e => {
      e.stopPropagation();
      if (confirm('این گفتگو حذف شود؟')) { await M.deleteSession(s.id); if (s.id === S.sessionId) newChat(); refreshSessions(); }
    });
    box.appendChild(d);
  }
}

async function openSession(id) {
  if (S.running) { toast('اول کار جاری را متوقف کن'); return; }
  const s = await M.loadSession(id);
  if (!s) { toast('گفتگو پیدا نشد'); return; }
  S.sessionId = id;
  S.cwd = s.cwd || S.cwd;
  S.history = s.history || [];
  S.transcript = s.transcript || [];
  updateCwd();
  renderFullTranscript();
  welcome(S.transcript.length === 0);
  refreshSessions();
}

function newChat() {
  if (S.running) { toast('اول کار جاری را متوقف کن'); return; }
  S.sessionId = null; S.history = []; S.transcript = []; S.liveBuf = '';
  clearLive();
  $('transcript').innerHTML = '';
  welcome(true);
  refreshSessions();
  $('input').focus();
}

/* ═══════════════ skills ═══════════════ */
async function refreshSkills() {
  const list = await M.skills();
  const box = $('skills');
  box.innerHTML = '';
  $('skills-count').textContent = list.length ? `(${list.length})` : '';
  for (const s of list) {
    const d = document.createElement('div');
    d.className = 'skill-item';
    d.innerHTML = `<b>${esc(s.name)}</b><br><span style="font-size:11px;color:var(--text-faint)">${esc(s.desc).slice(0, 60)}</span>`;
    d.addEventListener('click', async () => {
      const body = await M.skillRead(s.name);
      $('skill-title').textContent = '🧩 ' + s.name;
      $('skill-body').textContent = body || '(خالی)';
      $('modal-skill').classList.remove('hidden');
    });
    box.appendChild(d);
  }
}

/* ═══════════════ settings ═══════════════ */
let cfgCache = null;
async function openSettings() {
  const c = await M.getConfig();
  cfgCache = c;
  $('cfg-name').value = c.config.agent.name || '';
  $('cfg-lang').value = c.config.agent.language || 'auto';
  $('cfg-confirm').checked = c.config.agent.confirm_bash !== false;
  $('cfg-steps').value = c.config.agent.max_steps || 12;
  $('cfg-tokens').value = c.config.agent.max_tokens || 4096;
  $('cfg-order').value = (c.config.cascade.order || []).join(', ');
  $('cfg-purl').value = c.config.provider.base_url || '';
  $('cfg-pmodel').value = c.config.provider.model || '';
  $('cfg-pkey').value = c.config.provider.api_key || '';
  $('cfg-path').textContent = 'فایل تنظیمات: ' + c.configPath + '  ·  حافظه: ' + c.memoryPath;
  $('modal-settings').classList.remove('hidden');
}

async function saveSettings() {
  if (!cfgCache) return;
  const order = $('cfg-order').value.split(',').map(x => x.trim()).filter(Boolean);
  await M.setConfig({
    agent: {
      name: $('cfg-name').value,
      language: $('cfg-lang').value,
      confirm_bash: $('cfg-confirm').checked,
      max_steps: Number($('cfg-steps').value) || 12,
      max_tokens: Number($('cfg-tokens').value) || 4096,
    },
    order,
    provider: { base_url: $('cfg-purl').value, api_key: $('cfg-pkey').value, model: $('cfg-pmodel').value },
  });
  $('modal-settings').classList.add('hidden');
  toast('تنظیمات ذخیره شد ✓');
}

/* ═══════════════ cwd ═══════════════ */
async function changeCwd() {
  const p = await M.openFolder();
  if (p) { S.cwd = p; updateCwd(); toast('پوشه کاری تغییر کرد'); }
}
function updateCwd() { $('cwd-label').textContent = S.cwd || '…'; }

/* ═══════════════ misc UI ═══════════════ */
function autosize() {
  const t = $('input');
  t.style.height = 'auto';
  t.style.height = Math.min(t.scrollHeight, 180) + 'px';
}

document.addEventListener('click', e => {
  const t = e.target;
  if (t.closest('.cb-copy')) {
    const btn = t.closest('.cb-copy');
    const id = btn.getAttribute('data-copy-id');
    if (rawCodeMap.has(id)) copyText(rawCodeMap.get(id));
    return;
  }
  if (t.closest('.tool-head')) {
    const card = t.closest('.tool-card');
    const body = card.querySelector('.tool-body');
    if (body) body.style.display = body.style.display === 'none' ? '' : 'none';
    return;
  }
  if (t.closest('[data-appr]')) {
    const btn = t.closest('[data-appr]');
    M.approve(Number(btn.getAttribute('data-id')), btn.getAttribute('data-appr') === '1');
    if (S.pendingApprovalEl) { S.pendingApprovalEl.remove(); S.pendingApprovalEl = null; }
    toast(btn.getAttribute('data-appr') === '1' ? 'اجازه داده شد' : 'رد شد');
    return;
  }
  if (t.closest('.ext-link')) {
    e.preventDefault();
    const href = t.closest('.ext-link').getAttribute('data-href');
    if (M.openExternal) M.openExternal(href);
    return;
  }
  if (t.closest('[data-close]')) {
    $(t.closest('[data-close]').getAttribute('data-close')).classList.add('hidden');
    return;
  }
  if (t.closest('.chip[data-fill]')) {
    $('input').value = t.closest('.chip[data-fill]').getAttribute('data-fill');
    autosize();
    $('input').focus();
    return;
  }
});

$('btn-send').textContent = '↑';
$('btn-send').addEventListener('click', sendMessage);
$('btn-stop').addEventListener('click', async () => { await M.stop(); toast('در حال توقف…'); });
$('btn-new').addEventListener('click', newChat);
$('btn-cwd').addEventListener('click', changeCwd);
$('btn-settings').addEventListener('click', openSettings);
$('btn-cli').addEventListener('click', async () => {
  const r = await M.openTerminal(S.cwd);
  if (r && r.ok) toast('ترمینال CLI باز شد');
  else toast(r && r.error || 'خطا در باز کردن ترمینال');
});
$('cfg-save').addEventListener('click', saveSettings);
$('input').addEventListener('input', autosize);
$('input').addEventListener('keydown', e => {
  if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); sendMessage(); }
});
$('yolo').addEventListener('change', e => {
  S.yolo = e.target.checked;
  if (S.yolo) toast('⚡ حالت یولو: دستورها بدون تأیید اجرا می‌شوند');
});
document.addEventListener('keydown', e => { if (e.key === 'Escape') document.querySelectorAll('.modal').forEach(m => m.classList.add('hidden')); });

/* ═══════════════ boot ═══════════════ */
(async function boot() {
  try {
    const c = await M.getConfig();
    S.cwd = c.defaultCwd || null;
    $('ver').textContent = 'v' + c.version + (c.cli ? ' · CLI ✓' : '');
    updateCwd();
  } catch (e) {}
  refreshSessions();
  refreshSkills();
  autosize();
  $('input').focus();
  if (IS_DEMO) toast('نسخه نمایشی UI — بدون backend');
})();
