// MAIRON Code — LLM cascade (mirrors Rust llm.rs, keyless lanes)
'use strict';

function kilo(model) {
  return { name: String(model).split('/').pop(), url: 'https://api.kilo.ai/api/gateway/v1/chat/completions', model, api_key: null };
}
function ovh(model) {
  return { name: model, url: 'https://oai.endpoints.kepler.ai.cloud.ovh.net/v1/chat/completions', model, api_key: null };
}

function laneById(id) {
  switch (id) {
    case 'ernie-flash': return kilo('baidu/ernie-5.5-flash-preview:free');
    case 'nemotron-super': return kilo('nvidia/nemotron-3.5-super-vl:free');
    case 'nemotron-ultra': return kilo('nvidia/nemotron-3-ultra-550b-a55b:free');
    case 'gpt-oss-120b': return ovh('gpt-oss-120b');
    case 'qwen-ovh': return ovh('Qwen3.8-27B');
    default: return null;
  }
}

// UI model ids (Claude-shell picker) -> preferred lane
const MODEL_LANES = {
  '0x-alpha': 'ernie-flash',
  '0x-kia': 'nemotron-super',
  '0x-mairon': 'gpt-oss-120b',
};

function buildLanes(order, provider, preferredModel) {
  const lanes = [];
  if (provider && provider.base_url && provider.api_key && provider.model) {
    lanes.push({
      name: 'custom-provider',
      url: String(provider.base_url).replace(/\/+$/, ''),
      model: provider.model,
      api_key: provider.api_key,
    });
  }
  const ids = (order || []).slice();
  const pref = MODEL_LANES[preferredModel] || (laneById(preferredModel) ? preferredModel : null);
  if (pref) {
    const idx = ids.indexOf(pref);
    if (idx > 0) { ids.splice(idx, 1); ids.unshift(pref); }
    else if (idx === -1) ids.unshift(pref);
  }
  for (const id of ids) {
    const l = laneById(id);
    if (l) lanes.push(l);
  }
  return lanes;
}

function extractDelta(line) {
  try {
    const parsed = JSON.parse(line);
    const choice = (parsed.choices || [])[0];
    if (!choice) return null;
    const d = choice.delta || choice.message;
    if (!d || typeof d.content !== 'string' || d.content === '') return null;
    return d.content;
  } catch (e) { return null; }
}

const shortErr = e => String(e && e.message || e).slice(0, 120);

// One request to one lane, streamed. Returns full text or throws Error(message).
async function callLane(lane, system, history, maxTokens, onDelta, signal) {
  const msgs = [{ role: 'system', content: system }].concat(history.map(m => ({ role: m.role, content: m.content })));
  const body = JSON.stringify({
    model: lane.model,
    stream: true,
    max_tokens: maxTokens,
    temperature: 0.2,
    messages: msgs,
  });
  const headers = { 'Content-Type': 'application/json' };
  if (lane.api_key) headers['Authorization'] = 'Bearer ' + lane.api_key;

  const started = Date.now();
  const res = await fetch(lane.url, { method: 'POST', headers, body, signal });
  if (!res.ok) {
    let txt = '';
    try { txt = (await res.text()).slice(0, 160); } catch (e) {}
    throw new Error(`${lane.name}: HTTP ${res.status} ${txt}`);
  }

  const ct = res.headers.get('content-type') || '';
  let full = '';

  if (ct.includes('text/event-stream')) {
    const reader = res.body.getReader();
    const dec = new TextDecoder();
    let buffer = '';
    let done = false;
    while (!done) {
      if (Date.now() - started > 180000) break; // 180s overall cap
      let chunkResult;
      try {
        chunkResult = await withTimeout(reader.read(), 120000, `${lane.name}: stream timeout`);
      } catch (err) {
        try { await reader.cancel(); } catch (e) {}
        throw new Error(`${lane.name}: ${shortErr(err)}`);
      }
      done = chunkResult.done;
      if (chunkResult.value) buffer += dec.decode(chunkResult.value, { stream: true });
      let idx;
      while ((idx = buffer.indexOf('\n')) >= 0) {
        const line = buffer.slice(0, idx).trim();
        buffer = buffer.slice(idx + 1);
        if (!line.startsWith('data:')) continue;
        const data = line.slice(5).trim();
        if (!data || data === '[DONE]') continue;
        const delta = extractDelta(data);
        if (delta) { onDelta(delta); full += delta; }
      }
    }
  } else {
    const txt = await res.text();
    let v;
    try { v = JSON.parse(txt); } catch (e) { throw new Error(`${lane.name}: non-JSON body`); }
    const c = v && v.choices && v.choices[0] && v.choices[0].message && v.choices[0].message.content;
    if (typeof c === 'string' && c.length) { onDelta(c); full += c; }
  }

  if (!full.trim()) throw new Error(`${lane.name}: empty response`);
  return full;
}

function withTimeout(promise, ms, msg) {
  let timer;
  const timeout = new Promise((_, reject) => { timer = setTimeout(() => reject(new Error(msg)), ms); });
  return Promise.race([promise, timeout]).finally(() => clearTimeout(timer));
}

// Try lanes in order until one produces content. Returns {text, lane}.
async function complete(lanes, system, history, maxTokens, onDelta, onLaneError, signal) {
  const errors = [];
  for (const lane of lanes) {
    try {
      const text = await callLane(lane, system, history, maxTokens, onDelta, signal);
      return { text, lane: lane.name };
    } catch (e) {
      if (signal && signal.aborted) throw Object.assign(new Error('aborted'), { aborted: true });
      const msg = `${lane.name}: ${shortErr(e)}`;
      errors.push(msg);
      if (onLaneError) onLaneError(msg);
    }
  }
  throw new Error('همه مسیرهای مدل شکست خوردند:\n' + errors.join('\n').slice(0, 800));
}

module.exports = { buildLanes, laneById, complete };
