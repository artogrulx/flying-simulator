'use strict';
// Flying Simulator for Windows: the program that opens the game in its own window.
// It asks Windows for the fastest graphics card, lets the game use lots of memory, keeps itself up to date
// (the program through electron-updater, the game files through content.js) and nothing else.
const { app, BrowserWindow, protocol, session, shell, ipcMain, Menu, dialog, powerSaveBlocker, nativeTheme } = require('electron');
const path = require('path');
const fs = require('fs');
const os = require('os');
const { Content } = require('./content');

// Where updates come from. A copy of the program run from source (not installed) can point somewhere else for testing.
const SITE = !app.isPackaged && process.env.FLYSIM_SITE ? process.env.FLYSIM_SITE.replace(/\/+$/, '') : 'https://flying-simulator.onrender.com';
const ORIGIN = 'game://app/';

// ---- speed: set before Chromium starts ----
const ramMB = Math.round(os.totalmem() / 1048576);
const heapMB = Math.min(8192, Math.max(2048, Math.round(ramMB / 2))); // up to half of the memory, for terrain, buildings and textures
app.commandLine.appendSwitch('js-flags', `--max-old-space-size=${heapMB}`);
for (const flag of [
  'ignore-gpu-blocklist',           // use the graphics card even when its driver is on Chromium's cautious list
  'enable-gpu-rasterization',
  'enable-zero-copy',
  'force_high_performance_gpu',     // on a laptop with two graphics chips, pick the strong one
  'disable-gpu-process-crash-limit',// restart the graphics process after a crash instead of dropping to slow software drawing
  'disable-renderer-backgrounding',
  'disable-background-timer-throttling',
  'disable-backgrounding-occluded-windows',
]) app.commandLine.appendSwitch(flag);
app.commandLine.appendSwitch('disable-features', 'CalculateNativeWinOcclusion');
app.commandLine.appendSwitch('autoplay-policy', 'no-user-gesture-required');
nativeTheme.themeSource = 'dark';

protocol.registerSchemesAsPrivileged([{ scheme: 'game', privileges: { standard: true, secure: true, supportFetchAPI: true, corsEnabled: true } }]);

if (!app.requestSingleInstanceLock()) { app.quit(); process.exit(0); }

let win = null, splash = null, shown = false, content = null, gpuCrashes = 0, blocker = -1;
const states = { app: { kind: 'idle' }, game: { kind: 'idle' } };

// ---- window position and size are remembered ----
const stateFile = () => path.join(app.getPath('userData'), 'window.json');
function loadWindowState() { try { return JSON.parse(fs.readFileSync(stateFile(), 'utf8')); } catch { return {}; } }
function saveWindowState() {
  if (!win || win.isDestroyed()) return;
  try {
    const b = win.isMaximized() || win.isFullScreen() ? (loadWindowState().bounds || null) : win.getBounds();
    fs.writeFileSync(stateFile(), JSON.stringify({ bounds: b, max: win.isMaximized(), full: win.isFullScreen() }));
  } catch { /* not worth stopping for */ }
}

// ---- the game's files, served as game://app/ (so the page is a normal secure page: gamepads, HID, storage all work) ----
const MIME = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.mjs': 'text/javascript; charset=utf-8', '.json': 'application/json',
  '.wasm': 'application/wasm', '.txt': 'text/plain; charset=utf-8', '.css': 'text/css; charset=utf-8', '.png': 'image/png', '.jpg': 'image/jpeg', '.svg': 'image/svg+xml',
  '.glb': 'model/gltf-binary', '.bin': 'application/octet-stream' };
function serveGame(request) {
  let rel;
  try { rel = decodeURIComponent(new URL(request.url).pathname); } catch { return new Response('bad address', { status: 400 }); }
  rel = path.posix.normalize(rel === '/' ? '/index.html' : rel).replace(/^\/+/, '');
  if (!rel || rel.startsWith('..') || rel.includes('\\') || rel.includes('\0')) return new Response('not allowed', { status: 403 });
  for (const root of content.roots()) {
    const file = path.join(root, rel);
    if (!file.startsWith(root + path.sep)) continue;
    try {
      if (!fs.statSync(file).isFile()) continue;
      return new Response(fs.readFileSync(file), { headers: { 'content-type': MIME[path.extname(file).toLowerCase()] || 'application/octet-stream', 'cache-control': 'no-cache' } });
    } catch { /* try the next folder */ }
  }
  return new Response('not found', { status: 404 });
}

// ---- the picture shown while the program starts ----
function showSplash() {
  splash = new BrowserWindow({ width: 760, height: 428, frame: false, resizable: false, movable: true, show: false, center: true, backgroundColor: '#06101d',
    title: 'Flying Simulator', icon: path.join(__dirname, 'build', 'icon.ico'), webPreferences: { sandbox: true, contextIsolation: true, devTools: false } });
  splash.once('ready-to-show', () => splash && splash.show());
  splash.loadFile(path.join(__dirname, 'splash.html'));
}
function splashStatus(text, pct) {
  if (splash && !splash.isDestroyed()) splash.webContents.executeJavaScript(`setStatus(${JSON.stringify(text)}, ${Number(pct) || 0})`).catch(() => { });
}

// ---- information for the game's settings page (the page itself reads the graphics card's name from WebGL) ----
async function info() {
  return { version: app.getVersion(), cores: os.cpus().length, ramGB: Math.round(os.totalmem() / 2 ** 30), platform: process.platform };
}

// ---- update messages to the page ----
function summary() {
  const order = ['ready', 'downloading', 'checking', 'error', 'none', 'idle'];
  const a = [states.app, states.game].sort((p, q) => order.indexOf(p.kind) - order.indexOf(q.kind));
  return a[0];
}
function publish() { if (win && !win.isDestroyed()) win.webContents.send('desktop:update', summary()); }
function setState(which, s) { states[which] = Object.assign({ what: which }, s); publish(); }

async function checkGameFiles() {
  setState('game', { kind: 'checking' });
  try {
    const r = await content.check(percent => setState('game', { kind: 'downloading', percent }));
    setState('game', { kind: r === 'ready' ? 'ready' : 'none' });
  } catch (e) { setState('game', { kind: 'error' }); log('game files: ' + e.message); }
}

let autoUpdater = null;
function startProgramUpdates() {
  if (!app.isPackaged) return; // an installed program only
  try {
    ({ autoUpdater } = require('electron-updater'));
    autoUpdater.logger = { info: log, warn: log, error: log, debug() { } };
    autoUpdater.autoDownload = true;
    autoUpdater.autoInstallOnAppQuit = true; // like Chrome: the new version installs by itself when the game is closed
    autoUpdater.allowDowngrade = false;
    autoUpdater.on('checking-for-update', () => setState('app', { kind: 'checking' }));
    autoUpdater.on('update-not-available', () => setState('app', { kind: 'none' }));
    autoUpdater.on('update-available', i => setState('app', { kind: 'downloading', percent: 0, version: i.version }));
    autoUpdater.on('download-progress', p => setState('app', { kind: 'downloading', percent: Math.round(p.percent), version: states.app.version }));
    autoUpdater.on('update-downloaded', i => setState('app', { kind: 'ready', version: i.version }));
    autoUpdater.on('error', e => { setState('app', { kind: 'error' }); log('program update: ' + (e && e.message)); });
    const look = () => autoUpdater.checkForUpdates().catch(e => log('program update: ' + (e && e.message)));
    look();
    setInterval(() => { if (states.app.kind !== 'ready' && states.app.kind !== 'downloading') look(); }, 3 * 3600 * 1000);
  } catch (e) { log('updater: ' + e.message); }
}

function log(text) {
  try { fs.appendFileSync(path.join(app.getPath('userData'), 'program.log'), `${new Date().toISOString()} ${String(text).slice(0, 400)}\n`); } catch { /* ignore */ }
}

// ---- the game window ----
function createWindow() {
  const st = loadWindowState();
  win = new BrowserWindow({
    width: (st.bounds && st.bounds.width) || 1600, height: (st.bounds && st.bounds.height) || 900,
    x: st.bounds && st.bounds.x, y: st.bounds && st.bounds.y, minWidth: 900, minHeight: 540,
    show: false, backgroundColor: '#05080f', title: 'Flying Simulator', autoHideMenuBar: true,
    icon: path.join(__dirname, 'build', 'icon.ico'),
    webPreferences: { preload: path.join(__dirname, 'preload.js'), contextIsolation: true, nodeIntegration: false, sandbox: true, backgroundThrottling: false,
      spellcheck: false, devTools: !app.isPackaged || process.argv.includes('--devtools') },
  });
  win.removeMenu();
  win.on('close', saveWindowState);
  win.on('closed', () => { win = null; });
  win.webContents.setWindowOpenHandler(({ url }) => { if (/^https:\/\//i.test(url)) shell.openExternal(url); return { action: 'deny' }; });
  win.webContents.on('will-navigate', (e, url) => { if (!url.startsWith(ORIGIN)) { e.preventDefault(); if (/^https:\/\//i.test(url)) shell.openExternal(url); } });
  win.webContents.on('before-input-event', (e, input) => {
    if (input.type !== 'keyDown') return;
    if (input.key === 'F11' || (input.alt && input.key === 'Enter')) { e.preventDefault(); win.setFullScreen(!win.isFullScreen()); }
  });
  win.webContents.on('render-process-gone', (_e, d) => { log('page process gone: ' + d.reason); if (d.reason !== 'clean-exit' && win && !win.isDestroyed()) win.reload(); });
  win.loadURL(ORIGIN + 'index.html');
  setTimeout(() => showGame(), 25000); // never wait forever
}

function showGame() {
  if (shown || !win || win.isDestroyed()) return;
  shown = true;
  const st = loadWindowState();
  if (st.max) win.maximize();
  if (st.full) win.setFullScreen(true);
  win.show(); win.focus();
  if (splash && !splash.isDestroyed()) { splash.close(); splash = null; }
  blocker = powerSaveBlocker.start('prevent-display-sleep'); // no screen saver in the middle of a landing
  boostPriority(); setInterval(boostPriority, 15000);
  setTimeout(() => { checkGameFiles(); startProgramUpdates(); }, 4000); // let the game start first
}

// the game and its helper processes get a little more of the processor than other programs
function boostPriority() {
  for (const m of app.getAppMetrics()) { try { os.setPriority(m.pid, os.constants.priority.PRIORITY_ABOVE_NORMAL); } catch { /* some helpers may not allow it */ } }
}

function fromGame(event) { return !!win && event.sender === win.webContents; }

app.on('second-instance', () => { if (win) { if (win.isMinimized()) win.restore(); win.focus(); } });
app.on('window-all-closed', () => app.quit());
app.on('before-quit', () => { if (blocker >= 0) powerSaveBlocker.stop(blocker); });
app.on('child-process-gone', (_e, d) => {
  if (d.type !== 'GPU' || d.reason === 'clean-exit') return;
  log('graphics process stopped: ' + d.reason);
  if (++gpuCrashes === 4 && win) dialog.showMessageBox(win, { type: 'warning', title: 'Flying Simulator', message: 'The graphics driver keeps stopping.', detail: 'Please update your graphics driver, then start the game again.', buttons: ['OK'] });
});

app.whenReady().then(() => {
  app.setAppUserModelId('com.flyingsimulator.game');
  Menu.setApplicationMenu(null);
  content = new Content(SITE);
  showSplash(); splashStatus('Starting graphics…', 15);

  const ses = session.defaultSession;
  ses.setUserAgent(ses.getUserAgent().replace(/\s*Electron\/\S+/, '').replace(/\s*flying-simulator\/\S+/i, '')); // tile servers see an ordinary browser
  const allowed = new Set(['hid', 'fullscreen', 'pointerLock', 'clipboard-sanitized-write']);
  ses.setPermissionRequestHandler((_wc, permission, cb) => cb(allowed.has(permission)));
  ses.setPermissionCheckHandler((_wc, permission) => allowed.has(permission));
  ses.setDevicePermissionHandler(d => d.deviceType === 'hid');
  ses.on('select-hid-device', (event, details, callback) => { // a PlayStation controller first, otherwise the first game controller that matches
    event.preventDefault();
    const list = details.deviceList || [];
    const pick = list.find(d => d.vendorId === 0x054c) || list[0];
    callback(pick ? pick.deviceId : undefined);
  });
  protocol.handle('game', serveGame);

  ipcMain.handle('desktop:info', e => (fromGame(e) ? info() : null));
  ipcMain.on('desktop:ready', e => { if (fromGame(e)) { splashStatus('Ready', 100); setTimeout(showGame, 250); } });
  ipcMain.on('desktop:hello', e => { if (fromGame(e)) publish(); });
  ipcMain.on('desktop:check', e => { if (!fromGame(e)) return; checkGameFiles(); if (autoUpdater && states.app.kind !== 'downloading') autoUpdater.checkForUpdates().catch(() => { }); });
  ipcMain.on('desktop:fullscreen', e => { if (fromGame(e) && win) win.setFullScreen(!win.isFullScreen()); });
  ipcMain.on('desktop:restart', e => {
    if (!fromGame(e)) return;
    if (states.app.kind === 'ready' && autoUpdater) autoUpdater.quitAndInstall(true, true); // silent, and the game opens again by itself
    else { app.relaunch(); app.exit(0); }                                                       // new game files are read at start
  });

  splashStatus('Loading the world…', 45);
  createWindow();
});
