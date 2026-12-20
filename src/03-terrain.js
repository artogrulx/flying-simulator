// ===== Terrain: the real Earth, streamed as map tiles =====
// Heights: AWS Terrain Tiles (terrarium PNG). Photos: Sentinel-2 cloudless by EOX. Both allow use from web pages.
// If either cannot be reached (school filter, offline), the game paints the ground itself or makes up the land.
const Terrain = (() => {
  // Photos stop at zoom 14 (Sentinel-2 is 10 m data); finer tiles reuse their zoom-14 photo with finer heights.
  const N = 32, ROOT_Z = 6, DEM_MAX_Z = 14, IMG_MAX_Z = 14, DETAIL_Z = 18;
  const DEM_URL = (z, x, y) => `https://s3.amazonaws.com/elevation-tiles-prod/terrarium/${z}/${x}/${y}.png`;
  const IMG_URL = (z, x, y) => `https://tiles.maps.eox.at/wmts/1.0.0/s2cloudless_3857/default/g/${z}/${y}/${x}.jpg`;
  const group = new THREE.Group(); group.name = 'terrain';
  const tiles = new Map(), dems = new Map();
  const status = { demOff: params.has('offline'), imgOff: params.has('offline'), demFail: 0, imgFail: 0, demOk: 0, imgOk: 0, built: 0 };
  let frame = 0, now = 0, maxZ = 16, splitK = 1.95, buildBudget = 4, keepTiles = 480;
  const camE = [0, 0, 0];
  const decodeCanvas = document.createElement('canvas'); decodeCanvas.width = decodeCanvas.height = 256;
  const decodeCtx = decodeCanvas.getContext('2d', { willReadFrequently: true });
  let anisotropy = 4;

  // ---- fine grain on the ground close up: a repeating noise pattern that fades out with distance ----
  const detail = { value: 1 };
  const detailTex = (() => {
    const S = 256, c = document.createElement('canvas'); c.width = c.height = S;
    const cx = c.getContext('2d'), im = cx.createImageData(S, S);
    const hash = (i, j, o) => { let h = (i * 374761393 + j * 668265263 + o * 982451653) | 0; h = Math.imul(h ^ (h >>> 13), 1274126177); return ((h ^ (h >>> 16)) >>> 0) / 4294967296; };
    const sm = u => u * u * (3 - 2 * u);
    const val = new Float32Array(S * S); let lo = 1e9, hi = -1e9;
    for (let y = 0; y < S; y++) for (let x = 0; x < S; x++) {
      let v = 0, amp = 1;
      for (let o = 0; o < 5; o++) { // periodic, so the pattern repeats without seams
        const per = 4 << o, fx = x / S * per, fy = y / S * per, i = Math.floor(fx), j = Math.floor(fy), u = sm(fx - i), w = sm(fy - j);
        const a = hash(i % per, j % per, o), b = hash((i + 1) % per, j % per, o), c2 = hash(i % per, (j + 1) % per, o), d = hash((i + 1) % per, (j + 1) % per, o);
        v += amp * lerp(lerp(a, b, u), lerp(c2, d, u), w); amp *= 0.6;
      }
      val[y * S + x] = v; lo = Math.min(lo, v); hi = Math.max(hi, v);
    }
    for (let k = 0; k < S * S; k++) { const g = Math.round((val[k] - lo) / (hi - lo) * 255); im.data[k * 4] = im.data[k * 4 + 1] = im.data[k * 4 + 2] = g; im.data[k * 4 + 3] = 255; }
    cx.putImageData(im, 0, 0);
    const t = new THREE.CanvasTexture(c); t.wrapS = t.wrapT = THREE.RepeatWrapping;
    return t;
  })();
  function withDetail(mat) {
    mat.onBeforeCompile = sh => {
      sh.uniforms.detailMap = { value: detailTex }; sh.uniforms.detailK = detail;
      sh.vertexShader = sh.vertexShader
        .replace('#include <common>', '#include <common>\nattribute vec2 duv;\nvarying vec2 vDuv;\nvarying float vDDist;')
        .replace('#include <project_vertex>', '#include <project_vertex>\n  vDuv = duv; vDDist = -mvPosition.z;');
      sh.fragmentShader = sh.fragmentShader
        .replace('#include <common>', '#include <common>\nuniform sampler2D detailMap;\nuniform float detailK;\nvarying vec2 vDuv;\nvarying float vDDist;')
        .replace('#include <map_fragment>', `#include <map_fragment>
  { float f = (1.0 - smoothstep(600.0, 4500.0, vDDist)) * detailK;
    if (f > 0.004) diffuseColor.rgb *= mix(1.0, 0.7 + texture2D(detailMap, vDuv).r * 0.6, f); }`);
    };
    mat.customProgramCacheKey = () => 'terrain-detail';
    return mat;
  }
  const paintedMat = withDetail(new THREE.MeshLambertMaterial({ vertexColors: true }));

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
    const pos = new Float32Array(nv * 3), uv = new Float32Array(nv * 2), col = new Float32Array(nv * 3), nor = new Float32Array(nv * 3), duv = new Float32Array(nv * 2);
    // a tile finer than the photos uses its part of the zoom-14 photo
    const dzI = Math.max(0, t.z - IMG_MAX_Z), sc = 1 / (1 << dzI), ax = t.x - ((t.x >> dzI) << dzI), ay = t.y - ((t.y >> dzI) << dzI);
    // the grain pattern repeats once per zoom-18 tile, the same on every tile, so it has no seams
    const ds = 2 ** (DETAIL_Z - t.z), dox = (t.x * ds) % 4096, doy = (t.y * ds) % 4096;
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
      uv[k * 2] = (ax + i / N) * sc; uv[k * 2 + 1] = 1 - (ay + j / N) * sc;
      duv[k * 2] = dox + i / N * ds; duv[k * 2 + 1] = doy + j / N * ds;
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
        uv[sk * 2] = uv[k * 2]; uv[sk * 2 + 1] = uv[k * 2 + 1]; duv[sk * 2] = duv[k * 2]; duv[sk * 2 + 1] = duv[k * 2 + 1];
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
    geo.setAttribute('duv', new THREE.BufferAttribute(duv, 2));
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
  const photoOf = t => { while (t && t.z > IMG_MAX_Z) t = t.parent; return t; };
  function applyLook(t) {
    if (!t.mesh) return;
    const src = photoOf(t);
    if (settings.look === 'photo' && src && src.tex) {
      if (!src.mat) src.mat = withDetail(new THREE.MeshLambertMaterial({ map: src.tex }));
      t.mesh.material = src.mat;
    } else t.mesh.material = paintedMat;
  }
  // a photo that arrives late also dresses the finer tiles that share it
  function relookTree(t) { applyLook(t); if (t.children) for (const k of t.children) if (k.z > IMG_MAX_Z) relookTree(k); }
  // swap a photo tile's picture (the photo with roads drawn on it, or back to the plain photo)
  function setTex(t, tex) {
    if (t.dead || t.tex === tex) return;
    if (t.tex && t.tex !== t.photoTex) t.tex.dispose();
    if (tex !== t.photoTex) t.photoTex?.dispose(); // frees the drawing memory; the photo can be sent again
    t.tex = tex; t.mat?.dispose(); t.mat = null; relookTree(t);
  }
  const freeTile = k => { k.mat?.dispose(); k.tex?.dispose(); k.photoTex?.dispose(); };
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
        t.tex = t.photoTex = tex; t.photoImg = img; t.img = 'ok'; status.imgOk++; status.imgFail = 0; relookTree(t); resolve();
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
  function show(t, d) {
    t.shown = frame; t.mesh.visible = true;
    if (settings.look === 'photo') { const s = photoOf(t); if (s && s.photoImg) OSM.dress(s, d); }
  }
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
    show(t, d);
  }

  let lastEvict = 0;
  function evict() {
    if (tiles.size < keepTiles * 1.2) return;
    const old = [];
    for (const t of tiles.values()) {
      if (!t.children || t.z < ROOT_Z) continue;
      if (t.children.every(k => !k.children && now - k.used > 8 && k.shown < frame - 2)) old.push(t);
    }
    old.sort((a, b) => Math.max(...a.children.map(k => k.used)) - Math.max(...b.children.map(k => k.used)));
    for (const t of old.slice(0, Math.max(0, tiles.size - keepTiles) / 4 + 1)) {
      for (const k of t.children) {
        k.dead = true;
        if (k.mesh) { group.remove(k.mesh); k.mesh.geometry.dispose(); }
        freeTile(k);
        tiles.delete(k.key);
      }
      t.children = null;
    }
    for (const [key, d] of dems) if (now - d.used > 40 && d.state !== 'loading') dems.delete(key);
  }

  // ---- 3D trees and buildings near the plane ----
  // Trees go in the forests of the map (OpenStreetMap), or where the zoom-14 photo shows forest (dark green) if the
  // map has none there. Where the map has no buildings, small houses go where the photo shows town (grey with fine
  // detail). All on the real heights, kept clear of runways, roads, water and the map's own 3D buildings.
  const Scenery = (() => {
    const root = new THREE.Group(); root.name = 'scenery';
    const cells = new Map();
    const read = document.createElement('canvas'); read.width = read.height = 256;
    const rctx = read.getContext('2d', { willReadFrequently: true });
    const conifer = new THREE.ConeGeometry(0.5, 1, 6, 1, true); conifer.translate(0, 0.5, 0);
    const broadleaf = new THREE.OctahedronGeometry(0.5, 0); broadleaf.scale(1, 0.75, 1); broadleaf.translate(0, 0.62, 0);
    const box = new THREE.BoxGeometry(1, 1, 1); box.translate(0, 0.5, 0); box.setIndex([...box.index.array.slice(0, 18), ...box.index.array.slice(24)]); box.clearGroups(); // no floor: never seen
    const mat = new THREE.MeshLambertMaterial({ color: 0xffffff });
    let radius = 2000, density = 0.8, cap = 20000, budgetAt = 0;
    const G = 64; // blocks across a photo: about 30 m each
    function quality(q) {
      const r = q === 'low' ? 1200 : q === 'high' ? 3200 : 2000, d = q === 'low' ? 0.5 : q === 'high' ? 1.1 : 0.8;
      cap = q === 'low' ? 7000 : q === 'high' ? 45000 : 18000; // most objects drawn at once
      if (r !== radius || d !== density) { radius = r; density = d; clear(); }
    }
    function clear() { for (const c of cells.values()) drop(c); cells.clear(); }
    function drop(c) { for (const m of c.meshes || []) { root.remove(m); m.dispose(); } c.meshes = null; }
    // the most detailed heights already here for this photo tile; zoom 13 is asked for
    function heights(t) {
      const d = dem(13, t.x >> 1, t.y >> 1);
      if (d.state === 'ok') return d;
      if (d.state === 'new') requestDem(d, 0);
      if (d.state !== 'fail') return null;
      for (let k = 12; k >= 8; k--) { const p = dems.get(k + '/' + (t.x >> (14 - k)) + '/' + (t.y >> (14 - k))); if (p && p.state === 'ok') return p; }
      return status.demOff ? 'fake' : null;
    }
    function build(t, d, o) {
      let px;
      try { rctx.drawImage(t.photoImg, 0, 0, 256, 256); px = rctx.getImageData(0, 0, 256, 256).data; } catch { return []; }
      const bits = o && o.bits, useWood = !!(o && o.wood), noHouses = !!(o && o.buildings);
      const at = (u, v) => bits ? bits[Math.min(255, v * 256 | 0) * 256 + Math.min(255, u * 256 | 0)] : 0; // 1 wood, 2 kept clear
      const rnd = (() => { let a = (t.x * 73856093) ^ (t.y * 19349663); return () => { a = Math.imul(a ^ (a >>> 15), 2246822519) ^ Math.imul(a ^ (a >>> 13), 3266489917); return ((a ^= a >>> 16) >>> 0) / 4294967296; }; })();
      const hAt = (lat, lon) => d === 'fake' ? fakeHeight(lat, lon) : sampleDem(d, lat, lon);
      const rws = Airports.runwaysNear(t.clat, t.clon, t.size + 3000);
      const nearRunway = (lat, lon) => rws.some(rw => { const q = Airports.local(rw, lat, lon); return Math.abs(q.along) < rw.len / 2 + 900 && Math.abs(q.cross) < rw.width / 2 + 220; });
      const B = Geo.basis(t.clat, t.clon), C = t.cE, P = [0, 0, 0];
      const trees = [], houses = [];
      const cold = Math.abs(t.clat) > 52;
      for (let by = 0; by < G; by++) for (let bx = 0; bx < G; bx++) {
        let r = 0, g = 0, b = 0, l2 = 0;
        for (let yy = 0; yy < 4; yy++) for (let xx = 0; xx < 4; xx++) {
          const o = ((by * 4 + yy) * 256 + bx * 4 + xx) * 4, R = px[o], Gg = px[o + 1], Bb = px[o + 2];
          r += R; g += Gg; b += Bb; const l = (R + Gg + Bb) / 3; l2 += l * l;
        }
        r /= 16; g /= 16; b /= 16;
        const lum = (r + g + b) / 3, spread = Math.sqrt(Math.max(0, l2 / 16 - lum * lum)), sat = Math.max(r, g, b) - Math.min(r, g, b);
        const water = b > g + 4 && b > r;
        const green = !water && lum < 86 && g >= r * 0.97 && g >= b * 1.03;
        const forest = useWood || green; // with map forests, each point is checked against the map below
        const town = !forest && !noHouses && !water && sat < 30 && lum > 92 && lum < 210 && spread > 13;
        if (!forest && !town) continue;
        const n = forest ? (useWood ? (lum < 90 ? 2 : 1) : lum < 66 ? 2 : 1) : 1;
        for (let q = 0; q < n; q++) {
          if (rnd() > density * (forest ? 0.9 : 0.55)) continue;
          const u = (bx + rnd()) / G, v = (by + rnd()) / G, m = at(u, v);
          if (m & 2 || (useWood && forest && !(m & 1))) continue;
          const lon = lerp(t.lon0, t.lon1, u), lat = Tiles.lat(t.y + v, t.z);
          const h = hAt(lat, lon);
          if (h <= 0.5 || nearRunway(lat, lon)) continue;
          if (town) { // no houses on cliffs or high mountains (grey rock looks like town from space)
            const e = 25 / Airports.M_PER_DEG, sl = Math.abs(hAt(lat, lon + e / Math.cos(lat * DEG)) - h) + Math.abs(hAt(lat + e, lon) - h);
            if (sl > 6 || h > 2200) continue;
          }
          Geo.ecef(lat, lon, h - (forest ? 1.5 : 0.8), P);
          const dx = P[0] - C[0], dy = P[1] - C[1], dz = P[2] - C[2];
          const item = { x: B.e[0] * dx + B.e[1] * dy + B.e[2] * dz, y: B.u[0] * dx + B.u[1] * dy + B.u[2] * dz, z: B.s[0] * dx + B.s[1] * dy + B.s[2] * dz, r, g, b, k: rnd() };
          if (forest && !green) { item.r = lerp(r, 46, 0.7); item.g = lerp(g, 66, 0.7); item.b = lerp(b, 38, 0.7); } // a mapped forest where the photo is not green
          if (forest) { item.pine = cold || h > 1100 ? rnd() < 0.85 : rnd() < 0.35; trees.push(item); } else houses.push(item);
        }
      }
      for (const list of [trees, houses]) for (let i = list.length - 1; i > 0; i--) { const j = Math.floor(rnd() * (i + 1)); [list[i], list[j]] = [list[j], list[i]]; }
      const meshes = [], m4 = new THREE.Matrix4(), q4 = new THREE.Quaternion(), v = new THREE.Vector3(), sv = new THREE.Vector3(), up = new THREE.Vector3(0, 1, 0), col = new THREE.Color();
      const make = (geo, list, shape) => {
        if (!list.length) return;
        const mesh = new THREE.InstancedMesh(geo, mat, list.length);
        list.forEach((it, i) => {
          shape(it, sv, col);
          q4.setFromAxisAngle(up, it.k * Math.PI * 2);
          m4.compose(v.set(it.x, it.y, it.z), q4, sv); mesh.setMatrixAt(i, m4); mesh.setColorAt(i, col);
        });
        mesh.matrixAutoUpdate = false; geoMatrix(t.clat, t.clon, 0, 0, mesh.matrix);
        mesh.computeBoundingSphere(); mesh.full = list.length; meshes.push(mesh); root.add(mesh);
      };
      const leaf = (it, s, c, tall, wide) => { const h = tall * (0.7 + it.k * 0.6); s.set(h * wide, h, h * wide); c.setRGB(clamp(it.r / 255 * 1.45, 0, 1), clamp(it.g / 255 * 1.45, 0, 1), clamp(it.b / 255 * 1.4, 0, 1), THREE.SRGBColorSpace); };
      make(conifer, trees.filter(i => i.pine), (it, s, c) => leaf(it, s, c, 17, 0.42));
      make(broadleaf, trees.filter(i => !i.pine), (it, s, c) => leaf(it, s, c, 13, 0.85));
      make(box, houses, (it, s, c) => {
        const tall = it.r + it.g + it.b > 480 ? 18 : 8; // brighter, denser grey: bigger buildings
        s.set(9 + it.k * 14, tall * (0.6 + ((it.k * 7.3) % 1) * 0.9), 9 + ((it.k * 3.7) % 1) * 12);
        const gr = 0.55 + ((it.k * 5.1) % 1) * 0.35;
        c.setRGB(lerp(it.r / 255 * 1.3, gr, 0.6), lerp(it.g / 255 * 1.3, gr * 0.97, 0.6), lerp(it.b / 255 * 1.3, gr * 0.92, 0.6), THREE.SRGBColorSpace);
      });
      return meshes;
    }
    function update(lat, lon, agl) {
      const on = settings.scenery !== 'off' && settings.look === 'photo' && agl < 1000 && !Real3D.shown;
      root.visible = on;
      if (!on) return;
      const z = IMG_MAX_Z, fx = Tiles.x(lon, z), fy = Tiles.y(lat, z), size = 2 * Math.PI * R_EARTH * Math.cos(lat * DEG) / (1 << z);
      const reach = Math.ceil(radius / size + 0.5);
      for (let dy = -reach; dy <= reach; dy++) for (let dx = -reach; dx <= reach; dx++) {
        const x = Math.floor(fx) + dx, y = Math.floor(fy) + dy, key = z + '/' + x + '/' + y;
        const gx = Math.max(0, Math.abs(fx - (x + 0.5)) - 0.5) * size, gy = Math.max(0, Math.abs(fy - (y + 0.5)) - 0.5) * size;
        if (Math.hypot(gx, gy) > radius) continue;
        const t = tiles.get(key);
        const c0 = cells.get(key);
        if (c0 && !c0.osm && OSM.has(x, y)) { drop(c0); cells.delete(key); } // the map came late: place again
        if (!t || t.dead || t.img !== 'ok' || !t.photoImg || cells.has(key) || now - budgetAt < 0.12) continue;
        const o = OSM.forScenery(t); if (o === undefined) continue; // still loading the map
        const d = heights(t); if (!d) continue;
        budgetAt = now;
        cells.set(key, { t, osm: !!o, meshes: build(t, d, o) });
      }
      // fewer objects further away and higher up, where they are small on screen; never more than the cap
      const high = clamp(1 - (agl - 200) / 800, 0.1, 1);
      let want = 0;
      for (const [key, c] of cells) {
        const d = Math.hypot(c.t.x + 0.5 - fx, c.t.y + 0.5 - fy) * size;
        if (c.t.dead || d > radius * 1.6 + size) { drop(c); cells.delete(key); continue; }
        c.f = high * (d < 700 ? 1 : clamp(1 - 0.7 * (d - 700) / Math.max(1, radius - 700), 0, 1));
        for (const m of c.meshes) want += m.full * c.f;
      }
      const k = want > cap ? cap / want : 1;
      for (const c of cells.values()) for (const m of c.meshes) { m.count = Math.round(m.full * c.f * k); m.visible = m.count > 0; }
    }
    return { root, update, quality, clear, cells, get drawn() { let n = 0; for (const c of cells.values()) for (const m of c.meshes) n += m.visible ? m.count : 0; return n; } };
  })();

  // ground height on a zoom-14 tile for the map's 3D buildings: the finest heights, flattened at airports like the ground
  function groundFor(x, y) {
    let d = dem(14, x, y);
    if (d.state === 'new') requestDem(d, 0);
    if (d.state !== 'ok') {
      if (d.state !== 'fail' && !status.demOff) return null;
      d = null;
      for (let k = 13; k >= 8 && !d; k--) { const p = dem(k, x >> (14 - k), y >> (14 - k)); if (p.state === 'ok') d = p; else if (p.state === 'new' && !status.demOff) { requestDem(p, 0); return null; } else if (p.state === 'loading') return null; }
    }
    const lat = Tiles.lat(y + 0.5, 14), lon = Tiles.lon(x + 0.5, 14);
    const rws = Airports.runwaysNear(lat, lon, 2 * Math.PI * R_EARTH * Math.cos(lat * DEG) / (1 << 14) + 3000);
    return (la, lo) => {
      const raw = d ? sampleDem(d, la, lo) : fakeHeight(la, lo);
      let h = raw, w = raw <= 0.5;
      if (rws.length) { const f = flatten(rws, la, lo, raw); h = f[0]; if (!f[1]) w = false; }
      return w ? 0 : Math.max(h, 0.5);
    };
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
    const agl = g.h - heightAt(g.lat, g.lon, groundTmp).h;
    Scenery.update(g.lat, g.lon, agl);
    OSM.update(g.lat, g.lon, agl, camE, time);
  }
  const groundTmp = { h: 0, water: false, z: 0 };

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
    // finer tiles nearer the plane and further out on better settings
    maxZ = q === 'low' ? 15 : 16;
    splitK = q === 'low' ? 1.3 : q === 'high' ? 2.4 : 1.8;
    anisotropy = q === 'low' ? 2 : q === 'high' ? 8 : 4;
    keepTiles = q === 'low' ? 360 : q === 'high' ? 600 : 480;
    detail.value = q === 'low' ? 0 : 1; // the grain costs drawing time: not on low
    Scenery.quality(q); OSM.quality(q);
  }
  function relook() { for (const t of tiles.values()) { applyLook(t); } }
  function reset() {
    for (const t of tiles.values()) { t.dead = true; if (t.mesh) { group.remove(t.mesh); t.mesh.geometry.dispose(); } freeTile(t); }
    tiles.clear(); jobs.clear(); Scenery.clear(); OSM.reset();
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
  // what the map layer (03b-osm.js) needs from here
  const osm = { setTex, groundFor, anisotropy: () => anisotropy, IMG_MAX_Z };
  return { group, scenery: Scenery.root, osm, update, heightAt, heightSoon, readyAround, setQuality, relook, reset, refreshNear, status, tiles, loading: false, get frame() { return frame; } };
})();
