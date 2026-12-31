// ===== Instruments (drawn on the 2D overlay) =====
const Panel = (() => {
  const ov = $('ov'), g = ov.getContext('2d');
  let W = 0, H = 0, dpr = 1;
  function resize() { dpr = Math.min(devicePixelRatio || 1, 2); W = innerWidth; H = innerHeight; ov.width = W * dpr; ov.height = H * dpr; }
  resize(); Events.on('resize', resize);
  const BEZEL = '#15191f', FACE = '#0b0d10', MARK = '#e9edf2', DIM = '#8b95a3', AMBER = '#ffb84d', GREEN = '#3ddc74', RED = '#ff4d4d', WHITE = '#f4f6f8';
  const font = (px, w = 600) => `${w} ${px}px system-ui, -apple-system, "Segoe UI", Roboto, sans-serif`;
  const mono = px => `600 ${px}px ui-monospace, Menlo, Consolas, monospace`;

  function bezel(x, y, r, label) {
    g.save();
    const gr = g.createRadialGradient(x - r * 0.3, y - r * 0.3, r * 0.2, x, y, r * 1.12);
    gr.addColorStop(0, '#2c323b'); gr.addColorStop(1, '#090b0e');
    g.fillStyle = gr; g.beginPath(); g.arc(x, y, r * 1.1, 0, Math.PI * 2); g.fill();
    g.fillStyle = FACE; g.beginPath(); g.arc(x, y, r, 0, Math.PI * 2); g.fill();
    if (label) { g.fillStyle = DIM; g.font = font(r * 0.13); g.textAlign = 'center'; g.fillText(label, x, y + r * 0.42); }
    g.restore();
  }
  function needle(x, y, ang, len, w, col = WHITE, tail = 0.15) {
    g.save(); g.translate(x, y); g.rotate(ang);
    g.fillStyle = col; g.beginPath(); g.moveTo(-len * tail, -w); g.lineTo(len * 0.92, -w * 0.5); g.lineTo(len, 0); g.lineTo(len * 0.92, w * 0.5); g.lineTo(-len * tail, w); g.closePath(); g.fill();
    g.fillStyle = '#333'; g.beginPath(); g.arc(0, 0, w * 1.4, 0, Math.PI * 2); g.fill();
    g.restore();
  }
  function ticks(x, y, r, a0, a1, n, len, every, labels, fontPx) {
    g.strokeStyle = MARK; g.fillStyle = MARK; g.textAlign = 'center'; g.textBaseline = 'middle'; g.font = font(fontPx);
    for (let i = 0; i <= n; i++) {
      const a = a0 + (a1 - a0) * i / n, big = i % every === 0;
      g.lineWidth = big ? 2 : 1;
      g.beginPath(); g.moveTo(x + Math.cos(a) * r, y + Math.sin(a) * r); g.lineTo(x + Math.cos(a) * (r - (big ? len : len * 0.55)), y + Math.sin(a) * (r - (big ? len : len * 0.55))); g.stroke();
      if (big && labels) { const t = labels(i); if (t !== '') g.fillText(t, x + Math.cos(a) * (r - len - fontPx * 0.8), y + Math.sin(a) * (r - len - fontPx * 0.8)); }
    }
  }
  function arc(x, y, r, a0, a1, col, w) { g.strokeStyle = col; g.lineWidth = w; g.beginPath(); g.arc(x, y, r, a0, a1); g.stroke(); }
  function box(x, y, w, h, txt, col = WHITE, px) { g.fillStyle = '#000'; g.fillRect(x - w / 2, y - h / 2, w, h); g.strokeStyle = '#444'; g.lineWidth = 1; g.strokeRect(x - w / 2, y - h / 2, w, h); g.fillStyle = col; g.font = mono(px || h * 0.72); g.textAlign = 'center'; g.textBaseline = 'middle'; g.fillText(txt, x, y + 1); }

  const metric = () => settings.units === 'metric';
  function airspeed(x, y, r, p) {
    bezel(x, y, r, metric() ? 'KM/H' : 'KNOTS');
    const d = p.def, k = metric() ? 1.852 : 1, max = Math.ceil(d.vne * 1.15 / 20) * 20 * k, A = v => -Math.PI / 2 + v / max * Math.PI * 1.88;
    arc(x, y, r * 0.86, A(d.vs0 * k), A(d.vfe * k), WHITE, r * 0.06);
    arc(x, y, r * 0.93, A(d.vs1 * k), A(d.vno * k), GREEN, r * 0.07);
    arc(x, y, r * 0.93, A(d.vno * k), A(d.vne * k), '#ffd23f', r * 0.07);
    g.strokeStyle = RED; g.lineWidth = 3; g.beginPath(); g.moveTo(x + Math.cos(A(d.vne * k)) * r * 0.97, y + Math.sin(A(d.vne * k)) * r * 0.97); g.lineTo(x + Math.cos(A(d.vne * k)) * r * 0.78, y + Math.sin(A(d.vne * k)) * r * 0.78); g.stroke();
    const step = max > 500 ? 50 : max > 300 ? 20 : 10, n = max / step;
    ticks(x, y, r * 0.98, A(0), A(max), n, r * 0.12, max > 500 ? 2 : 2, i => i ? String(i * step) : '', r * 0.13);
    const ias = p.d.ias * KT * k;
    needle(x, y, A(clamp(ias, 0, max)), r * 0.82, r * 0.045);
    box(x, y + r * 0.62, r * 0.62, r * 0.22, String(Math.round(ias)), WHITE);
    if (d.engine === 'jet') { g.fillStyle = DIM; g.font = mono(r * 0.13); g.textAlign = 'center'; g.fillText('M ' + p.d.mach.toFixed(2), x, y - r * 0.34); }
  }
  function attitude(x, y, r, p) {
    bezel(x, y, r);
    const pitch = p.d.pitch, bank = p.d.bank, ppd = r * 0.035;
    g.save(); g.beginPath(); g.arc(x, y, r * 0.98, 0, Math.PI * 2); g.clip();
    g.translate(x, y); g.rotate(-bank * DEG); g.translate(0, pitch * ppd);
    g.fillStyle = '#2f7fd6'; g.fillRect(-r * 3, -r * 6, r * 6, r * 6);
    g.fillStyle = '#7a4a22'; g.fillRect(-r * 3, 0, r * 6, r * 6);
    g.strokeStyle = WHITE; g.lineWidth = 2; g.beginPath(); g.moveTo(-r * 3, 0); g.lineTo(r * 3, 0); g.stroke();
    g.lineWidth = 1.3; g.fillStyle = WHITE; g.font = font(r * 0.1); g.textAlign = 'right'; g.textBaseline = 'middle';
    for (let a = -30; a <= 30; a += 5) {
      if (!a) continue; const yy = -a * ppd, w = a % 10 ? r * 0.12 : r * 0.26;
      g.beginPath(); g.moveTo(-w, yy); g.lineTo(w, yy); g.stroke();
      if (!(a % 10)) { g.fillText(Math.abs(a), -w - 3, yy); }
    }
    g.restore();
    // bank scale
    g.save(); g.translate(x, y);
    g.strokeStyle = WHITE; g.lineWidth = 2;
    for (const b of [-60, -45, -30, -20, -10, 0, 10, 20, 30, 45, 60]) { const a = (-90 + b) * DEG, l = b % 30 ? 0.08 : 0.14; g.beginPath(); g.moveTo(Math.cos(a) * r * 0.95, Math.sin(a) * r * 0.95); g.lineTo(Math.cos(a) * r * (0.95 - l), Math.sin(a) * r * (0.95 - l)); g.stroke(); }
    g.rotate(-bank * DEG); g.fillStyle = AMBER; g.beginPath(); g.moveTo(0, -r * 0.8); g.lineTo(-r * 0.06, -r * 0.68); g.lineTo(r * 0.06, -r * 0.68); g.fill();
    g.restore();
    g.strokeStyle = AMBER; g.lineWidth = r * 0.05; g.lineCap = 'round';
    g.beginPath(); g.moveTo(x - r * 0.55, y); g.lineTo(x - r * 0.18, y); g.lineTo(x - r * 0.1, y + r * 0.08); g.moveTo(x + r * 0.55, y); g.lineTo(x + r * 0.18, y); g.lineTo(x + r * 0.1, y + r * 0.08); g.stroke();
    g.fillStyle = AMBER; g.beginPath(); g.arc(x, y, r * 0.035, 0, Math.PI * 2); g.fill(); g.lineCap = 'butt';
  }
  function altimeter(x, y, r, p) {
    bezel(x, y, r, metric() ? 'METRES' : 'FEET');
    const alt = metric() ? p.d.alt : p.d.alt * FT;
    ticks(x, y, r * 0.98, -Math.PI / 2, Math.PI * 1.5, 50, r * 0.12, 5, i => i < 50 ? String(i / 5) : '', r * 0.17);
    const t = alt / 1000;
    needle(x, y, -Math.PI / 2 + (alt / 10000) * Math.PI * 2, r * 0.42, r * 0.07, WHITE, 0.1);
    needle(x, y, -Math.PI / 2 + (t % 1) * Math.PI * 2, r * 0.82, r * 0.04);
    box(x, y + r * 0.5, r * 0.88, r * 0.24, Math.round(alt).toLocaleString('en-US'), WHITE);
    g.fillStyle = DIM; g.font = mono(r * 0.11); g.textAlign = 'center'; g.fillText(metric() ? '1013' : '29.92', x, y - r * 0.32);
  }
  function turnCoord(x, y, r, p) {
    bezel(x, y, r, 'TURN');
    g.fillStyle = WHITE; g.font = font(r * 0.13); g.textAlign = 'center';
    g.fillText('L', x - r * 0.72, y + r * 0.28); g.fillText('R', x + r * 0.72, y + r * 0.28);
    g.strokeStyle = WHITE; g.lineWidth = 3;
    // reference marks: level and standard-rate turn (3°/s)
    for (const deg of [0, 20, -20]) { g.save(); g.translate(x, y); g.rotate(deg * DEG); g.beginPath(); g.moveTo(-r * 0.92, 0); g.lineTo(-r * 0.76, 0); g.moveTo(r * 0.92, 0); g.lineTo(r * 0.76, 0); g.stroke(); g.restore(); }
    const rot = clamp(p.d.turn / 3 * 20, -40, 40) * DEG;
    g.save(); g.translate(x, y); g.rotate(rot); g.fillStyle = WHITE;
    g.fillRect(-r * 0.7, -r * 0.035, r * 1.4, r * 0.07); g.beginPath(); g.arc(0, 0, r * 0.11, 0, Math.PI * 2); g.fill(); g.fillRect(-r * 0.03, -r * 0.3, r * 0.06, r * 0.22); g.fillRect(-r * 0.22, -r * 0.18, r * 0.44, r * 0.05);
    g.restore();
    // slip ball
    const by = y + r * 0.48;
    g.fillStyle = '#1a1f26'; g.beginPath(); g.ellipse(x, by, r * 0.5, r * 0.11, 0, 0, Math.PI * 2); g.fill();
    g.strokeStyle = DIM; g.lineWidth = 1.5; g.beginPath(); g.moveTo(x - r * 0.12, by - r * 0.12); g.lineTo(x - r * 0.12, by + r * 0.12); g.moveTo(x + r * 0.12, by - r * 0.12); g.lineTo(x + r * 0.12, by + r * 0.12); g.stroke();
    g.fillStyle = '#111'; g.strokeStyle = WHITE; g.lineWidth = 1; g.beginPath(); g.arc(x + p.d.slip * r * 0.4, by, r * 0.09, 0, Math.PI * 2); g.fill(); g.stroke();
  }
  function heading(x, y, r, p) {
    bezel(x, y, r);
    g.save(); g.translate(x, y); g.rotate(-p.d.hdg * DEG);
    g.strokeStyle = WHITE; g.fillStyle = WHITE; g.textAlign = 'center'; g.textBaseline = 'middle';
    for (let a = 0; a < 360; a += 5) {
      const big = a % 30 === 0, mid = a % 10 === 0; g.lineWidth = big ? 2 : 1;
      g.save(); g.rotate(a * DEG); g.beginPath(); g.moveTo(0, -r * 0.95); g.lineTo(0, -r * (big ? 0.8 : mid ? 0.85 : 0.89)); g.stroke();
      if (big) { g.font = font(r * (a % 90 ? 0.14 : 0.18), a % 90 ? 600 : 800); g.fillText(a === 0 ? 'N' : a === 90 ? 'E' : a === 180 ? 'S' : a === 270 ? 'W' : String(a / 10), 0, -r * 0.66); }
      g.restore();
    }
    // autopilot heading bug
    g.save(); g.rotate(AP.hdg * DEG); g.fillStyle = AMBER; g.fillRect(-r * 0.08, -r * 0.98, r * 0.16, r * 0.1); g.restore();
    g.restore();
    g.fillStyle = AMBER; g.beginPath(); g.moveTo(x, y - r * 0.78); g.lineTo(x - r * 0.06, y - r * 0.92); g.lineTo(x + r * 0.06, y - r * 0.92); g.fill();
    // a little plane in the middle
    g.fillStyle = WHITE; g.fillRect(x - r * 0.03, y - r * 0.3, r * 0.06, r * 0.55); g.fillRect(x - r * 0.28, y - r * 0.08, r * 0.56, r * 0.06); g.fillRect(x - r * 0.12, y + r * 0.2, r * 0.24, r * 0.05);
    box(x, y + r * 0.48, r * 0.5, r * 0.2, String(Math.round(p.d.hdg) % 360).padStart(3, '0'), WHITE);
  }
  function vsi(x, y, r, p) {
    bezel(x, y, r, metric() ? 'M/S' : 'FT/MIN ×100');
    const max = metric() ? (p.def.engine === 'jet' ? 30 : 10) : (p.def.engine === 'jet' ? 6000 : 2000);
    const A = v => Math.PI + clamp(v / max, -1, 1) * 170 * DEG;
    const n = metric() ? (p.def.engine === 'jet' ? 6 : 10) : (p.def.engine === 'jet' ? 12 : 8);
    ticks(x, y, r * 0.98, A(-max), A(max), n * 2, r * 0.12, 2, i => { const v = Math.abs(-max + i * max / n); return metric() ? String(v) : String(v / 100); }, r * 0.14);
    const vs = metric() ? p.d.vs : p.d.vs * FPM;
    needle(x, y, A(vs), r * 0.82, r * 0.045);
    g.fillStyle = DIM; g.font = font(r * 0.12); g.textAlign = 'center'; g.fillText('UP', x - r * 0.35, y - r * 0.32); g.fillText('DN', x - r * 0.35, y + r * 0.34);
  }
  function engine(x, y, r, p) {
    const jet = p.def.engine === 'jet';
    bezel(x, y, r, jet ? 'N1 %' : 'RPM ×100');
    const max = jet ? 110 : 30, A = v => Math.PI * 0.75 + v / max * Math.PI * 1.5;
    if (jet) { arc(x, y, r * 0.92, A(22), A(100), GREEN, r * 0.06); arc(x, y, r * 0.92, A(100), A(110), RED, r * 0.06); }
    else { arc(x, y, r * 0.92, A(21), A(27), GREEN, r * 0.06); arc(x, y, r * 0.92, A(27), A(30), RED, r * 0.06); }
    ticks(x, y, r * 0.98, A(0), A(max), jet ? 11 : 15, r * 0.12, jet ? 2 : 5, i => jet ? String(i * 10) : String(i * 2), r * 0.15);
    const v = jet ? p.n1 : p.rpm / 100;
    needle(x, y, A(clamp(v, 0, max)), r * 0.8, r * 0.045, p.reverse ? AMBER : WHITE);
    box(x, y + r * 0.55, r * 0.6, r * 0.22, jet ? v.toFixed(0) : String(Math.round(p.rpm)), p.reverse ? AMBER : WHITE);
  }
  function status(x, y, w, h, p, game) {
    g.fillStyle = 'rgba(8,10,14,.82)'; g.fillRect(x, y, w, h); g.strokeStyle = '#2a313b'; g.strokeRect(x, y, w, h);
    const rows = 11 + (p.def.hasSpoilers ? 1 : 0) + (game.dest ? 1 : 0), px = clamp(h / (rows * 1.3 + 0.7), 7.5, 13), lh = px * 1.3;
    let yy = y + px + 4; const L = x + 7, R = x + w - 7;
    const row = (a, b, col = WHITE) => { g.font = font(px * 0.92); g.fillStyle = DIM; g.textAlign = 'left'; g.fillText(a, L, yy); g.font = mono(px); g.fillStyle = col; g.textAlign = 'right'; g.fillText(b, R, yy); yy += lh; };
    g.textBaseline = 'middle';
    row('THROTTLE', p.reverse ? `REV ${Math.round(p.thr * 100)}%` : `${Math.round(p.thr * 100)}%`, p.reverse ? AMBER : WHITE);
    row('FLAPS', p.def.flapNames[p.flapIdx] + (Math.abs(p.flap - p.def.flaps[p.flapIdx]) > 0.5 ? '…' : ''));
    const gl = p.def.gearRetract ? (p.gear > 0.99 ? 'DOWN' : p.gear < 0.01 ? 'UP' : 'MOVING') : 'FIXED';
    row('GEAR', gl, gl === 'DOWN' || gl === 'FIXED' ? GREEN : gl === 'UP' ? WHITE : RED);
    { // fuel bar
      g.font = font(px * 0.92); g.fillStyle = DIM; g.textAlign = 'left'; g.fillText('FUEL', L, yy); const fx = L + w * 0.42, fw = R - fx, f = clamp(p.fuel, 0, 1);
      g.fillStyle = '#222'; g.fillRect(fx, yy - 4, fw, 8); g.fillStyle = f < 0.12 ? RED : f < 0.25 ? AMBER : GREEN; g.fillRect(fx, yy - 4, fw * f, 8); yy += lh;
    }
    // trim bar
    g.font = font(px * 0.92); g.fillStyle = DIM; g.textAlign = 'left'; g.fillText('TRIM', L, yy);
    const tx = L + w * 0.42, tw = R - tx; g.fillStyle = '#222'; g.fillRect(tx, yy - 3, tw, 6); g.fillStyle = AMBER; g.fillRect(tx + tw / 2 + p.trim * tw / 2 - 2, yy - 6, 4, 12); yy += lh;
    row('BRAKES', p.park ? 'PARKED' : p.brake > 0.05 ? 'ON' : 'OFF', p.park ? RED : p.brake > 0.05 ? AMBER : WHITE);
    if (p.def.hasSpoilers) row('SPOILERS', p.spoiler > 0.05 ? (p.autoSpoiler ? 'AUTO' : 'OUT') : 'IN', p.spoiler > 0.05 ? AMBER : WHITE);
    row('AUTOPILOT', AP.on ? [AP.navMode ? 'NAV' : AP.hdgMode ? 'HDG' : 'ROL', AP.vsMode ? 'VS' : AP.altMode ? 'ALT' : '', AP.spdMode ? 'SPD' : ''].filter(Boolean).join(' ') : 'OFF', AP.on ? GREEN : WHITE);
    row('G', p.d.g.toFixed(1), Math.abs(p.d.g) > p.def.gLimit ? RED : WHITE);
    row('GROUND SPD', fmtSpeed(p.d.gs));
    row('WIND', Env.windSpeed > 0.5 ? `${String(Math.round(Env.windDir)).padStart(3, '0')}° ${fmtSpeed(Env.windSpeed)}` : 'CALM');
    if (game.dest) { const dd = Geo.dist(p.d.lat, p.d.lon, game.dest.lat, game.dest.lon); row('TO ' + game.dest.ident, fmtDist(dd), AMBER); }
  }
  function warnings(p) {
    const w = [];
    if (p.stallWarn) w.push(['STALL', RED]);
    if (p.d.ias * KT > p.def.vne || (p.def.mmo && p.d.mach > p.def.mmo)) w.push(['OVERSPEED', RED]);
    if (!p.onGround && p.d.agl < 150 && p.d.vs < -8 && !(p.d.runway)) w.push(['PULL UP', RED]);
    else if (!p.onGround && p.d.agl < 300 && p.def.gearRetract && p.gear < 0.5 && p.d.vs < -1 && p.thr < 0.4) w.push(['GEAR UP', AMBER]);
    if (p.park && p.thr > 0.3) w.push(['PARKING BRAKE', AMBER]);
    if (p.fail.engine) w.push(['ENGINE FAILURE', RED]); else if (p.fuel <= 0) w.push(['NO FUEL', RED]); else if (!p.engineOn) w.push(['ENGINE OFF', AMBER]);
    if (p.fuel > 0 && p.fuel < 0.12) w.push(['LOW FUEL', AMBER]);
    if (p.fail.flaps) w.push(['FLAPS JAMMED', AMBER]); if (p.fail.gear) w.push(['GEAR JAMMED', AMBER]);
    if (p.reverse) w.push(['REVERSE', AMBER]);
    if (Math.abs(p.d.g) > p.def.gLimit) w.push(['G LIMIT', RED]);
    return w;
  }
  function drawWarnings(list, x, y, size) {
    g.font = font(size, 800); g.textAlign = 'center'; g.textBaseline = 'middle';
    let xx = x;
    const widths = list.map(([t]) => g.measureText(t).width + size * 1.2), total = widths.reduce((a, b) => a + b + 6, 0);
    xx = x - total / 2;
    list.forEach(([t, c], i) => {
      const blink = c === RED && (performance.now() % 700) < 350;
      g.fillStyle = blink ? c : 'rgba(0,0,0,.7)'; g.fillRect(xx, y - size * 0.8, widths[i], size * 1.6);
      g.strokeStyle = c; g.lineWidth = 2; g.strokeRect(xx, y - size * 0.8, widths[i], size * 1.6);
      g.fillStyle = blink ? '#000' : c; g.fillText(t, xx + widths[i] / 2, y + 1); xx += widths[i] + 6;
    });
  }
  // a small screen for phones and the compact choice
  function compact(p, game, x, y, w, h) {
    g.fillStyle = 'rgba(6,10,16,.78)'; g.strokeStyle = '#2a3442'; g.lineWidth = 1;
    g.beginPath(); g.roundRect ? g.roundRect(x, y, w, h, 10) : g.rect(x, y, w, h); g.fill(); g.stroke();
    const r = Math.min(h * 0.36, w * 0.14), cx = x + w / 2, cy = y + h * 0.42;
    attitude(cx, cy, r, p);
    const big = Math.max(14, Math.min(24, h * 0.2)), small = big * 0.58;
    g.textBaseline = 'middle';
    const col = (xx, label, val, unit, color = WHITE, sub) => {
      g.textAlign = 'center'; g.fillStyle = DIM; g.font = font(small); g.fillText(label, xx, y + h * 0.14);
      g.fillStyle = color; g.font = mono(big); g.fillText(val, xx, y + h * 0.36);
      g.fillStyle = DIM; g.font = font(small); g.fillText(unit, xx, y + h * 0.54);
      if (sub) { g.fillStyle = WHITE; g.font = mono(small); g.fillText(sub, xx, y + h * 0.68); }
    };
    const m = metric();
    col(x + w * 0.15, 'SPEED', String(Math.round(p.d.ias * (m ? 3.6 : KT))), m ? 'km/h' : 'kt', p.stallWarn ? RED : WHITE, p.def.engine === 'jet' ? 'M' + p.d.mach.toFixed(2) : '');
    const vs = m ? p.d.vs.toFixed(1) : String(Math.round(p.d.vs * FPM / 10) * 10);
    col(x + w * 0.85, 'ALTITUDE', Math.round(m ? p.d.alt : p.d.alt * FT).toLocaleString('en-US'), m ? 'm' : 'ft', WHITE, (p.d.vs >= 0 ? '▲' : '▼') + vs);
    g.fillStyle = AMBER; g.font = mono(small * 1.15); g.textAlign = 'center'; g.fillText(String(Math.round(p.d.hdg) % 360).padStart(3, '0') + '°', cx, y + h * 0.1);
    // bottom line
    const items = [`THR ${Math.round(p.thr * 100)}%${p.reverse ? ' REV' : ''}`, `FLAPS ${p.def.flapNames[p.flapIdx]}`, p.def.gearRetract ? `GEAR ${p.gear > 0.99 ? 'DN' : p.gear < 0.01 ? 'UP' : '…'}` : '', p.park ? 'PARK' : p.brake > 0.05 ? 'BRK' : '', AP.on ? 'AP' : '', game.dest ? `${game.dest.ident} ${fmtDist(Geo.dist(p.d.lat, p.d.lon, game.dest.lat, game.dest.lon))}` : ''].filter(Boolean);
    g.font = font(small); g.fillStyle = WHITE; g.textAlign = 'center';
    g.fillText(items.join('  ·  '), cx, y + h * 0.88);
  }
  // marker for a point in the world: on screen, or an arrow at the edge
  const pv = new THREE.Vector3();
  function marker(worldPos, label, color = AMBER) {
    pv.copy(worldPos).project(camera);
    const behind = pv.z > 1;
    let sx = (pv.x * 0.5 + 0.5) * W, sy = (-pv.y * 0.5 + 0.5) * H;
    if (behind) { sx = W - sx; sy = H - sy; }
    const m = 40, inside = !behind && sx > m && sx < W - m && sy > m && sy < H - m;
    g.save(); g.strokeStyle = color; g.fillStyle = color; g.lineWidth = 2.5; g.font = font(13, 700); g.textAlign = 'center';
    if (inside) {
      g.beginPath(); g.moveTo(sx, sy - 12); g.lineTo(sx + 12, sy); g.lineTo(sx, sy + 12); g.lineTo(sx - 12, sy); g.closePath(); g.stroke();
      g.fillText(label, sx, sy - 20);
    } else {
      const cx = W / 2, cy = H / 2, ang = Math.atan2(sy - cy, sx - cx), ex = cx + Math.cos(ang) * (Math.min(W, H) * 0.42), ey = cy + Math.sin(ang) * (Math.min(W, H) * 0.42);
      g.translate(ex, ey); g.rotate(ang); g.beginPath(); g.moveTo(18, 0); g.lineTo(-8, -12); g.lineTo(-2, 0); g.lineTo(-8, 12); g.closePath(); g.fill();
      g.rotate(-ang); g.fillText(label, 0, -20);
    }
    g.restore();
  }

  let layout = null;
  function computeLayout() {
    const pad = $('ctrlpad').getBoundingClientRect(), stick = $('stick').getBoundingClientRect();
    const right = pad.width ? pad.left - 10 : W - 10;
    if (settings.panel === 'classic') {
      const s = clamp(Math.min(W * 0.07, H * 0.095, (right - 30) / 9.6), 36, 70);
      layout = { kind: 'classic', s, x0: 12 + s * 1.1, y0: H - s * 3.45, top: H - s * 4.5 };
    } else if (settings.panel === 'compact') {
      const left = IS_TOUCH && stick.width ? stick.right + 12 : 12;
      const w = clamp(right - left, 200, 460), h = clamp(H * 0.24, 92, 140);
      layout = { kind: 'compact', x: left + (right - left - w) / 2, y: H - h - Math.max(8, H * 0.015), w, h, top: H - h - 30 };
    } else layout = { kind: 'off', top: H };
  }
  Events.on('resize', () => { layout = null; });
  return {
    relayout() { layout = null; },
    // where the instruments start: the 3D view is centred in the space above them
    get top() { if (!layout) computeLayout(); return layout.top; },
    draw(p, game) {
      g.setTransform(dpr, 0, 0, dpr, 0, 0); g.clearRect(0, 0, W, H);
      if (!p) return;
      OSM.drawLabels(g, W, H, p); // place names, under the instruments
      if (!layout) computeLayout();
      const L = layout;
      let warnY = H * 0.3;
      if (L.kind === 'classic') {
        const s = L.s, gap = s * 2.25, x0 = L.x0, y1 = L.y0 + s * 0.05, y2 = y1 + s * 2.2;
        airspeed(x0, y1, s, p); attitude(x0 + gap, y1, s, p); altimeter(x0 + gap * 2, y1, s, p);
        turnCoord(x0, y2, s, p); heading(x0 + gap, y2, s, p); vsi(x0 + gap * 2, y2, s, p);
        engine(x0 + gap * 3, y1, s * 0.9, p);
        status(x0 + gap * 3 - s * 1.05, y2 - s * 1.05, s * 2.1 + Math.max(0, s * 0.6), s * 2.1 + s * 0.05, p, game);
        warnY = y1 - s * 1.45;
        drawWarnings(warnings(p), x0 + gap, warnY, Math.max(11, s * 0.2));
      } else if (L.kind === 'compact') {
        compact(p, game, L.x, L.y, L.w, L.h);
        drawWarnings(warnings(p), L.x + L.w / 2, L.y - 18, 12);
      } else drawWarnings(warnings(p), W / 2, H - 30, 14);
      for (const m of game.markers || []) marker(m.pos, m.label, m.color);
      if (Input.mouse.locked) {
        g.strokeStyle = 'rgba(255,255,255,.6)'; g.lineWidth = 1.5; g.strokeRect(W / 2 - 60, H / 2 - 60, 120, 120);
        g.fillStyle = AMBER; g.beginPath(); g.arc(W / 2 + Input.mouse.a * 60, H / 2 + Input.mouse.e * 60, 5, 0, Math.PI * 2); g.fill();
      }
      if (Cam.mode === 0 && L.kind !== 'classic') {
        // a simple flight-path marker in the cockpit
        g.strokeStyle = 'rgba(120,255,160,.85)'; g.lineWidth = 2; g.beginPath(); g.arc(W / 2, H / 2, 6, 0, Math.PI * 2); g.moveTo(W / 2 - 16, H / 2); g.lineTo(W / 2 - 6, H / 2); g.moveTo(W / 2 + 6, H / 2); g.lineTo(W / 2 + 16, H / 2); g.stroke();
      }
    },
  };
})();
