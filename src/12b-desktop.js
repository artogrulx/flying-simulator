// ===== The installed Windows program: update notices, the graphics card in use, full screen =====
// This only runs inside the program from the installer. It has window.desktop (see desktop/preload.js); a web page does not.
if (DESKTOP) {
  const box = $('desktopBox'), line = $('deskInfo'), btnCheck = $('deskCheck'), btnUpdate = $('deskUpdate'), btnFull = $('deskFull');
  let info = null, now = { kind: 'idle' };
  // which graphics card is drawing this: WebGL knows, and says "SwiftShader" or "llvmpipe" when Windows fell back to the processor
  const card = (() => {
    try {
      const gl = renderer.getContext(), ext = gl.getExtension('WEBGL_debug_renderer_info');
      const raw = String(gl.getParameter(ext ? ext.UNMASKED_RENDERER_WEBGL : gl.RENDERER));
      const parts = raw.replace(/^ANGLE \(|\)$/g, '').split(', ');
      const name = (parts.length > 1 ? parts[1] : parts[0]).replace(/\s+Direct3D.*$|\s*\(0x[0-9a-f]+\)/gi, '').trim();
      return { name, hardware: !/swiftshader|llvmpipe|software|basic render/i.test(raw) };
    } catch { return { name: '', hardware: true }; }
  })();
  const NOTE = {
    idle: '', checking: 'Looking for updates…', none: 'You have the newest version.', error: 'Could not look for updates just now. It will try again later.',
  };
  function show() {
    const gpu = info ? `${card.name || 'Graphics card'}${card.hardware ? '' : ' (not in use: update your graphics driver)'} · ${info.cores} processor cores · ${info.ramGB} GB memory` : '';
    let note = NOTE[now.kind] || '';
    if (now.kind === 'downloading') note = `Downloading ${now.what === 'game' ? 'the new game files' : 'an update'}… ${now.percent || 0}%`;
    if (now.kind === 'ready') note = now.what === 'game' ? 'New game files are ready.' : `Update ${now.version || ''} is ready.`;
    line.textContent = `Version ${info ? info.version : ''} · ${gpu}${note ? ' · ' + note : ''}`;
    btnUpdate.hidden = now.kind !== 'ready';
  }
  box.hidden = false;
  if (!card.hardware) setTimeout(() => toast('The game is drawing with the processor, not your graphics card. Update the graphics driver to fix it.', 'warn', 12000), 4000);
  desktop.info().then(i => { info = i; show(); });
  desktop.onUpdate(s => {
    const was = now.kind; now = s; show();
    if (s.kind === 'ready' && was !== 'ready') toast(s.what === 'game' ? 'New game files are ready: restart the game to use them' : 'An update is ready: it installs when you close the game', 'good', 9000);
  });
  btnCheck.onclick = () => desktop.check();
  btnUpdate.onclick = () => desktop.restart();
  btnFull.onclick = () => desktop.fullscreen();
  // tell the program the window is up, so it can close its start-up picture
  let told = false; const tell = () => { if (!told) { told = true; desktop.ready(); } };
  requestAnimationFrame(() => requestAnimationFrame(tell)); setTimeout(tell, 1500); // a window that is still hidden may not draw frames yet
}
