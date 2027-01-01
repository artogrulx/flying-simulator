// ===== Renderer, sky, sun, weather =====
const canvas = $('view');
// smooth edges on every level, except for weak computers on low
const renderer = new THREE.WebGLRenderer({ canvas, antialias: settings.quality !== 'low' || !tooWeak(), logarithmicDepthBuffer: true, powerPreference: 'high-performance', preserveDrawingBuffer: DEBUG });
renderer.outputColorSpace = THREE.SRGBColorSpace;
renderer.toneMapping = THREE.NoToneMapping;
const scene = new THREE.Scene();
const camera = new THREE.PerspectiveCamera(60, innerWidth / innerHeight, 0.15, 1.2e6);
camera.rotation.order = 'YXZ';
scene.add(camera);
const earth = new THREE.Group(); earth.name = 'earth'; earth.matrixAutoUpdate = false;
scene.add(earth); earth.add(Terrain.group, Terrain.scenery, OSM.root);
let pixelScale = 1;
// Keeps the game smooth on slow computers by drawing fewer pixels, but never so few that the picture turns into blocks.
// It only judges steady flight (loading stutters do not count), and if fewer pixels do not make the game faster,
// the picture is not what slows it down: then it goes back to full sharpness.
const Sharp = (() => {
  const SLOW = 1 / 25, FAST = 1 / 42;
  let s = 1, list = [], sum = 0, clock = 0, before = null, steps = 0, noDrop = 0, noRise = 0, risen = 0, settle = 4, last = 0;
  const lowest = () => settings.sharp === 'full' ? 1 : Math.min(1, (settings.sharp === 'fast' ? 0.5 : 0.8) / pixelScale);
  function apply() { s = clamp(s, lowest(), 1); renderer.setPixelRatio(pixelScale * s); renderer.setSize(innerWidth, innerHeight, false); }
  const set = v => { v = clamp(v, lowest(), 1); if (v !== s) { s = v; apply(); } };
  function reset() { s = 1; list = []; sum = 0; before = null; steps = 0; noDrop = noRise = clock; risen = 0; settle = 4; apply(); }
  // dt: the real time of this frame in seconds; steady: false while loading, paused or hidden
  function step(dt, steady) {
    if (!steady || dt > 1) { list = []; sum = 0; settle = Math.max(settle, 2); return; }
    clock += dt;
    if (settle > 0) { settle -= dt; return; }
    list.push(dt); sum += dt;
    if (sum < 2 || list.length < 10) return;
    // the usual frame: the slowest sixth are stutters, such as a new piece of ground arriving
    list.sort((a, b) => a - b); const n = Math.ceil(list.length * 5 / 6); let v = 0; for (let i = 0; i < n; i++) v += list[i]; v /= n;
    list = []; sum = 0; last = v;
    if (before && (steps >= 2 || s <= lowest() + 1e-3)) { // two steps down: did they help?
      const b = before; before = null; steps = 0;
      if (v > b.v * 0.9) { noDrop = clock + 120; set(b.s); return; }
    }
    if (v > SLOW) {
      if (risen) { set(risen); risen = 0; noRise = clock + 60; return; } // the last step up was too much
      if (s > lowest() + 1e-3) { if (clock >= noDrop) { before = before || { s, v }; steps++; set(s * 0.82); } }
      else if (settings.quality === 'low' && settings.sharp !== 'full' && clock >= noDrop && v > SLOW * 1.3) store.set('weak', 1);
    } else if (v < FAST && s < 1 && clock >= noRise) { risen = s; before = null; steps = 0; set(s * 1.12); }
    else risen = 0;
  }
  return { apply, reset, step, get scale() { return s; }, get info() { return `${canvas.width} × ${canvas.height} dots${last ? ` · ${Math.round(1 / last)} pictures a second` : ''}`; } };
})();
function applyQuality() {
  const q = settings.quality;
  pixelScale = Math.min(devicePixelRatio || 1, q === 'low' ? 1 : q === 'high' ? 2 : 1.5);
  const budget = DESKTOP && q === 'high' ? 8.3e6 : 3.2e6; // pixels per frame: the installed program draws up to 4K, and the frame-rate guard below backs off if the card cannot keep up
  if (innerWidth * innerHeight * pixelScale * pixelScale > budget) pixelScale = Math.sqrt(budget / (innerWidth * innerHeight));
  Sharp.apply();
  Terrain.setQuality(q);
  document.body.classList.toggle('lowq', q === 'low'); // slow machines skip the screen-edge shading and the glass blur
}
applyQuality();
addEventListener('resize', () => { camera.aspect = innerWidth / innerHeight; camera.updateProjectionMatrix(); applyQuality(); Events.emit('resize'); });

// ---- the floating origin: the local frame follows the plane so numbers stay small ----
const World = {
  setOrigin(lat, lon) {
    const before = Frame.B ? Frame.matrix(new THREE.Matrix4()) : null;
    Frame.set(lat, lon);
    Frame.matrix(earth.matrix); earth.matrixWorldNeedsUpdate = true;
    if (before) {
      const m = new THREE.Matrix4().multiplyMatrices(Frame.matrix(new THREE.Matrix4()), before.invert());
      const rot = new THREE.Matrix3().setFromMatrix4(m), q = new THREE.Quaternion().setFromRotationMatrix(m);
      Events.emit('rebase', { point: v => v.applyMatrix4(m), dir: v => v.applyMatrix3(rot), quat: qq => qq.premultiply(q) });
    }
  },
  // move the origin when the plane is far from it
  follow(p) {
    if (Math.hypot(p.x, p.z) < 8000) return;
    const g = Frame.toGeo(p);
    this.setOrigin(g.lat, g.lon);
  },
};

// ---- sky ----
const skyMat = new THREE.ShaderMaterial({
  uniforms: {
    sunDir: { value: new THREE.Vector3(0, 1, 0) }, zenith: { value: new THREE.Color() }, horizon: { value: new THREE.Color() },
    ground: { value: new THREE.Color(0.05, 0.06, 0.07) }, sunColor: { value: new THREE.Color(1, 0.95, 0.85) },
    dip: { value: 0 }, night: { value: 0 }, cover: { value: 0 }, moonDir: { value: new THREE.Vector3(0, -1, 0) },
  },
  // drawn after the ground, at the far end of the depth range: only the sky that shows is painted
  vertexShader: `varying vec3 vDir; void main(){ vDir = position; gl_Position = projectionMatrix * modelViewMatrix * vec4(position,1.0); gl_Position.z = gl_Position.w; }`,
  fragmentShader: `uniform vec3 sunDir, moonDir, zenith, horizon, ground, sunColor; uniform float dip, night, cover; varying vec3 vDir;
    float hash3(vec3 p){ return fract(sin(dot(p, vec3(12.9898, 78.233, 37.719))) * 43758.5453); }
    float vn(vec3 p){ vec3 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
      return mix(mix(mix(hash3(i), hash3(i + vec3(1,0,0)), f.x), mix(hash3(i + vec3(0,1,0)), hash3(i + vec3(1,1,0)), f.x), f.y),
                 mix(mix(hash3(i + vec3(0,0,1)), hash3(i + vec3(1,0,1)), f.x), mix(hash3(i + vec3(0,1,1)), hash3(i + vec3(1,1,1)), f.x), f.y), f.z); }
    void main(){
      vec3 d = normalize(vDir); float h = d.y + dip;
      vec3 col = h > 0.0 ? mix(horizon, zenith, pow(clamp(h * 1.3, 0.0, 1.0), 0.5)) : mix(horizon, ground, clamp(-h * 4.0, 0.0, 1.0));
      float sd = max(dot(d, sunDir), 0.0), open = 1.0 - cover;
      col += sunColor * (pow(sd, 6.0) * 0.18 + pow(sd, 60.0) * 0.35 + pow(sd, 400.0) * 0.5) * (0.3 + 0.7 * open);
      col += sunColor * smoothstep(0.99955, 0.99975, sd) * 6.0 * open;
      // twilight: a warm glow along the horizon under the sun, and a pink belt opposite it
      float twi = smoothstep(0.32, 0.0, abs(sunDir.y - 0.03)) * step(-0.18, sunDir.y);
      if (twi > 0.0) {
      vec2 hz = normalize(d.xz + 1e-5), sz = normalize(sunDir.xz + 1e-5); float az = dot(hz, sz);
      float band = exp(-abs(h) * 6.5) * step(-0.02, h);
      col += vec3(1.0, 0.5, 0.22) * pow(max(az, 0.0), 3.0) * band * twi * (0.45 + 0.4 * open);
      col += vec3(0.55, 0.3, 0.5) * pow(max(-az, 0.0), 2.0) * exp(-abs(h) * 4.5) * step(0.0, h) * twi * 0.22 * open;
      }
      if (night > 0.01 && h > 0.0) {
        vec3 p = floor(d * 380.0); float r = hash3(p);
        vec3 tint = mix(vec3(1.0, 0.82, 0.7), vec3(0.72, 0.85, 1.0), fract(r * 91.7));
        col += tint * smoothstep(0.9975, 1.0, r) * (0.6 + 0.8 * fract(r * 53.1)) * night * open * 1.5;
        // the Milky Way: a soft band of faint light with dark lanes
        vec3 ax = normalize(vec3(0.35, 0.8, 0.5)); float mw = exp(-pow(dot(d, ax) * 4.2, 2.0));
        float cl = vn(d * 9.0) * 0.6 + vn(d * 22.0) * 0.4;
        col += vec3(0.5, 0.55, 0.75) * mw * smoothstep(0.25, 0.9, cl) * 0.11 * night * open * smoothstep(0.0, 0.15, h);
        // the Moon, with a halo and a few dark patches
        float md = dot(d, moonDir);
        if (md > 0.9) {
          float disc = smoothstep(0.99965, 0.99975, md), maria = 0.78 + 0.22 * vn(d * 260.0);
          col += vec3(0.92, 0.94, 1.0) * disc * maria * 1.6 * open;
          col += vec3(0.55, 0.65, 0.9) * (pow(max(md, 0.0), 350.0) * 0.4 + pow(max(md, 0.0), 40.0) * 0.05) * night * open;
        }
      }
      gl_FragColor = vec4(col, 1.0);
      #include <colorspace_fragment>
    }`,
  side: THREE.BackSide, depthWrite: false, fog: false,
});
const sky = new THREE.Mesh(new THREE.SphereGeometry(1000, 32, 16), skyMat);
sky.renderOrder = 100; sky.frustumCulled = false; scene.add(sky);
const sunLight = new THREE.DirectionalLight(0xffffff, 2); scene.add(sunLight); scene.add(sunLight.target);
const hemi = new THREE.HemisphereLight(0xbfd8ff, 0x3a3020, 1); scene.add(hemi);
scene.fog = new THREE.FogExp2(0xa9c9e6, 1e-5);

const Env = {
  time: 13, day: 0, sunDir: new THREE.Vector3(0, 1, 0), sunEl: 60, night: 0,
  weather: 'clear', windName: 'calm', wind: new THREE.Vector3(), windDir: 270, windSpeed: 0, gust: 0, turb: 0,
  baseElev: 0, cloudBase: 1500, flash: 0, whiteout: 0, raining: false,
  W: null,
};
const WEATHER = {
  clear: { cover: 0, vis: 90e3, layer: false, base: 1800, thick: 400, rain: 0, turb: 0.05, gray: 0 },
  few: { cover: 0.22, vis: 75e3, layer: false, base: 1500, thick: 500, rain: 0, turb: 0.15, gray: 0 },
  scattered: { cover: 0.55, vis: 55e3, layer: false, base: 1200, thick: 900, rain: 0, turb: 0.3, gray: 0.1 },
  overcast: { cover: 0.35, vis: 30e3, layer: true, base: 900, thick: 600, rain: 0, turb: 0.25, gray: 0.55 },
  rain: { cover: 0.4, vis: 9e3, layer: true, base: 700, thick: 900, rain: 1, turb: 0.45, gray: 0.7 },
  storm: { cover: 0.7, vis: 5e3, layer: true, base: 600, thick: 2500, rain: 2, turb: 1.1, gray: 0.85 },
  snow: { cover: 0.4, vis: 4.5e3, layer: true, base: 750, thick: 900, rain: 0, snow: 1, turb: 0.25, gray: 0.72 },
  dust: { cover: 0, vis: 2.6e3, layer: false, base: 1800, thick: 400, rain: 0, turb: 0.6, gray: 0.35, tint: [0.62, 0.40, 0.19] },
  fog: { cover: 0, vis: 1.4e3, layer: false, base: 1500, thick: 300, rain: 0, turb: 0.02, gray: 0.45, fogTop: 520 },
};
const WINDS = { calm: [0, 0], light: [4, 0.1], moderate: [9, 0.25], strong: [15, 0.45], gusty: [14, 1] };

// colours of the sky through the day (linear values)
const C = (r, g, b) => new THREE.Color().setRGB(r, g, b, THREE.SRGBColorSpace);
const SKY_KEYS = [
  [-18, C(.01, .015, .035), C(.02, .03, .06), C(.0, .0, .0)],
  [-6, C(.03, .05, .12), C(.22, .16, .22), C(.5, .25, .2)],
  [0, C(.12, .22, .45), C(.85, .5, .32), C(1, .55, .3)],
  [8, C(.2, .42, .78), C(.85, .75, .62), C(1, .82, .62)],
  [25, C(.18, .43, .85), C(.68, .8, .92), C(1, .96, .9)],
  [90, C(.13, .38, .82), C(.62, .77, .92), C(1, .98, .95)],
];
const tmpC = new THREE.Color(), tmpC2 = new THREE.Color();
function skyColors(el, zen, hor, sun) {
  let i = 0; while (i < SKY_KEYS.length - 2 && el > SKY_KEYS[i + 1][0]) i++;
  const a = SKY_KEYS[i], b = SKY_KEYS[i + 1], t = clamp((el - a[0]) / (b[0] - a[0]), 0, 1);
  zen.copy(a[1]).lerp(b[1], t); hor.copy(a[2]).lerp(b[2], t); sun.copy(a[3]).lerp(b[3], t);
}
function updateSun(lat) {
  const doy = Env.day, dec = 23.44 * DEG * Math.sin(2 * Math.PI * (284 + doy) / 365), H = (Env.time - 12) * 15 * DEG, p = lat * DEG;
  const E = -Math.cos(dec) * Math.sin(H), Nn = Math.sin(dec) * Math.cos(p) - Math.cos(dec) * Math.sin(p) * Math.cos(H), U = Math.sin(dec) * Math.sin(p) + Math.cos(dec) * Math.cos(p) * Math.cos(H);
  Env.sunDir.set(E, U, -Nn).normalize();
  Env.sunEl = Math.asin(clamp(U, -1, 1)) * RAD;
}

// ---- clouds ----
function puffTexture(seed) {
  const c = document.createElement('canvas'); c.width = c.height = 128; const g = c.getContext('2d');
  for (let i = 0; i < 26; i++) {
    const a = hash2(seed, i) * Math.PI * 2, r = hash2(i, seed) * 34, x = 64 + Math.cos(a) * r, y = 64 + Math.sin(a) * r * 0.7, s = 18 + hash2(seed + i, 7) * 24;
    const gr = g.createRadialGradient(x, y, 0, x, y, s); gr.addColorStop(0, 'rgba(255,255,255,0.5)'); gr.addColorStop(1, 'rgba(255,255,255,0)');
    g.fillStyle = gr; g.beginPath(); g.arc(x, y, s, 0, Math.PI * 2); g.fill();
  }
  const t = new THREE.CanvasTexture(c); t.colorSpace = THREE.SRGBColorSpace; return t;
}
const puffTex = [1, 2, 3, 4].map(puffTexture);
const cloudMats = puffTex.map(map => new THREE.SpriteMaterial({ map, transparent: true, depthWrite: false, fog: true, opacity: 0.9 }));
const clouds = new THREE.Group(); clouds.name = 'clouds'; scene.add(clouds);
const CLOUD_SPAN = 22000;
function makeClouds(rng = Math.random) {
  clouds.clear();
  const w = Env.W; if (!w.cover) return;
  const n = Math.round((settings.quality === 'low' ? 26 : settings.quality === 'high' ? 70 : 46) * w.cover / 0.5);
  const tall = Env.weather === 'storm';
  for (let c = 0; c < n; c++) {
    const g = new THREE.Group();
    g.position.set((rng() * 2 - 1) * CLOUD_SPAN + camera.position.x, Env.cloudBase + rng() * w.thick * 0.4, (rng() * 2 - 1) * CLOUD_SPAN + camera.position.z);
    const puffs = 3 + Math.floor(rng() * 5), size = 500 + rng() * 700;
    for (let i = 0; i < puffs; i++) {
      const s = new THREE.Sprite(cloudMats[(c + i) % 4]);
      const sc = size * (0.6 + rng() * 0.7);
      s.scale.set(sc, sc * 0.62, 1);
      s.position.set((rng() - 0.5) * size * 1.6, (rng() * 0.6) * (tall ? w.thick : sc * 0.35), (rng() - 0.5) * size * 1.6);
      s.userData.r = sc * 0.32;
      g.add(s);
    }
    clouds.add(g);
  }
}
// an overcast layer: a sheet of cloud that follows the camera
function layerTexture() {
  const c = document.createElement('canvas'); c.width = c.height = 256; const g = c.getContext('2d'), im = g.createImageData(256, 256);
  for (let y = 0; y < 256; y++) for (let x = 0; x < 256; x++) {
    const n = fbm(x / 32, y / 32, 5), v = 200 + n * 55, a = clamp((n - 0.25) * 2.2, 0.35, 1) * 255, k = (y * 256 + x) * 4;
    im.data[k] = im.data[k + 1] = im.data[k + 2] = v; im.data[k + 3] = a;
  }
  g.putImageData(im, 0, 0);
  const t = new THREE.CanvasTexture(c); t.wrapS = t.wrapT = THREE.RepeatWrapping; t.repeat.set(40, 40); t.colorSpace = THREE.SRGBColorSpace; return t;
}
const layer = new THREE.Mesh(new THREE.CircleGeometry(70000, 48).rotateX(-Math.PI / 2), new THREE.MeshLambertMaterial({ map: layerTexture(), transparent: true, depthWrite: false, side: THREE.DoubleSide, fog: true }));
layer.visible = false; scene.add(layer);
// rain and snow round the camera: each drop stays where it is in the air and falls, so flying fast makes streaks that come at you
const RAIN_N = 2600, FALL_BOX = 70;
const rainGeo = new THREE.BufferGeometry(); rainGeo.setAttribute('position', new THREE.BufferAttribute(new Float32Array(RAIN_N * 6), 3));
const rain = new THREE.LineSegments(rainGeo, new THREE.LineBasicMaterial({ color: 0xaabbcc, transparent: true, opacity: 0.35, fog: false }));
rain.frustumCulled = false; rain.visible = false; scene.add(rain);
const snowGeo = new THREE.BufferGeometry(); snowGeo.setAttribute('position', new THREE.BufferAttribute(new Float32Array(RAIN_N * 3), 3));
const snowTex = (() => { const c = document.createElement('canvas'); c.width = c.height = 32; const g = c.getContext('2d'), r = g.createRadialGradient(16, 16, 0, 16, 16, 16); r.addColorStop(0, 'rgba(255,255,255,1)'); r.addColorStop(0.5, 'rgba(255,255,255,.7)'); r.addColorStop(1, 'rgba(255,255,255,0)'); g.fillStyle = r; g.fillRect(0, 0, 32, 32); return new THREE.CanvasTexture(c); })();
const flakes = new THREE.Points(snowGeo, new THREE.PointsMaterial({ map: snowTex, color: 0xffffff, size: 0.16, transparent: true, opacity: 0.9, depthWrite: false, fog: false }));
flakes.frustumCulled = false; flakes.visible = false; scene.add(flakes);
const rainDrops = new Float32Array(RAIN_N * 3).map(() => Math.random() * FALL_BOX);
const fallen = new THREE.Vector3(), camLast = new THREE.Vector3(), camVel = new THREE.Vector3();
function updateFalling(dt, cp, W, day) {
  const wet = W.rain > 0, on = (wet || W.snow > 0) && camGeoAlt < Env.cloudBase;
  rain.visible = on && wet; flakes.visible = on && !wet;
  if (dt > 0) { camVel.copy(cp).sub(camLast).divideScalar(dt); if (camVel.lengthSq() > 4e5) camVel.set(0, 0, 0); }
  camLast.copy(cp);
  if (!on) return;
  fallen.x += Env.wind.x * dt; fallen.y -= (wet ? 9 : 1.6) * dt; fallen.z += Env.wind.z * dt;
  const wrap = (v, c) => { const x = (v - c) % FALL_BOX; return c - FALL_BOX / 2 + (x < 0 ? x + FALL_BOX : x); };
  if (wet) {
    const a = rainGeo.attributes.position.array, k = 0.016 + 0.006 * W.rain;
    const dx = (Env.wind.x - camVel.x) * k, dy = (-9 - camVel.y) * k, dz = (Env.wind.z - camVel.z) * k;
    for (let i = 0; i < RAIN_N; i++) {
      const x = wrap(rainDrops[i * 3] + fallen.x, cp.x), y = wrap(rainDrops[i * 3 + 1] + fallen.y, cp.y), z = wrap(rainDrops[i * 3 + 2] + fallen.z, cp.z);
      a[i * 6] = x; a[i * 6 + 1] = y; a[i * 6 + 2] = z; a[i * 6 + 3] = x - dx; a[i * 6 + 4] = y - dy; a[i * 6 + 5] = z - dz;
    }
    rainGeo.attributes.position.needsUpdate = true;
    rain.material.opacity = (0.16 + 0.1 * W.rain) * (0.35 + 0.65 * day);
  } else {
    const a = snowGeo.attributes.position.array, t = performance.now() / 1000;
    for (let i = 0; i < RAIN_N; i++) {
      a[i * 3] = wrap(rainDrops[i * 3] + fallen.x + Math.sin(t * 0.9 + i) * 0.7, cp.x); a[i * 3 + 1] = wrap(rainDrops[i * 3 + 1] + fallen.y, cp.y); a[i * 3 + 2] = wrap(rainDrops[i * 3 + 2] + fallen.z + Math.cos(t * 0.7 + i * 1.7) * 0.7, cp.z);
    }
    snowGeo.attributes.position.needsUpdate = true;
    flakes.material.opacity = 0.35 + 0.55 * day;
  }
}
let camGeoAlt = 0;

function setWeather(name, windName, rng = Math.random) {
  Env.weather = name in WEATHER ? name : 'clear'; Env.W = WEATHER[Env.weather];
  Env.windName = windName in WINDS ? windName : 'calm';
  const [ws, gust] = WINDS[Env.windName];
  Env.windSpeed = ws; Env.gust = gust; Env.turb = Env.W.turb + gust * 0.6;
  Env.cloudBase = Env.baseElev + Env.W.base;
  makeClouds(rng);
  layer.visible = Env.W.layer;
  GroundFx.snow.value = Env.W.snow ? 1 : 0; Env.live = null;
}
// the weather at a place right now, from the Norwegian weather service (open data, CC BY 4.0). Gives null when it cannot be reached
const LiveWeather = {
  cache: new Map(),
  async get(lat, lon) {
    const key = lat.toFixed(2) + ',' + lon.toFixed(2), had = this.cache.get(key); if (had && Date.now() - had.at < 18e5) return had.w;
    try {
      const stop = new AbortController(), timer = setTimeout(() => stop.abort(), 6000);
      const r = await fetch(`https://api.met.no/weatherapi/locationforecast/2.0/compact?lat=${lat.toFixed(2)}&lon=${lon.toFixed(2)}`, { signal: stop.signal }); clearTimeout(timer);
      if (!r.ok) return null;
      const s = (await r.json()).properties.timeseries[0].data, i = s.instant.details, code = ((s.next_1_hours || s.next_6_hours || {}).summary || {}).symbol_code || '', c = i.cloud_area_fraction || 0;
      const weather = /thunder/.test(code) ? 'storm' : /snow|sleet/.test(code) ? 'snow' : /rain/.test(code) ? 'rain' : /fog/.test(code) ? 'fog' : c < 12 ? 'clear' : c < 40 ? 'few' : c < 82 ? 'scattered' : 'overcast';
      const ws = i.wind_speed || 0, w = { weather, wind: ws < 1.5 ? 'calm' : ws < 6 ? 'light' : ws < 12 ? 'moderate' : 'strong', speed: ws, dir: i.wind_from_direction || 0, temp: i.air_temperature };
      this.cache.set(key, { at: Date.now(), w }); return w;
    } catch { return null; }
  },
};
Events.on('rebase', xf => { for (const g of clouds.children) xf.point(g.position); });

// ---- sun glare: a bright bloom and a chain of soft rings across the view when you look towards the sun ----
const Flare = (() => {
  const mk = draw => { const c = document.createElement('canvas'); c.width = c.height = 128; draw(c.getContext('2d')); const t = new THREE.CanvasTexture(c); t.colorSpace = THREE.SRGBColorSpace; return t; };
  const soft = mk(g => { const r = g.createRadialGradient(64, 64, 0, 64, 64, 64); r.addColorStop(0, 'rgba(255,255,255,1)'); r.addColorStop(0.25, 'rgba(255,255,255,.45)'); r.addColorStop(1, 'rgba(255,255,255,0)'); g.fillStyle = r; g.fillRect(0, 0, 128, 128); });
  const ring = mk(g => { const r = g.createRadialGradient(64, 64, 30, 64, 64, 62); r.addColorStop(0, 'rgba(255,255,255,0)'); r.addColorStop(0.7, 'rgba(255,255,255,.5)'); r.addColorStop(0.85, 'rgba(255,255,255,.12)'); r.addColorStop(1, 'rgba(255,255,255,0)'); g.fillStyle = r; g.fillRect(0, 0, 128, 128); });
  const hex = mk(g => { g.beginPath(); for (let i = 0; i < 6; i++) { const a = i / 6 * Math.PI * 2 + 0.3; g.lineTo(64 + Math.cos(a) * 52, 64 + Math.sin(a) * 52); } g.closePath(); g.fillStyle = 'rgba(255,255,255,.22)'; g.fill(); g.strokeStyle = 'rgba(255,255,255,.5)'; g.lineWidth = 3; g.stroke(); });
  const els = [
    { t: 0, tex: soft, size: 0.5, a: 0.55, c: [1, 0.9, 0.7] }, { t: 0, tex: soft, size: 0.14, a: 0.9, c: [1, 1, 0.95] },
    { t: 0.4, tex: hex, size: 0.045, a: 0.28, c: [1, 0.8, 0.5] }, { t: 0.7, tex: ring, size: 0.12, a: 0.3, c: [0.6, 0.85, 1] },
    { t: 1.0, tex: soft, size: 0.07, a: 0.35, c: [1, 0.75, 0.45] }, { t: 1.35, tex: hex, size: 0.09, a: 0.2, c: [0.6, 1, 0.8] },
    { t: 1.75, tex: ring, size: 0.24, a: 0.16, c: [1, 0.7, 0.55] }, { t: 2.1, tex: soft, size: 0.13, a: 0.18, c: [0.7, 0.8, 1] },
  ].map(e => {
    const s = new THREE.Sprite(new THREE.SpriteMaterial({ map: e.tex, color: new THREE.Color().setRGB(...e.c), transparent: true, depthTest: false, depthWrite: false, blending: THREE.AdditiveBlending, fog: false }));
    s.renderOrder = 60; s.visible = false; s.frustumCulled = false; scene.add(s); return { ...e, s };
  });
  const v = new THREE.Vector3(), q = new THREE.Quaternion(), D = 600;
  let level = 0;
  function update(dt, el, open) {
    v.copy(Env.sunDir).applyQuaternion(q.copy(camera.quaternion).invert());
    const tf = Math.tan(camera.fov * Math.PI / 360), nx = v.z < -0.02 ? v.x / -v.z / (tf * camera.aspect) : 9, ny = v.z < -0.02 ? v.y / -v.z / tf : 9;
    const edge = 1 - smooth(0.9, 1.6, Math.max(Math.abs(nx), Math.abs(ny)));
    const want = edge * smooth(-1.5, 3, el) * open * (1 - Env.whiteout) * (Env.raining ? 0.4 : 1);
    level += (want - level) * (1 - Math.exp(-dt * 6));
    for (const e of els) {
      e.s.visible = level > 0.01;
      if (!e.s.visible) continue;
      const k = 1 - e.t; v.set(nx * k * tf * camera.aspect, ny * k * tf, -1).normalize().multiplyScalar(D).applyQuaternion(camera.quaternion).add(camera.position);
      e.s.position.copy(v); e.s.scale.setScalar(e.size * 2 * D * tf);
      e.s.material.opacity = Math.min(1, e.a * level * (e.t === 0 ? 1 : 0.5 + 0.5 * Math.min(1, Math.hypot(nx, ny))));
    }
  }
  return { update };
})();

let flashTimer = 5;
function updateEnv(dt, camAlt, groundAlt) {
  Env.time = (Env.time + dt / 3600 + 24) % 24;
  updateSun(Frame.lat);
  const W = Env.W, el = Env.sunEl, wf = Env.windDir * DEG;
  Env.wind.set(-Math.sin(wf) * Env.windSpeed, 0, Math.cos(wf) * Env.windSpeed); // the clouds, rain and snow drift with the wind
  skyColors(el, skyMat.uniforms.zenith.value, skyMat.uniforms.horizon.value, skyMat.uniforms.sunColor.value);
  // clouds grey the sky; above the layer it is clear again
  const above = W.layer && camAlt > Env.cloudBase + W.thick * 0.6;
  const gray = above ? 0.05 : W.gray;
  const dim = 1 - gray * 0.55;
  tmpC.setRGB(0.5, 0.52, 0.55).multiplyScalar(clamp((el + 8) / 30, 0.05, 1));
  skyMat.uniforms.zenith.value.lerp(tmpC, gray * 0.8).multiplyScalar(dim);
  skyMat.uniforms.horizon.value.lerp(tmpC, gray * 0.7).multiplyScalar(dim);
  if (W.tint && !above) { // blowing dust colours the light
    const k = (1 - smooth(300, 2600, camAlt - groundAlt)) * 0.85, lit = clamp((el + 8) / 30, 0.04, 1);
    tmpC.setRGB(...W.tint).multiplyScalar(lit); skyMat.uniforms.horizon.value.lerp(tmpC, k); skyMat.uniforms.zenith.value.lerp(tmpC, k * 0.8);
  }
  skyMat.uniforms.cover.value = above ? 0 : W.layer ? 0.9 : W.cover * 0.3;
  skyMat.uniforms.sunDir.value.copy(Env.sunDir);
  skyMat.uniforms.moonDir.value.set(-Env.sunDir.x + 0.28, -Env.sunDir.y * 0.9 + 0.12, -Env.sunDir.z + 0.2).normalize();
  skyMat.uniforms.night.value = Env.night = smooth(-4, -14, el);
  skyMat.uniforms.dip.value = Math.sqrt(2 * Math.max(camAlt, 0) / R_EARTH);
  // lightning
  if (Env.weather === 'storm') { flashTimer -= dt; if (flashTimer < 0) { flashTimer = 4 + Math.random() * 14; Env.flash = 1; Events.emit('lightning'); } }
  Env.flash = Math.max(0, Env.flash - dt * 3.5);
  const flash = Env.flash > 0.3 ? Env.flash : Env.flash * 0.2;
  skyMat.uniforms.horizon.value.addScalar(flash * 0.4);
  // lights
  const day = smooth(-6, 10, el), sunLow = smooth(0, 25, el);
  const shade = above ? 1 : (W.layer ? 0.35 : 1 - W.cover * 0.35);
  sunLight.position.copy(Env.sunDir);
  sunLight.color.copy(skyMat.uniforms.sunColor.value);
  sunLight.intensity = 2.4 * day * (0.5 + 0.5 * sunLow) * shade;
  hemi.color.copy(skyMat.uniforms.zenith.value).lerp(tmpC2.setRGB(1, 1, 1), 0.45);
  hemi.groundColor.setRGB(0.25, 0.22, 0.18);
  hemi.intensity = 0.06 + 1.25 * day * (W.layer && !above ? 1.1 : 1) + flash * 2;
  // haze: thinner higher up, and a ground fog for the fog preset
  const agl = camAlt - groundAlt;
  let vis = W.vis * Math.pow(1 + Math.max(camAlt - Env.baseElev, 0) / 2500, 1.1);
  if (W.fogTop) vis = lerp(W.vis, 60e3, smooth(W.fogTop * 0.6, W.fogTop * 1.6, agl));
  if (W.layer && !above && camAlt > Env.cloudBase - 50) vis = Math.min(vis, 300);
  // inside a cloud puff: white-out
  let wo = 0;
  const cp = camera.position;
  for (const g of clouds.children) {
    const dx = cp.x - g.position.x, dz = cp.z - g.position.z;
    if (Math.abs(dx) > 1500 || Math.abs(dz) > 1500) continue;
    for (const s of g.children) {
      const d = Math.hypot(dx - s.position.x, cp.y - g.position.y - s.position.y, dz - s.position.z);
      if (d < s.userData.r) wo = Math.max(wo, 1 - d / s.userData.r);
    }
  }
  if (W.layer && Math.abs(camAlt - (Env.cloudBase + W.thick * 0.3)) < W.thick * 0.3) wo = Math.max(wo, 0.9);
  Env.whiteout = lerp(Env.whiteout, wo, 1 - Math.exp(-dt * 4));
  vis = lerp(Math.min(vis, 230e3), 60, smooth(0, 0.8, Env.whiteout));
  scene.fog.density = 2.2 / vis;
  scene.fog.color.copy(skyMat.uniforms.horizon.value).lerp(tmpC2.setRGB(0.75, 0.77, 0.8).multiplyScalar(0.2 + 0.8 * day), smooth(0, 0.6, Env.whiteout));
  // cloud colours follow the light
  const cc = tmpC.copy(skyMat.uniforms.sunColor.value).multiplyScalar(0.55 * day + 0.04).add(tmpC2.copy(skyMat.uniforms.zenith.value).multiplyScalar(0.4));
  if (W.layer) cc.multiplyScalar(0.7);
  for (const m of cloudMats) m.color.copy(cc).addScalar(flash * 0.5);
  layer.material.color.copy(cc).multiplyScalar(above ? 1.3 : 0.7).addScalar(flash * 0.5);
  layer.position.set(cp.x, Env.cloudBase + W.thick * 0.3, cp.z);
  layer.material.map.offset.set(cp.x / 70000 * 20, -cp.z / 70000 * 20);
  // drift and wrap the clouds around the camera
  for (const g of clouds.children) {
    g.position.x += Env.wind.x * dt; g.position.z += Env.wind.z * dt;
    if (g.position.x - cp.x > CLOUD_SPAN) g.position.x -= 2 * CLOUD_SPAN; else if (cp.x - g.position.x > CLOUD_SPAN) g.position.x += 2 * CLOUD_SPAN;
    if (g.position.z - cp.z > CLOUD_SPAN) g.position.z -= 2 * CLOUD_SPAN; else if (cp.z - g.position.z > CLOUD_SPAN) g.position.z += 2 * CLOUD_SPAN;
  }
  Env.raining = W.rain > 0 && camAlt < Env.cloudBase;
  camGeoAlt = camAlt; updateFalling(dt, cp, W, day);
  GroundFx.time.value = (GroundFx.time.value + dt) % 3600; GroundFx.sun.value.copy(Env.sunDir);
  GroundFx.sunC.value.copy(sunLight.color).multiplyScalar(sunLight.intensity * 0.8); GroundFx.sky.value.copy(skyMat.uniforms.zenith.value).lerp(skyMat.uniforms.horizon.value, 0.45);
  sky.position.copy(cp);
  Flare.update(dt, el, 1 - skyMat.uniforms.cover.value);
}

// wind at a height, with gusts and turbulence (m/s, in the local frame)
const windTmp = new THREE.Vector3();
function windAt(alt, agl, t, out = windTmp) {
  const k = Env.windSpeed * Math.min(2.2, 0.55 + 0.45 * Math.log10(Math.max(agl, 3)) + alt / 6000);
  const from = Env.windDir * DEG;
  out.set(-Math.sin(from) * k, 0, Math.cos(from) * k); // blows from windDir toward the opposite side
  const g = Env.gust * Env.windSpeed * (Math.sin(t * 0.7) * 0.5 + Math.sin(t * 1.9 + 1) * 0.3 + Math.sin(t * 0.23 + 2) * 0.4);
  out.x *= 1 + g / Math.max(1, Env.windSpeed) * 0.32; out.z *= 1 + g / Math.max(1, Env.windSpeed) * 0.32;
  const tu = Env.turb * (agl < 600 ? 1 : 0.5) * (Env.whiteout > 0.3 ? 2 : 1) * 1.6;
  if (tu > 0) {
    out.x += (vnoise(t * 1.3, 3.1) - 0.5) * 2 * tu;
    out.y += (vnoise(t * 1.7, 9.4) - 0.5) * 2 * tu;
    out.z += (vnoise(t * 1.1, 17.2) - 0.5) * 2 * tu;
  }
  return out;
}
