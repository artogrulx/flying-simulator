// Controllers over WebHID (Chrome on Chromebooks and computers), after the player gives permission.
// PS5 and PS4: sticks and buttons, light bar and rumble; report layouts follow Linux hid-playstation.
// Other controllers: read through the layout the controller describes itself (its HID report descriptor).
// Most of the time the browser's own Gamepad API already sees the controller; this is used when it does not,
// and for the PlayStation light bar and rumble.
window.PadHID = (() => {
  const supported = !!navigator.hid;
  const SONY = 0x054c, MODELS = { 0x0ce6: 'PS5', 0x0df2: 'PS5', 0x05c4: 'PS4', 0x09cc: 'PS4', 0x0ba0: 'PS4' };
  let dev = null, kind = null, bt = false, seq = 0, sending = false, dirty = false, rumbleTimer = 0, setup = false, fields = null;
  let message = supported ? 'No controller connected through HID.' : 'This browser cannot connect controllers through HID. Use Chrome on a Chromebook or a computer.';
  const out = { r: 0, g: 60, b: 255, strong: 0, weak: 0 };
  // standard layout: 0 cross/A, 1 circle/B, 2 square/X, 3 triangle/Y, 4 L1, 5 R1, 6 L2, 7 R2, 8 share/view, 9 options/menu, 10 L3, 11 R3, 12-15 d-pad, 16 PS/home
  const st = { axes: [0, 0, 0, 0], buttons: new Array(18).fill(0), at: 0 };
  const hex = n => n.toString(16).padStart(4, '0');
  const crcTable = Array.from({ length: 256 }, (_, n) => { for (let k = 0; k < 8; k++) n = n & 1 ? 0xedb88320 ^ (n >>> 1) : n >>> 1; return n >>> 0; });
  const crc32 = bytes => { let c = 0xffffffff; for (const x of bytes) c = crcTable[(c ^ x) & 255] ^ (c >>> 8); return (c ^ 0xffffffff) >>> 0; };
  const hasOutput = (d, id) => (d.collections || []).some(c => (c.outputReports || []).some(r => r.reportId === id));
  const ax = v => Math.max(-1, Math.min(1, (v - 128) / 127));
  function hat(v, b) { // 0..7 clockwise from up, anything else = released
    b[12] = +(v === 7 || v === 0 || v === 1); b[13] = +(v >= 3 && v <= 5); b[14] = +(v >= 5 && v <= 7); b[15] = +(v >= 1 && v <= 3);
  }
  function sony(v, at, order) {
    const g = i => v.getUint8(at + i), b = st.buttons;
    const [b0, b1, b2, l2, r2] = order === 'ps5' ? [g(7), g(8), g(9), g(4), g(5)] : [g(4), g(5), g(6), g(7), g(8)];
    st.axes[0] = ax(g(0)); st.axes[1] = ax(g(1)); st.axes[2] = ax(g(2)); st.axes[3] = ax(g(3));
    hat(b0 & 15, b);
    b[2] = +!!(b0 & 0x10); b[0] = +!!(b0 & 0x20); b[1] = +!!(b0 & 0x40); b[3] = +!!(b0 & 0x80);
    b[4] = +!!(b1 & 1); b[5] = +!!(b1 & 2); b[6] = l2 / 255; b[7] = r2 / 255;
    b[8] = +!!(b1 & 0x10); b[9] = +!!(b1 & 0x20); b[10] = +!!(b1 & 0x40); b[11] = +!!(b1 & 0x80);
    b[16] = +!!(b2 & 1); b[17] = +!!(b2 & 2);
    st.at = performance.now();
  }
  // ---- any controller: follow its own report descriptor ----
  function describe(d) {
    const reports = new Map();
    for (const c of d.collections || []) for (const r of c.inputReports || []) {
      let bit = 0; const list = [];
      for (const it of r.items || []) {
        const size = it.reportSize || 0, count = it.reportCount || 0;
        if (!it.isConstant) for (let j = 0; j < count; j++) {
          let usage = it.isRange ? (it.usageMinimum + j) : (it.usages && it.usages.length ? it.usages[Math.min(j, it.usages.length - 1)] : 0);
          if (it.isRange && usage > it.usageMaximum) continue;
          list.push({ bit: bit + j * size, size, usage, min: it.logicalMinimum, max: it.logicalMaximum, hasNull: it.hasNull });
        }
        bit += size * count;
      }
      if (list.length) reports.set(r.reportId, list);
    }
    return reports;
  }
  function bits(v, start, size, signed) {
    let x = 0;
    for (let i = 0; i < size; i++) { const k = start + i, byte = k >> 3; if (byte >= v.byteLength) break; if ((v.getUint8(byte) >> (k & 7)) & 1) x |= 1 << i; }
    if (signed && size < 32 && (x & (1 << (size - 1)))) x -= 1 << size;
    return x;
  }
  function generic(v, list, vendor) {
    const b = st.buttons, axes = {}, sonyLike = vendor === SONY;
    for (const f of list) {
      const raw = bits(v, f.bit, f.size, f.min < 0), page = f.usage >>> 16, id = f.usage & 0xffff;
      const norm = f.max > f.min ? (raw - f.min) / (f.max - f.min) : 0;
      if (page === 1 && id >= 0x30 && id <= 0x35) axes[id] = norm;
      else if (page === 1 && id === 0x39) { const steps = f.max - f.min + 1; hat(raw < f.min || raw > f.max ? -1 : Math.round((raw - f.min) * 8 / steps), b); }
      else if (page === 2 && (id === 0xc4 || id === 0xc5)) axes[id === 0xc4 ? 0x35 : 0x32] = norm;
      else if (page === 9 && id >= 1) {
        const map = sonyLike ? [2, 0, 1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 16, 17] : [0, 1, 2, 3, 4, 5, 8, 9, 10, 11, 16, 6, 7];
        const k = map[id - 1]; if (k != null) b[k] = raw ? 1 : 0;
      }
    }
    const s = n => n == null ? 0 : n * 2 - 1;
    st.axes[0] = s(axes[0x30]); st.axes[1] = s(axes[0x31]);
    if (sonyLike || (axes[0x33] == null && axes[0x34] == null)) { st.axes[2] = s(axes[0x32]); st.axes[3] = s(axes[0x35]); if (axes[0x33] != null) { b[6] = axes[0x33]; b[7] = axes[0x34] ?? 0; } }
    else { st.axes[2] = s(axes[0x33]); st.axes[3] = s(axes[0x34]); if (axes[0x32] != null) b[6] = axes[0x32]; if (axes[0x35] != null) b[7] = axes[0x35]; }
    for (let i = 0; i < 4; i++) if (Math.abs(st.axes[i]) < 0.02) st.axes[i] = 0;
    st.at = performance.now();
  }
  function onInput(e) {
    const v = e.data, id = e.reportId;
    if (kind === 'PS5') {
      if (id === 0x01 && v.byteLength >= 40) return sony(v, 0, 'ps5');
      if (id === 0x31 && v.byteLength >= 41) return sony(v, 1, 'ps5');
      if (id === 0x01 && v.byteLength >= 9) return sony(v, 0, 'ps4');
    } else if (kind === 'PS4') {
      if (id === 0x01 && v.byteLength >= 9) return sony(v, 0, 'ps4');
      if (id === 0x11 && v.byteLength >= 11) return sony(v, 2, 'ps4');
    } else if (fields && fields.has(id)) generic(v, fields.get(id), dev.vendorId);
  }
  function report() {
    let id, data, at = 0;
    if (kind === 'PS5') {
      id = bt ? 0x31 : 0x02; data = new Uint8Array(bt ? 77 : 47);
      if (bt) { data[0] = seq << 4; seq = (seq + 1) & 15; data[1] = 0x10; at = 2; }
      data[at] = 0x03; data[at + 1] = 0x04; data[at + 2] = out.weak; data[at + 3] = out.strong;
      data[at + 38] = 0x04; if (setup) { data[at + 38] |= 0x02; data[at + 41] = 0x02; }
      data[at + 44] = out.r; data[at + 45] = out.g; data[at + 46] = out.b;
    } else {
      id = bt ? 0x11 : 0x05; data = new Uint8Array(bt ? 77 : 31);
      if (bt) { data[0] = 0xc4; at = 2; }
      data[at] = 0x07; data[at + 3] = out.weak; data[at + 4] = out.strong; data[at + 5] = out.r; data[at + 6] = out.g; data[at + 7] = out.b;
    }
    if (bt) new DataView(data.buffer).setUint32(73, crc32([0xa2, id, ...data.subarray(0, 73)]), true);
    return [id, data];
  }
  async function flush() {
    if (!dev || !dev.opened || (kind !== 'PS5' && kind !== 'PS4')) return;
    if (sending) { dirty = true; return; }
    sending = true; dirty = false;
    try { const [id, data] = report(); await dev.sendReport(id, data); setup = false; } catch (e) { message = 'The controller did not accept the light/rumble command (' + e.message + ').'; }
    sending = false;
    if (dirty) setTimeout(flush, 30);
  }
  async function use(d) {
    if (!d || dev) return false;
    try {
      if (!d.opened) await d.open();
      dev = d; kind = d.vendorId === SONY && MODELS[d.productId] ? MODELS[d.productId] : 'generic';
      bt = kind === 'PS5' ? hasOutput(d, 0x31) : kind === 'PS4' ? hasOutput(d, 0x11) : false;
      if (bt) { setup = kind === 'PS5'; try { await d.receiveFeatureReport(0x05); } catch { } }
      fields = kind === 'generic' ? describe(d) : null;
      d.addEventListener('inputreport', onInput);
      message = `${kind === 'generic' ? (d.productName || 'Controller') : kind + ' controller'} connected over ${bt ? 'Bluetooth' : kind === 'generic' ? 'HID' : 'USB'}.`;
      flush();
      return true;
    } catch (e) {
      message = 'Could not open the controller: ' + e.message;
      dev = null; kind = null;
      return false;
    }
  }
  function forget() { try { dev?.removeEventListener('inputreport', onInput); } catch { } dev = null; kind = null; fields = null; st.at = 0; }
  async function connect() {
    if (!supported) return false;
    try {
      const list = await navigator.hid.requestDevice({ filters: [{ vendorId: SONY }, { usagePage: 1, usage: 5 }, { usagePage: 1, usage: 4 }] });
      if (!list.length) { message = 'No controller was chosen.'; return false; }
      if (dev && dev !== list[0]) { try { await dev.close(); } catch { } forget(); }
      return dev ? true : await use(list[0]);
    } catch (e) { message = 'Connecting failed: ' + e.message; return false; }
  }
  if (supported) {
    const again = async () => { try { for (const d of await navigator.hid.getDevices()) if (await use(d)) break; } catch { } };
    navigator.hid.addEventListener('connect', e => { if (!dev) use(e.device); });
    navigator.hid.addEventListener('disconnect', e => { if (e.device === dev) { forget(); message = 'The controller was disconnected.'; again(); } });
    again();
  }
  const byte = x => Math.max(0, Math.min(255, Math.round(x)));
  return {
    supported, connect,
    get message() { return message; }, get connected() { return !!dev; }, get kind() { return kind; },
    // the controller's state, if it sent something in the last half second
    state() { return dev && performance.now() - st.at < 500 ? st : null; },
    // is this Gamepad API entry the same controller?
    same(gp) { return !!dev && new RegExp(hex(dev.vendorId), 'i').test(gp.id) && new RegExp(hex(dev.productId), 'i').test(gp.id); },
    light(r, g, b) { r = byte(r); g = byte(g); b = byte(b); if (r === out.r && g === out.g && b === out.b) return; out.r = r; out.g = g; out.b = b; flush(); },
    rumble(ms, strong, weak) {
      if (!dev) return false; clearTimeout(rumbleTimer); out.strong = byte(strong * 255); out.weak = byte(weak * 255); flush();
      rumbleTimer = setTimeout(() => { out.strong = out.weak = 0; flush(); }, ms); return true;
    },
  };
})();
