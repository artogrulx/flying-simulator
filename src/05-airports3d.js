// ===== Airports in 3D: runways, markings, lights, PAPI =====
const AirportScene = (() => {
  const active = new Map();
  function canvasTex(w, h, draw, repeat = false) {
    const c = document.createElement('canvas'); c.width = w; c.height = h; const g = c.getContext('2d'); draw(g, w, h);
    const t = new THREE.CanvasTexture(c); t.colorSpace = THREE.SRGBColorSpace; t.anisotropy = 8;
    if (repeat) { t.wrapS = THREE.ClampToEdgeWrapping; t.wrapT = THREE.RepeatWrapping; }
    return t;
  }
  // asphalt with edge lines and centre-line dashes, 60 m of runway per repeat
  const asphalt = canvasTex(128, 512, (g, w, h) => {
    g.fillStyle = '#45484b'; g.fillRect(0, 0, w, h);
    for (let i = 0; i < 3000; i++) { const v = 55 + Math.random() * 30; g.fillStyle = `rgb(${v},${v + 2},${v + 4})`; g.fillRect(Math.random() * w, Math.random() * h, 2, 2); }
    g.fillStyle = 'rgba(30,30,30,.5)'; g.fillRect(w * 0.42, 0, w * 0.16, h); // tyre marks
    g.fillStyle = '#e8e8e8'; g.fillRect(3, 0, 3, h); g.fillRect(w - 6, 0, 3, h);
    g.fillRect(w / 2 - 2, h * 0.5, 4, h * 0.5);
  }, true);
  const grass = canvasTex(128, 512, (g, w, h) => {
    g.fillStyle = '#5d7a3a'; g.fillRect(0, 0, w, h);
    for (let i = 0; i < 2500; i++) { g.fillStyle = Math.random() < .5 ? '#6b8a43' : '#4f6a30'; g.fillRect(Math.random() * w, Math.random() * h, 3, 3); }
    g.fillStyle = 'rgba(255,255,255,.08)'; for (let y = 0; y < h; y += 64) g.fillRect(0, y, w, 32);
  }, true);
  // the first 400 m: threshold bars, touchdown zone and aiming point marks
  const ends = canvasTex(256, 1024, (g, w, h) => {
    const Y = m => h - m / 400 * h;
    g.fillStyle = '#f2f2f2';
    for (let i = 0; i < 16; i++) { if (i === 7 || i === 8) continue; const x = 10 + i * (w - 20) / 16; g.fillRect(x + 2, Y(36), (w - 20) / 16 - 6, Y(6) - Y(36)); }
    const bar = (m, len, xs) => { for (const x of xs) { g.fillRect(w / 2 + x * w - 5, Y(m + len), 10, Y(m) - Y(m + len)); } };
    bar(150, 22, [-0.32, -0.27, -0.22, 0.22, 0.27, 0.32]);
    g.fillRect(w * 0.18, Y(345), w * 0.1, Y(300) - Y(345)); g.fillRect(w * 0.72, Y(345), w * 0.1, Y(300) - Y(345));
  });
  const numCache = new Map();
  function numTex(id) {
    if (numCache.has(id)) return numCache.get(id);
    const m = /^(\d{1,2})([LRCW]?)/i.exec(id) || [id, id, ''];
    const t = canvasTex(128, 256, (g, w, h) => {
      g.fillStyle = '#f2f2f2'; g.textAlign = 'center'; g.textBaseline = 'middle';
      g.font = 'bold 92px Arial, sans-serif'; g.save(); g.scale(1, 1.25); g.fillText(m[1].padStart(2, '0'), w / 2, 62); g.restore();
      if (m[2]) { g.font = 'bold 84px Arial, sans-serif'; g.save(); g.scale(1, 1.25); g.fillText(m[2].toUpperCase(), w / 2, 168); g.restore(); }
    });
    numCache.set(id, t);
    return t;
  }
  const matAsphalt = new THREE.MeshLambertMaterial({ map: asphalt, side: THREE.DoubleSide });
  const matGrass = new THREE.MeshLambertMaterial({ map: grass, side: THREE.DoubleSide });
  const matEnds = new THREE.MeshLambertMaterial({ map: ends, transparent: true, side: THREE.DoubleSide, depthWrite: false });
  const lightMat = new THREE.PointsMaterial({ size: 4, sizeAttenuation: false, vertexColors: true, transparent: true, depthWrite: false, fog: false });
  const papiMat = new THREE.PointsMaterial({ size: 6, sizeAttenuation: false, vertexColors: true, transparent: true, depthWrite: false, fog: false });
  const shared = new Set([matAsphalt, matGrass, matEnds, lightMat, papiMat]);

  // a strip that follows the runway's slope and the Earth's curve
  function strip(rw, a0, a1, xl, xr, lift, v0, v1) {
    const segs = Math.max(1, Math.ceil(Math.abs(a1 - a0) / 100)), pos = [], uv = [], idx = [];
    for (let i = 0; i <= segs; i++) {
      const f = i / segs, a = lerp(a0, a1, f), y = Airports.elevAt(rw, a) - rw.elev - a * a / (2 * R_EARTH) + lift;
      pos.push(xl, y, -a, xr, y, -a); uv.push(0, lerp(v0, v1, f), 1, lerp(v0, v1, f));
      if (i) { const k = (i - 1) * 2; idx.push(k, k + 1, k + 2, k + 1, k + 3, k + 2); }
    }
    const geo = new THREE.BufferGeometry();
    geo.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
    geo.setAttribute('uv', new THREE.Float32BufferAttribute(uv, 2));
    geo.setIndex(idx); geo.computeVertexNormals();
    // normals should point up whichever way the strip runs
    const n = geo.attributes.normal; for (let i = 0; i < n.count; i++) if (n.getY(i) < 0) n.setXYZ(i, -n.getX(i), -n.getY(i), -n.getZ(i));
    return geo;
  }
  const yAt = (rw, a) => Airports.elevAt(rw, a) - rw.elev - a * a / (2 * R_EARTH);

  function makeRunway(rw) {
    const g = new THREE.Group(); g.matrixAutoUpdate = false; geoMatrix(rw.clat, rw.clon, rw.elev, rw.hdg1, g.matrix);
    const L = rw.len / 2, W = rw.width / 2, paved = rw.surface === 'P';
    const body = new THREE.Mesh(strip(rw, -L, L, -W, W, 0.05, 0, rw.len / 60), paved ? matAsphalt : matGrass);
    body.renderOrder = 1; g.add(body);
    const objs = { group: g, papi: [], rw };
    const lp = [], lc = [];
    const addLight = (a, x, lift, r, gg, b) => { lp.push(x, yAt(rw, a) + lift, -a); lc.push(r, gg, b); };
    for (const d of [1, -1]) {
      const a0 = d * -L;
      if (paved) {
        const m = new THREE.Mesh(strip(rw, a0, d * (-L + Math.min(400, L)), -d * W, d * W, 0.1, 0, Math.min(400, L) / 400), matEnds);
        m.renderOrder = 2; g.add(m);
        const id = d === 1 ? rw.id1 : rw.id2;
        const nm = new THREE.Mesh(strip(rw, d * (-L + 42), d * (-L + 72), -d * Math.min(7, W * 0.4), d * Math.min(7, W * 0.4), 0.12, 0, 1),
          new THREE.MeshLambertMaterial({ map: numTex(id), transparent: true, depthWrite: false, side: THREE.DoubleSide }));
        nm.renderOrder = 3; g.add(nm);
      }
      // threshold lights (green) and runway end lights (red, seen from the other side) share a bar
      for (let i = -4; i <= 4; i++) addLight(a0 - d * 2, i * W / 4.2, 0.4, 0.3, 1, 0.4);
      // approach lights at the bigger airports
      if (rw.ap.large && paved) {
        for (let k = 1; k <= 30; k++) for (let i = -2; i <= 2; i++) addLight(a0 - d * k * 30, i * 1.2, 0.6 + k * 0.05, 1, 0.95, 0.8);
        for (let i = -10; i <= 10; i++) addLight(a0 - d * 300, i * 1.5, 1, 1, 0.95, 0.8);
      }
      // PAPI: four lights on the left, 300 m from the threshold
      const pa = d * (-L + 300), pts = [];
      for (let i = 0; i < 4; i++) pts.push(-d * (W + 15 + i * 9));
      objs.papi.push({ along: pa, cross: pts, d, thr: [3.5, 3.17, 2.83, 2.5], ecef: null, end: d });
    }
    for (let a = -L + 60; a < L - 30; a += 60) { addLight(a, -W - 1.5, 0.4, 1, 1, 0.92); addLight(a, W + 1.5, 0.4, 1, 1, 0.92); }
    const lg = new THREE.BufferGeometry();
    lg.setAttribute('position', new THREE.Float32BufferAttribute(lp, 3)); lg.setAttribute('color', new THREE.Float32BufferAttribute(lc, 3));
    const lights = new THREE.Points(lg, lightMat); g.add(lights); objs.lights = lights;
    // PAPI points
    const pp = [], pc = [];
    for (const p of objs.papi) for (const x of p.cross) { pp.push(x, yAt(rw, p.along) + 1, -p.along); pc.push(1, 0, 0); }
    const pg = new THREE.BufferGeometry();
    pg.setAttribute('position', new THREE.Float32BufferAttribute(pp, 3)); pg.setAttribute('color', new THREE.Float32BufferAttribute(pc, 3));
    objs.papiPoints = new THREE.Points(pg, papiMat); g.add(objs.papiPoints);
    for (const p of objs.papi) { const pt = Airports.pointAt(rw, p.along, p.cross[1]); p.elev = Airports.elevAt(rw, p.along) + 1; p.ecef = Geo.ecef(pt.lat, pt.lon, p.elev); }
    return objs;
  }

  function add(ap) {
    const g = new THREE.Group(); g.name = ap.ident;
    const rws = ap.runways.map(rw => { const o = makeRunway(rw); g.add(o.group); return o; });
    earth.add(g);
    active.set(ap.ident, { ap, group: g, rws });
  }
  function remove(ident) {
    const a = active.get(ident); if (!a) return;
    earth.remove(a.group);
    a.group.traverse(o => { if (o.geometry) o.geometry.dispose(); if (o.material && !shared.has(o.material)) o.material.dispose(); });
    active.delete(ident);
  }
  let lastScan = -10;
  const tmp = new THREE.Vector3();
  function update(t, camPos, camGeo) {
    if (t - lastScan > 1.5) {
      lastScan = t;
      const near = Airports.near(camGeo.lat, camGeo.lon, 70000), keep = new Set(near.map(a => a.ident));
      for (const id of [...active.keys()]) if (!keep.has(id)) { const a = active.get(id); if (Geo.dist(camGeo.lat, camGeo.lon, a.ap.lat, a.ap.lon) > 90000) remove(id); }
      for (const ap of near) if (!active.has(ap.ident)) add(ap);
    }
    const night = Env.night, lowVis = scene.fog.density > 2.2 / 12000;
    lightMat.opacity = clamp(night * 1.2 + (lowVis ? 0.6 : 0) + smooth(10, 0, Env.sunEl) * 0.4, 0, 1);
    lightMat.size = 3 + night * 2;
    papiMat.size = 5 + night * 2;
    // PAPI colour from the angle between each light and the camera
    for (const a of active.values()) {
      if (Geo.dist(camGeo.lat, camGeo.lon, a.ap.lat, a.ap.lon) > 25000) continue;
      for (const r of a.rws) {
        const col = r.papiPoints.geometry.attributes.color; let k = 0;
        for (const p of r.papi) {
          Frame.fromEcef(p.ecef, tmp);
          const dx = camPos.x - tmp.x, dz = camPos.z - tmp.z, hd = Math.hypot(dx, dz), ang = Math.atan2(camGeo.h - p.elev - hd * hd / (2 * R_EARTH), hd) * RAD;
          for (let i = 0; i < 4; i++, k++) { const white = ang > p.thr[i]; col.setXYZ(k, 1, white ? 1 : 0.05, white ? 1 : 0.05); }
        }
        col.needsUpdate = true;
      }
    }
  }
  // runways near a point, for wheels and scoring: surface height if the point is on one
  function runwayAt(lat, lon) {
    for (const a of active.values()) for (const r of a.rws) {
      const rw = r.rw, l = Airports.local(rw, lat, lon);
      if (Math.abs(l.along) <= rw.len / 2 + 5 && Math.abs(l.cross) <= rw.width / 2 + 2) return { rw, along: l.along, cross: l.cross, elev: Airports.elevAt(rw, l.along) + 0.05 };
    }
    return null;
  }
  function clear() { for (const id of [...active.keys()]) remove(id); lastScan = -10; }
  return { update, runwayAt, clear, active };
})();
