// MAIRON Code — preload (secure bridge)
'use strict';
const { contextBridge, ipcRenderer } = require('electron');

contextBridge.exposeInMainWorld('mairon', {
  send: (payload) => ipcRenderer.invoke('mairon:send', payload),
  stop: () => ipcRenderer.invoke('mairon:stop'),
  approve: (id, granted) => ipcRenderer.invoke('mairon:approve', { id, granted }),
  listSessions: () => ipcRenderer.invoke('mairon:sessions:list'),
  loadSession: (id) => ipcRenderer.invoke('mairon:sessions:load', id),
  deleteSession: (id) => ipcRenderer.invoke('mairon:sessions:delete', id),
  skills: () => ipcRenderer.invoke('mairon:skills'),
  skillRead: (name) => ipcRenderer.invoke('mairon:skill:read', name),
  getConfig: () => ipcRenderer.invoke('mairon:config:get'),
  setConfig: (c) => ipcRenderer.invoke('mairon:config:set', c),
  openFolder: () => ipcRenderer.invoke('mairon:open-folder'),
  openTerminal: (cwd) => ipcRenderer.invoke('mairon:open-terminal', cwd),
  versions: () => ipcRenderer.invoke('mairon:versions'),
  openExternal: (url) => ipcRenderer.invoke('mairon:open-external', url),
  onEvent: (cb) => { ipcRenderer.on('mairon:event', (e, ev) => cb(ev)); },
});
