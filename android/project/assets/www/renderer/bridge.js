// MAIRON Code — Android bridge (implements window.mairon over the Java JS-bridge)
// The full desktop UI (app.js) is unchanged; only the transport swaps IPC -> Android bridge.
'use strict';
(function () {
  const listeners = [];
  let pendingSend = false;
  let resolveSend = null;

  function raw(name, argStr) {
    try {
      const r = window.MaironBridge && window.MaironBridge.call(name, argStr == null ? null : argStr);
      if (r == null || r === '') return null;
      return JSON.parse(r);
    } catch (e) { return null; }
  }

  // Java pushes events here on the UI thread.
  window.__maironEvent = function (json) {
    let ev;
    try { ev = JSON.parse(json); } catch (e) { return; }
    if (ev.type === 'done' || ev.type === 'aborted' || ev.type === 'error') {
      if (resolveSend) { const r = resolveSend; resolveSend = null; pendingSend = false; r(ev); }
    }
    for (const cb of listeners) { try { cb(ev); } catch (e) {} }
  };

  window.mairon = {
    send: function (payload) {
      if (pendingSend) return Promise.resolve({ ok: false, error: 'a task is already running' });
      pendingSend = true;
      return new Promise(function (resolve) {
        resolveSend = resolve;
        raw('send', JSON.stringify(payload || {}));
      });
    },
    stop: function () { raw('stop'); return Promise.resolve(true); },
    approve: function (id, granted) { raw('approve', JSON.stringify({ id: id, granted: !!granted })); return Promise.resolve(true); },
    listSessions: function () { return Promise.resolve(raw('sessions_list') || []); },
    loadSession: function (id) { return Promise.resolve(raw('session_load', JSON.stringify({ id: id }))); },
    deleteSession: function (id) { return Promise.resolve(raw('session_delete', JSON.stringify({ id: id }))); },
    skills: function () { return Promise.resolve(raw('skills') || []); },
    skillRead: function (name) { return Promise.resolve(raw('skill_read', JSON.stringify({ name: name }))); },
    getConfig: function () { return Promise.resolve(raw('config_get')); },
    setConfig: function (c) { raw('config_set', JSON.stringify(c || {})); return Promise.resolve({ ok: true }); },
    openFolder: function () {
      return new Promise(function (resolve) {
        const st = raw('workspace_info') || {};
        const def = st.cwd || st.defaultCwd || '';
        const p = window.prompt('مسیر پوشهٔ کاری را وارد کن (اینجا فایل‌ها ساخته می‌شوند):', def);
        resolve(p || null);
      });
    },
    openTerminal: function () { return Promise.resolve({ ok: false, error: 'ترمینال CLI روی اندروید در دسترس نیست' }); },
    versions: function () { return Promise.resolve(raw('versions') || { version: '0.2.0-android', electron: 'android' }); },
    openExternal: function (url) { raw('open_external', JSON.stringify({ url: url })); },
    onEvent: function (cb) { listeners.push(cb); },
  };

  // mobile: slide-in sidebar toggle (mobile.css shows/hides #sidebar)
  document.addEventListener('DOMContentLoaded', function () {
    if (document.getElementById('btn-menu')) return;
    const b = document.createElement('button');
    b.id = 'btn-menu';
    b.setAttribute('aria-label', 'منو');
    b.innerHTML = '☰';
    b.addEventListener('click', function () {
      document.body.classList.toggle('sidebar-open');
    });
    document.body.appendChild(b);
    // tapping the chat area closes the drawer
    document.getElementById('chat-scroll').addEventListener('click', function () {
      document.body.classList.remove('sidebar-open');
    });
    const sb = document.getElementById('sidebar');
    sb.addEventListener('click', function (e) {
      if (e.target.closest('.session-title') || e.target.closest('#btn-new') || e.target.closest('#btn-settings') || e.target.closest('#btn-cli')) {
        document.body.classList.remove('sidebar-open');
      }
    });
  });
})();
