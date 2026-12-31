// ===== OpenStreetMap on the ground: roads, real 3D buildings, forests and place names =====
// From OpenFreeMap's free vector tiles (OpenMapTiles layout, no key). Zoom-14 tiles line up with the photo tiles:
// their roads, water edges and airport surfaces are drawn sharp onto the photo, their buildings are raised in 3D
// to their mapped heights, and their woods get trees. Place names float above the ground, like a globe app.
const MVT = (() => {
  // A small reader for Mapbox Vector Tiles (protobuf): layers of features with tags and geometry.
  function reader(buf) {
    let p = 0;
    const varint = () => { let r = 0, s = 0, b; do { b = buf[p++]; if (s < 28) r |= (b & 0x7f) << s; else r += (b & 0x7f) * 2 ** s; s += 7; } while (b & 0x80); return r >>> 0 === r ? r : r; };
    return {
      get pos() { return p; }, set pos(v) { p = v; }, varint,
      fields(end, fn) { // calls fn(field, type) for each field until end; fn reads the value or returns false to skip it
        while (p < end) {
          const key = varint(), f = key >>> 3, t = key & 7;
          if (fn(f, t) === false) {
            if (t === 0) varint(); else if (t === 1) p += 8; else if (t === 2) { const l = varint(); p += l; } else if (t === 5) p += 4; else throw new Error('protobuf type ' + t);
          }
        }
      },
      bytes() { const l = varint(), s = p; p += l; return [s, p]; },
      string() { const [s, e] = this.bytes(); return new TextDecoder().decode(buf.subarray(s, e)); },
      float() { const v = new DataView(buf.buffer, buf.byteOffset + p, 4).getFloat32(0, true); p += 4; return v; },
      double() { const v = new DataView(buf.buffer, buf.byteOffset + p, 8).getFloat64(0, true); p += 8; return v; },
    };
  }
  const zz = n => (n >>> 1) ^ -(n & 1);
  // geometry as rings or lines of [x, y] in tile units (0..extent)
  function geometry(r, end) {
    const out = []; let x = 0, y = 0, cur = null;
    while (r.pos < end) {
      const c = r.varint(), id = c & 7, n = c >>> 3;
      if (id === 7) { if (cur && cur.length) cur.closed = true; continue; }
      for (let i = 0; i < n; i++) {
        x += zz(r.varint()); y += zz(r.varint());
        if (id === 1) { cur = [[x, y]]; out.push(cur); } else cur.push([x, y]);
      }
    }
    return out;
  }
  // { layerName: { extent, features: [{ type, tags, geom }] } }; only the layers asked for
  function decode(buf, want) {
    const r = reader(buf), layers = {};
    r.fields(buf.length, (f, t) => {
      if (f !== 3 || t !== 2) return false;
      const [s, e] = r.bytes(), save = e; r.pos = s;
      let name = '', extent = 4096; const keys = [], vals = [], feats = [];
      r.fields(e, (lf, lt) => {
        if (lf === 1) { name = r.string(); if (want && !want.includes(name)) r.pos = e; return; } // a layer not asked for: skip it
        if (lf === 5) { extent = r.varint(); return; }
        if (lf === 3) { keys.push(r.string()); return; }
        if (lf === 4) {
          const [vs, ve] = r.bytes(); r.pos = vs; let v = null;
          r.fields(ve, vf => { if (vf === 1) v = r.string(); else if (vf === 2) v = r.float(); else if (vf === 3) v = r.double(); else if (vf === 4 || vf === 5) v = r.varint(); else if (vf === 6) v = zz(r.varint()); else if (vf === 7) v = !!r.varint(); else return false; });
          vals.push(v); r.pos = ve; return;
        }
        if (lf === 2) { const [fs, fe] = r.bytes(); feats.push([fs, fe]); return; }
        return false;
      });
      if (want && !want.includes(name)) { r.pos = save; return; }
      const features = [];
      for (const [fs, fe] of feats) {
        r.pos = fs; let type = 0, tagIdx = null, g = null;
        r.fields(fe, ff => {
          if (ff === 3) { type = r.varint(); return; }
          if (ff === 2) { const [ts, te] = r.bytes(); r.pos = ts; tagIdx = []; while (r.pos < te) tagIdx.push(r.varint()); return; }
          if (ff === 4) { const [gs, ge] = r.bytes(); g = [gs, ge]; r.pos = ge; return; }
          return false;
        });
        const tags = {};
        if (tagIdx) for (let i = 0; i + 1 < tagIdx.length; i += 2) tags[keys[tagIdx[i]]] = vals[tagIdx[i + 1]];
        if (g) { r.pos = g[0]; features.push({ type, tags, geom: geometry(r, g[1]) }); }
      }
      layers[name] = { extent, features };
      r.pos = save;
    });
    return layers;
  }
  return { decode };
})();

// ---- the map on the ground ----
const OSM = (() => {
  const HOST = 'https://tiles.openfreemap.org/', INFO = HOST + 'planet';
  const NET = { mode: 'cors', credentials: 'omit', referrerPolicy: 'no-referrer' };
  const LAYERS = ['transportation', 'building', 'landcover', 'boundary', 'place', 'aeroway', 'water'];
  const src = { state: params.has('offline') ? 'off' : 'new', url: '', retry: 0, ok: 0, fail: 0 };
  const cache = new Map(), places = new Map(), dressQ = new Map();
  let now = 0, frameNo = 0, running = 0, minDress = 12, qual = 'medium', lastEvict = 0, lastPrune = 0;
  const roadsOn = () => settings.mapGround !== 'off' && src.state !== 'off';
  const T = () => Terrain.osm;

  // the tile list is versioned: ask the server for today's address (always on the same server)
  async function info() {
    src.state = 'loading';
    try {
      const r = await fetch(INFO, NET);
      if (!r.ok) throw new Error('HTTP ' + r.status);
      const u = (await r.json())?.tiles?.[0];
      if (typeof u !== 'string' || !u.startsWith(HOST) || !u.includes('{z}/{x}/{y}')) throw new Error('no tile address');
      src.url = u; src.state = 'ok';
    } catch { src.state = 'off'; src.retry = now + 90; }
  }

  // ---- vector tiles: asked for every frame they are needed, nearest first, four at a time ----
  function ask(z, x, y, prio) {
    const key = z + '/' + x + '/' + y;
    let e = cache.get(key);
    if (!e) { e = { z, x, y, key, state: 'new', prio, frame: frameNo, used: now }; cache.set(key, e); }
    if (e.frame !== frameNo) { e.frame = frameNo; e.prio = prio; } else if (prio < e.prio) e.prio = prio;
    e.used = now;
    return e;
  }
  function pump() {
    if (src.state !== 'ok') return;
    while (running < 4) {
      let best = null;
      for (const e of cache.values()) {
        if (e.state === 'fail' && now - e.failAt > 30) e.state = 'new';
        if (e.state === 'new' && frameNo - e.frame < 5 && (!best || e.prio < best.prio)) best = e;
      }
      if (!best) return;
      load(best);
    }
  }
  async function load(e) {
    e.state = 'loading'; running++;
    try {
      const r = await fetch(src.url.replace('{z}', e.z).replace('{x}', e.x).replace('{y}', e.y), NET);
      if (r.status === 204 || r.status === 404) e.state = 'empty';
      else if (!r.ok) throw new Error('HTTP ' + r.status);
      else { e.buf = new Uint8Array(await r.arrayBuffer()); e.state = e.buf.length ? 'raw' : 'empty'; }
      src.ok++; src.fail = 0;
    } catch {
      e.state = 'fail'; e.failAt = now;
      if (++src.fail > 8 && !src.ok) { src.state = 'off'; src.retry = now + 120; }
    } finally { running--; }
  }

  // ---- turning a tile into lists ready to draw (coordinates 0..1 across the tile) ----
  const ROAD_OF = { motorway: 'motorway', trunk: 'trunk', primary: 'primary', secondary: 'secondary', tertiary: 'tertiary', minor: 'minor', raceway: 'minor', busway: 'minor', service: 'service', track: 'track', path: 'path', rail: 'rail', transit: 'rail' };
  const flat = (ring, k) => { const a = new Float32Array(ring.length * 2); for (let i = 0; i < ring.length; i++) { a[i * 2] = ring[i][0] * k; a[i * 2 + 1] = ring[i][1] * k; } return a; };
  const area = a => { let s = 0; for (let i = 0, n = a.length; i < n; i += 2) { const j = (i + 2) % n; s += a[i] * a[j + 1] - a[j] * a[i + 1]; } return s / 2; };
  // polygons: an outer ring (positive area, y down) and then its holes
  function polys(geom, k) {
    const out = [];
    for (const r of geom) {
      if (r.length < 3) continue;
      const a = flat(r, k);
      if (area(a) > 0 || !out.length) out.push([a]); else out[out.length - 1].push(a);
    }
    return out;
  }
  function decodeOne() {
    let e = null;
    for (const c of cache.values()) if (c.state === 'raw' && (!e || c.prio < e.prio)) e = c;
    if (!e) return;
    const buf = e.buf; e.buf = null;
    try { prepare(e, MVT.decode(buf, e.z < 10 ? ['place'] : LAYERS)); e.state = 'ok'; } catch { e.state = 'empty'; }
  }
  function prepare(e, L) {
    const each = (name, fn) => { const l = L[name]; if (l) for (const f of l.features) fn(f, 1 / (l.extent || 4096)); };
    each('place', (f, k) => { if (f.type === 1) addPlace(e, f, k); });
    Object.assign(e, { roads: {}, borders: [], aprons: [], taxi: [], runways: [], runwayLines: [], wood: [], water: [], buildings: [] });
    if (e.z < 10) return;
    each('transportation', (f, k) => {
      const cls = ROAD_OF[f.tags.class];
      if (f.type !== 2 || !cls || f.tags.brunnel === 'tunnel') return;
      if (cls === 'rail' && !/^(rail|light_rail|narrow_gauge|preserved)$/.test(f.tags.subclass || 'rail')) return;
      for (const l of f.geom) if (l.length > 1) (e.roads[cls] ??= []).push(flat(l, k));
    });
    each('aeroway', (f, k) => {
      const c = f.tags.class;
      if (f.type === 3 && (c === 'apron' || c === 'taxiway')) e.aprons.push(...polys(f.geom, k));
      else if (f.type === 2 && c === 'taxiway') for (const l of f.geom) e.taxi.push(flat(l, k));
      else if (c === 'runway') { if (f.type === 3) e.runways.push(...polys(f.geom, k)); else if (f.type === 2) for (const l of f.geom) e.runwayLines.push(flat(l, k)); }
    });
    each('boundary', (f, k) => {
      const lv = +f.tags.admin_level;
      if (f.type !== 2 || !(lv <= 4) || f.tags.maritime == 1) return;
      for (const l of f.geom) if (l.length > 1) e.borders.push({ lv, dis: f.tags.disputed == 1, a: flat(l, k) });
    });
    each('landcover', (f, k) => { if (f.type === 3 && f.tags.class === 'wood') e.wood.push(...polys(f.geom, k)); });
    each('water', (f, k) => { if (f.type === 3) e.water.push(...polys(f.geom, k)); });
    if (e.z === 14) each('building', (f, k) => {
      if (f.type !== 3 || f.tags.hide_3d) return;
      const h = +f.tags.render_height || 6, mh = +f.tags.render_min_height || 0;
      for (const p of polys(f.geom, k)) e.buildings.push({ rings: p, h, mh, col: f.tags.colour });
    });
  }

  // ---- roads, borders and airport surfaces drawn sharp onto the photo ----
  const ROADS = [ // bottom to top: class, width in metres, thinnest in pixels, colour, edge colour
    ['path', 1.6, 0.5, 'rgba(240,228,200,.5)'],
    ['track', 3, 0.5, 'rgba(226,206,160,.6)'],
    ['service', 4.5, 0.6, 'rgba(255,255,255,.7)'],
    ['rail', 3, 0.8, 'rgba(105,105,115,.9)'],
    ['minor', 7, 0.8, 'rgba(255,255,255,.85)'],
    ['tertiary', 10, 1, '#ffffff', 'rgba(70,70,70,.5)'],
    ['secondary', 12, 1.1, '#fffbe2', 'rgba(70,70,70,.55)'],
    ['primary', 15, 1.3, '#ffe98a', 'rgba(110,90,30,.6)'],
    ['trunk', 19, 1.5, '#ffcc5c', 'rgba(120,80,20,.6)'],
    ['motorway', 24, 1.7, '#ffa53a', 'rgba(130,65,10,.65)'],
  ];
  function trace(g, list, S, close) {
    g.beginPath();
    for (const a of list) {
      g.moveTo(a[0] * S, a[1] * S);
      for (let i = 2; i < a.length; i += 2) g.lineTo(a[i] * S, a[i + 1] * S);
      if (close) g.closePath();
    }
  }
  const rings = list => { const out = []; for (const p of list) out.push(...p); return out; };
  function paint(t, e) {
    const S = t.z >= 13 && qual !== 'low' ? 512 : 256, mpp = t.size / S, px = (m, min) => Math.max(min, m / mpp);
    const c = document.createElement('canvas'); c.width = c.height = S;
    const g = c.getContext('2d');
    g.drawImage(t.photoImg, 0, 0, S, S);
    g.lineCap = g.lineJoin = 'round';
    if (e.aprons.length) { trace(g, rings(e.aprons), S, true); g.fillStyle = 'rgba(72,74,78,.5)'; g.fill(); }
    if (e.taxi.length) {
      trace(g, e.taxi, S); g.strokeStyle = 'rgba(62,64,68,.85)'; g.lineWidth = px(20, 1); g.stroke();
      if (mpp < 5) { g.strokeStyle = 'rgba(255,204,40,.9)'; g.lineWidth = Math.max(0.6, 0.6 / mpp); g.stroke(); }
    }
    for (const [cls, w, min, , edge] of ROADS) {
      const l = e.roads[cls], lw = px(w, min);
      if (!l || !edge || lw < 2.5) continue;
      trace(g, l, S); g.strokeStyle = edge; g.lineWidth = lw + 1.6; g.stroke();
    }
    for (const [cls, w, min, fill] of ROADS) {
      const l = e.roads[cls]; if (!l) continue;
      trace(g, l, S); g.strokeStyle = fill; g.lineWidth = px(w, min); g.stroke();
    }
    for (const b of e.borders.sort((p, q) => q.lv - p.lv)) { // countries in yellow on top, states and provinces in lilac
      trace(g, [b.a], S); g.setLineDash(b.dis ? [S / 40, S / 64] : []);
      g.strokeStyle = 'rgba(0,0,0,.35)'; g.lineWidth = (b.lv <= 2 ? 3.2 : 2.2) * S / 512 + 1.5; g.stroke();
      g.strokeStyle = b.lv <= 2 ? 'rgba(255,214,40,.95)' : 'rgba(226,172,255,.8)'; g.lineWidth = (b.lv <= 2 ? 3.2 : 2.2) * S / 512; g.stroke();
    }
    g.setLineDash([]);
    const tex = new THREE.CanvasTexture(c);
    tex.colorSpace = THREE.SRGBColorSpace; tex.anisotropy = T().anisotropy(); tex.wrapS = tex.wrapT = THREE.ClampToEdgeWrapping;
    tex.onUpdate = () => { tex.onUpdate = null; c.width = c.height = 1; }; // on the graphics card now: free the drawing
    T().setTex(t, tex);
    t.dressed = true;
  }
  // called for each photo tile drawn this frame
  function dress(t, d) {
    if (!roadsOn() || t.dressed || t.z < minDress || t.z > 14) return;
    const q = dressQ.get(t.key);
    if (!q) dressQ.set(t.key, { t, d, f: frameNo });
    else if (q.f !== frameNo) { q.f = frameNo; q.d = d; } else if (d < q.d) q.d = d;
  }
  function dressNext() {
    let best = null;
    for (const [k, q] of dressQ) {
      if (q.t.dead || q.t.dressed || frameNo - q.f > 1 || !roadsOn()) { dressQ.delete(k); continue; }
      const e = ask(q.t.z, q.t.x, q.t.y, q.d);
      if (e.state === 'empty') { q.t.dressed = true; dressQ.delete(k); continue; }
      if (e.state === 'ok' && (!best || q.d < best.q.d)) best = { q, e };
    }
    if (best) { dressQ.delete(best.q.t.key); paint(best.q.t, best.e); }
  }
  // the setting was changed: put the plain photos back (they are drawn again when it is on)
  function restyle() {
    if (roadsOn()) return;
    for (const t of Terrain.tiles.values()) if (t.dressed) { t.dressed = false; if (t.photoTex) T().setTex(t, t.photoTex); }
    dressQ.clear();
  }

  // ---- where trees may grow on a zoom-14 tile: 1 = mapped forest, 2 = kept clear (buildings, roads, water) ----
  const mc = document.createElement('canvas'); mc.width = mc.height = 256;
  const mg = mc.getContext('2d', { willReadFrequently: true });
  function maskOf(e, size) {
    if (e.mask) return e.mask;
    const S = 256, mpp = size / S;
    mg.globalCompositeOperation = 'source-over'; mg.fillStyle = '#000'; mg.fillRect(0, 0, S, S);
    if (e.wood.length) { trace(mg, rings(e.wood), S, true); mg.fillStyle = '#f00'; mg.fill(); }
    mg.globalCompositeOperation = 'lighter'; mg.fillStyle = mg.strokeStyle = '#0f0'; mg.lineCap = mg.lineJoin = 'round';
    const areas = [...rings(e.water), ...rings(e.aprons), ...rings(e.runways)];
    for (const b of e.buildings) areas.push(...b.rings);
    if (areas.length) { trace(mg, areas, S, true); mg.fill(); }
    for (const [cls, w] of ROADS) { const l = e.roads[cls]; if (l) { trace(mg, l, S); mg.lineWidth = Math.max(1, (w + 4) / mpp); mg.stroke(); } }
    if (e.taxi.length) { trace(mg, e.taxi, S); mg.lineWidth = Math.max(1, 30 / mpp); mg.stroke(); }
    if (e.runwayLines.length) { trace(mg, e.runwayLines, S); mg.lineWidth = Math.max(1, 70 / mpp); mg.stroke(); }
    const d = mg.getImageData(0, 0, S, S).data, bits = new Uint8Array(S * S);
    let wood = 0;
    for (let i = 0; i < S * S; i++) { const w = d[i * 4] > 127; bits[i] = (w ? 1 : 0) | (d[i * 4 + 1] > 100 ? 2 : 0); if (w) wood++; }
    return e.mask = { bits, wood: wood > 20, buildings: e.buildings.length > 0 };
  }
  // for the trees on a photo tile: the mask, null when there is no map, undefined while it is still coming
  function forScenery(t) {
    if (src.state === 'off' || t.z !== 14) return null;
    const e = ask(14, t.x, t.y, 0);
    if (e.state === 'ok') return maskOf(e, t.size);
    if (e.state === 'empty' || e.state === 'fail') return null;
    e.wait ??= now;
    return now - e.wait > 8 ? null : undefined;
  }
  const has = (x, y) => src.state !== 'off' && cache.get('14/' + x + '/' + y)?.state === 'ok';

  // ---- real 3D buildings: the map's outlines raised to their mapped heights ----
  const root = new THREE.Group(); root.name = 'map buildings';
  // walls get windows (a grid of floors and bays drawn by the graphics card, lit at night); roofs stay plain
  const lightsOn = GroundFx.lights;
  const bMat = new THREE.MeshLambertMaterial({ vertexColors: true, flatShading: true });
  bMat.onBeforeCompile = sh => {
    sh.uniforms.lightsOn = lightsOn; sh.uniforms.snowK = GroundFx.snow;
    sh.vertexShader = sh.vertexShader
      .replace('#include <common>', '#include <common>\nattribute vec4 fac;\nvarying vec4 vFac;')
      .replace('#include <begin_vertex>', '#include <begin_vertex>\n  vFac = fac;');
    sh.fragmentShader = sh.fragmentShader
      .replace('#include <common>', `#include <common>
uniform float lightsOn, snowK;
varying vec4 vFac;
float wHash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
// windows from a to b in each cell, averaged over the pixel's footprint w: sharp near, stripes further, a tint far away
float wInt(float x, float a, float b) { float fl = floor(x); return fl * (b - a) + clamp(x - fl, a, b) - a; }
float wPulse(float x, float w, float a, float b) { return (wInt(x + 0.5 * w, a, b) - wInt(x - 0.5 * w, a, b)) / w; }`)
      .replace('#include <color_fragment>', `#include <color_fragment>
  float winLit = 0.0; vec3 winLight = vec3(1.0, 0.74, 0.42);
  if (vFac.z > 0.5) {
    float st = vFac.z; // 1 house, 2 flats, 3 offices and towers, 4 sheds and factories
    vec2 cell = st < 1.5 ? vec2(3.6, 2.9) : st < 2.5 ? vec2(3.2, 3.0) : st < 3.5 ? vec2(3.0, 3.7) : vec2(7.5, 5.5);
    vec4 box = st < 1.5 ? vec4(0.28, 0.32, 0.72, 0.78) : st < 2.5 ? vec4(0.2, 0.26, 0.8, 0.82) : st < 3.5 ? vec4(0.06, 0.14, 0.94, 0.9) : vec4(0.12, 0.64, 0.88, 0.84);
    vec2 c = vFac.xy / cell, f = fract(c), id = floor(c), w = fwidth(c) + 1e-4;
    float m = wPulse(c.x, w.x, box.x, box.z) * wPulse(c.y, w.y, box.y, box.w) * step(0.0, c.y);
    float near = 1.0 - smoothstep(0.25, 0.6, max(w.x, w.y)); // single windows told apart
    float r = wHash(id + vFac.w);
    bool tower = st > 2.5 && st < 3.5;
    vec3 g0 = tower ? vec3(0.09, 0.13, 0.18) : vec3(0.05, 0.065, 0.085), g1 = tower ? vec3(0.26, 0.34, 0.43) : vec3(0.2, 0.25, 0.31);
    vec3 glass = mix(g0, g1, r * (tower ? 0.35 : 0.6) * near + 0.15);
    diffuseColor.rgb = mix(diffuseColor.rgb, glass, m * 0.92);
    float on = step(0.7, wHash(id * 1.37 + vFac.w + 3.1)), warm = wHash(id + vFac.w * 1.7);
    winLight = mix(vec3(0.72, 0.78, 1.0), vec3(1.0, 0.72, 0.4), step(0.3, warm)) * (0.55 + 0.45 * warm);
    winLit = m * mix(0.12, on, smoothstep(0.1, 0.9, near)) * lightsOn * 0.6;
    // brick, plaster or panels between the windows, and streaks of dirt under them
    vec2 br = st < 2.5 ? vFac.xy / vec2(0.5, 0.25) : vFac.xy / vec2(1.5, 1.2); br.x += st < 2.5 ? mod(floor(br.y), 2.0) * 0.5 : 0.0;
    vec2 bw = fwidth(br); float sharp = 1.0 - smoothstep(0.25, 0.8, max(bw.x, bw.y)), line = max(smoothstep(0.9, 0.97, fract(br.x)), smoothstep(0.84, 0.94, fract(br.y)));
    float grain = wHash(floor(br) + vFac.w);
    diffuseColor.rgb *= 1.0 - (1.0 - m) * sharp * (st < 2.5 ? 0.22 * grain + 0.2 * line : 0.08 * grain + 0.28 * line);
    diffuseColor.rgb *= 1.0 - 0.16 * near * (1.0 - m) * wHash(vec2(floor(vFac.x * 2.5), id.y)) * smoothstep(0.1, 0.9, 1.0 - f.y);
    diffuseColor.rgb *= 0.78 + 0.22 * smoothstep(0.0, 5.0, vFac.y); // darker by the street
  } else diffuseColor.rgb = mix(diffuseColor.rgb, vec3(0.8, 0.85, 0.92), snowK * 0.92);`)
      .replace('#include <emissivemap_fragment>', '#include <emissivemap_fragment>\n  totalEmissiveRadiance += winLight * winLit;');
  };
  bMat.customProgramCacheKey = () => 'map-buildings-2';
  const bCells = new Map();
  let bJob = null, bRadius = 2800, bBudget = 450e3;
  const C3 = list => list.map(h => new THREE.Color(h));
  const PAL = { // wall colours for each kind of building
    1: C3([0xf2ede2, 0xe9e1cf, 0xf1e6c8, 0xe6e8e3, 0xdcd3c3, 0xefe2d2, 0xd8cfc0, 0xe8d8bd]),
    2: C3([0xe4ddd0, 0xd6cfc4, 0xcdbfae, 0xb9a48e, 0x9e6f58, 0xd9d4cc, 0xc4c0b8, 0xa8826a]),
    3: C3([0xc9ccd0, 0xb8bec6, 0xd5d6d6, 0xa9b2bc, 0xe0dfda, 0x9aa4ae]),
    4: C3([0xd9dadb, 0xc9cbcc, 0xb4b9bd, 0xe3e1dc, 0x9ea6ad, 0xc7c2b5]),
  };
  const TILES = C3([0x8e4b36, 0x9c5a3c, 0x7a3f2e]), SLATES = C3([0x4a4d52, 0x5b5653, 0x6b4a3a]);
  const tagColour = (v, out) => {
    if (typeof v !== 'string') return null;
    if (/^#([0-9a-f]{3}|[0-9a-f]{6})$/i.test(v)) return out.setStyle(v);
    const h = THREE.Color.NAMES[v.toLowerCase()];
    return h === undefined ? null : out.setHex(h);
  };
  // a ring cut to the tile's square (Sutherland-Hodgman), as a flat list of x, y
  function clip(a) {
    let p = Array.from(a), inside = true;
    for (let i = 0; i < p.length; i++) if (p[i] < 0 || p[i] > 1) { inside = false; break; }
    if (!inside) for (const [axis, lim, below] of [[0, 0, false], [0, 1, true], [1, 0, false], [1, 1, true]]) {
      const out = [], n = p.length;
      for (let i = 0; i < n; i += 2) {
        const j = (i + n - 2) % n, cx = p[i], cy = p[i + 1], qx = p[j], qy = p[j + 1];
        const cv = axis ? cy : cx, qv = axis ? qy : qx, cin = below ? cv <= lim : cv >= lim, qin = below ? qv <= lim : qv >= lim;
        if (cin !== qin) { const k = (lim - qv) / (cv - qv); out.push(axis ? qx + (cx - qx) * k : lim, axis ? lim : qy + (cy - qy) * k); }
        if (cin) out.push(cx, cy);
      }
      p = out;
      if (!p.length) return null;
    }
    const q = [];
    for (let i = 0; i < p.length; i += 2) { const n = q.length; if (n && q[n - 2] === p[i] && q[n - 1] === p[i + 1]) continue; q.push(p[i], p[i + 1]); }
    while (q.length >= 4 && q[0] === q[q.length - 2] && q[1] === q[q.length - 1]) q.length -= 2;
    return q.length >= 6 ? q : null;
  }
  // the photo under the buildings, for the colour of their roofs
  function photoPixels(x, y) {
    const t = Terrain.tiles.get('14/' + x + '/' + y);
    if (!t || !t.photoImg) return null;
    try { mg.globalCompositeOperation = 'copy'; mg.drawImage(t.photoImg, 0, 0, 256, 256); mg.globalCompositeOperation = 'source-over'; return mg.getImageData(0, 0, 256, 256).data; } catch { return null; }
  }
  // the smallest rectangle around a ring (for house roofs): corners, long and short sides
  function rectOf(L, m) {
    let best = null;
    for (let i = 0; i < m; i++) {
      const j = (i + 1) % m, ex = L[j * 3] - L[i * 3], ez = L[j * 3 + 2] - L[i * 3 + 2], el = Math.hypot(ex, ez);
      if (el < 0.5) continue;
      const ax = ex / el, az = ez / el;
      let a0 = Infinity, a1 = -Infinity, b0 = Infinity, b1 = -Infinity;
      for (let k = 0; k < m; k++) { const x = L[k * 3], z = L[k * 3 + 2], pa = x * ax + z * az, pb = -x * az + z * ax; a0 = Math.min(a0, pa); a1 = Math.max(a1, pa); b0 = Math.min(b0, pb); b1 = Math.max(b1, pb); }
      const ar = (a1 - a0) * (b1 - b0);
      if (!best || ar < best.ar) best = { ar, ax, az, a0, a1, b0, b1 };
    }
    if (!best) return null;
    let { ax, az, a0, a1, b0, b1 } = best;
    if (b1 - b0 > a1 - a0) { [ax, az] = [-az, ax]; [a0, a1, b0, b1] = [b0, b1, -a1, -a0]; } // long side first
    const P = (pa, pb) => [pa * ax - pb * az, pa * az + pb * ax];
    return { ar: best.ar, len: a1 - a0, wid: b1 - b0, ca: (a0 + a1) / 2, cb: (b0 + b1) / 2, P, corners: [P(a0, b0), P(a1, b0), P(a1, b1), P(a0, b1)] };
  }
  // built a slice at a time so a big city does not stall the flight
  function* makeBuildings(e, hAt, photo) {
    const z = 14, lon0 = Tiles.lon(e.x, z), lon1 = Tiles.lon(e.x + 1, z), clat = Tiles.lat(e.y + 0.5, z), clon = (lon0 + lon1) / 2;
    const B = Geo.basis(clat, clon), C = Geo.ecef(clat, clon, 0), P = [0, 0, 0];
    const pos = [], col = [], fac = [], idx = [], wall = new THREE.Color(), roof = new THREE.Color(), tmp = new THREE.Color();
    let nv = 0, t0 = performance.now();
    const vert = (x, y, zz, c, k, u, v, st, sd) => { pos.push(x, y, zz); col.push(c.r * k, c.g * k, c.b * k); fac.push(u, v, st, sd); return nv++; };
    // a triangle facing away from a point inside the building
    const face = (p, q, r, c, cx, cy, cz) => {
      const ux = q[0] - p[0], uy = q[1] - p[1], uz = q[2] - p[2], vx = r[0] - p[0], vy = r[1] - p[1], vz = r[2] - p[2];
      const nx = uy * vz - uz * vy, ny = uz * vx - ux * vz, nz = ux * vy - uy * vx;
      const out = nx * ((p[0] + q[0] + r[0]) / 3 - cx) + ny * ((p[1] + q[1] + r[1]) / 3 - cy) + nz * ((p[2] + q[2] + r[2]) / 3 - cz) >= 0;
      const a = vert(p[0], p[1], p[2], c, 1, 0, 0, 0, 0), b = vert(q[0], q[1], q[2], c, 1, 0, 0, 0, 0), d = vert(r[0], r[1], r[2], c, 1, 0, 0, 0, 0);
      if (out) idx.push(a, b, d); else idx.push(a, d, b);
    };
    // walls along a ring, windows counted from the ground; none along a cut at the tile edge
    const walls = (L, r, m, outer, bottom, top, g0, st, sd) => {
      let A = 0;
      for (let i = 0; i < m; i++) { const j = (i + 1) % m; A += L[i * 3] * L[j * 3 + 2] - L[j * 3] * L[i * 3 + 2]; }
      const out = (A > 0) === outer, base = nv;
      let u = 0;
      for (let i = 0; i <= m; i++) {
        const k = i % m, x = L[k * 3], y = L[k * 3 + 1], zz = L[k * 3 + 2];
        if (i) u += Math.hypot(x - L[(i - 1) * 3], zz - L[(i - 1) * 3 + 2]);
        vert(x, y + bottom, zz, wall, 0.62, u, bottom - g0, st, sd); vert(x, y + top, zz, wall, 1, u, top - g0, st, sd);
      }
      for (let i = 0; i < m; i++) {
        const j = (i + 1) % m;
        if (r) { const ua = r[i * 2], va = r[i * 2 + 1], ub = r[j * 2], vb = r[j * 2 + 1]; if ((ua === ub && (ua <= 0 || ua >= 1)) || (va === vb && (va <= 0 || va >= 1))) continue; }
        const a0 = base + i * 2, a1 = a0 + 1, b0 = a0 + 2, b1 = a0 + 3;
        if (out) idx.push(a0, b1, b0, a0, a1, b1); else idx.push(a0, b0, b1, a0, b1, a1);
      }
    };
    for (let bi = 0; bi < e.buildings.length; bi++) {
      if (performance.now() - t0 > 5) { yield; t0 = performance.now(); }
      const b = e.buildings[bi], outer = clip(b.rings[0]);
      if (!outer) continue;
      const whole = outer.length === b.rings[0].length && b.rings.length === 1;
      const rs = [outer];
      for (let i = 1; i < b.rings.length; i++) { const h = clip(b.rings[i]); if (h) rs.push(h); }
      let gmin = Infinity, gmax = -Infinity, cu = 0, cv = 0;
      const loc = rs.map((r, ri) => {
        const m = r.length / 2, L = new Float64Array(m * 3);
        for (let i = 0; i < m; i++) {
          const u = r[i * 2], v = r[i * 2 + 1], lon = lon0 + (lon1 - lon0) * u, lat = Tiles.lat(e.y + v, z);
          Geo.ecef(lat, lon, 0, P);
          const dx = P[0] - C[0], dy = P[1] - C[1], dz = P[2] - C[2];
          L[i * 3] = B.e[0] * dx + B.e[1] * dy + B.e[2] * dz; L[i * 3 + 1] = B.u[0] * dx + B.u[1] * dy + B.u[2] * dz; L[i * 3 + 2] = B.s[0] * dx + B.s[1] * dy + B.s[2] * dz;
          if (!ri) { const gh = hAt(lat, lon); gmin = Math.min(gmin, gh); gmax = Math.max(gmax, gh); cu += u; cv += v; }
        }
        return L;
      });
      const L0 = loc[0], m0 = outer.length / 2;
      let area = 0;
      for (let i = 0; i < m0; i++) { const j = (i + 1) % m0; area += L0[i * 3] * L0[j * 3 + 2] - L0[j * 3] * L0[i * 3 + 2]; }
      area = Math.abs(area / 2);
      const h = Math.max(2.5, b.h), lifted = b.mh > 0;
      // what kind of building: 1 house, 2 flats, 3 offices and towers, 4 sheds and factories
      const kind = h > 40 || (h > 24 && area > 1200) ? 3 : area > 2500 && h <= 16 ? 4 : area < 260 && h <= 13 ? 1 : 2;
      const sd = hash2(e.x * 977 + bi, e.y * 131 - bi), pal = PAL[kind], seed = sd * 97;
      wall.copy(pal[(sd * pal.length) | 0]);
      if (tagColour(b.col, tmp)) wall.lerp(tmp, 0.5);
      const pu = clamp((cu / m0 * 256) | 0, 0, 254), pv = clamp((cv / m0 * 256) | 0, 0, 254);
      let pr = 0, pg = 0, pb = 0;
      if (photo) for (const o of [0, 1, 256, 257]) { const k = ((pv * 256 + pu) + o) * 4; pr += photo[k] / 1020; pg += photo[k + 1] / 1020; pb += photo[k + 2] / 1020; }
      // a house: a pitched roof over its rectangle, hipped or gabled, in tiles or slates
      const rect = kind === 1 && !lifted && whole && m0 <= 8 ? rectOf(L0, m0) : null;
      if (rect && area / rect.ar > 0.8 && rect.wid > 3) {
        const roofH = clamp(rect.wid * 0.42, 1.6, 4.5), wallH = Math.max(2.8, h - roofH * 0.6);
        const bottom = gmin - 3, top = Math.max(gmin + wallH, gmax + 1.2), ridge = top + roofH;
        const y0 = L0[1], cs = rect.corners, Lr = new Float64Array(12);
        cs.forEach((c, i) => { Lr[i * 3] = c[0]; Lr[i * 3 + 1] = y0; Lr[i * 3 + 2] = c[1]; });
        walls(Lr, null, 4, true, bottom, top, gmin, 1, seed);
        const set = (photo ? pr > pg * 1.08 : sd > 0.5) ? TILES : SLATES;
        roof.copy(set[(((sd * 7.3) % 1) * set.length) | 0]);
        if (photo) roof.lerp(tmp.setRGB(Math.min(1, pr * 1.1), Math.min(1, pg * 1.1), Math.min(1, pb * 1.1), THREE.SRGBColorSpace), 0.3);
        const hip = ((sd * 13.1) % 1) < 0.5, inset = hip ? rect.wid / 2 : 0;
        const ra = rect.P(rect.ca - rect.len / 2 + inset, rect.cb), rb = rect.P(rect.ca + rect.len / 2 - inset, rect.cb);
        const R0 = [ra[0], y0 + ridge, ra[1]], R1 = [rb[0], y0 + ridge, rb[1]];
        const mid = rect.P(rect.ca, rect.cb), cx = mid[0], cy = y0 + top, cz = mid[1];
        const [c0, c1, c2, c3] = cs.map(c => [c[0], y0 + top, c[1]]);
        face(c0, c1, R1, roof, cx, cy, cz); face(c0, R1, R0, roof, cx, cy, cz);
        face(c2, c3, R0, roof, cx, cy, cz); face(c2, R0, R1, roof, cx, cy, cz);
        face(c1, c2, R1, hip ? roof : wall, cx, cy, cz); face(c3, c0, R0, hip ? roof : wall, cx, cy, cz);
        continue;
      }
      const bottom = lifted ? gmin + b.mh : gmin - 3, top = lifted ? gmin + h : Math.max(gmin + h, gmax + 1.5);
      if (top - bottom < 1) continue;
      if (photo) roof.setRGB(Math.min(1, pr * 1.12), Math.min(1, pg * 1.12), Math.min(1, pb * 1.12), THREE.SRGBColorSpace).lerp(wall, kind === 3 ? 0.45 : 0.25);
      else roof.copy(wall).multiplyScalar(0.8);
      for (let ri = 0; ri < rs.length; ri++) walls(loc[ri], rs[ri], rs[ri].length / 2, ri === 0, bottom, top, gmin, kind, seed);
      // the flat roof
      const contour = [], holes = [], rb = nv;
      rs.forEach((r, ri) => {
        const L = loc[ri], m = r.length / 2, list = ri ? [] : contour;
        for (let i = 0; i < m; i++) { list.push(new THREE.Vector2(L[i * 3], -L[i * 3 + 2])); vert(L[i * 3], L[i * 3 + 1] + top, L[i * 3 + 2], roof, 1, 0, 0, 0, 0); }
        if (ri) holes.push(list);
      });
      let faces = [];
      try { faces = THREE.ShapeUtils.triangulateShape(contour, holes); } catch { faces = []; }
      const all = holes.length ? contour.concat(...holes) : contour;
      for (const [a, b2, c] of faces) {
        const A = all[a], Bv = all[b2], Cv = all[c];
        if ((Bv.x - A.x) * (Cv.y - A.y) - (Bv.y - A.y) * (Cv.x - A.x) > 0) idx.push(rb + a, rb + b2, rb + c); else idx.push(rb + a, rb + c, rb + b2);
      }
    }
    if (!idx.length) return null;
    const geo = new THREE.BufferGeometry();
    geo.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
    const c8 = new Uint8Array(col.length);
    for (let i = 0; i < col.length; i++) c8[i] = Math.min(255, Math.round(col[i] * 255));
    geo.setAttribute('color', new THREE.BufferAttribute(c8, 3, true));
    geo.setAttribute('fac', new THREE.Float32BufferAttribute(fac, 4));
    geo.setIndex(nv > 65535 ? new THREE.Uint32BufferAttribute(idx, 1) : new THREE.Uint16BufferAttribute(idx, 1));
    geo.computeBoundingSphere();
    const mesh = new THREE.Mesh(geo, bMat);
    mesh.matrixAutoUpdate = false; geoMatrix(clat, clon, 0, 0, mesh.matrix);
    mesh.tris = idx.length / 3;
    return mesh;
  }
  function dropCell(key) { const c = bCells.get(key); if (c && c.mesh) { root.remove(c.mesh); c.mesh.geometry.dispose(); } bCells.delete(key); }
  function updateBuildings(lat, lon, agl) {
    const on = settings.scenery !== 'off' && src.state !== 'off' && agl < 6000;
    root.visible = on;
    if (!on) return;
    const z = 14, fx = Tiles.x(lon, z), fy = Tiles.y(lat, z), size = 2 * Math.PI * R_EARTH * Math.cos(lat * DEG) / (1 << z);
    const gap = (x, y) => Math.hypot(Math.max(0, Math.abs(fx - (x + 0.5)) - 0.5), Math.max(0, Math.abs(fy - (y + 0.5)) - 0.5)) * size;
    const reach = Math.ceil(bRadius / size + 0.5);
    let next = null;
    for (let dy = -reach; dy <= reach; dy++) for (let dx = -reach; dx <= reach; dx++) {
      const x = Math.floor(fx) + dx, y = Math.floor(fy) + dy, d = gap(x, y);
      if (d > bRadius || y < 0 || y >= 1 << z) continue;
      const e = ask(z, x, y, d);
      if (e.state === 'ok' && e.buildings.length && !bCells.has(e.key) && (!next || d < next.d)) next = { e, d };
    }
    if (!bJob && next) {
      const hAt = T().groundFor(next.e.x, next.e.y);
      if (hAt) bJob = { e: next.e, gen: makeBuildings(next.e, hAt, photoPixels(next.e.x, next.e.y)) };
    }
    if (bJob) {
      const r = bJob.gen.next();
      if (r.done) { const mesh = r.value; bCells.set(bJob.e.key, { e: bJob.e, mesh }); if (mesh) root.add(mesh); bJob = null; }
    }
    // nearest first, as many as the graphics setting allows
    const list = [];
    for (const [key, c] of bCells) { const d = gap(c.e.x, c.e.y); if (d > bRadius * 1.5 + size) dropCell(key); else if (c.mesh) list.push([d, c.mesh]); }
    list.sort((a, b) => a[0] - b[0]);
    let tris = 0;
    for (const [, m] of list) { m.visible = !tris || tris + m.tris <= bBudget; if (m.visible) tris += m.tris; }
  }

  // ---- place names over the 3D world ----
  const PLACE = { // how far away each kind is named, from how high, and its order when names crowd
    country: { d: 2500e3, alt: 8000, o: 0 }, state: { d: 500e3, alt: 4000, o: 1 }, city: { d: 220e3, o: 2 }, town: { d: 55e3, o: 3 },
    island: { d: 40e3, o: 4 }, village: { d: 12e3, o: 5 }, suburb: { d: 4e3, o: 6 }, quarter: { d: 2.5e3, o: 7 }, neighbourhood: { d: 2e3, o: 8 }, hamlet: { d: 3e3, o: 8 },
  };
  const F = (w, px, it) => `${it ? 'italic ' : ''}${w} ${px}px system-ui, -apple-system, "Segoe UI", Roboto, sans-serif`;
  const small = { font: F(600, 11), px: 11, color: '#eaf0f7', r: 0, upper: true };
  const STYLE = {
    country: { font: F(700, 16), px: 16, color: '#fff3c4', r: 0, upper: true }, state: { font: F(600, 13), px: 13, color: '#f1ddff', r: 0, upper: true },
    city: { font: F(700, 16), px: 16, color: '#ffffff', r: 4 }, town: { font: F(600, 14), px: 14, color: '#ffffff', r: 3 },
    island: { font: F(600, 13, 1), px: 13, color: '#e6f3ff', r: 0 }, village: { font: F(600, 12), px: 12, color: '#f6f6f6', r: 2.5 },
    suburb: small, quarter: small, neighbourhood: small, hamlet: { font: F(500, 11), px: 11, color: '#e8e8e8', r: 2 },
  };
  function addPlace(e, f, k) {
    const cls = f.tags.class, rule = PLACE[cls], pt = f.geom[0] && f.geom[0][0];
    const t = f.tags, name = (cls === 'country' || cls === 'state' ? t['name:en'] || t.name_en : '') || t['name:latin'] || t.name_int || t.name;
    if (!rule || !pt || typeof name !== 'string' || !name) return;
    const u = pt[0] * k, v = pt[1] * k;
    if (u < 0 || u >= 1 || v < 0 || v >= 1) return; // in the tile's margin: the next tile has it
    const lon = Tiles.lon(e.x + u, e.z), lat = Tiles.lat(e.y + v, e.z);
    const key = cls + '|' + name + '|' + Math.round(lat * 40) + '|' + Math.round(lon * 40);
    if (!places.has(key)) places.set(key, { name: name.slice(0, 40), cls, rule, rank: +f.tags.rank || 20, cap: f.tags.capital == 2, lat, lon, E: Geo.ecef(lat, lon, 0), h: 0, hAt: -1e9, w: 0 });
  }
  const camE = [0, 0, 0], v3 = new THREE.Vector3(), hTmp = { h: 0, water: false, z: 0 };
  let camAgl = 0, camH = 0;
  function drawLabels(g, W, H, plane) {
    if (!roadsOn() || !places.size || Real3D.shown) return;
    const R = R_EARTH, dc = Math.sqrt(Math.max(0, (R + camH) ** 2 - R * R)), cand = [];
    for (const p of places.values()) {
      const r = p.rule;
      if (r.alt && camAgl < r.alt) continue;
      const max = r.d * Math.sqrt(1 + Math.max(0, camAgl) / 3000) * (p.cap ? 1.6 : 1);
      const dx = p.E[0] - camE[0], dy = p.E[1] - camE[1], dz = p.E[2] - camE[2], d = Math.sqrt(dx * dx + dy * dy + dz * dz);
      if (d > max || d > dc + Math.sqrt(2 * R * (Math.max(0, p.h) + 300))) continue; // too far, or under the horizon
      cand.push({ p, d, max, s: r.o * 1000 + Math.min(p.rank, 30) * 20 + d / max * 10 });
    }
    if (!cand.length) return;
    cand.sort((a, b) => a.s - b.s);
    const placed = [];
    if (plane && Cam.mode !== 0) { // keep names off the plane itself
      v3.copy(plane.pos).applyMatrix4(camera.matrixWorldInverse);
      if (v3.z < -1) {
        const r = plane.def.len * 0.8 / (-v3.z * Math.tan(camera.fov * DEG / 2)) * H / 2;
        v3.applyMatrix4(camera.projectionMatrix);
        const sx = (v3.x * 0.5 + 0.5) * W, sy = (-v3.y * 0.5 + 0.5) * H;
        placed.push([sx - r, sy - r * 0.55, sx + r, sy + r * 0.45]);
      }
    }
    g.save(); g.textAlign = 'center'; g.textBaseline = 'alphabetic'; g.lineJoin = 'round';
    for (const c of cand) {
      if (placed.length >= 32) break;
      const p = c.p, st = STYLE[p.cls];
      if (now - p.hAt > 3) { p.hAt = now; p.h = Terrain.heightAt(p.lat, p.lon, hTmp).h; Geo.ecef(p.lat, p.lon, p.h + 2, p.E); }
      Frame.fromEcef(p.E, v3).applyMatrix4(camera.matrixWorldInverse);
      if (v3.z > -1) continue; // behind the camera
      v3.applyMatrix4(camera.projectionMatrix);
      const sx = (v3.x * 0.5 + 0.5) * W, sy = (-v3.y * 0.5 + 0.5) * H;
      if (sx < -60 || sx > W + 60 || sy < 10 || sy > H) continue;
      g.font = st.font;
      const text = st.upper ? p.name.toUpperCase() : p.name, w = p.w || (p.w = g.measureText(text).width);
      const ty = sy - st.r - 4, box = [sx - w / 2 - 4, ty - st.px - 3, sx + w / 2 + 4, sy + st.r + 2];
      if (placed.some(q => box[0] < q[2] && box[2] > q[0] && box[1] < q[3] && box[3] > q[1])) continue;
      placed.push(box);
      g.globalAlpha = 1 - smooth(c.max * 0.7, c.max, c.d);
      if (st.r) { g.beginPath(); g.arc(sx, sy, st.r, 0, Math.PI * 2); g.fillStyle = st.color; g.fill(); g.lineWidth = 1.2; g.strokeStyle = 'rgba(0,0,0,.7)'; g.stroke(); }
      g.lineWidth = 3.2; g.strokeStyle = 'rgba(0,0,0,.72)'; g.strokeText(text, sx, ty);
      g.fillStyle = st.color; g.fillText(text, sx, ty);
    }
    g.restore();
  }

  // ---- each frame, from Terrain.update ----
  function update(lat, lon, agl, cE, time) {
    now = time; camAgl = agl; camE[0] = cE[0]; camE[1] = cE[1]; camE[2] = cE[2];
    camH = Math.hypot(cE[0], cE[1], cE[2]) - R_EARTH;
    if (src.state === 'off' && src.retry && now > src.retry) { src.retry = 0; src.fail = 0; src.state = src.url ? 'ok' : 'new'; }
    if (src.state === 'off' || (!roadsOn() && settings.scenery === 'off') || Real3D.shown) { root.visible = false; frameNo++; return; }
    if (src.state === 'new') info();
    if (roadsOn()) { // names of cities and towns around: the zoom-8 tiles nearest the plane
      const n = 1 << 8, fx = Tiles.x(lon, 8), fy = Tiles.y(lat, 8), x0 = Math.round(fx) - 1, y0 = Math.round(fy) - 1;
      for (let dy = 0; dy < 2; dy++) for (let dx = 0; dx < 2; dx++) { const y = y0 + dy; if (y >= 0 && y < n) ask(8, ((x0 + dx) % n + n) % n, y, 20000); }
    }
    dressNext();
    lightsOn.value = smooth(3, -7, Env.sunEl); // windows light up at dusk
    updateBuildings(lat, lon, agl);
    pump();
    decodeOne();
    if (now - lastEvict > 5) {
      lastEvict = now;
      if (cache.size > 160) {
        const old = [...cache.values()].filter(e => e.state !== 'loading' && now - e.used > 20 && !bCells.has(e.key)).sort((a, b) => a.used - b.used);
        for (const e of old.slice(0, cache.size - 130)) cache.delete(e.key);
      }
    }
    if (now - lastPrune > 15) { lastPrune = now; for (const [k, p] of places) if (Geo.dist(lat, lon, p.lat, p.lon) > 3000e3) places.delete(k); }
    frameNo++;
  }
  function quality(q) {
    qual = q;
    minDress = q === 'low' ? 13 : q === 'high' ? 11 : 12; // how far out the roads are drawn
    bRadius = q === 'low' ? 1500 : q === 'high' ? 4500 : 2500;
    bBudget = q === 'low' ? 120e3 : q === 'high' ? 1.2e6 : 320e3; // triangles
  }
  function reset() { for (const k of [...bCells.keys()]) dropCell(k); bJob = null; dressQ.clear(); }
  return {
    root, dress, forScenery, has, update, quality, reset, restyle, drawLabels, status: src, cache, places,
    get stats() { let tris = 0, n = 0; for (const c of bCells.values()) if (c.mesh && c.mesh.visible) { tris += c.mesh.tris; n++; } return { tiles: cache.size, buildingTiles: n, tris, places: places.size }; },
  };
})();
