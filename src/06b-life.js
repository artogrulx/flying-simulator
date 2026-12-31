// ===== Life around the airports: balloons, birds, other planes, windsocks, signs, parachute crates, fireworks =====
const Life = (() => {
  const root = new THREE.Group(); root.name = 'life'; scene.add(root);
  const cv = (w, h, draw) => { const c = document.createElement('canvas'); c.width = w; c.height = h; draw(c.getContext('2d'), w, h); const t = new THREE.CanvasTexture(c); t.colorSpace = THREE.SRGBColorSpace; t.anisotropy = 4; return t; };
  const speckle = (g, w, h, n, a) => { for (let i = 0; i < n; i++) { g.fillStyle = `rgba(${Math.random() < 0.5 ? '0,0,0' : '255,255,255'},${Math.random() * a})`; g.fillRect(Math.random() * w, Math.random() * h, 1 + Math.random() * 2, 1 + Math.random() * 2); } };

  // ---- hot-air balloons ----
  const PALETTES = [['#e63946', '#ffd23f', '#f1faee'], ['#1d6fd8', '#ffffff', '#ff8a1f'], ['#7b2ff7', '#ff5ad1', '#ffd23f'], ['#0e9f6e', '#f4f1de', '#e07a5f'], ['#111827', '#f59e0b', '#ef4444']];
  const envelopeTex = PALETTES.map((p, k) => cv(512, 256, (g, w, h) => {
    const gores = 16; for (let i = 0; i < gores; i++) { // cloth panels, each with its own pattern
      g.fillStyle = p[i % 2]; g.fillRect(i * w / gores, 0, w / gores + 1, h);
      g.fillStyle = p[2]; if (k % 3 === 0) g.fillRect(i * w / gores, h * (0.35 + (i % 4) * 0.07), w / gores + 1, h * 0.1); else if (k % 3 === 1) { g.beginPath(); g.moveTo(i * w / gores, h * 0.5); g.lineTo((i + 0.5) * w / gores, h * 0.36); g.lineTo((i + 1) * w / gores, h * 0.5); g.lineTo((i + 0.5) * w / gores, h * 0.64); g.fill(); } else g.fillRect(i * w / gores, h * 0.62, w / gores + 1, h * 0.06);
      g.strokeStyle = 'rgba(0,0,0,.28)'; g.lineWidth = 1.5; g.beginPath(); g.moveTo(i * w / gores, 0); g.lineTo(i * w / gores, h); g.stroke();
    }
    g.strokeStyle = 'rgba(0,0,0,.13)'; for (let y = 0; y < h; y += 14) { g.beginPath(); g.moveTo(0, y); g.lineTo(w, y); g.stroke(); }
    speckle(g, w, h, 900, 0.06);
  }));
  const wicker = cv(64, 64, (g, w, h) => { g.fillStyle = '#8a5a2b'; g.fillRect(0, 0, w, h); for (let y = 0; y < 8; y++) for (let x = 0; x < 8; x++) { g.fillStyle = (x + y) % 2 ? '#a8733c' : '#6d441d'; g.fillRect(x * 8 + 1, y * 8 + 1, 7, 6); } });
  const profile = []; for (let i = 0; i <= 26; i++) { const t = i / 26, a = t * Math.PI; profile.push(new THREE.Vector2(Math.max(0.12, 8.6 * Math.sin(a) * (1 - 0.28 * (1 - t) * Math.sin(a)) + (t < 0.12 ? 1.2 : 0)), -8 + 17.5 * (0.5 - 0.5 * Math.cos(a)))); }
  const envGeo = new THREE.LatheGeometry(profile, 32), baskGeo = new THREE.BoxGeometry(1.7, 1.2, 1.7), ropeGeo = new THREE.CylinderGeometry(0.03, 0.03, 4.6, 4);
  const baskMat = new THREE.MeshLambertMaterial({ map: wicker }), ropeMat = new THREE.MeshLambertMaterial({ color: 0x55524c });
  const flameMat = new THREE.SpriteMaterial({ map: PlaneModel.glowTex, color: 0xffa040, transparent: true, blending: THREE.AdditiveBlending, depthWrite: false });
  function balloon(k) {
    const g = new THREE.Group(), env = new THREE.Mesh(envGeo, new THREE.MeshLambertMaterial({ map: envelopeTex[k % envelopeTex.length], side: THREE.DoubleSide, emissive: 0xff9a3c, emissiveIntensity: 0 }));
    env.position.y = 8; g.add(env); const b = new THREE.Mesh(baskGeo, baskMat); b.position.y = -4.6; g.add(b);
    for (const [x, z] of [[1, 1], [1, -1], [-1, 1], [-1, -1]]) { const r = new THREE.Mesh(ropeGeo, ropeMat); r.position.set(x * 0.95, -2.1, z * 0.95); r.rotation.set(z * 0.1, 0, -x * 0.1); g.add(r); }
    const f = new THREE.Sprite(flameMat.clone()); f.position.y = -1.6; f.scale.setScalar(2.2); g.add(f); g.userData = { env, f, burn: Math.random() * 8 };
    return g;
  }
  let balloons = [];
  function balloonNear(pos) { let d = 1e9; for (const b of balloons) d = Math.min(d, b.g.position.distanceTo(pos)); return d; }

  // ---- birds: flocks that circle and flap (the wings move in the graphics card) ----
  const birdGeo = (() => { const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute([0, 0, -0.35, 0, 0, 0.35, 0.95, 0, 0.1, 0, 0, -0.35, -0.95, 0, 0.1, 0, 0, 0.35], 3)); g.setAttribute('normal', new THREE.Float32BufferAttribute([0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0], 3)); return g; })();
  const birdMat = new THREE.MeshLambertMaterial({ color: 0x3a3a40, side: THREE.DoubleSide }), birdTime = { value: 0 };
  birdMat.onBeforeCompile = sh => { sh.uniforms.bt = birdTime; sh.vertexShader = sh.vertexShader.replace('#include <common>', '#include <common>\nuniform float bt;').replace('#include <begin_vertex>', '#include <begin_vertex>\n  transformed.y += abs(position.x) * sin(bt * 9.0 + float(gl_InstanceID) * 1.7) * 0.7;'); };
  let flocks = [];
  function flock(n) { const m = new THREE.InstancedMesh(birdGeo, birdMat, n); m.frustumCulled = false; m.userData.off = [...Array(n)].map((_, i) => { const row = Math.ceil(i / 2), s = i % 2 ? 1 : -1; return [s * row * 1.9 + rnd(-0.5, 0.5), rnd(-0.6, 0.6), row * 1.7 + rnd(-0.5, 0.5)]; }); return m; }
  const rnd = (a, b) => a + Math.random() * (b - a);

  // ---- windsocks and signs beside the runways ----
  const sockTex = cv(128, 32, (g, w, h) => { for (let i = 0; i < 5; i++) { g.fillStyle = i % 2 ? '#f5f5f0' : '#f0561d'; g.fillRect(i * w / 5, 0, w / 5 + 1, h); } speckle(g, w, h, 160, 0.12); });
  const sockGeo = (() => { const g = new THREE.CylinderGeometry(0.22, 0.45, 3.4, 12, 6, true); g.rotateZ(Math.PI / 2); g.translate(1.7, 0, 0); const uv = g.attributes.uv; for (let i = 0; i < uv.count; i++) { const u = uv.getX(i); uv.setXY(i, 1 - uv.getY(i), u); } return g; })();
  const sockMat = new THREE.MeshLambertMaterial({ map: sockTex, side: THREE.DoubleSide }), poleMat = new THREE.MeshLambertMaterial({ color: 0xd9dde2 });
  const poleGeo = new THREE.CylinderGeometry(0.07, 0.1, 6, 8), signCache = new Map();
  function signMat(text, bg, fg) {
    const key = text + bg; if (signCache.has(key)) return signCache.get(key);
    const m = new THREE.MeshLambertMaterial({ map: cv(256, 96, (g, w, h) => { g.fillStyle = '#15181c'; g.fillRect(0, 0, w, h); g.fillStyle = bg; g.fillRect(5, 5, w - 10, h - 10); g.fillStyle = fg; g.font = '800 62px Arial, sans-serif'; g.textAlign = 'center'; g.textBaseline = 'middle'; g.fillText(text, w / 2, h / 2 + 4, w - 24); speckle(g, w, h, 200, 0.08); }), emissive: 0xffffff, emissiveIntensity: 0 });
    m.emissiveMap = m.map; signCache.set(key, m); return m;
  }
  let field = null; // { ident, group, socks }
  function dressField(ap) {
    const g = new THREE.Group(), socks = [];
    for (const rw of ap.runways.slice(0, 5)) {
      const place = (along, cross, h, o, turn = 0) => { const pt = Airports.pointAt(rw, along, cross); o.matrixAutoUpdate = false; geoMatrix(pt.lat, pt.lon, Airports.elevAt(rw, along) + h, rw.hdg1 + turn, o.matrix); g.add(o); return o; };
      const W = rw.width / 2, L = rw.len / 2;
      for (const d of [1, -1]) {
        const pole = new THREE.Group(); const p = new THREE.Mesh(poleGeo, poleMat); p.position.y = 3; pole.add(p);
        const sock = new THREE.Mesh(sockGeo, sockMat); sock.position.y = 5.8; pole.add(sock); socks.push({ sock, hdg: rw.hdg1 }); place(d * (-L + 260), -d * (W + 45), 0, pole);
        const board = (text, bg, fg, along, cross) => { const m = new THREE.Mesh(new THREE.BoxGeometry(2.6, 1, 0.2), [poleMat, poleMat, poleMat, poleMat, signMat(text, bg, fg), signMat(text, bg, fg)]); place(along, cross, 0.8, m); };
        board(d === 1 ? rw.id1 + '-' + rw.id2 : rw.id2 + '-' + rw.id1, '#c81e1e', '#ffffff', d * (-L + 25), d * (W + 14));
        if (rw.len > 1500) for (let k = 1, a = L - 304.8; a > -L + 600 && k <= 9; k++, a -= 304.8) if (d === 1) board(String(k), '#0c0d0f', '#f5f5f5', a, W + 12); else board(String(k), '#0c0d0f', '#f5f5f5', -a, -W - 12);
      }
    }
    earth.add(g); return { ident: ap.ident, group: g, socks };
  }
  function clearField() { if (!field) return; earth.remove(field.group); field.group.traverse(o => { if (o.geometry && o.geometry.type === 'BoxGeometry') o.geometry.dispose(); }); field = null; }

  // ---- other planes: one flying circuits near the airport, one landing on another runway, an airliner far above with its trail ----
  let traffic = [], plan = 0;
  function addTraffic(kind) {
    const ap = Game.ap, end = Game.end; if (!ap) return;
    const id = kind === 'circuit' ? (Math.random() < 0.7 ? 'trainer' : 'aero') : kind === 'land' ? (ap.large ? 'liner' : 'bizjet') : 'liner', def = PLANES.find(p => p.id === id);
    let rw = null;
    if (kind === 'land') { rw = ap.runways.find(r => r !== end.rw && r.len > 1500 && Math.abs(Airports.local(end.rw, r.clat, r.clon).cross) > 200); if (!rw) return; }
    const list = PLANE_LIVERIES[id], m = PlaneModel.build(def, list[1 + Math.floor(Math.random() * (list.length - 1))]); m.parts.cockpit(false); scene.add(m.root);
    const t = { kind, def, m, t: kind === 'land' ? -rnd(0, 30) : rnd(0, 100), rw, hdg0: rnd(0, 360), P: new THREE.Vector3(), last: new THREE.Vector3(), bank: 0, hd: null, name: def.name, side: Math.random() < 0.5 ? 1 : -1 };
    if (kind === 'high') { const mat = new THREE.MeshBasicMaterial({ color: 0xffffff, transparent: true, opacity: 0.45, depthWrite: false, side: THREE.DoubleSide, map: PlaneModel.glowTex }); t.trail = new THREE.Mesh(new THREE.PlaneGeometry(1, 1).rotateX(-Math.PI / 2), mat); scene.add(t.trail); }
    traffic.push(t);
  }
  function moveTraffic(t, dt) {
    t.t += dt; const ap = Game.ap, G0 = { lat: 0, lon: 0, h: 0 }; let gear = 0, gone = false;
    if (t.kind === 'circuit') { // an oval beside the airport
      const V = t.def.vcruise * 0.8 / KT, a = 2600, s = (t.t * V) % (4 * a + 2 * Math.PI * 900), R = 900; let x, z;
      const half = 2 * a, arc = Math.PI * R;
      if (s < half) { x = -a + s; z = -R; } else if (s < half + arc) { const u = (s - half) / R; x = a + Math.sin(u) * R; z = -Math.cos(u) * R; } else if (s < 2 * half + arc) { x = a - (s - half - arc); z = R; } else { const u = (s - 2 * half - arc) / R; x = -a - Math.sin(u) * R; z = Math.cos(u) * R; }
      const h = t.hdg0, q = Geo.dest(ap.lat, ap.lon, wrap360(h + 90), 3200 * t.side), w = Geo.dest(q.lat, q.lon, wrap360(h + Math.atan2(z, x) * RAD), Math.hypot(x, z));
      G0.lat = w.lat; G0.lon = w.lon; G0.h = Math.max(ap.elev + 420, (t.gh || 0) + 260); if (Math.random() < 0.05) t.gh = Terrain.heightAt(w.lat, w.lon).h;
    } else if (t.kind === 'land') {
      const V = t.def.vapp / KT, L = t.rw.len / 2, fly = 9000 / V, end = 1; gear = 1; let along, h = 0;
      if (t.t < fly) { along = -L + 300 - (fly - t.t) * V; h = Math.max(0, (fly - t.t) * V * Math.tan(3 * DEG)); } else { const u = t.t - fly, stop = V / 1.9; along = -L + 300 + (u < stop ? V * u - 0.95 * u * u : V * stop / 2); gone = u > stop + 12; }
      const pt = Airports.pointAt(t.rw, Math.min(along, L - 60) * end, 0); G0.lat = pt.lat; G0.lon = pt.lon; G0.h = Airports.elevAt(t.rw, along) + h - t.def.nose[1] - 0.05;
      if (gone) { t.t = -rnd(20, 60); }
    } else { const V = 235, along = (t.t * V) % 160000 - 80000, q = Geo.dest(ap.lat, ap.lon, t.hdg0, along); G0.lat = q.lat; G0.lon = q.lon; G0.h = 10600; }
    Frame.fromGeo(G0.lat, G0.lon, G0.h, t.P);
    const v = TMPV.copy(t.P).sub(t.last); t.last.copy(t.P); const moved = v.length();
    if (moved > 0.001 && moved < 200) {
      const hd = Math.atan2(v.x, -v.z) * RAD, pitch = t.kind === 'land' ? 2.5 : Math.asin(clamp(v.y / moved, -1, 1)) * RAD, V = moved / dt;
      if (t.hd != null) t.bank = lerp(t.bank, clamp(Math.atan(V * wrap180(hd - t.hd) / dt * DEG / G) * RAD, -45, 45), 1 - Math.exp(-dt * 1.5));
      t.hd = hd; t.m.root.quaternion.setFromEuler(new THREE.Euler(pitch * DEG, -hd * DEG, -t.bank * DEG, 'YXZ'));
    }
    t.m.root.position.copy(t.P); t.m.root.visible = t.t > 0; t.pos = t.P; t.alt = G0.h;
    PlaneModel.spin(t.m.parts, 2300, dt); PlaneModel.lights(t.m.root, t.m.parts, true, t.t, false, true, t.kind === 'land');
    if (t.trail) { const len = 9000, hd = (t.hd || 0) * DEG; t.trail.scale.set(90, 1, len); t.trail.position.set(t.P.x - Math.sin(hd) * len * 0.5, t.P.y, t.P.z + Math.cos(hd) * len * 0.5); t.trail.rotation.y = -hd; t.trail.material.opacity = 0.5 * (1 - Env.night * 0.8); }
  }

  // ---- crates on parachutes ----
  const crateTex = cv(128, 128, (g, w, h) => {
    g.fillStyle = '#a9743a'; g.fillRect(0, 0, w, h); for (let i = 0; i < 5; i++) { g.fillStyle = i % 2 ? '#b98348' : '#9c6831'; g.fillRect(0, i * h / 5, w, h / 5 - 2); g.fillStyle = 'rgba(60,34,10,.6)'; g.fillRect(0, (i + 1) * h / 5 - 2, w, 2); }
    g.strokeStyle = '#6b431b'; g.lineWidth = 12; g.strokeRect(6, 6, w - 12, h - 12); g.beginPath(); g.moveTo(6, 6); g.lineTo(w - 6, h - 6); g.stroke(); g.fillStyle = '#f4efe2'; g.beginPath(); g.arc(w / 2, h / 2, 22, 0, 7); g.fill(); g.fillStyle = '#d62828'; g.fillRect(w / 2 - 5, h / 2 - 15, 10, 30); g.fillRect(w / 2 - 15, h / 2 - 5, 30, 10); speckle(g, w, h, 500, 0.18);
  });
  const chuteTex = cv(256, 64, (g, w, h) => { for (let i = 0; i < 12; i++) { g.fillStyle = i % 2 ? '#f8f8f2' : '#ff6b1a'; g.fillRect(i * w / 12, 0, w / 12 + 1, h); g.fillStyle = 'rgba(0,0,0,.2)'; g.fillRect(i * w / 12, 0, 1.5, h); } });
  const crateGeo = new THREE.BoxGeometry(1.5, 1.3, 1.5), chuteGeo = new THREE.SphereGeometry(4.2, 24, 8, 0, Math.PI * 2, 0, Math.PI * 0.42), lineGeo = (() => { const p = []; for (let i = 0; i < 8; i++) { const a = i / 8 * Math.PI * 2; p.push(0, 0.7, 0, Math.cos(a) * 4, 6.1, Math.sin(a) * 4); } const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(p, 3)); return g; })();
  const crateMat = new THREE.MeshLambertMaterial({ map: crateTex }), chuteMat = new THREE.MeshLambertMaterial({ map: chuteTex, side: THREE.DoubleSide }), lineMat = new THREE.LineBasicMaterial({ color: 0xdddddd });
  function crate() {
    const g = new THREE.Group(), box = new THREE.Mesh(crateGeo, crateMat), ch = new THREE.Group(), dome = new THREE.Mesh(chuteGeo, chuteMat); dome.position.y = 5; ch.add(dome, new THREE.LineSegments(lineGeo, lineMat)); g.add(box, ch); g.userData.chute = ch; return g;
  }

  // ---- fireworks for a finished mission ----
  let sparks = [];
  function fireworks(at) {
    const p = Game.plane, fwd = TMPV.set(0, 0, -1).applyQuaternion(p.quat).setY(0).normalize();
    for (let k = 0; k < 6; k++) {
      const n = 110, pos = new Float32Array(n * 3), vel = [], c = new THREE.Color().setHSL(Math.random(), 0.95, 0.6), col = new Float32Array(n * 3);
      for (let i = 0; i < n; i++) { const v = new THREE.Vector3().randomDirection().multiplyScalar(rnd(22, 30)); vel.push(v); const w = Math.random() < 0.2; col[i * 3] = w ? 1 : c.r; col[i * 3 + 1] = w ? 1 : c.g; col[i * 3 + 2] = w ? 0.9 : c.b; }
      const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.BufferAttribute(pos, 3)); g.setAttribute('color', new THREE.BufferAttribute(col, 3));
      const m = new THREE.Points(g, new THREE.PointsMaterial({ size: 5, map: PlaneModel.glowTex, sizeAttenuation: false, vertexColors: true, transparent: true, depthWrite: false, blending: THREE.AdditiveBlending, fog: false }));
      m.position.copy(at).addScaledVector(fwd, 260 + p.vel.length() * 2.2 + rnd(0, 120)).add(new THREE.Vector3(rnd(-130, 130), rnd(50, 130), rnd(-130, 130))); m.frustumCulled = false; m.visible = false; scene.add(m);
      sparks.push({ m, vel, t: -k * 0.45, boom: false });
    }
  }
  function updateSparks(dt) {
    for (const s of sparks) {
      s.t += dt; if (s.t < 0) continue;
      if (!s.boom) { s.boom = true; s.m.visible = true; Sound.firework(); }
      const a = s.m.geometry.attributes.position; for (let i = 0; i < s.vel.length; i++) { const v = s.vel[i]; v.multiplyScalar(1 - dt * 0.9); v.y -= 7 * dt; a.setXYZ(i, a.getX(i) + v.x * dt, a.getY(i) + v.y * dt, a.getZ(i) + v.z * dt); } a.needsUpdate = true;
      s.m.material.opacity = 1 - smooth(1.2, 2.6, s.t);
    }
    sparks = sparks.filter(s => { if (s.t < 2.7) return true; scene.remove(s.m); s.m.geometry.dispose(); s.m.material.dispose(); return false; });
  }

  // ---- a new flight: who is out today ----
  function begin() {
    clear(); if (settings.life === 'off') return;
    const ap = Game.ap, calm = Env.windSpeed < 6 && !Env.W.layer && !Env.W.tint && !Env.W.fogTop, q = settings.quality;
    if (calm && Env.sunEl > -3) for (let i = 0; i < (q === 'low' ? 4 : 8); i++) {
      const side = i % 2 ? 1 : -1, pt = Airports.pointAt(Game.end.rw, Game.end.dir * (Game.end.rw.len / 2 + rnd(-300, 3600)), side * rnd(450, 1900)), g = balloon(i);
      balloons.push({ g, lat: pt.lat, lon: pt.lon, h: Terrain.heightAt(pt.lat, pt.lon).h + rnd(130, 620), turn: rnd(0, 6) }); root.add(g);
    }
    if (Env.sunEl > -2 && !Env.W.rain) for (let i = 0; i < 3; i++) { const pt = Airports.pointAt(Game.end.rw, rnd(-1, 1) * Game.end.rw.len, rnd(300, 1300) * (i % 2 ? 1 : -1)), m = flock(9 + i * 4); flocks.push({ m, lat: pt.lat, lon: pt.lon, h: Terrain.heightAt(pt.lat, pt.lon).h + rnd(45, 160), a: rnd(0, 6), r: rnd(150, 420), w: rnd(9, 13) }); root.add(m); }
    plan = 2;
  }
  function clear() {
    for (const b of balloons) { root.remove(b.g); b.g.userData.env.material.dispose(); } balloons = [];
    for (const f of flocks) { root.remove(f.m); f.m.dispose(); } flocks = [];
    for (const t of traffic) { scene.remove(t.m.root); PlaneModel.dispose(t.m.root); if (t.trail) { scene.remove(t.trail); t.trail.geometry.dispose(); t.trail.material.dispose(); } } traffic = [];
    for (const s of sparks) { scene.remove(s.m); s.m.geometry.dispose(); s.m.material.dispose(); } sparks = [];
    clearField(); plan = 0;
  }
  const M4 = new THREE.Matrix4(), QT = new THREE.Quaternion(), ONE = new THREE.Vector3(1, 1, 1), W3 = new THREE.Vector3(), UPV = new THREE.Vector3(0, 1, 0);
  let scan = 0;
  function update(dt, t) {
    birdTime.value = t % 1000; updateSparks(dt);
    if ((scan -= dt) < 0 && camGeo) { // signs and windsocks at the nearest airport
      scan = 1.5; const near = Airports.near(camGeo.lat, camGeo.lon, 9000)[0];
      if (field && (!near || near.ident !== field.ident)) clearField();
      if (near && !field) field = dressField(near);
    }
    if (field) {
      const k = clamp(Env.windSpeed / 9, 0, 1), droop = lerp(-1.25, -0.08, smooth(0, 1, k)) + Math.sin(t * (2 + k * 5)) * 0.05 * (0.3 + k);
      for (const s of field.socks) s.sock.rotation.set(0, (90 - (Env.windDir + 180 - s.hdg)) * DEG + Math.sin(t * 1.7) * 0.08, droop, 'YXZ');
      for (const m of signCache.values()) m.emissiveIntensity = Env.night * 0.7;
    }
    if (Game.state !== 'flying') return;
    const drift = Env.windSpeed * 0.6;
    for (const b of balloons) {
      const q = Geo.dest(b.lat, b.lon, wrap360(Env.windDir + 180), drift * dt); b.lat = q.lat; b.lon = q.lon; b.turn += dt * 0.03;
      Frame.fromGeo(b.lat, b.lon, b.h + Math.sin(t * 0.07 + b.turn) * 14, b.g.position); b.g.rotation.y = b.turn;
      const u = b.g.userData; u.burn -= dt; if (u.burn < -1.6) u.burn = rnd(4, 11); const on = u.burn < 0; u.f.visible = on; u.f.material.opacity = on ? 0.6 + 0.4 * Math.random() : 0; u.env.material.emissiveIntensity = on ? 0.1 + Env.night * 0.6 : Env.night * 0.05;
    }
    for (const f of flocks) {
      f.a += f.w / f.r * dt; const q = Geo.dest(f.lat, f.lon, wrap360(f.a * RAD), f.r); Frame.fromGeo(q.lat, q.lon, f.h + Math.sin(f.a * 2.3) * 14, W3); QT.setFromAxisAngle(UPV, -(f.a + Math.PI / 2));
      f.m.userData.off.forEach((o, i) => { M4.compose(TMPL.set(o[0], o[1], o[2]).applyQuaternion(QT).add(W3), QT, ONE); f.m.setMatrixAt(i, M4); }); f.m.instanceMatrix.needsUpdate = true;
    }
    if (plan > 0 && settings.traffic !== 'off' && settings.quality !== 'low' && Game.mode !== 'race') { // one plane at a time, so building them never stops the game for long
      plan -= dt; if (plan <= 0) { const kinds = ['circuit', 'land', 'high']; const i = traffic.length + (update.skipped || 0); if (i < kinds.length) { const n = traffic.length; addTraffic(kinds[i]); if (traffic.length === n) update.skipped = (update.skipped || 0) + 1; plan = 3; } else update.skipped = 0; }
    }
    for (const a of traffic) moveTraffic(a, dt);
  }
  Events.on('rebase', xf => { for (const c of Mission.crates) xf.point(c.mesh.position); for (const s of sparks) xf.point(s.m.position); for (const t of traffic) xf.point(t.last); });
  return { begin, clear, update, crate, fireworks, balloonNear, get traffic() { return traffic; }, get balloons() { return balloons; } };
})();
