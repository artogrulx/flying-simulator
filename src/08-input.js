// ===== Input: keyboard, controllers (Gamepad API and HID), touch, phone tilt, mouse =====
const Input = (() => {
  const keys = new Set();
  const axis = { e: 0, a: 0, r: 0 };           // keyboard ramps
  const touch = { e: 0, a: 0, active: false }, tilt = { on: false, e: 0, a: 0, roll0: 0, pitch0: 0, raw: null };
  const mouse = { e: 0, a: 0, locked: false };
  const look = { dx: 0, dy: 0, zoom: 0, reset: false };
  const held = { brake: false, rudL: false, rudR: false };
  const out = { e: 0, a: 0, r: 0, brake: 0, user: 0 };
  const padStick = new Map(); let onAction = () => { }, plane = null, active = false, lastPad = '';
  const padPrev = new Map();
  const sign = () => settings.invert === 'inverted' ? -1 : 1;
  const act = (name, arg) => onAction(name, arg);

  // ---- keyboard ----
  const PREVENT = new Set(['F1', 'F2', 'F3', 'F4', 'F5', 'F6', 'F7', 'F8', 'F9', 'F10', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'Space', 'Slash', 'Quote', 'Tab', 'Backspace']);
  addEventListener('keydown', e => {
    if (e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement) return;
    if (!active) { if (e.code === 'Escape') act('back'); return; }
    if (PREVENT.has(e.code) || (e.ctrlKey && e.code === 'Period')) e.preventDefault();
    const first = !keys.has(e.code); keys.add(e.code);
    if (!first || e.repeat) return;
    const c = e.code, sh = e.shiftKey;
    switch (c) {
      case 'F1': act('throttleSet', 0); break;
      case 'F4': act('throttleSet', 1); break;
      case 'F5': act('flapsSet', 0); break;
      case 'F6': case 'BracketLeft': act('flapsUp'); break;
      case 'F7': case 'BracketRight': act('flapsDown'); break;
      case 'F8': act('flapsSet', 99); break;
      case 'KeyG': act('gear'); break;
      case 'KeyB': if (sh) act('park'); break;
      case 'Period': if (e.ctrlKey || sh) act('park'); break;
      case 'Slash': act('spoilers'); break;
      case 'KeyZ': act('ap'); break;
      case 'KeyH': act('hdg'); break;
      case 'KeyU': act('alt'); break;
      case 'KeyN': act('nav'); break;
      case 'KeyE': if (sh) act('engine'); break;
      case 'KeyL': act('lights'); break;
      case 'KeyO': act('smoke'); break;
      case 'KeyC': act('view', sh ? -1 : 1); break;
      case 'Digit1': case 'Digit2': case 'Digit3': case 'Digit4': act('viewSet', +c.slice(5) - 1); break;
      case 'KeyM': act('map'); break;
      case 'KeyI': act('panel'); break;
      case 'KeyJ': act('check'); break;
      case 'KeyV': act('replay'); break;
      case 'KeyK': case 'F9': act('photo'); break;
      case 'KeyX': act('drop'); break;
      case 'KeyP': case 'Escape': act('pause'); break;
      case 'KeyR': if (sh) act('restart'); break;
    }
  }, { passive: false });
  addEventListener('keyup', e => keys.delete(e.code));
  addEventListener('blur', () => keys.clear());
  const k = (...codes) => codes.some(c => keys.has(c));

  // ---- touch stick ----
  const stick = $('stick'), knob = stick.querySelector('.knob');
  let stickId = null;
  function stickMove(e) {
    const r = stick.getBoundingClientRect(), cx = r.left + r.width / 2, cy = r.top + r.height / 2, rad = r.width / 2;
    let x = (e.clientX - cx) / rad, y = (e.clientY - cy) / rad; const l = Math.hypot(x, y); if (l > 1) { x /= l; y /= l; }
    touch.a = x; touch.e = y; touch.active = true;
    knob.style.transform = `translate(${x * rad * 0.62}px, ${y * rad * 0.62}px)`;
  }
  stick.addEventListener('pointerdown', e => { stickId = e.pointerId; stick.setPointerCapture(e.pointerId); stickMove(e); e.preventDefault(); });
  stick.addEventListener('pointermove', e => { if (e.pointerId === stickId) stickMove(e); });
  const stickUp = e => { if (e.pointerId !== stickId) return; stickId = null; touch.a = touch.e = 0; touch.active = false; knob.style.transform = ''; };
  stick.addEventListener('pointerup', stickUp); stick.addEventListener('pointercancel', stickUp);

  // ---- levers ----
  function lever(el, set) {
    const track = el.querySelector('.track'); let id = null;
    const move = e => { const r = track.getBoundingClientRect(); set(clamp(1 - (e.clientY - r.top) / r.height, 0, 1), e.type === 'pointerup'); };
    track.addEventListener('pointerdown', e => { id = e.pointerId; track.setPointerCapture(id); move(e); e.preventDefault(); });
    track.addEventListener('pointermove', e => { if (e.pointerId === id) move(e); });
    track.addEventListener('pointerup', e => { if (e.pointerId === id) { move(e); id = null; } });
    track.addEventListener('pointercancel', () => { id = null; });
  }
  lever($('thrLever'), v => act('throttleSet', v));
  lever($('flapLever'), (v, done) => act('flapsLever', v));

  // ---- buttons in the HUD ----
  for (const b of document.querySelectorAll('#hud button[data-act]')) {
    const name = b.dataset.act;
    if (b.classList.contains('hold')) {
      const on = e => { e.preventDefault(); b.setPointerCapture?.(e.pointerId); b.classList.add('down'); held[name] = true; };
      const off = () => { b.classList.remove('down'); held[name] = false; };
      b.addEventListener('pointerdown', on); b.addEventListener('pointerup', off); b.addEventListener('pointercancel', off); b.addEventListener('lostpointercapture', off);
    } else if (b.classList.contains('rep')) {
      let t1 = 0, t2 = 0;
      const stop = () => { clearTimeout(t1); clearInterval(t2); b.classList.remove('down'); };
      b.addEventListener('pointerdown', e => { e.preventDefault(); b.classList.add('down'); act(name); t1 = setTimeout(() => { t2 = setInterval(() => act(name), 90); }, 380); });
      b.addEventListener('pointerup', stop); b.addEventListener('pointercancel', stop); b.addEventListener('pointerleave', stop);
    } else b.addEventListener('click', () => act(name));
  }

  // ---- looking around and zoom: drag on the view, mouse wheel, pinch ----
  const pts = new Map();
  let pinch0 = 0;
  canvas.addEventListener('pointerdown', e => {
    if (!active && !api.looking) return;
    if (active && settings.mouse === 'on' && e.pointerType === 'mouse' && e.button === 0) { canvas.requestPointerLock?.(); return; }
    pts.set(e.pointerId, { x: e.clientX, y: e.clientY }); canvas.setPointerCapture(e.pointerId);
    if (pts.size === 2) { const [a, b] = [...pts.values()]; pinch0 = Math.hypot(a.x - b.x, a.y - b.y); }
  });
  canvas.addEventListener('pointermove', e => {
    if (mouse.locked) { mouse.a = clamp(mouse.a + e.movementX / 260, -1, 1); mouse.e = clamp(mouse.e + e.movementY / 220, -1, 1); return; }
    const p = pts.get(e.pointerId); if (!p) return;
    if (pts.size === 2) { const [a, b] = [...pts.values()]; p.x = e.clientX; p.y = e.clientY; const d = Math.hypot(a.x - b.x, a.y - b.y); look.zoom += (pinch0 - d) * 0.15; pinch0 = d; return; }
    look.dx += e.clientX - p.x; look.dy += e.clientY - p.y; p.x = e.clientX; p.y = e.clientY;
  });
  const lift = e => { pts.delete(e.pointerId); };
  canvas.addEventListener('pointerup', lift); canvas.addEventListener('pointercancel', lift);
  canvas.addEventListener('dblclick', () => { look.reset = true; });
  canvas.addEventListener('wheel', e => { e.preventDefault(); if (mouse.locked) act('throttleStep', -Math.sign(e.deltaY) * 0.05); else look.zoom += Math.sign(e.deltaY) * 6; }, { passive: false });
  canvas.addEventListener('contextmenu', e => e.preventDefault());
  document.addEventListener('pointerlockchange', () => { mouse.locked = document.pointerLockElement === canvas; if (!mouse.locked) { mouse.a = mouse.e = 0; } });

  // ---- phone tilt ----
  function onOrient(e) {
    if (e.beta == null) return;
    const b = e.beta * DEG, g = e.gamma * DEG;
    let ux = -Math.cos(b) * Math.sin(g), uy = Math.sin(b), uz = Math.cos(b) * Math.cos(g);
    const ang = ((screen.orientation && screen.orientation.angle) ?? window.orientation ?? 0) * DEG;
    const sx = ux * Math.cos(ang) - uy * Math.sin(ang), sy = ux * Math.sin(ang) + uy * Math.cos(ang);
    const roll = Math.asin(clamp(-sx, -1, 1)) * RAD, pitch = Math.atan2(sy, uz) * RAD;
    tilt.raw = { roll, pitch };
    if (tilt.on) { tilt.a = clamp((roll - tilt.roll0) / 28, -1, 1); tilt.e = clamp((pitch - tilt.pitch0) / 22, -1, 1); }
  }
  async function setTilt(on) {
    if (on && typeof DeviceOrientationEvent !== 'undefined' && typeof DeviceOrientationEvent.requestPermission === 'function') {
      try { if (await DeviceOrientationEvent.requestPermission() !== 'granted') on = false; } catch { on = false; }
    }
    if (on && !('DeviceOrientationEvent' in window)) on = false;
    tilt.on = on; settings.tilt = on ? 'on' : 'off'; saveSettings();
    if (on) { addEventListener('deviceorientation', onOrient); setTimeout(center, 300); }
    $('tiltBtn').classList.toggle('on', on); stick.classList.toggle('tilting', on);
    if (!on) tilt.a = tilt.e = 0;
    return on;
  }
  function center() { if (tilt.raw) { tilt.roll0 = 0; tilt.pitch0 = tilt.raw.pitch; } }
  addEventListener('deviceorientation', onOrient);

  // ---- controllers ----
  const dz = v => { const a = Math.abs(v); if (a < 0.12) return 0; const n = (a - 0.12) / 0.88; return Math.sign(v) * n * (0.35 + 0.65 * n * n); };
  function readPads() {
    const list = [];
    for (const gp of navigator.getGamepads ? navigator.getGamepads() : []) if (gp && gp.connected) list.push({ id: gp.id, index: gp.index, axes: gp.axes, buttons: gp.buttons.map(b => typeof b === 'object' ? b.value : b), standard: gp.mapping === 'standard', gp });
    const h = PadHID.state();
    if (h && !list.some(p => PadHID.same(p.gp))) list.push({ id: 'hid', index: 'hid', axes: h.axes, buttons: h.buttons, standard: true });
    return list;
  }
  function pads(dt, o) {
    const list = readPads();
    const name = list.length ? list.map(p => p.id === 'hid' ? 'HID controller' : p.id.replace(/\(.*?\)/g, '').trim()).join(', ') : '';
    if (name !== lastPad) { lastPad = name; Events.emit('pads', name); }
    for (const p of list) {
      const B = i => p.buttons[i] || 0, prev = padPrev.get(p.index) || [], press = i => B(i) > 0.5 && !(prev[i] > 0.5);
      o.a += dz(p.axes[0] || 0); o.e += dz(p.axes[1] || 0);
      // Triggers (L2/R2, LT/RT) are the throttle and the bumpers (L1/R1, LB/RB) the rudder, as in most flight
      // games; the "Controller layout" setting swaps them. A trigger moves the throttle faster the harder it is pressed.
      const trig = settings.padLayout !== 'bumpers', up = trig ? B(7) : B(5), down = trig ? B(6) : B(4);
      const rud = trig ? B(5) - B(4) : B(7) - B(6); if (Math.abs(rud) > 0.05) o.r += rud;
      if (up > 0.08) act('throttleStep', dt * 0.7 * (trig ? 0.35 + 0.65 * up : 1));
      if (down > 0.08) act('throttleStep', -dt * 0.7 * (trig ? 0.35 + 0.65 * down : 1));
      if (B(0) > 0.3) o.brake = Math.max(o.brake, B(0));
      if (press(1)) act('flapsDown'); if (press(2)) act('flapsUp'); if (press(3)) act('gear');
      if (B(12) > 0.5) act('trim', -dt * 0.4); if (B(13) > 0.5) act('trim', dt * 0.4);
      if (press(14)) act('view', -1); if (press(15)) act('view', 1);
      if (press(10)) act('ap'); if (press(11)) look.reset = true;
      if (press(9)) act('pause'); if (press(8)) act('map');
      const lx = dz(p.axes[2] || 0), ly = dz(p.axes[3] || 0);
      look.dx += lx * dt * 500; look.dy += ly * dt * 400;
      padPrev.set(p.index, p.buttons.slice());
      if (!active) { // menus: the D-pad or the left stick moves, A chooses, B goes back
        const sx = p.axes[0] || 0, sy = p.axes[1] || 0, was = padStick.get(p.index), now = Math.abs(sx) > 0.6 ? 'x' + Math.sign(sx) : Math.abs(sy) > 0.6 ? 'y' + Math.sign(sy) : '';
        padStick.set(p.index, now); const go = now && now !== was ? now : '';
        if (press(14) || go === 'x-1') act('menuNav', [-1, 0]); if (press(15) || go === 'x1') act('menuNav', [1, 0]); if (press(12) || go === 'y-1') act('menuNav', [0, -1]); if (press(13) || go === 'y1') act('menuNav', [0, 1]);
        if (press(0)) act('padStart'); if (press(1)) act('back');
      }
    }
    return list.length;
  }

  function update(dt, pl) {
    plane = pl;
    const o = { e: 0, a: 0, r: 0, brake: 0 };
    // keyboard: surfaces move smoothly toward the key's direction and spring back
    const ramp = (cur, target, rate, back) => target ? clamp(cur + Math.sign(target - cur) * Math.min(Math.abs(target - cur), rate * dt), -1, 1) : cur - Math.sign(cur) * Math.min(Math.abs(cur), back * dt);
    const ke = (k('ArrowDown', 'KeyS', 'Numpad2') ? 1 : 0) - (k('ArrowUp', 'KeyW', 'Numpad8') ? 1 : 0);
    const ka = (k('ArrowRight', 'KeyD', 'Numpad6') ? 1 : 0) - (k('ArrowLeft', 'KeyA', 'Numpad4') ? 1 : 0);
    const kr = (k('KeyE', 'NumpadEnter') && !k('ShiftLeft', 'ShiftRight') ? 1 : 0) - (k('KeyQ', 'Numpad0') ? 1 : 0) + (held.rudR ? 1 : 0) - (held.rudL ? 1 : 0);
    axis.e = ramp(axis.e, ke * 0.62, 1.5, 3); axis.a = ramp(axis.a, ka * 0.8, 3, 4); axis.r = ramp(axis.r, kr, 2.5, 3);
    o.e += axis.e; o.a += axis.a; o.r += axis.r;
    if (active) {
      if (k('F3', 'Equal', 'NumpadAdd')) act('throttleStep', dt * 0.5);
      if (k('F2', 'Minus', 'NumpadSubtract')) act('throttleStep', -dt * 0.5, true);
      if (k('KeyT', 'Numpad7')) act('trim', -dt * 0.35);
      if (k('KeyY', 'Numpad1')) act('trim', dt * 0.35);
    }
    if (k('KeyB', 'Period') && !k('ShiftLeft', 'ShiftRight', 'ControlLeft', 'ControlRight') || held.brake) o.brake = 1;
    pads(dt, o);
    if (touch.active) { o.e += touch.e; o.a += touch.a; }
    if (tilt.on) { o.e += tilt.e; o.a += tilt.a; }
    if (mouse.locked) { o.e += mouse.e; o.a += mouse.a; }
    const user = Math.max(Math.abs(o.e), Math.abs(o.a));
    out.e = clamp(o.e * sign(), -1, 1); out.a = clamp(o.a, -1, 1); out.r = clamp(o.r, -1, 1); out.brake = clamp(o.brake, 0, 1); out.user = user;
    out.manualRudder = Math.abs(o.r) > 0.05;
    return out;
  }
  const api = {
    update, look, mouse, tilt, setTilt, center, keys, looking: false,
    set onAction(f) { onAction = f; },
    set active(v) { active = v; if (!v) { keys.clear(); held.brake = held.rudL = held.rudR = false; } },
    get active() { return active; },
    pollMenus(dt) { pads(dt, { e: 0, a: 0, r: 0, brake: 0 }); },
  };
  return api;
})();
