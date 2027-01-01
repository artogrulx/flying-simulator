// ===== Flying Simulator: core, settings and Earth maths =====
let THREE;
{
  const loadText = document.getElementById('loadText');
  // three.js comes from this site first; the public CDNs are only a fallback
  const sources = ['./vendor/three.module.min.js', 'https://cdn.jsdelivr.net/npm/three@0.160.1/build/three.module.min.js', 'https://unpkg.com/three@0.160.1/build/three.module.min.js'];
  for (const src of sources) {
    try { THREE = await import(src); break; } catch (e) { console.warn('three.js did not load from ' + src); }
  }
  if (!THREE) { loadText.textContent = 'Could not load the 3D engine. Check the internet connection and reload.'; throw new Error('three.js did not load'); }
}

const $ = id => document.getElementById(id);
const clamp = (v, a, b) => v < a ? a : v > b ? b : v;
const lerp = (a, b, t) => a + (b - a) * t;
const smooth = (a, b, x) => { const t = clamp((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); };
const DEG = Math.PI / 180, RAD = 180 / Math.PI;
const wrap360 = d => ((d % 360) + 360) % 360;
const wrap180 = d => { d = wrap360(d); return d > 180 ? d - 360 : d; };
const KT = 1.943844, FT = 3.28084, FPM = 196.8504; // m/s→kt, m→ft, m/s→ft/min
const params = new URLSearchParams(location.search);
const DEBUG = params.has('debug');
const IS_TOUCH = matchMedia('(pointer: coarse)').matches || 'ontouchstart' in window;
if (IS_TOUCH) document.body.classList.add('touch');

// ---- saved settings (storage can be missing in walled-off pages) ----
const store = {
  get(key, fallback) { try { const v = localStorage.getItem('flysim.' + key); return v == null ? fallback : JSON.parse(v); } catch { return fallback; } },
  set(key, value) { try { localStorage.setItem('flysim.' + key, JSON.stringify(value)); } catch { } },
};
// the installed Windows program (desktop/preload.js adds window.desktop): it can use the whole graphics card
const DESKTOP = !!window.desktop;
const lowEnd = !DESKTOP && (/CrOS|Android|iPhone|iPad/i.test(navigator.userAgent) || (navigator.hardwareConcurrency || 8) <= 4);
const settings = Object.assign({
  units: 'avia', quality: DESKTOP ? 'high' : lowEnd ? 'low' : 'medium', look: 'photo', sharp: 'auto',
  panel: innerWidth < 900 || IS_TOUCH ? 'compact' : 'classic', invert: 'yoke', autorudder: IS_TOUCH ? 'on' : 'off',
  crashes: 'on', mouse: 'off', padLayout: 'triggers', mapStyle: 'hybrid', scenery: 'on', mapGround: 'on', real3d: 'off', gkey: '', tilt: 'off', rate: '1', volume: 0.7,
  fuel: 'on', failures: 'off', radio: 'on', voice: 'off', minimap: 'on', check: 'off', traffic: 'on', life: 'on',
}, store.get('settings', {}));
// Is there no graphics chip, so that the processor paints everything? Asked once, with a tiny picture of its own.
const noChip = (() => {
  let known = null;
  const ask = () => {
    try {
      const g = document.createElement('canvas').getContext('webgl2'), x = g.getExtension('WEBGL_debug_renderer_info');
      const name = String(g.getParameter(x ? x.UNMASKED_RENDERER_WEBGL : g.RENDERER)); g.getExtension('WEBGL_lose_context')?.loseContext();
      return /swiftshader|llvmpipe|softpipe|software|basic render/i.test(name);
    } catch { return false; }
  };
  return () => known ??= ask();
})();
// on low graphics, these computers go without smooth edges and ground grain: no graphics chip, or too slow last time
const tooWeak = () => !!store.get('weak', 0) || noChip();
const saveSettings = () => store.set('settings', settings);

// ---- units ----
const fmtSpeed = ms => settings.units === 'metric' ? `${Math.round(ms * 3.6)} km/h` : `${Math.round(ms * KT)} kt`;
const fmtAlt = m => settings.units === 'metric' ? `${Math.round(m).toLocaleString()} m` : `${Math.round(m * FT).toLocaleString()} ft`;
const fmtDist = m => settings.units === 'metric' ? (m < 10000 ? `${(m / 1000).toFixed(1)} km` : `${Math.round(m / 1000)} km`) : (m < 18520 ? `${(m / 1852).toFixed(1)} nm` : `${Math.round(m / 1852)} nm`);
const fmtVs = ms => settings.units === 'metric' ? `${ms.toFixed(1)} m/s` : `${Math.round(ms * FPM)} ft/min`;
const fmtTime = s => { s = Math.max(0, s); const m = Math.floor(s / 60); return `${m}:${(s - m * 60).toFixed(2).padStart(5, '0')}`; };
const fmtClock = h => { h = ((h % 24) + 24) % 24; const hh = Math.floor(h), mm = Math.round((h - hh) * 60); return `${String(hh).padStart(2, '0')}:${String(mm % 60).padStart(2, '0')}`; };

// ---- Earth: a sphere is close enough for flying ----
const R_EARTH = 6371008.8;
const Geo = {
  ecef(lat, lon, h, out = [0, 0, 0]) {
    const p = lat * DEG, l = lon * DEG, r = R_EARTH + h, c = Math.cos(p);
    out[0] = r * c * Math.cos(l); out[1] = r * c * Math.sin(l); out[2] = r * Math.sin(p);
    return out;
  },
  geodetic(x, y, z, out = { lat: 0, lon: 0, h: 0 }) {
    const rxy = Math.hypot(x, y);
    out.lat = Math.atan2(z, rxy) * RAD; out.lon = Math.atan2(y, x) * RAD; out.h = Math.hypot(rxy, z) - R_EARTH;
    return out;
  },
  // East, up and south axes (the three.js frame: x east, y up, z south) at a place, in ECEF.
  basis(lat, lon) {
    const p = lat * DEG, l = lon * DEG, sp = Math.sin(p), cp = Math.cos(p), sl = Math.sin(l), cl = Math.cos(l);
    return { e: [-sl, cl, 0], u: [cp * cl, cp * sl, sp], s: [sp * cl, sp * sl, -cp] };
  },
  dist(lat1, lon1, lat2, lon2) {
    const p1 = lat1 * DEG, p2 = lat2 * DEG, dp = p2 - p1, dl = (lon2 - lon1) * DEG;
    const a = Math.sin(dp / 2) ** 2 + Math.cos(p1) * Math.cos(p2) * Math.sin(dl / 2) ** 2;
    return 2 * R_EARTH * Math.asin(Math.min(1, Math.sqrt(a)));
  },
  bearing(lat1, lon1, lat2, lon2) {
    const p1 = lat1 * DEG, p2 = lat2 * DEG, dl = (lon2 - lon1) * DEG;
    return wrap360(Math.atan2(Math.sin(dl) * Math.cos(p2), Math.cos(p1) * Math.sin(p2) - Math.sin(p1) * Math.cos(p2) * Math.cos(dl)) * RAD);
  },
  dest(lat, lon, brg, d) {
    const p = lat * DEG, l = lon * DEG, b = brg * DEG, a = d / R_EARTH;
    const p2 = Math.asin(Math.sin(p) * Math.cos(a) + Math.cos(p) * Math.sin(a) * Math.cos(b));
    const l2 = l + Math.atan2(Math.sin(b) * Math.sin(a) * Math.cos(p), Math.cos(a) - Math.sin(p) * Math.sin(p2));
    return { lat: p2 * RAD, lon: wrap180(l2 * RAD) };
  },
};

// Web Mercator tiles (the map tile grid used by both tile servers)
const Tiles = {
  MAX_LAT: 85.0511,
  x(lon, z) { return (lon + 180) / 360 * (1 << z); },
  y(lat, z) { lat = clamp(lat, -this.MAX_LAT, this.MAX_LAT) * DEG; return (1 - Math.asinh(Math.tan(lat)) / Math.PI) / 2 * (1 << z); },
  lon(x, z) { return x / (1 << z) * 360 - 180; },
  lat(y, z) { return Math.atan(Math.sinh(Math.PI * (1 - 2 * y / (1 << z)))) * RAD; },
};

// The local frame: a flat-looking piece of the globe around an origin that moves with the plane.
// Children of `earth` are placed in ECEF; `earth.matrix` turns ECEF into this local frame.
const Frame = {
  lat: 0, lon: 0, O: [0, 0, 0], B: null,
  set(lat, lon) {
    this.lat = lat; this.lon = lon; this.O = Geo.ecef(lat, lon, 0); this.B = Geo.basis(lat, lon);
  },
  // local (x east, y up, z south) → ECEF
  toEcef(p, out = [0, 0, 0]) {
    const { e, u, s } = this.B, O = this.O;
    for (let i = 0; i < 3; i++) out[i] = O[i] + e[i] * p.x + u[i] * p.y + s[i] * p.z;
    return out;
  },
  fromEcef(P, out) {
    const { e, u, s } = this.B, O = this.O, dx = P[0] - O[0], dy = P[1] - O[1], dz = P[2] - O[2];
    return out.set(e[0] * dx + e[1] * dy + e[2] * dz, u[0] * dx + u[1] * dy + u[2] * dz, s[0] * dx + s[1] * dy + s[2] * dz);
  },
  fromGeo(lat, lon, h, out) { return this.fromEcef(Geo.ecef(lat, lon, h), out); },
  toGeo(p, out = { lat: 0, lon: 0, h: 0 }) { const P = this.toEcef(p); return Geo.geodetic(P[0], P[1], P[2], out); },
  // rotation matrix (THREE.Matrix4) ECEF → local, plus translation
  matrix(m) {
    const { e, u, s } = this.B, O = this.O;
    const tx = -(e[0] * O[0] + e[1] * O[1] + e[2] * O[2]), ty = -(u[0] * O[0] + u[1] * O[1] + u[2] * O[2]), tz = -(s[0] * O[0] + s[1] * O[1] + s[2] * O[2]);
    return m.set(e[0], e[1], e[2], tx, u[0], u[1], u[2], ty, s[0], s[1], s[2], tz, 0, 0, 0, 1);
  },
  // the true "up" at a local point (differs a little from +y away from the origin)
  upAt(p, out) { const g = this.toGeo(p); const b = Geo.basis(g.lat, g.lon); return this.dirFromEcef(b.u, out); },
  dirFromEcef(d, out) { const { e, u, s } = this.B; return out.set(e[0] * d[0] + e[1] * d[1] + e[2] * d[2], u[0] * d[0] + u[1] * d[1] + u[2] * d[2], s[0] * d[0] + s[1] * d[1] + s[2] * d[2]); },
};
// Matrix that places an object in ECEF with its own east/up/south axes at lat/lon/h.
function geoMatrix(lat, lon, h, headingDeg = 0, m = new THREE.Matrix4()) {
  const P = Geo.ecef(lat, lon, h), b = Geo.basis(lat, lon), c = Math.cos(headingDeg * DEG), s = Math.sin(headingDeg * DEG);
  // rotate about up so that local -z points along the heading (0 = north)
  const X = [0, 1, 2].map(i => b.e[i] * c + b.s[i] * s);   // right
  const Z = [0, 1, 2].map(i => b.s[i] * c - b.e[i] * s);   // backwards
  return m.set(X[0], b.u[0], Z[0], P[0], X[1], b.u[1], Z[1], P[1], X[2], b.u[2], Z[2], P[2], 0, 0, 0, 1);
}

const Events = {
  m: {},
  on(name, fn) { (this.m[name] ??= []).push(fn); },
  emit(name, ...args) { for (const fn of this.m[name] || []) try { fn(...args); } catch (e) { console.error(e); } },
};

// small deterministic noise for the made-up world and for turbulence
function hash2(x, y) { let h = Math.imul(x | 0, 374761393) ^ Math.imul(y | 0, 668265263); h = Math.imul(h ^ (h >>> 13), 1274126177); return ((h ^ (h >>> 16)) >>> 0) / 4294967296; }
function vnoise(x, y) {
  const xi = Math.floor(x), yi = Math.floor(y), xf = x - xi, yf = y - yi, u = xf * xf * (3 - 2 * xf), v = yf * yf * (3 - 2 * yf);
  return lerp(lerp(hash2(xi, yi), hash2(xi + 1, yi), u), lerp(hash2(xi, yi + 1), hash2(xi + 1, yi + 1), u), v);
}
function fbm(x, y, oct = 5) { let a = 0, f = 1, s = 0.5, t = 0; for (let i = 0; i < oct; i++) { a += vnoise(x * f, y * f) * s; t += s; f *= 2.03; s *= 0.5; } return a / t; }
