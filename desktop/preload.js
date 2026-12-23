'use strict';
// The only things the game page may ask the program to do. The page cannot reach Node or the file system.
const { contextBridge, ipcRenderer } = require('electron');

contextBridge.exposeInMainWorld('desktop', {
  info: () => ipcRenderer.invoke('desktop:info'),
  ready: () => ipcRenderer.send('desktop:ready'),
  onUpdate: cb => { ipcRenderer.on('desktop:update', (_e, s) => cb(s)); ipcRenderer.send('desktop:hello'); },
  check: () => ipcRenderer.send('desktop:check'),
  restart: () => ipcRenderer.send('desktop:restart'),
  fullscreen: () => ipcRenderer.send('desktop:fullscreen'),
});
