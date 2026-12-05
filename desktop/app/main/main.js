// MAIRON Code — Electron main process
'use strict';
const { app, BrowserWindow, ipcMain, dialog, Menu, shell, protocol, net } = require('electron');
const path = require('path');
const fs = require('fs');
const { spawn } = require('child_process');
const { Engine } = require('./engine');
const skillsMod = require('./skills');

let win = null;
let engine = null;

const APP_VERSION = '0.3.0';

// Serve the built React UI (Next.js static export) over a standard scheme so
// absolute /_next/... asset paths resolve inside the packaged app.
protocol.registerSchemesAsPrivileged([
  { scheme: 'mairon', privileges: { standard: true, secure: true, supportFetchAPI: true } },
]);

const MIME = {
  '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css',
  '.json': 'application/json', '.png': 'image/png', '.jpg': 'image/jpeg',
  '.svg': 'image/svg+xml', '.ico': 'image/x-icon', '.woff': 'font/woff',
  '.woff2': 'font/woff2', '.txt': 'text/plain', '.map': 'application/json',
};

function serveRenderer(url) {
  const root = path.join(__dirname, '..', 'renderer');
  let pathname = decodeURIComponent((url.pathname || '/').replace(/^\//, ''));
  if (!pathname || pathname.endsWith('/')) pathname += 'index.html';
  const filePath = path.normalize(path.join(root, pathname));
  if (!filePath.startsWith(root)) return new Response('forbidden', { status: 403 });
  try {
    const data = fs.readFileSync(filePath);
    return new Response(data, {
      headers: { 'content-type': MIME[path.extname(filePath).toLowerCase()] || 'application/octet-stream' },
    });
  } catch (e) {
    // SPA-ish fallback to the shell entry
    try {
      const data = fs.readFileSync(path.join(root, 'index.html'));
      return new Response(data, { headers: { 'content-type': 'text/html' } });
    } catch (e2) {
      return new Response('not found', { status: 404 });
    }
  }
}

function cliPath() {
  // CLI sidecar sits in app/bin/ both in dev and packaged (resources/app/bin)
  const p = path.join(__dirname, '..', 'bin', 'mairon-cli.exe');
  return fs.existsSync(p) ? p : null;
}

function createWindow() {
  win = new BrowserWindow({
    width: 1320,
    height: 860,
    minWidth: 960,
    minHeight: 620,
    backgroundColor: '#0b0b10',
    title: 'MAIRON Code',
    icon: path.join(__dirname, '..', 'assets', 'dragon-256.png'),
    show: false,
    webPreferences: {
      preload: path.join(__dirname, 'preload.js'),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
      spellcheck: false,
    },
  });
  win.removeMenu();
  win.loadURL('mairon://app/index.html');
  win.once('ready-to-show', () => win.show());
  win.on('closed', () => { win = null; });
}

const gotLock = app.requestSingleInstanceLock();
if (!gotLock) {
  app.quit();
} else {
  app.on('second-instance', () => {
    if (win) { if (win.isMinimized()) win.restore(); win.focus(); }
  });

  app.whenReady().then(() => {
    protocol.handle('mairon', serveRenderer);
    engine = new Engine(ev => {
      if (win && !win.isDestroyed()) win.webContents.send('mairon:event', ev);
    });
    engine.init();
    createWindow();
    app.on('activate', () => { if (!win) createWindow(); });
  });
}

app.on('window-all-closed', () => { app.quit(); });

// ---- IPC -------------------------------------------------------------------
ipcMain.handle('mairon:send', async (e, payload) => {
  try {
    return await engine.start(payload || {});
  } catch (err) {
    return { ok: false, error: String(err && err.message || err) };
  }
});

ipcMain.handle('mairon:stop', async () => { engine.stop(); return true; });

ipcMain.handle('mairon:approve', (e, { id, granted }) => {
  engine.resolveApproval(Number(id), !!granted);
  return true;
});

ipcMain.handle('mairon:sessions:list', () => engine.listSessions());
ipcMain.handle('mairon:sessions:load', (e, id) => engine.loadSession(id));
ipcMain.handle('mairon:sessions:delete', (e, id) => engine.deleteSession(id));

ipcMain.handle('mairon:skills', () => {
  const cwd = (engine.state && engine.state.cwd) || null;
  return skillsMod.discover(cwd).map(s => ({ name: s.name, desc: s.desc }));
});

ipcMain.handle('mairon:skill:read', (e, name) => {
  const cwd = (engine.state && engine.state.cwd) || null;
  const s = skillsMod.discover(cwd).find(x => x.name === name);
  return s ? s.body : null;
});

ipcMain.handle('mairon:config:get', () => {
  engine.init();
  const cfg = engine.config;
  return {
    configPath: engine.cfgPath,
    config: cfg,
    memoryPath: engine.memoryPath,
    defaultCwd: app.getPath('home'),
    version: APP_VERSION,
    cli: !!cliPath(),
  };
});

ipcMain.handle('mairon:config:set', (e, partial) => {
  engine.init();
  const cfg = engine.config;
  const a = partial.agent || {};
  if (typeof a.name === 'string' && a.name.trim()) cfg.agent.name = a.name.trim();
  if (typeof a.language === 'string') cfg.agent.language = a.language;
  if (typeof a.confirm_bash === 'boolean') cfg.agent.confirm_bash = a.confirm_bash;
  if (Number(a.max_steps) > 0) cfg.agent.max_steps = Number(a.max_steps);
  if (Number(a.max_tokens) > 0) cfg.agent.max_tokens = Number(a.max_tokens);
  if (Array.isArray(partial.order) && partial.order.length) {
    cfg.cascade.order = partial.order.map(String).filter(Boolean);
  }
  const pv = partial.provider || {};
  cfg.provider = {
    base_url: typeof pv.base_url === 'string' && pv.base_url.trim() ? pv.base_url.trim() : null,
    api_key: typeof pv.api_key === 'string' && pv.api_key.trim() ? pv.api_key.trim() : null,
    model: typeof pv.model === 'string' && pv.model.trim() ? pv.model.trim() : null,
  };
  require('./config').saveConfig(cfg);
  return { ok: true };
});

ipcMain.handle('mairon:open-folder', async () => {
  const r = await dialog.showOpenDialog(win, {
    title: 'انتخاب پوشه پروژه',
    properties: ['openDirectory'],
    defaultPath: (engine.state && engine.state.cwd) || app.getPath('home'),
  });
  if (r.canceled || !r.filePaths.length) return null;
  return r.filePaths[0];
});

ipcMain.handle('mairon:open-terminal', (e, cwd) => {
  const cli = cliPath();
  if (!cli) return { ok: false, error: 'mairon-cli.exe not found' };
  const dir = cwd || app.getPath('home');
  if (process.platform === 'win32') {
    spawn('cmd.exe', ['/k', `cd /d "${dir}" && "${cli}"`], { detached: true, stdio: 'ignore', windowsHide: false }).unref();
  } else {
    spawn(process.env.SHELL || '/bin/sh', [], { cwd: dir, detached: true, stdio: 'ignore' }).unref();
  }
  return { ok: true };
});

ipcMain.handle('mairon:versions', () => ({ version: APP_VERSION, electron: process.versions.electron }));

ipcMain.handle('mairon:open-external', (e, url) => {
  if (typeof url === 'string' && /^https?:\/\//i.test(url)) shell.openExternal(url);
  return true;
});
