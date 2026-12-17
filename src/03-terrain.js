// ===== Terrain: the real Earth, streamed as map tiles =====
// Heights: AWS Terrain Tiles (terrarium PNG). Photos: Sentinel-2 cloudless by EOX. Both allow use from web pages.
// If either cannot be reached (school filter, offline), the game paints the ground itself or makes up the land.
const Terrain = (() => {
  const N = 32, ROOT_Z = 6, DEM_MAX_Z = 12, IMG_MAX_Z = 14;
  const DEM_URL = (z, x, y) => `https://s3.amazonaws.com/elevation-tiles-prod/terrarium/${z}/${x}/${y}.png`;
  const IMG_URL = (z, x, y) => `https://tiles.maps.eox.at/wmts/1.0.0/s2cloudless_3857/default/g/${z}/${y}/${x}.jpg`;
  const group = new THREE.Group(); group.name = 'terrain';
  const tiles = new Map(), dems = new Map();
  const status = { demOff: params.has('offline'), imgOff: params.has('offline'), demFail: 0, imgFail: 0, demOk: 0, imgOk: 0, built: 0 };
  let frame = 0, now = 0, maxZ = 14, splitK = 1.7, buildBudget = 4;
  const camE = [0, 0, 0];
  const decodeCanvas = document.createElement('canvas'); decodeCanvas.width = decodeCanvas.height = 256;
  const decodeCtx = decodeCanvas.getContext('2d', { willReadFrequently: true });
  const paintedMat = new THREE.MeshLambertMaterial({ vertexColors: true });
  let anisotropy = 4;

  // ---- a small download queue: nearest first, a few at a time ----
  const jobs = new Map(); let running = 0;
  function want(key, prio, run) { const j = jobs.get(key); if (j) { j.prio = Math.min(j.prio, prio); j.seen = now; } else jobs.set(key, { key, prio, run, seen: now }); }
  function pump() {
    const max = 10;
    while (running < max && jobs.size) {
      let best = null;
      for (const j of jobs.values()) { if (now - j.seen > 3) { jobs.delete(j.key); continue; } if (!best || j.prio < best.prio) best = j; }
      if (!best) break;
      jobs.delete(best.key); running++;
      best.run().finally(() => { running--; });
    }
    for (const j of jobs.values()) j.prio = Infinity; // re-ranked by the next frame's wants
  }

  // ---- heights ----
  function dem(z, x, y) {
    const key = z + '/' + x + '/' + y;
    let d = dems.get(key);
    if (!d) { d = { z, x, y, key, state: 'new', data: null, used: now }; dems.set(key, d); }
    d.used = now;
    return d;
  }
  function requestDem(d, prio) {
    if (d.state !== 'new') return;
    if (status.demOff) { d.state = 'fail'; return; }
    want('d' + d.key, prio, async () => {
      if (d.state !== 'new') return;
      d.state = 'loading';
      try {
        const res = await fetch(DEM_URL(d.z, d.x, d.y), { mode: 'cors', credentials: 'omit', referrerPolicy: 'no-referrer' });
        if (!res.ok) throw new Error('HTTP ' + res.status);
        const bmp = await createImageBitmap(await res.blob(), { colorSpaceConversion: 'none', premultiplyAlpha: 'none' });
        decodeCtx.clearRect(0, 0, 256, 256); decodeCtx.drawImage(bmp, 0, 0, 256, 256); bmp.close?.();
        const px = decodeCtx.getImageData(0, 0, 256, 256).data, h = new Float32Array(65536);
        for (let i = 0, j = 0; i < 65536; i++, j += 4) h[i] = px[j] * 256 + px[j + 1] + px[j + 2] / 256 - 32768;
        d.data = h; d.state = 'ok'; status.demOk++; status.demFail = 0;
      } catch (e) {
        d.state = 'fail';
        if (++status.demFail > 10 && !status.demOk) { status.demOff = true; Events.emit('terrainOffline', 'heights'); }
      }
    });
  }
  function sampleDem(d, lat, lon) {
    const fx = (Tiles.x(lon, d.z) - d.x) * 256 - 0.5, fy = (Tiles.y(lat, d.z) - d.y) * 256 - 0.5;
    const x0 = clamp(Math.floor(fx), 0, 255), y0 = clamp(Math.floor(fy), 0, 255), x1 = Math.min(x0 + 1, 255), y1 = Math.min(y0 + 1, 255);
    const u = clamp(fx - x0, 0, 1), v = clamp(fy - y0, 0, 1), D = d.data;
    return lerp(lerp(D[y0 * 256 + x0], D[y0 * 256 + x1], u), lerp(D[y1 * 256 + x0], D[y1 * 256 + x1], u), v);
  }
  // made-up land for when the height server cannot be reached
  function fakeHeight(lat, lon) {
    const n = fbm(lon * 0.08 + 31.7, lat * 0.08 - 12.3, 6), m = fbm(lon * 0.6 + 5, lat * 0.6 + 9, 4);
    const land = (n - 0.47) * 9000;
    return land > 0 ? land * (0.4 + m * 1.2) : land;
  }
  // the best height source for a tile: its own height tile, or a coarser one that is already here
  function demFor(z, x, y) {
    const zE = clamp(z - 2, 0, DEM_MAX_Z), sh = z - zE;
    let d = dem(zE, x >> sh, y >> sh);
    if (d.state === 'ok') return d;
    if (status.demOff) {
      for (let k = zE - 1; k >= 0; k--) { const p = dems.get(k + '/' + (x >> (z - k)) + '/' + (y >> (z - k))); if (p && p.state === 'ok') return p; }
      return 'fake';
    }
    if (d.state === 'fail') {
      for (let k = zE - 1; k >= 0; k--) { const p = dem(k, x >> (z - k), y >> (z - k)); if (p.state === 'ok') return p; if (p.state === 'new') { requestDem(p, 0); return null; } if (p.state === 'loading') return null; }
      return 'fake';
    }
    return null;
  }

  // ---- runways flattened into the ground ----
  function flattenFor(t) {
    if (t.z < 8) return [];
    const rad = t.size * 0.75 + 4000;
    return Airports.runwaysNear(t.clat, t.clon, rad);
  }
  function flatten(rws, lat, lon, h) {
    let water = true;
    for (const rw of rws) {
      const { along, cross } = Airports.local(rw, lat, lon);
      const a = Math.abs(along) - (rw.len / 2 + 150), c = Math.abs(cross) - (rw.width / 2 + 110);
      const d = Math.hypot(Math.max(a, 0), Math.max(c, 0));
      if (d < 450) {
        const t = smooth(0, 450, d), target = Airports.elevAt(rw, along) - 0.25;
        h = lerp(target, h, t);
        if (t < 0.6) water = false;
      }
    }
    return [h, water];
  }

  // ---- colours for the painted look ----
  function paint(h, ny, lat, water, n, out, o) {
    let r, g, b;
    if (water) { const deep = clamp(-h / 1500, 0, 1); r = lerp(0.05, 0.01, deep); g = lerp(0.22, 0.06, deep); b = lerp(0.32, 0.18, deep); }
    else {
      const alat = Math.abs(lat), snowLine = alat > 60 ? 300 : alat > 45 ? 2400 - (alat - 45) * 140 : 4200 - alat * 40;
      const dry = smooth(12, 22, alat) * (1 - smooth(30, 38, alat)) * (0.5 + n * 0.8);
      r = lerp(0.12, 0.62, dry); g = lerp(0.3, 0.5, dry); b = lerp(0.1, 0.3, dry);
      if (h < 8) { r = 0.7; g = 0.65; b = 0.45; }
      const rock = smooth(0.92, 0.75, ny) + smooth(1500, 3200, h) * 0.6;
      r = lerp(r, 0.42, clamp(rock, 0, 1)); g = lerp(g, 0.38, clamp(rock, 0, 1)); b = lerp(b, 0.33, clamp(rock, 0, 1));
      const snow = smooth(snowLine - 300, snowLine + 300, h + n * 400) * smooth(0.6, 0.85, ny);
      r = lerp(r, 0.95, snow); g = lerp(g, 0.96, snow); b = lerp(b, 0.98, snow);
      r *= 0.85 + n * 0.3; g *= 0.85 + n * 0.3; b *= 0.85 + n * 0.3;
    }
    out[o] = r * r; out[o + 1] = g * g; out[o + 2] = b * b; // roughly sRGB → linear
  }

  // ---- tiles ----
  class Tile {
    constructor(z, x, y, parent) {
      this.z = z; this.x = x; this.y = y; this.parent = parent; this.key = z + '/' + x + '/' + y;
      this.lon0 = Tiles.lon(x, z); this.lon1 = Tiles.lon(x + 1, z); this.latN = Tiles.lat(y, z); this.latS = Tiles.lat(y + 1, z);
      this.clon = (this.lon0 + this.lon1) / 2; this.clat = Tiles.lat(y + 0.5, z);
      this.size = 2 * Math.PI * R_EARTH * Math.cos(this.clat * DEG) / (1 << z);
      this.children = null; this.mesh = null; this.H = null; this.W = null; this.tex = null;
      this.img = 'new'; this.used = now; this.shown = -1; this.born = now; this.avgH = 0;
      this.cE = Geo.ecef(this.clat, this.clon, 0);
    }
    get ready() {
      if (!this.mesh) return false;
      if (settings.look === 'painted' || status.imgOff || this.z > IMG_MAX_Z) return true;
      return this.img === 'ok' || this.img === 'fail' || now - this.meshAt > 6;
    }
  }
  function tile(z, x, y, parent) {
    const key = z + '/' + x + '/' + y;
    let t = tiles.get(key);
    if (!t) { t = new Tile(z, x, y, parent); tiles.set(key, t); }
    return t;
  }
  function kids(t) {
    if (!t.children) { const z = t.z + 1, x = t.x * 2, y = t.y * 2; t.children = [tile(z, x, y, t), tile(z, x + 1, y, t), tile(z, x, y + 1, t), tile(z, x + 1, y + 1, t)]; }
    return t.children;
  }

  function build(t, d) {
    const V = N + 1, H = new Float32Array(V * V), W = new Uint8Array(V * V), rws = flattenFor(t);
    const lats = new Float64Array(V), lons = new Float64Array(V);
    for (let i = 0; i < V; i++) { lons[i] = lerp(t.lon0, t.lon1, i / N); lats[i] = Tiles.lat(t.y + i / N, t.z); }
    let sum = 0;
    for (let j = 0; j < V; j++) for (let i = 0; i < V; i++) {
      const lat = lats[j], lon = lons[i];
      let raw = d === 'fake' ? fakeHeight(lat, lon) : sampleDem(d, lat, lon);
      let h = raw, water = raw <= 0.5;
      if (rws.length) { const f = flatten(rws, lat, lon, raw); h = f[0]; if (!f[1]) water = false; }
      if (water) h = Math.min(h, 0); // the sea surface
      const k = j * V + i;
      H[k] = water ? 0 : Math.max(h, 0.5);
      W[k] = water ? 1 : 0;
      t.raw ??= new Float32Array(V * V); t.raw[k] = raw;
      sum += H[k];
    }
    t.avgH = sum / (V * V);
    // geometry in the tile's own frame (x east, y up, z south at its centre)
    const B = Geo.basis(t.clat, t.clon), C = t.cE;
    const skirt = Math.max(25, t.size / N * 0.35);
    const nv = V * V + 4 * V;
    const pos = new Float32Array(nv * 3), uv = new Float32Array(nv * 2), col = new Float32Array(nv * 3), nor = new Float32Array(nv * 3);
    const P = [0, 0, 0];
    const put = (k, lat, lon, h) => {
      Geo.ecef(lat, lon, h, P);
      const dx = P[0] - C[0], dy = P[1] - C[1], dz = P[2] - C[2];
      pos[k * 3] = B.e[0] * dx + B.e[1] * dy + B.e[2] * dz;
      pos[k * 3 + 1] = B.u[0] * dx + B.u[1] * dy + B.u[2] * dz;
      pos[k * 3 + 2] = B.s[0] * dx + B.s[1] * dy + B.s[2] * dz;
    };
    for (let j = 0; j < V; j++) for (let i = 0; i < V; i++) {
      const k = j * V + i; put(k, lats[j], lons[i], H[k]);
      uv[k * 2] = i / N; uv[k * 2 + 1] = 1 - j / N;
    }
    // normals from neighbours
    const p = (i, j) => { i = clamp(i, 0, N); j = clamp(j, 0, N); return (j * V + i) * 3; };
    for (let j = 0; j < V; j++) for (let i = 0; i < V; i++) {
      const a = p(i + 1, j), b = p(i - 1, j), c = p(i, j + 1), e = p(i, j - 1);
      const dxx = pos[a] - pos[b], dxy = pos[a + 1] - pos[b + 1], dxz = pos[a + 2] - pos[b + 2];
      const dzx = pos[c] - pos[e], dzy = pos[c + 1] - pos[e + 1], dzz = pos[c + 2] - pos[e + 2];
      let nx = dzy * dxz - dzz * dxy, ny = dzz * dxx - dzx * dxz, nz = dzx * dxy - dzy * dxx;
      const l = Math.hypot(nx, ny, nz) || 1; nx /= l; ny /= l; nz /= l;
      const k = (j * V + i) * 3; nor[k] = nx; nor[k + 1] = ny; nor[k + 2] = nz;
      const kk = j * V + i;
      paint(H[kk], W[kk] ? 1 : ny, lats[j], W[kk], fbm(lons[i] * 40, lats[j] * 40, 3), col, k);
    }
    // index buffer: two triangles per cell, then skirts around the edge
    const idx = [];
    for (let j = 0; j < N; j++) for (let i = 0; i < N; i++) {
      const a = j * V + i, b = a + 1, c = a + V, dd = c + 1;
      idx.push(a, c, dd, a, dd, b);
    }
    const edges = [[...Array(V)].map((_, i) => i), [...Array(V)].map((_, i) => N * V + i), [...Array(V)].map((_, j) => j * V), [...Array(V)].map((_, j) => j * V + N)];
    let sk = V * V;
    for (const e of edges) {
      const first = sk;
      for (const k of e) {
        const i = k % V, j = (k / V) | 0;
        put(sk, lats[j], lons[i], H[k] - skirt);
        uv[sk * 2] = uv[k * 2]; uv[sk * 2 + 1] = uv[k * 2 + 1];
        for (let c = 0; c < 3; c++) { col[sk * 3 + c] = col[k * 3 + c]; nor[sk * 3 + c] = nor[k * 3 + c]; }
        sk++;
      }
      // pick the winding that faces away from the tile centre
      const t0 = e[0], t1 = e[1], s0 = first;
      const ax = pos[s0 * 3] - pos[t0 * 3], ay = pos[s0 * 3 + 1] - pos[t0 * 3 + 1], az = pos[s0 * 3 + 2] - pos[t0 * 3 + 2];
      const bx = pos[t1 * 3] - pos[t0 * 3], by = pos[t1 * 3 + 1] - pos[t0 * 3 + 1], bz = pos[t1 * 3 + 2] - pos[t0 * 3 + 2];
      const nx = ay * bz - az * by, nz = ax * by - ay * bx;
      const out = nx * pos[t0 * 3] + nz * pos[t0 * 3 + 2] > 0;
      for (let q = 0; q < V - 1; q++) {
        const a = e[q], b = e[q + 1], sa = first + q, sb = first + q + 1;
        if (out) idx.push(a, sa, b, b, sa, sb); else idx.push(a, b, sa, b, sb, sa);
      }
    }
    const geo = new THREE.BufferGeometry();
    geo.setAttribute('position', new THREE.BufferAttribute(pos, 3));
    geo.setAttribute('normal', new THREE.BufferAttribute(nor, 3));
    geo.setAttribute('uv', new THREE.BufferAttribute(uv, 2));
    geo.setAttribute('color', new THREE.BufferAttribute(col, 3));
    geo.setIndex(idx);
    geo.computeBoundingSphere();
    const mesh = new THREE.Mesh(geo, paintedMat);
    mesh.matrixAutoUpdate = false; geoMatrix(t.clat, t.clon, 0, 0, mesh.matrix);
    mesh.visible = false; mesh.renderOrder = 0;
    t.mesh = mesh; t.H = H; t.W = W; t.meshAt = now; t.rws = rws.length;
    group.add(mesh);
    applyLook(t);
    status.built++;
  }
  function applyLook(t) {
    if (!t.mesh) return;
    if (settings.look === 'photo' && t.tex) {
      if (!t.mat) t.mat = new THREE.MeshLambertMaterial({ map: t.tex });
      t.mesh.material = t.mat;
    } else t.mesh.material = paintedMat;
  }
  function requestImg(t, prio) {
    if (t.img !== 'new' || settings.look !== 'photo' || status.imgOff || t.z > IMG_MAX_Z) return;
    want('i' + t.key, prio, () => new Promise(resolve => {
      if (t.img !== 'new' || t.dead) return resolve();
      t.img = 'loading';
      const img = new Image(); img.crossOrigin = 'anonymous'; img.decoding = 'async'; img.referrerPolicy = 'no-referrer';
      const timer = setTimeout(() => { img.src = ''; fail(); }, 15000);
      const fail = () => { clearTimeout(timer); if (t.img === 'loading') { t.img = 'fail'; if (++status.imgFail > 12 && !status.imgOk) { status.imgOff = true; Events.emit('terrainOffline', 'photos'); } } resolve(); };
      img.onload = () => {
        clearTimeout(timer);
        if (t.dead) return resolve();
        const tex = new THREE.Texture(img);
        tex.colorSpace = THREE.SRGBColorSpace; tex.anisotropy = anisotropy;
        tex.wrapS = tex.wrapT = THREE.ClampToEdgeWrapping; tex.needsUpdate = true;
        t.tex = tex; t.img = 'ok'; status.imgOk++; status.imgFail = 0; applyLook(t); resolve();
      };
      img.onerror = fail;
      img.src = IMG_URL(t.z, t.x, t.y);
    }));
  }
  function prepare(t, prio) {
    t.used = now;
    if (!t.mesh) {
      const d = demFor(t.z, t.x, t.y);
      if (d === null) { const zE = clamp(t.z - 2, 0, DEM_MAX_Z), sh = t.z - zE; requestDem(dem(zE, t.x >> sh, t.y >> sh), prio); }
      else if (buildBudget > 0) { buildBudget--; build(t, d); }
    }
    requestImg(t, prio);
  }

  function dist(t) {
    const C = t.cE, k = (R_EARTH + t.avgH) / R_EARTH;
    return Math.hypot(camE[0] - C[0] * k, camE[1] - C[1] * k, camE[2] - C[2] * k);
  }
  function show(t) { t.shown = frame; t.mesh.visible = true; }
  function visit(t) {
    const d = dist(t);
    prepare(t, d);
    if (!t.ready) return;
    if (t.z < maxZ && d < t.size * splitK) {
      const ks = kids(t);
      let all = true;
      for (const k of ks) { const dk = dist(k); prepare(k, dk); if (!k.ready) all = false; }
      if (all) { for (const k of ks) visit(k); return; }
    }
    show(t);
  }

  let lastEvict = 0;
  function evict() {
    if (tiles.size < 420) return;
    const old = [];
    for (const t of tiles.values()) {
      if (!t.children || t.z < ROOT_Z) continue;
      if (t.children.every(k => !k.children && now - k.used > 8 && k.shown < frame - 2)) old.push(t);
    }
    old.sort((a, b) => Math.max(...a.children.map(k => k.used)) - Math.max(...b.children.map(k => k.used)));
    for (const t of old.slice(0, Math.max(0, tiles.size - 360) / 4 + 1)) {
      for (const k of t.children) {
        k.dead = true;
        if (k.mesh) { group.remove(k.mesh); k.mesh.geometry.dispose(); }
        k.mat?.dispose(); k.tex?.dispose();
        tiles.delete(k.key);
      }
      t.children = null;
    }
    for (const [key, d] of dems) if (now - d.used > 40 && d.state !== 'loading') dems.delete(key);
  }

  function update(camLocal, time) {
    now = time; frame++; buildBudget = Terrain.loading ? 24 : 5;
    Frame.toEcef(camLocal, camE);
    const g = Geo.geodetic(camE[0], camE[1], camE[2]);
    const n = 1 << ROOT_Z, cx = Math.floor(Tiles.x(g.lon, ROOT_Z)), cy = Math.floor(Tiles.y(g.lat, ROOT_Z));
    for (const m of group.children) m.visible = false;
    for (let dy = -1; dy <= 1; dy++) for (let dx = -1; dx <= 1; dx++) {
      const y = cy + dy; if (y < 0 || y >= n) continue;
      visit(tile(ROOT_Z, ((cx + dx) % n + n) % n, y, null));
    }
    pump();
    if (time - lastEvict > 2) { lastEvict = time; evict(); }
  }

  // ground height where the plane is: from the tile drawn there, so wheels meet the ground you see
  function heightAt(lat, lon, out = { h: 0, water: false, z: 0 }) {
    let best = null;
    for (let z = maxZ; z >= ROOT_Z; z--) {
      const t = tiles.get(z + '/' + Math.floor(Tiles.x(lon, z)) + '/' + clamp(Math.floor(Tiles.y(lat, z)), 0, (1 << z) - 1));
      if (!t || !t.H) continue;
      if (t.shown >= frame - 1) { best = t; break; }
      if (!best) best = t;
    }
    if (!best) { out.h = 0; out.water = false; out.z = -1; return out; }
    const V = N + 1, fx = (Tiles.x(lon, best.z) - best.x) * N, fy = (Tiles.y(lat, best.z) - best.y) * N;
    const i = clamp(Math.floor(fx), 0, N - 1), j = clamp(Math.floor(fy), 0, N - 1), u = clamp(fx - i, 0, 1), v = clamp(fy - j, 0, 1);
    const H = best.H, a = j * V + i, h00 = H[a], h10 = H[a + 1], h01 = H[a + V], h11 = H[a + V + 1];
    out.h = u >= v ? h00 + u * (h10 - h00) + v * (h11 - h10) : h00 + v * (h01 - h00) + u * (h11 - h01);
    const W = best.W; out.water = (W[a] + W[a + 1] + W[a + V] + W[a + V + 1]) >= 3;
    out.z = best.z;
    return out;
  }
  // a rough height anywhere, fetching a coarse height tile if needed (for placing rings and gates)
  async function heightSoon(lat, lon, z = 10) {
    const x = Math.floor(Tiles.x(lon, z)), y = Math.floor(Tiles.y(lat, z));
    const d = dem(z, x, y);
    if (d.state === 'ok') return Math.max(0, sampleDem(d, lat, lon));
    if (status.demOff) return Math.max(0, fakeHeight(lat, lon));
    if (d.state === 'new') {
      d.state = 'loading';
      try {
        const res = await fetch(DEM_URL(z, x, y), { mode: 'cors', credentials: 'omit', referrerPolicy: 'no-referrer' });
        if (!res.ok) throw 0;
        const bmp = await createImageBitmap(await res.blob(), { colorSpaceConversion: 'none', premultiplyAlpha: 'none' });
        decodeCtx.clearRect(0, 0, 256, 256); decodeCtx.drawImage(bmp, 0, 0, 256, 256);
        const px = decodeCtx.getImageData(0, 0, 256, 256).data, h = new Float32Array(65536);
        for (let i = 0, j = 0; i < 65536; i++, j += 4) h[i] = px[j] * 256 + px[j + 1] + px[j + 2] / 256 - 32768;
        d.data = h; d.state = 'ok';
      } catch { d.state = 'fail'; }
    } else if (d.state === 'loading') {
      for (let k = 0; k < 100 && d.state === 'loading'; k++) await new Promise(r => setTimeout(r, 100));
    }
    if (d.state === 'ok') return Math.max(0, sampleDem(d, lat, lon));
    return Math.max(0, heightAt(lat, lon).h);
  }
  // fine tiles are in place around a point (used before a flight starts)
  function readyAround(lat, lon, z) {
    for (let k = maxZ; k >= z; k--) {
      const t = tiles.get(k + '/' + Math.floor(Tiles.x(lon, k)) + '/' + Math.floor(Tiles.y(lat, k)));
      if (t && t.ready && t.shown >= frame - 1) return true;
    }
    return false;
  }
  function setQuality(q) {
    maxZ = 14;
    splitK = q === 'low' ? 1.25 : q === 'high' ? 2.3 : 1.7;
    anisotropy = q === 'low' ? 1 : q === 'high' ? 8 : 4;
  }
  function relook() { for (const t of tiles.values()) { applyLook(t); } }
  function reset() {
    for (const t of tiles.values()) { t.dead = true; if (t.mesh) { group.remove(t.mesh); t.mesh.geometry.dispose(); } t.mat?.dispose(); t.tex?.dispose(); }
    tiles.clear(); jobs.clear();
  }
  // rebuild tiles near new or changed runways (they are flattened into the ground)
  function refreshNear(lat, lon, radius) {
    for (const t of tiles.values()) {
      if (t.z < 8 || !t.mesh) continue;
      if (Geo.dist(lat, lon, t.clat, t.clon) > radius + t.size) continue;
      const rw = flattenFor(t).length;
      if (rw !== t.rws) { group.remove(t.mesh); t.mesh.geometry.dispose(); t.mesh = null; t.H = null; }
    }
  }
  return { group, update, heightAt, heightSoon, readyAround, setQuality, relook, reset, refreshNear, status, tiles, loading: false, get frame() { return frame; } };
})();
