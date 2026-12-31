// ===== Autopilot, cameras, sound =====
const AP = {
  on: false, hdgMode: false, altMode: false, vsMode: false, spdMode: false, navMode: false,
  hdg: 0, alt: 0, vs: 0, spd: 0, thetaT: 0, eInt: 0, aInt: 0, tInt: 0,
  engage(p) {
    const d = p.d;
    this.on = true; this.hdg = Math.round(d.hdg);
    // level off a little ahead when climbing or descending, so the capture is smooth
    this.alt = Math.round((d.alt + clamp(d.vs * Math.abs(d.vs) / 2.4, -600, 600)) * FT / 100) * 100 / FT;
    this.hdgMode = !this.navMode; this.altMode = !this.vsMode;
    if (!this.spd) this.spd = Math.round(d.ias * KT);
    this.thetaT = d.pitch; this.eInt = p.ctl.e; this.aInt = 0; this.tInt = p.thr;
    Events.emit('ap', true);
  },
  disengage(why) { if (!this.on) return; this.on = false; this.spdMode = false; Events.emit('ap', false, why); },
  update(dt, p, dest, user) {
    if (!this.on) return null;
    const d = p.d, def = p.def;
    if (p.onGround) { this.disengage('Autopilot off: on the ground.'); return null; }
    if (user > 0.45) { this.disengage('Autopilot off: you took the controls.'); return null; }
    const qref = 0.5 * 1.225 * (def.vcruise / KT * 0.75) ** 2, sc = clamp(qref / Math.max(p.qbar || 1, 1), 0.35, 2.5);
    // lateral: heading (or the route) → bank → roll rate → ailerons
    let want = null;
    if (this.navMode && dest) want = Geo.bearing(d.lat, d.lon, dest.lat, dest.lon);
    else if (this.hdgMode) want = this.hdg;
    const maxBank = def.id === 'liner' || def.id === 'bizjet' ? 25 : 28;
    const bankT = want == null ? 0 : clamp(wrap180(want - d.hdg) * 1.6, -maxBank, maxBank);
    const pT = clamp((bankT - d.bank) * 0.9, -8, 8), pNow = -p.omega.z * RAD;
    this.aInt = clamp(this.aInt + (pT - pNow) * 0.02 * dt * sc, -0.4, 0.4);
    const a = clamp(this.aInt + (pT - pNow) * 0.035 * sc, -1, 1);
    // vertical: altitude or vertical speed → pitch → elevator
    const vmax = def.engine === 'jet' ? 11 : 4;
    const aErr = this.alt - d.alt;
    let vsT = this.vsMode ? this.vs : Math.sign(aErr) * Math.min(vmax, Math.sqrt(2.4 * Math.abs(aErr)), Math.abs(aErr) / 3);
    if (this.altMode && Math.abs(this.alt - d.alt) < 15) vsT = (this.alt - d.alt) / 6;
    // look after the speed: never climb into a stall, and do not dive past the speed limit
    const kt = d.ias * KT, vlo = 1.25 * lerp(def.vs1, def.vs0, p.flap / def.flapMax), vhi = 0.93 * def.vne;
    vsT = clamp(vsT, -Math.max(2, (vhi - kt) * 0.5), Math.max(-3, (kt - vlo) * 0.25));
    const rate = clamp(0.15 * G / Math.max(d.tas, 20) * RAD, 0.5, 2.5); // gentle pitch changes (about 0.15 g)
    this.thetaT = clamp(this.thetaT + clamp((vsT - d.vs) * 0.35, -rate, rate) * dt, -12, 18);
    const err = this.thetaT - d.pitch, q = p.omega.x * RAD;
    this.eInt = clamp(this.eInt + err * 0.05 * dt * sc, -1, 1);
    const e = clamp(this.eInt + (err * 0.06 - q * 0.03) * sc, -1, 1);
    // speed
    let thr = null;
    if (this.spdMode) {
      const se = this.spd - d.ias * KT;
      this.tInt = clamp(this.tInt + se * 0.008 * dt, 0, 1);
      thr = clamp(this.tInt + se * 0.03, 0, 1);
    }
    return { e, a, thr };
  },
};

const Cam = {
  mode: 1, names: ['Cockpit', 'Chase', 'Orbit', 'Tower'],
  yaw: 0, pitch: 0, zoom: 0, idle: 0, cq: new THREE.Quaternion(), fly: null, flyT: 0, init: false,
  set(m) { this.mode = (m + 4) % 4; this.yaw = this.mode === 2 ? 200 : 0; this.pitch = this.mode === 2 ? -12 : 0; this.zoom = 0; this.fly = null; this.init = false; Events.emit('view', this.names[this.mode]); },
  update(dt, p) {
    const L = Input.look, def = p.def, len = def.len;
    if (L.reset) { this.yaw = this.mode === 2 ? 200 : 0; this.pitch = this.mode === 2 ? -12 : 0; this.zoom = 0; L.reset = false; }
    if (L.dx || L.dy) this.idle = 0; else this.idle += dt;
    this.yaw = wrap180(this.yaw - L.dx * 0.25); this.pitch = clamp(this.pitch - L.dy * 0.25, -80, 80);
    this.zoom = clamp(this.zoom + L.zoom, -40, 60);
    L.dx = L.dy = L.zoom = 0;
    const q = p.quat, pos = p.pos;
    p.parts.cockpit(this.mode === 0); // from the cockpit: the cabin round you, the wings and nose outside
    let fov = 60;
    if (this.mode === 0) {
      camera.position.set(...def.eye).applyQuaternion(q).add(pos);
      camera.quaternion.copy(q).multiply(TMPQ.setFromEuler(new THREE.Euler(this.pitch * DEG - 0.08, this.yaw * DEG, 0, 'YXZ')));
      fov = clamp(62 + this.zoom * 0.6, 20, 95);
    } else if (this.mode === 1) {
      if (this.idle > 2.5) { this.yaw *= 1 - Math.min(1, dt * 1.5); this.pitch *= 1 - Math.min(1, dt * 1.5); }
      // follow the plane's heading and pitch, with only a little of its bank
      const f = TMPD.set(0, 0, -1).applyQuaternion(q);
      const hd = Math.atan2(f.x, -f.z), pt = Math.asin(clamp(f.y, -1, 1));
      const target = TMPQ2.setFromEuler(new THREE.Euler(pt * 0.85, -hd, -p.d.bank * DEG * 0.25, 'YXZ'));
      if (!this.init) { this.cq.copy(target); this.init = true; }
      this.cq.slerp(target, 1 - Math.exp(-dt * 4));
      const dist = (len * 1.25 + 7) * (1 + this.zoom / 60);
      const off = TMPL.set(0, len * 0.22 + 1.6, dist).applyEuler(new THREE.Euler(this.pitch * DEG, this.yaw * DEG, 0, 'YXZ')).applyQuaternion(this.cq);
      camera.position.copy(pos).add(off);
      camera.up.set(0, 1, 0).applyQuaternion(this.cq);
      camera.lookAt(TMPR.set(0, len * 0.12, -len * 0.2).applyQuaternion(q).add(pos));
    } else if (this.mode === 2) {
      const dist = (len * 1.9 + 8) * Math.pow(2, this.zoom / 30);
      const hd = Math.atan2(TMPD.set(0, 0, -1).applyQuaternion(q).x, -TMPD.z);
      camera.position.set(0, 0, dist).applyEuler(new THREE.Euler(this.pitch * DEG, -hd + this.yaw * DEG, 0, 'YXZ')).add(pos);
      camera.up.set(0, 1, 0); camera.lookAt(pos);
    } else {
      // tower at the nearest airport when close, otherwise a fly-by point ahead of the plane
      const near = AirportScene.runwayAt ? nearestRunway(p.d.lat, p.d.lon, 9000) : null;
      this.flyT -= dt;
      if (near) {
        if (!this.fly || this.fly.rw !== near) { const pt = Airports.pointAt(near, 0, near.width / 2 + 220); this.fly = { rw: near, P: Frame.fromGeo(pt.lat, pt.lon, near.elev + 28, new THREE.Vector3()), geo: Geo.ecef(pt.lat, pt.lon, near.elev + 28) }; }
        Frame.fromEcef(this.fly.geo, this.fly.P);
      } else if (!this.fly || this.fly.rw || this.flyT < 0 || this.fly.P.distanceTo(pos) > Math.max(600, p.vel.length() * 6)) {
        const ahead = TMPD.copy(p.vel).multiplyScalar(4).add(pos), side = TMPL.set(1, 0, 0).applyQuaternion(q).multiplyScalar(len * 2 + 25);
        this.fly = { rw: null, P: ahead.add(side).add(TMPR.set(0, len * 0.6 + 6, 0)).clone() }; this.flyT = 10;
      }
      camera.position.copy(this.fly.P); camera.up.set(0, 1, 0); camera.lookAt(pos);
      const dist = camera.position.distanceTo(pos);
      fov = clamp(2 * Math.atan(len * 1.6 / dist) * RAD * (1 + this.zoom / 60), 2, 60);
    }
    // buffet before a stall: the whole view shakes a little
    if (p.buffet > 0.02) {
      const a = p.buffet * (this.mode === 0 ? 0.035 : 0.06 + len * 0.004), t = performance.now() / 1000;
      camera.position.addScaledVector(TMPR.set(1, 0, 0).applyQuaternion(camera.quaternion), (vnoise(t * 23, 1.1) - 0.5) * 2 * a);
      camera.position.addScaledVector(TMPR.set(0, 1, 0).applyQuaternion(camera.quaternion), (vnoise(t * 29, 5.3) - 0.5) * 2 * a);
    }
    // keep outside cameras above the ground
    if (this.mode !== 0) {
      const g = Frame.toGeo(camera.position), gh = Terrain.heightAt(g.lat, g.lon).h;
      if (g.h < gh + 1.5) camera.position.y += gh + 1.5 - g.h;
    }
    if (Math.abs(camera.fov - fov) > 0.01) { camera.fov = fov; camera.updateProjectionMatrix(); }
  },
};
function nearestRunway(lat, lon, max) {
  let best = null, bd = max;
  for (const a of AirportScene.active.values()) for (const r of a.rws) { const dd = Geo.dist(lat, lon, r.rw.clat, r.rw.clon); if (dd < bd) { bd = dd; best = r.rw; } }
  return best;
}

const Sound = (() => {
  let ctx = null, master, nodes = null, muted = false;
  function init() {
    if (ctx) { if (ctx.state === 'suspended') ctx.resume(); return; }
    const AC = window.AudioContext || window.webkitAudioContext; if (!AC) return;
    ctx = new AC(); master = ctx.createGain(); master.gain.value = settings.volume; master.connect(ctx.destination);
    const noiseBuf = ctx.createBuffer(1, ctx.sampleRate * 2, ctx.sampleRate), ch = noiseBuf.getChannelData(0);
    for (let i = 0; i < ch.length; i++) ch[i] = Math.random() * 2 - 1;
    const noise = () => { const s = ctx.createBufferSource(); s.buffer = noiseBuf; s.loop = true; s.start(); return s; };
    const gain = (v = 0) => { const g = ctx.createGain(); g.gain.value = v; g.connect(master); return g; };
    const filt = (type, f, q = 1) => { const b = ctx.createBiquadFilter(); b.type = type; b.frequency.value = f; b.Q.value = q; return b; };
    // propeller engine: two buzzing tones through a low-pass filter
    const pg = gain(), pf = filt('lowpass', 700, 0.8); pf.connect(pg);
    const o1 = ctx.createOscillator(); o1.type = 'sawtooth'; o1.connect(pf); o1.start();
    const o2 = ctx.createOscillator(); o2.type = 'square'; const o2g = ctx.createGain(); o2g.gain.value = 0.4; o2.connect(o2g); o2g.connect(pf); o2.start();
    // jet: roar and whine
    const jg = gain(), jf = filt('bandpass', 600, 0.6); noise().connect(jf); jf.connect(jg);
    const wg = gain(), wo = ctx.createOscillator(); wo.type = 'sine'; wo.connect(wg); wo.start();
    // wind, rolling, rain
    const ag = gain(), af = filt('lowpass', 500, 0.5); noise().connect(af); af.connect(ag);
    const rg = gain(), rf = filt('lowpass', 180, 0.7); noise().connect(rf); rf.connect(rg);
    const rng = gain(), rnf = filt('highpass', 2500, 0.5); noise().connect(rnf); rnf.connect(rng);
    // stall horn
    const hg = gain(), ho = ctx.createOscillator(); ho.type = 'square'; ho.frequency.value = 420; const hf = filt('lowpass', 1500); ho.connect(hf); hf.connect(hg); ho.start();
    nodes = { pg, pf, o1, o2, jg, jf, wg, wo, ag, af, rg, rng, hg, noise, gain, filt };
  }
  const set = (p, v, t = 0.08) => p.setTargetAtTime(v, ctx.currentTime, t);
  function update(p, paused) {
    if (!ctx || !nodes) return;
    master.gain.setTargetAtTime(muted ? 0 : settings.volume, ctx.currentTime, 0.1);
    const n = nodes;
    if (!p || paused || p.crashed) { for (const g of [n.pg, n.jg, n.wg, n.ag, n.rg, n.rng, n.hg]) set(g.gain, 0, 0.2); return; }
    const cockpit = Cam.mode === 0 ? 1 : 0.7, v = p.d.tas;
    if (p.def.engine === 'prop') {
      const f = p.rpm / 60 * 2;
      set(n.o1.frequency, Math.max(f, 8)); set(n.o2.frequency, Math.max(f / 2, 4));
      set(n.pf.frequency, 300 + p.rpm * 0.35);
      set(n.pg.gain, p.rpm > 200 ? (0.06 + 0.12 * p.thr) * cockpit : 0); set(n.jg.gain, 0); set(n.wg.gain, 0);
    } else {
      const k = clamp((p.n1 - 15) / 85, 0, 1);
      set(n.jf.frequency, 300 + k * 1600); set(n.jg.gain, (0.05 + 0.3 * k * k) * cockpit * (p.n1 > 5 ? 1 : 0));
      set(n.wo.frequency, 800 + p.n1 * 45); set(n.wg.gain, 0.012 * k); set(n.pg.gain, 0);
    }
    set(n.af.frequency, 250 + v * 9); set(n.ag.gain, clamp((v / 90) ** 2 * 0.25, 0, 0.35) * (Cam.mode === 0 ? 0.6 : 1));
    set(n.rg.gain, p.onGround ? clamp(p.d.gs / 40, 0, 1) * 0.35 : 0);
    set(n.rng.gain, Env.raining ? 0.05 + 0.04 * Env.W.rain : 0, 0.5);
    set(n.hg.gain, p.stallWarn ? 0.12 : 0, 0.02);
  }
  function tone(freq, dur, type = 'sine', vol = 0.2, slide = 0) {
    if (!ctx) return; const o = ctx.createOscillator(), g = ctx.createGain(), t = ctx.currentTime;
    o.type = type; o.frequency.setValueAtTime(freq, t); if (slide) o.frequency.exponentialRampToValueAtTime(freq * slide, t + dur);
    g.gain.setValueAtTime(vol, t); g.gain.exponentialRampToValueAtTime(0.001, t + dur); o.connect(g); g.connect(master); o.start(t); o.stop(t + dur + 0.05);
  }
  function burst(dur, f, vol, type = 'lowpass') {
    if (!ctx) return; const s = nodes.noise(), b = nodes.filt(type, f), g = ctx.createGain(), t = ctx.currentTime;
    g.gain.setValueAtTime(vol, t); g.gain.exponentialRampToValueAtTime(0.001, t + dur); s.connect(b); b.connect(g); g.connect(master); s.stop(t + dur + 0.1);
  }
  return {
    init, update,
    get muted() { return muted; }, set muted(v) { muted = v; },
    chime() { tone(880, 0.25, 'sine', 0.18); setTimeout(() => tone(1320, 0.35, 'sine', 0.15), 90); },
    click() { tone(1800, 0.03, 'square', 0.05); },
    thud(k = 0.5) { burst(0.35, 160, 0.3 + k * 0.6); tone(70, 0.25, 'sine', 0.3 * k + 0.1, 0.5); },
    screech() { burst(0.4, 3000, 0.15, 'bandpass'); },
    crash() { burst(1.6, 700, 1.0); tone(55, 1.2, 'sawtooth', 0.4, 0.3); },
    thunder() { setTimeout(() => burst(3.5, 120, 0.9), 600 + Math.random() * 2500); },
    apOff() { [0, 0.18, 0.36].forEach((t, i) => setTimeout(() => tone([988, 784, 659][i], 0.16, 'triangle', 0.14), t * 1000)); },
    gear() { burst(2.5, 300, 0.08, 'bandpass'); },
    award(big) { [659, 784, 988, big ? 1319 : 1175].forEach((f, i) => setTimeout(() => tone(f, 0.28, 'triangle', 0.13), i * 95)); },
    squelch() { burst(0.09, 2600, 0.07, 'bandpass'); }, shutter() { burst(0.05, 5000, 0.25, 'bandpass'); setTimeout(() => burst(0.06, 3500, 0.2, 'bandpass'), 70); },
    firework() { burst(0.9, 420, 0.28); setTimeout(() => burst(0.7, 5200, 0.05, 'highpass'), 250); },
    warn() { tone(660, 0.12, 'square', 0.08); setTimeout(() => tone(660, 0.12, 'square', 0.08), 200); },
    win() { [523, 659, 784, 1047].forEach((f, i) => setTimeout(() => tone(f, 0.3, 'triangle', 0.15), i * 120)); },
  };
})();
Events.on('lightning', () => Sound.thunder());
