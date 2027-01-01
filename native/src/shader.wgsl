struct Scene {
  view_proj: mat4x4<f32>,
  shadow: array<mat4x4<f32>, 2>,
  right: vec4<f32>, up: vec4<f32>, fwd: vec4<f32>,
  sun: vec4<f32>,        // direction, strength
  sun_col: vec4<f32>,    // colour, how much of the disc shows
  zenith: vec4<f32>,     // colour, stars
  horizon: vec4<f32>,    // colour, high thin cloud
  ambient: vec4<f32>,    // colour, lightning
  ground_amb: vec4<f32>, // colour, wetness
  fog: vec4<f32>,        // density, night, time, snow on the ground
  moon: vec4<f32>,       // direction, strength of the shadows
  cam: vec4<f32>,        // height of the camera, drift of the high cloud (2), lamps
  layer: vec4<f32>,      // fog on the ground: how deep the camera is under its top (m), density
};
struct Obj { model: mat4x4<f32>, uv_rect: vec4<f32>, tint: vec4<f32>, extra: vec4<f32> };
@group(0) @binding(0) var<uniform> S: Scene;
@group(0) @binding(1) var mats: texture_2d_array<f32>;
@group(0) @binding(2) var rep: sampler;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;
@group(2) @binding(0) var<uniform> O: Obj;
@group(3) @binding(0) var shadow_tex: texture_depth_2d_array;
@group(3) @binding(1) var shadow_samp: sampler_comparison;

const DETAIL: i32 = 0;
const LEAF: i32 = 3;
const NEEDLE: i32 = 4;
const CONCRETE: i32 = 15;
const LETTERS: i32 = 17;
const ROAD: i32 = 20;

fn hash21(p: vec2<f32>) -> f32 { return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453); }
fn hash11(p: f32) -> f32 { return fract(sin(p * 91.345) * 47453.5453); }
fn enc(c: vec3<f32>) -> vec3<f32> {
  let m = c / (1.0 + max(c - vec3<f32>(0.85), vec3<f32>(0.0)) * 0.8);
  return pow(clamp(m, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2));
}
fn lin(c: vec3<f32>) -> vec3<f32> { return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2)); }
fn lum(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.3, 0.55, 0.15)); }

// ---------- light, haze, shadows ----------
fn sky_col(d: vec3<f32>) -> vec3<f32> {
  let e = d.y;
  let t = pow(clamp(e, 0.0, 1.0), 0.45);
  var c = mix(S.horizon.rgb, S.zenith.rgb, t);
  c = mix(c, S.horizon.rgb * 0.75, smoothstep(0.0, -0.1, e));
  let sd = max(dot(d, S.sun.xyz), 0.0);
  let glow = S.sun_col.rgb * S.sun.w;
  c += glow * (pow(sd, 220.0) * 0.30 + pow(sd, 24.0) * 0.12 + pow(sd, 5.0) * 0.08 * (1.0 - clamp(e, 0.0, 1.0))) * (0.25 + 0.75 * S.sun_col.w);
  return c + vec3<f32>(0.5, 0.55, 0.7) * S.ambient.w * 0.6;
}
fn haze_col(d: vec3<f32>) -> vec3<f32> {
  let dh = normalize(vec3<f32>(d.x, 0.02, d.z));
  let sd = max(dot(dh, S.sun.xyz), 0.0);
  return S.horizon.rgb + S.sun_col.rgb * S.sun.w * pow(sd, 6.0) * 0.2 * (0.25 + 0.75 * S.sun_col.w) + vec3<f32>(0.5, 0.55, 0.7) * S.ambient.w * 0.4;
}
// fog on the ground is a layer with a soft top: how much of it lies above a depth
fn fog_sum(d: f32) -> f32 { let t = clamp(d, 0.0, 70.0); return t * t / 140.0 + max(d - 70.0, 0.0); }
// how much haze lies between the camera and a point
fn air(w: vec3<f32>) -> f32 {
  let dist = length(w); var n = dist * S.fog.x;
  if (S.layer.y > 0.0) { let a = S.layer.x; let b = a - w.y; n += dist * S.layer.y * select((fog_sum(a) - fog_sum(b)) / (a - b), clamp(a / 70.0, 0.0, 1.0), abs(a - b) < 1.0); }
  return n;
}
fn haze(c: vec3<f32>, w: vec3<f32>, most: f32) -> vec3<f32> {
  return mix(c, haze_col(w / max(length(w), 1.0)), clamp(1.0 - exp(-air(w)), 0.0, max(most, min(S.layer.y * 1e4, 1.0))));
}
fn shadow_tap(p: vec3<f32>, layer: i32, spread: f32) -> f32 {
  let uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
  if (uv.x < 0.004 || uv.y < 0.004 || uv.x > 0.996 || uv.y > 0.996 || p.z < 0.0 || p.z > 1.0) { return 1.0; }
  let px = spread / f32(textureDimensions(shadow_tex).x);
  var s = 0.0;
  for (var j = -1; j <= 1; j++) { for (var i = -1; i <= 1; i++) { s += textureSampleCompareLevel(shadow_tex, shadow_samp, uv + vec2<f32>(f32(i), f32(j)) * px, layer, p.z); } }
  return s / 9.0;
}
fn sunlit(w: vec3<f32>, n: vec3<f32>) -> f32 {
  if (S.moon.w < 0.01) { return 1.0; }
  let a = (S.shadow[0] * vec4<f32>(w + n * 0.03, 1.0)).xyz;
  let b = (S.shadow[1] * vec4<f32>(w + n * 0.5, 1.0)).xyz;
  let edge = 1.0 - smoothstep(0.75, 0.98, max(abs(b.x), abs(b.y)));
  let l = min(shadow_tap(a, 0, S.cam.x), mix(1.0, shadow_tap(b, 1, 1.0), edge));
  return 1.0 - (1.0 - l) * S.moon.w;
}

// ---------- sky ----------
struct SkyOut { @builtin(position) pos: vec4<f32>, @location(0) ndc: vec2<f32> };
@vertex fn vs_sky(@builtin(vertex_index) i: u32) -> SkyOut {
  var p = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
  var o: SkyOut;
  o.pos = vec4<f32>(p[i], 0.0, 1.0);
  o.ndc = p[i];
  return o;
}
fn stars(d: vec3<f32>) -> vec3<f32> {
  // stars live in cells on the faces of a cube round the viewer
  let a = abs(d);
  var uv: vec2<f32>; var f = 0.0;
  if (a.x >= a.y && a.x >= a.z) { uv = d.yz / a.x; f = 1.0 + step(0.0, d.x); } else if (a.y >= a.z) { uv = d.xz / a.y; f = 3.0 + step(0.0, d.y); } else { uv = d.xy / a.z; f = 5.0 + step(0.0, d.z); }
  var c = vec3<f32>(0.0);
  for (var k = 0; k < 2; k++) {
    let n = select(70.0, 150.0, k == 1);
    let g = uv * n; let id = floor(g) + f * 57.0 + f32(k) * 19.0;
    let h = hash21(id);
    let q = fract(g) - vec2<f32>(0.2 + 0.6 * hash21(id + 5.0), 0.2 + 0.6 * hash21(id + 9.0));
    let b = pow(h, 9.0) * select(1.0, 0.55, k == 1);
    let tw = 0.8 + 0.2 * sin(S.fog.z * (2.0 + h * 4.0) + h * 80.0);
    c += mix(vec3<f32>(1.0, 0.82, 0.65), vec3<f32>(0.72, 0.84, 1.0), hash21(id + 2.0)) * b * tw * (1.0 - smoothstep(0.0, select(0.10, 0.2, k == 1), length(q))) * 1.6;
  }
  return c;
}
@fragment fn fs_sky(i: SkyOut) -> @location(0) vec4<f32> {
  let d = normalize(S.fwd.xyz + S.right.xyz * (i.ndc.x * S.right.w) + S.up.xyz * (i.ndc.y * S.up.w));
  var c = sky_col(d);
  let up = smoothstep(0.0, 0.16, d.y);
  // the Milky Way: a rough band across the sky
  let band = normalize(vec3<f32>(0.45, 0.62, -0.64));
  let along = d.xz * 1.3 + d.y * 0.7;
  let mw = textureSampleLevel(mats, rep, along * 0.32, DETAIL, 0.0).r;
  let mf = textureSampleLevel(mats, rep, along * 1.4, DETAIL, 0.0).r;
  let bd = abs(dot(d, band));
  if (S.zenith.w > 0.01 && d.y > 0.0) {
    c += stars(d) * S.zenith.w * up;
    let milk = exp(-bd * bd * 26.0) * (0.35 + 0.9 * mw) * smoothstep(0.25, 0.7, mf + 0.25 * mw);
    c += vec3<f32>(0.052, 0.056, 0.078) * milk * S.zenith.w * up;
  }
  // the moon, a ball lit by the sun
  let m = S.moon.xyz;
  let md = dot(d, m);
  if (m.y > -0.05 && md > 0.999) {
    let R = 0.0105;
    let r = normalize(cross(m, vec3<f32>(0.0, 1.0, 0.01))); let u = cross(r, m);
    let q = vec2<f32>(dot(d, r), dot(d, u)) / R;
    let rr = dot(q, q);
    if (rr < 1.0) {
      let n = r * q.x + u * q.y - m * sqrt(1.0 - rr);
      let lit = smoothstep(-0.05, 0.25, dot(n, S.sun.xyz));
      let mare = textureSampleLevel(mats, rep, q * 0.16 + 0.3, DETAIL, 1.0).r;
      c = mix(c, vec3<f32>(0.95, 0.93, 0.86) * (0.55 + 0.75 * smoothstep(0.3, 0.6, mare)), lit * (0.35 + 0.65 * S.fog.y) * smoothstep(1.0, 0.9, rr) * S.cam.w);
    }
    c += vec3<f32>(0.5, 0.55, 0.7) * exp(-max(rr - 1.0, 0.0) * 0.12) * 0.05 * S.fog.y * S.cam.w;
  }
  // the sun
  let sd = max(dot(d, S.sun.xyz), 0.0);
  c += S.sun_col.rgb * S.sun.w * S.sun_col.w * (smoothstep(0.99996, 0.999975, sd) * 26.0 + pow(sd, 1800.0) * 1.4);
  // thin high cloud, streaked by the wind
  if (d.y > 0.015 && S.horizon.w > 0.01) {
    let q = d.xz / (d.y + 0.09) * 0.11 + S.cam.yz;
    let n1 = textureSampleLevel(mats, rep, q * vec2<f32>(0.35, 1.0), DETAIL, 0.0).r;
    let n2 = textureSampleLevel(mats, rep, q * vec2<f32>(1.3, 3.4) + 0.4, DETAIL, 0.0).r;
    let k = smoothstep(0.50, 0.82, n1 * 0.7 + n2 * 0.38) * S.horizon.w * smoothstep(0.015, 0.2, d.y);
    let cc = S.sun_col.rgb * S.sun.w * (0.62 + 0.8 * pow(sd, 12.0)) + S.ambient.rgb * 0.75;
    c = mix(c, cc, k * 0.62);
  }
  // the sky through fog on the ground: looking up you see out of it, looking down you see its top
  if (S.layer.y > 0.0) { c = mix(c, haze_col(d), 1.0 - exp(-air(d * min(30000.0, (abs(S.layer.x) + 90.0) / max(abs(d.y), 0.003))))); }
  return vec4<f32>(enc(c), 1.0);
}

// ---------- terrain ----------
struct TIn { @location(0) pos: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) nrm: vec3<f32>, @location(3) misc: vec2<f32> };
struct TOut { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) nrm: vec3<f32>, @location(2) world: vec3<f32>, @location(3) grid: vec2<f32>, @location(4) misc: vec2<f32> };
@vertex fn vs_terrain(v: TIn) -> TOut {
  var o: TOut;
  let w = (O.model * vec4<f32>(v.pos, 1.0)).xyz;
  o.clip = S.view_proj * vec4<f32>(w, 1.0);
  o.uv = O.uv_rect.xy + v.uv * O.uv_rect.zw;
  o.nrm = (O.model * vec4<f32>(v.nrm, 0.0)).xyz;
  o.world = w;
  o.grid = O.extra.xy + v.uv * O.extra.z;
  o.misc = v.misc;
  return o;
}
// slope of the water: two sets of ripples moving across each other
fn waves(g: vec2<f32>, k: f32, dir: vec2<f32>, e: f32, dx: vec2<f32>, dy: vec2<f32>) -> vec2<f32> {
  let p = g * k + dir * S.fog.z;
  let a = textureSampleGrad(mats, rep, p, DETAIL, dx * k, dy * k).a;
  let b = textureSampleGrad(mats, rep, p + vec2<f32>(e, 0.0), DETAIL, dx * k, dy * k).a;
  let c = textureSampleGrad(mats, rep, p + vec2<f32>(0.0, e), DETAIL, dx * k, dy * k).a;
  return vec2<f32>(b - a, c - a);
}
@fragment fn fs_terrain(i: TOut) -> @location(0) vec4<f32> {
  let photo0 = textureSample(tex, samp, i.uv).rgb;
  let photo = max(mix(vec3<f32>(lum(photo0)), photo0, 1.08), vec3<f32>(0.0)) * 1.46 / (1.0 + 1.25 * lum(photo0)); // pale fields and deserts keep their colour in full sun
  // two looks at the fine texture, turned against each other so that no pattern repeats
  let d1a = textureSample(mats, rep, i.grid * 384.0, DETAIL);
  let d1b = textureSample(mats, rep, vec2<f32>(i.grid.x * 0.8 - i.grid.y * 0.6, i.grid.x * 0.6 + i.grid.y * 0.8) * 130.0, DETAIL);
  let d1 = d1a * 0.5 + d1b * 0.5;
  let d2 = textureSample(mats, rep, i.grid * 61.0, DETAIL);
  let d3 = textureSample(mats, rep, i.grid * 7.0, DETAIL);
  let gx = dpdx(i.grid); let gy = dpdy(i.grid);
  let dist = length(i.world);
  let v = -i.world / max(dist, 0.01);
  var n = normalize(i.nrm);
  let s = pow(photo0, vec3<f32>(1.0 / 2.2));
  let night = S.fog.y;

  // water: level ground that is dark or blue on the photo
  let blue = smoothstep(0.015, 0.07, s.b - s.r) * smoothstep(-0.05, 0.0, s.b - s.g + 0.02);
  let dark = 1.0 - smoothstep(0.16, 0.30, lum(s));
  var water = smoothstep(0.55, 0.9, i.misc.x) * clamp(max(blue, dark * smoothstep(-0.03, 0.02, s.b - s.r)), 0.0, 1.0) * (1.0 - smoothstep(0.42, 0.58, s.r));
  water = clamp(water * 1.3, 0.0, 1.0);

  // detail between the pixels of the photo: grass, soil and rock
  let veg = smoothstep(0.0, 0.07, s.g - 0.5 * (s.r + s.b));
  let steep = smoothstep(0.72, 0.88, 1.0 - n.y + 0.45 * smoothstep(1900.0, 2700.0, i.misc.y) * (1.0 - veg) + 0.4);
  let near = 1.0 - smoothstep(50.0, 260.0, dist);
  let mid = 1.0 - smoothstep(500.0, 3200.0, dist);
  let far = (1.0 - smoothstep(5000.0, 16000.0, dist)) * (1.0 - smoothstep(20.0, 60.0, O.extra.z));
  let f1 = mix(mix(d1.r, d1.g, veg), d1.b, steep) - 0.5;
  let f2 = mix(mix(d2.r, d2.g, veg * 0.6), d2.b, steep) - 0.5;
  let f3 = d3.r - 0.5;
  var k = 1.0 + f1 * 0.95 * near + f2 * 0.62 * mid + f3 * 0.5 * far;
  var alb = photo * max(k, 0.15);
  alb *= mix(vec3<f32>(1.0), vec3<f32>(1.06, 1.0, 0.86), clamp((d3.g - 0.4) * 2.0 + f2, -1.0, 1.0) * 0.5 * far * veg);
  // bumps from the same detail (only close by)
  let hx = dpdx(f1); let hy = dpdy(f1); let wx = dpdx(i.world); let wy = dpdy(i.world);
  if (near > 0.01) {
    let r1 = cross(wy, n); let r2 = cross(n, wx); let det = dot(wx, r1);
    n = normalize(n - (r1 * hx + r2 * hy) * sign(det) / max(abs(det), 1e-6) * 0.10 * near);
  }
  // snow lies on what is not steep
  let snow = clamp(S.fog.w * smoothstep(0.45, 0.8, n.y + (d2.r - 0.5) * 0.5) * (0.82 + 0.5 * (d3.r - 0.3)), 0.0, 1.0) * (1.0 - water);
  alb = mix(alb, vec3<f32>(0.80, 0.84, 0.90) * (0.9 + 0.25 * f1 * near + 0.2 * f2 * mid), snow);
  alb *= 1.0 - 0.28 * S.ground_amb.w * (1.0 - snow);

  let lit = sunlit(i.world, n);
  let flat_l = max(S.sun.y, 0.0);
  let ndl = mix(flat_l, max(dot(n, S.sun.xyz), 0.0), 0.62) * lit;
  let hemi = mix(S.ground_amb.rgb, S.ambient.rgb, n.y * 0.5 + 0.5) + vec3<f32>(S.ambient.w * 0.5);
  var c = alb * (hemi + S.sun_col.rgb * S.sun.w * ndl * 0.85);

  if (water > 0.01) {
    let calm = 1.0 / (1.0 + dist * 0.0016);
    let w1 = waves(i.grid, 24.0, vec2<f32>(0.010, 0.006), 0.012, gx, gy);
    let w2 = waves(i.grid, 131.0, vec2<f32>(-0.025, 0.021), 0.012, gx, gy);
    let sl = (w1 * 0.9 + w2 * 0.8) * calm * (0.7 + S.ground_amb.w);
    let wn = normalize(vec3<f32>(-sl.x, 1.0, -sl.y));
    var r = reflect(-v, wn); r.y = abs(r.y) + 0.02; r = normalize(r);
    let fres = 0.025 + 0.85 * pow(1.0 - max(dot(v, wn), 0.0), 5.0);
    let deep = photo0 * 0.6 + vec3<f32>(0.004, 0.02, 0.03);
    var wc = deep * (S.ambient.rgb * 1.3 + S.sun_col.rgb * S.sun.w * flat_l * 0.6 * (0.6 + 0.4 * lit));
    wc = mix(wc, sky_col(r), fres);
    let sharp = mix(420.0, 45.0, clamp(dist / 9000.0, 0.0, 1.0));
    let spark = pow(max(dot(r, S.sun.xyz), 0.0), sharp) * mix(5.0, 0.75, clamp(dist / 9000.0, 0.0, 1.0));
    wc += S.sun_col.rgb * S.sun.w * S.sun_col.w * spark * lit;
    let ms = pow(max(dot(r, S.moon.xyz), 0.0), 120.0) * night * S.cam.w * 0.35;
    wc += vec3<f32>(0.6, 0.66, 0.8) * ms;
    let foam = smoothstep(0.66, 0.78, d2.a * 0.6 + d1.a * 0.4) * near * 0.35;
    wc += (S.ambient.rgb + S.sun_col.rgb * S.sun.w * flat_l) * foam * 0.4;
    c = mix(c, wc, water);
  }
  // towns light up at night: grey, level, not too high
  if (night > 0.02 && water < 0.5) {
    let sat = max(s.r, max(s.g, s.b)) - min(s.r, min(s.g, s.b));
    let town = (1.0 - smoothstep(0.03, 0.10, sat)) * smoothstep(0.26, 0.36, lum(s)) * (1.0 - smoothstep(0.62, 0.75, lum(s))) * smoothstep(0.93, 0.985, i.nrm.y) * (1.0 - smoothstep(1500.0, 2100.0, i.misc.y)) * (1.0 - S.fog.w * 0.4);
    let cell = i.grid * 46.0; let id = floor(cell); let q = fract(cell) - vec2<f32>(0.3 + 0.4 * hash21(id), 0.3 + 0.4 * hash21(id + 7.0));
    let on = step(0.45, hash21(id + 3.0));
    let pt = on * (exp(-dot(q, q) * 160.0) * 2.2 + exp(-dot(q, q) * 14.0) * 0.16);
    let lamp = mix(pt, 0.11, smoothstep(1800.0, 6000.0, dist));
    c += mix(vec3<f32>(1.0, 0.62, 0.28), vec3<f32>(0.9, 0.92, 1.0), step(0.8, hash21(id + 11.0))) * lamp * town * night * 1.3;
  }
  return vec4<f32>(enc(haze(c, i.world, 0.985)), 1.0);
}

// ---------- runways ----------
@vertex fn vs_runway(v: TIn) -> TOut {
  var o: TOut;
  var w = (O.model * vec4<f32>(v.pos, 1.0)).xyz;
  o.world = w;
  let d = length(w);
  w = w - normalize(w) * (0.03 + 0.0011 * d + 0.0000003 * d * d);
  o.clip = S.view_proj * vec4<f32>(w, 1.0);
  o.uv = v.uv;
  o.nrm = vec3<f32>(0.0, 1.0, 0.0);
  o.grid = v.uv;
  o.misc = v.misc;
  return o;
}
fn box1(x: f32, a: f32, b: f32, w: f32) -> f32 { return smoothstep(a - w, a + w, x) * (1.0 - smoothstep(b - w, b + w, x)); }
// a letter of the letter sheet, p = 0..1 across and up
fn glyph(ch: f32, p: vec2<f32>, lod: f32) -> f32 {
  if (p.x < 0.0 || p.y < 0.0 || p.x > 1.0 || p.y > 1.0 || ch < 0.0) { return 0.0; }
  let col = ch - floor(ch / 8.0) * 8.0; let row = floor(ch / 8.0);
  return textureSampleLevel(mats, rep, vec2<f32>((col + p.x) / 8.0, (row + 1.0 - p.y) / 5.0), LETTERS, lod).a;
}
// the number at one end: e metres from the threshold, x metres to the right
fn number_at(code: f32, e: f32, x: f32, lod: f32) -> f32 {
  let suf = floor(code / 40.0); let num = code - suf * 40.0;
  var y0 = 42.0; var a = 0.0;
  if (suf > 0.5) {
    var ch = 21.0; if (suf > 1.5) { ch = 12.0; } if (suf > 2.5) { ch = 27.0; } // L, C, R
    a = glyph(ch, vec2<f32>((x + 3.0) / 6.0, (e - 42.0) / 15.0), lod);
    y0 = 63.0;
  }
  let t = floor(num / 10.0); let o = num - t * 10.0;
  if (t > 0.5) { return max(a, max(glyph(t, vec2<f32>((x + 6.6) / 6.0, (e - y0) / 18.0), lod), glyph(o, vec2<f32>((x - 0.6) / 6.0, (e - y0) / 18.0), lod))); }
  return max(a, max(glyph(0.0, vec2<f32>((x + 6.6) / 6.0, (e - y0) / 18.0), lod), glyph(o, vec2<f32>((x - 0.6) / 6.0, (e - y0) / 18.0), lod)));
}
@fragment fn fs_runway(i: TOut) -> @location(0) vec4<f32> {
  let len = O.extra.x; let wid = O.extra.y;
  let al = i.uv.x; let cr = i.uv.y;
  let e = len * 0.5 - abs(al);
  let ac = abs(cr);
  let fw = fwidth(i.uv);
  let w = clamp(max(fw.x, fw.y) * 0.5, 0.03, 0.6);
  let wa = clamp(fw.x * 0.5, 0.03, 4.0); let wc = clamp(fw.y * 0.5, 0.02, 1.2);
  let slab = textureSample(mats, rep, i.uv / vec2<f32>(37.0, 37.0), CONCRETE).r;
  let fine = textureSample(mats, rep, i.uv / 3.1, DETAIL);
  let big = textureSample(mats, rep, i.uv / 71.0, DETAIL);
  let dist = length(i.world);
  let near = 1.0 - smoothstep(60.0, 400.0, dist);
  let grass = O.uv_rect.x > 0.5;
  var c = vec3<f32>(0.0); var paint = 0.0;
  if (grass) {
    c = mix(vec3<f32>(0.10, 0.16, 0.045), vec3<f32>(0.16, 0.2, 0.07), big.r) * (0.75 + 0.6 * fine.g) * (0.92 + 0.16 * step(0.5, fract(cr / 9.0)));
    let worn = exp(-cr * cr / 14.0) * smoothstep(0.35, 0.6, big.r) * 0.6; c = mix(c, vec3<f32>(0.21, 0.17, 0.10) * (0.7 + 0.6 * fine.r), worn);
    paint = box1(ac, wid * 0.5 - 1.6, wid * 0.5 - 0.6, wc) * step(fract(al / 60.0), 0.05);
  } else {
    let seamx = 1.0 - smoothstep(0.03, 0.05 + wc, abs(fract(cr / 7.5 + 0.5) - 0.5) * 7.5);
    let seamy = 1.0 - smoothstep(0.03, 0.05 + wa, abs(fract(al / 37.0 + 0.5) - 0.5) * 37.0);
    let patch_ = step(0.86, hash21(floor(i.uv / vec2<f32>(37.0, 7.5) + 0.5)));
    c = vec3<f32>(0.072, 0.073, 0.078) * (0.68 + 0.62 * slab) * (0.8 + 0.4 * big.r) * (1.0 + (fine.r - 0.5) * 0.55 * near) * (1.0 - 0.25 * patch_);
    c *= 1.0 - 0.45 * max(seamx, seamy) * (0.35 + 0.65 * near);
    // black rubber where the wheels touch down
    let streak = 0.55 + 0.6 * textureSample(mats, rep, vec2<f32>(al / 260.0, cr / 5.0), DETAIL).r;
    let rub = box1(e, 90.0, 900.0, 90.0) * (exp(-pow((ac - 4.2) / 2.0, 2.0)) + 0.35 * exp(-cr * cr / 40.0)) * streak;
    c *= 1.0 - 0.72 * clamp(rub, 0.0, 1.0);
    // paint: edges, centreline, threshold bars, touchdown marks, aiming point, numbers
    paint = box1(ac, wid * 0.5 - 1.5, wid * 0.5 - 0.6, wc) * step(2.0, e);
    paint = max(paint, (1.0 - smoothstep(0.42, 0.42 + wc, ac)) * step(78.0, e) * box1(fract((al + len * 0.5) / 50.0) * 50.0, 4.0, 34.0, wa));
    let bw = 1.8; let bx = fract(ac / (bw * 2.0)) * bw * 2.0;
    paint = max(paint, box1(e, 6.0, 36.0, wa) * box1(bx, 0.5, 0.5 + bw, wc) * step(ac, wid * 0.5 - 2.4) * step(1.0, ac));
    if (len > 900.0) {
      paint = max(paint, box1(e, 300.0, 345.0, wa) * box1(ac, 5.0, min(11.0, wid * 0.5 - 4.0), wc));
      let tz = fract((ac - 5.0) / 3.0) * 3.0; let n3 = select(select(1.0, 2.0, e < 400.0), 3.0, e < 200.0);
      paint = max(paint, (box1(e, 150.0, 172.0, wa) + box1(e, 450.0, 472.0, wa) * step(1500.0, len) + box1(e, 600.0, 622.0, wa) * step(2000.0, len)) * box1(tz, 0.1, 1.9, wc) * step(5.0, ac) * step(ac, 5.0 + 3.0 * n3) * step(ac, wid * 0.5 - 2.0));
    }
    let lod = log2(max(min(fw.x * 3.0, fw.y * 9.0), 0.1)) + 1.0;
    if (e > 40.0 && e < 90.0 && wid > 16.0) { paint = max(paint, number_at(select(O.extra.w, O.extra.z, al < 0.0), e, select(-cr, cr, al < 0.0), max(lod, 0.0))); }
    paint *= 0.72 + 0.4 * slab - 0.5 * clamp(rub, 0.0, 1.0) * 0.6;
  }
  c = mix(c, vec3<f32>(0.66, 0.66, 0.63), clamp(paint, 0.0, 1.0) * 0.92);
  let snow = S.fog.w * smoothstep(0.42, 0.62, big.r * 0.7 + fine.r * 0.3) * select(0.55, 0.95, grass) * smoothstep(wid * 0.12, wid * 0.5, ac + wid * 0.1);
  c = mix(c, vec3<f32>(0.8, 0.84, 0.9), snow);
  let wet = S.ground_amb.w;
  c *= 1.0 - 0.4 * wet;
  let lit = sunlit(i.world, vec3<f32>(0.0, 1.0, 0.0));
  c = c * (S.ambient.rgb * 1.15 + vec3<f32>(S.ambient.w * 0.5) + S.sun_col.rgb * S.sun.w * max(S.sun.y, 0.0) * 0.95 * lit);
  // the sheen of tarmac against the light, and of puddles
  let v = -i.world / max(dist, 0.01);
  let r = normalize(vec3<f32>(-v.x, abs(v.y) + 0.01, -v.z));
  let fr = pow(1.0 - clamp(v.y, 0.0, 1.0), 5.0);
  let pool = wet * smoothstep(0.40, 0.55, big.r) * select(1.0, 0.2, grass);
  c = mix(c, sky_col(r), clamp(fr * (0.10 + 0.7 * pool) + 0.06 * pool, 0.0, 0.8) * (1.0 - snow));
  return vec4<f32>(enc(haze(c, i.world, 0.985)), 1.0);
}

// ---------- planes ----------
struct PIn { @location(0) pos: vec3<f32>, @location(1) nrm: vec3<f32>, @location(2) uv: vec2<f32>, @location(3) col: vec4<f32> };
struct POut { @builtin(position) clip: vec4<f32>, @location(0) nrm: vec3<f32>, @location(1) col: vec4<f32>, @location(2) world: vec3<f32>, @location(3) uv: vec2<f32> };
@vertex fn vs_plane(v: PIn) -> POut {
  var o: POut;
  let w = (O.model * vec4<f32>(v.pos, 1.0)).xyz;
  o.clip = S.view_proj * vec4<f32>(w, 1.0);
  o.nrm = (O.model * vec4<f32>(v.nrm, 0.0)).xyz;
  o.col = v.col; o.uv = v.uv;
  o.world = w;
  return o;
}
@fragment fn fs_plane(i: POut) -> @location(0) vec4<f32> {
  let skin = textureSample(tex, samp, i.uv);
  let base = lin(i.col.rgb * O.tint.rgb) * skin.rgb;
  let night = S.fog.y;
  let v = normalize(-i.world);
  var n = normalize(i.nrm);
  if (dot(n, v) < 0.0) { n = -n; }
  if (i.col.a > 1.9) { return vec4<f32>(enc(base * 2.2 * O.tint.a), 1.0); }
  let metal = step(1.2, i.col.a);
  let glass = 1.0 - smoothstep(0.35, 0.75, abs(skin.a - 0.5) * 2.0);
  let window = 1.0 - smoothstep(0.1, 0.3, skin.a);
  var shin = mix(i.col.a, 0.9, metal);
  shin = mix(shin, 1.0, max(glass, window));
  let l = S.sun.xyz;
  let lit = sunlit(i.world, n);
  let ndl = max(dot(n, l), 0.0) * lit;
  let hemi = mix(S.ground_amb.rgb * 1.25, S.ambient.rgb * 1.2, n.y * 0.5 + 0.5) + vec3<f32>(S.ambient.w * 0.5);
  let h = normalize(l + v);
  let nh = max(dot(n, h), 0.0);
  let spec = (pow(nh, mix(40.0, 420.0, shin)) * mix(0.25, 3.2, shin) + pow(nh, 18.0) * 0.12) * shin * step(0.001, ndl) * lit;
  let nv = max(dot(n, v), 0.0);
  let fres = pow(1.0 - nv, 5.0);
  var r = reflect(-v, n);
  let ground = S.horizon.rgb * 0.18 + vec3<f32>(0.05, 0.06, 0.035) * (S.sun.w * max(S.sun.y, 0.0) + S.ambient.rgb);
  let env = select(mix(S.horizon.rgb, ground, smoothstep(0.0, -0.35, r.y)), sky_col(normalize(vec3<f32>(r.x, max(r.y, 0.0), r.z))), r.y > 0.0);
  var c = base * (hemi + S.sun_col.rgb * S.sun.w * ndl * 0.92);
  let refl = mix(mix(0.03, 1.0, fres) * shin * 0.8, 0.55 + 0.4 * fres, metal);
  c = mix(c, env * mix(vec3<f32>(1.0), base * 1.7, metal), clamp(mix(refl, 0.12 + 0.8 * fres, max(glass, window)), 0.0, 1.0) * mix(0.75, 1.0, S.sun_col.w));
  c += S.sun_col.rgb * S.sun.w * S.sun_col.w * spec;
  c += vec3<f32>(1.0, 0.78, 0.46) * window * night * 0.85 + vec3<f32>(0.10, 0.12, 0.10) * glass * night * 0.4;
  c = mix(c, vec3<f32>(0.85, 0.88, 0.92) * (hemi + S.sun_col.rgb * S.sun.w * ndl), O.uv_rect.x * smoothstep(0.5, 0.95, n.y) * 0.8);
  return vec4<f32>(enc(haze(c, i.world, 0.95)), 1.0);
}
@fragment fn fs_disc(i: POut) -> @location(0) vec4<f32> {
  let l = S.ambient.rgb * 1.5 + S.sun_col.rgb * S.sun.w;
  return vec4<f32>(enc(lin(i.col.rgb) * l), i.col.a * O.tint.a);
}
@fragment fn fs_glass(i: POut) -> @location(0) vec4<f32> {
  let v = normalize(-i.world); var n = normalize(i.nrm); if (dot(n, v) < 0.0) { n = -n; }
  let r = reflect(-v, n); let f = 0.05 + 0.8 * pow(1.0 - max(dot(n, v), 0.0), 3.5);
  let sp = pow(max(dot(n, normalize(S.sun.xyz + v)), 0.0), 300.0) * S.sun.w * S.sun_col.w;
  let a = clamp(f + i.col.a + sp, 0.0, 1.0);
  let c = mix(lin(i.col.rgb) * S.ambient.rgb, sky_col(normalize(vec3<f32>(r.x, abs(r.y), r.z))), f / max(f + i.col.a, 0.01)) + S.sun_col.rgb * sp * 3.0;
  return vec4<f32>(enc(haze(c, i.world, 0.95)), a);
}
struct CastP { @builtin(position) clip: vec4<f32> };
@vertex fn vs_cast_plane(v: PIn) -> CastP { var o: CastP; o.clip = S.shadow[u32(O.extra.w)] * vec4<f32>((O.model * vec4<f32>(v.pos, 1.0)).xyz, 1.0); return o; }

// ---------- buildings, trees and other things on the ground ----------
struct GIn { @location(0) pos: vec3<f32>, @location(1) nrm: vec3<f32>, @location(2) uv: vec2<f32>, @location(3) col: vec4<f32>, @location(4) layer: f32,
  @location(5) at: vec4<f32>, @location(6) scale: vec4<f32>, @location(7) t1: vec4<f32>, @location(8) t2: vec4<f32> };
struct GOut { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) nrm: vec3<f32>, @location(2) world: vec3<f32>, @location(3) col: vec4<f32>, @location(4) @interpolate(flat) layer: i32, @location(5) @interpolate(flat) seed: f32 };
fn place(v: GIn) -> vec3<f32> {
  var p = v.pos * v.scale.xyz;
  let kind = v.layer - floor(v.layer / 100.0) * 100.0;
  if (kind > 2.5 && kind < 4.5) { let h = p.y * 0.012; p.x += sin(S.fog.z * 1.3 + v.scale.w * 40.0 + p.y * 0.2) * h * h * 6.0; }
  let s = sin(v.at.w); let c = cos(v.at.w);
  return vec3<f32>(c * p.x + s * p.z, p.y, c * p.z - s * p.x) + v.at.xyz;
}
@vertex fn vs_thing(v: GIn) -> GOut {
  var o: GOut;
  var w = (O.model * vec4<f32>(place(v), 1.0)).xyz;
  o.world = w;
  if (v.layer > 19.5 && v.layer < 21.5) { let d = length(w); w -= normalize(w) * (0.0010 * d + 0.0000004 * d * d); }
  o.clip = S.view_proj * vec4<f32>(w, 1.0);
  let s = sin(v.at.w); let c = cos(v.at.w); let m = v.nrm / v.scale.xyz;
  o.nrm = (O.model * vec4<f32>(c * m.x + s * m.z, m.y, c * m.z - s * m.x, 0.0)).xyz;
  o.uv = v.uv; o.seed = v.scale.w;
  let which = floor(v.layer / 100.0);
  o.layer = i32(v.layer - which * 100.0 + 0.5);
  var t = vec3<f32>(1.0); if (which > 2.5) { t = vec3<f32>(1.0); } else if (which > 1.5) { t = v.t2.rgb; } else if (which > 0.5) { t = v.t1.rgb; }
  o.col = vec4<f32>(v.col.rgb * t * O.tint.rgb, v.col.a);
  return o;
}
@fragment fn fs_thing(i: GOut) -> @location(0) vec4<f32> {
  let t = textureSample(mats, rep, i.uv, i.layer);
  let leaf = i.layer == LEAF || i.layer == NEEDLE;
  if ((leaf && t.a < 0.42) || (i.layer == LETTERS && t.a < 0.5)) { discard; }
  let base = lin(i.col.rgb) * lin(t.rgb);
  if (i.col.a > 1.9) { return vec4<f32>(enc(haze(base * i.col.a, i.world, 0.9)), 1.0); }
  let v = normalize(-i.world);
  var n = normalize(i.nrm);
  if (dot(n, v) < 0.0) { n = select(-n, normalize(n + v * 0.6), leaf); }
  let lit = sunlit(i.world, n);
  let raw = dot(n, S.sun.xyz);
  let ndl = select(max(raw, 0.0), max(raw * 0.6 + 0.4, 0.0), leaf) * lit;
  let hemi = mix(S.ground_amb.rgb * 1.1, S.ambient.rgb * 1.1, n.y * 0.5 + 0.5) + vec3<f32>(S.ambient.w * 0.5);
  var alb = mix(base, vec3<f32>(0.80, 0.84, 0.9), S.fog.w * smoothstep(0.35, 0.7, n.y + (t.g - 0.6) * 0.5) * 0.92);
  var c = alb * (hemi + S.sun_col.rgb * S.sun.w * ndl * 0.9);
  // glass mirrors the sky and glows at night
  let g = clamp(i.col.a, 0.0, 1.0) * step(0.01, t.a);
  let r = reflect(-v, n);
  let fres = 0.08 + 0.6 * pow(1.0 - max(dot(n, v), 0.0), 4.0);
  c = mix(c, sky_col(normalize(vec3<f32>(r.x, abs(r.y), r.z))), g * fres);
  c += mix(vec3<f32>(1.0, 0.74, 0.42), vec3<f32>(0.8, 0.9, 1.0), step(0.8, fract(i.seed * 7.7 + t.a * 3.1))) * t.a * clamp(i.col.a, 0.0, 1.0) * S.fog.y * 0.8;
  return vec4<f32>(enc(haze(c, i.world, 0.985)), 1.0);
}
struct CastG { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) @interpolate(flat) layer: i32 };
@vertex fn vs_cast_thing(v: GIn) -> CastG {
  var o: CastG;
  o.clip = S.shadow[1] * vec4<f32>((O.model * vec4<f32>(place(v), 1.0)).xyz, 1.0);
  o.uv = v.uv; o.layer = i32(v.layer - floor(v.layer / 100.0) * 100.0 + 0.5);
  return o;
}
@fragment fn fs_cast_thing(i: CastG) { let a = textureSample(mats, rep, i.uv, i.layer).a; if ((i.layer == LEAF || i.layer == NEEDLE) && a < 0.42) { discard; } }

// ---------- soft pictures that face the viewer: clouds, smoke, lights, sparks ----------
struct QIn { @builtin(vertex_index) i: u32, @location(0) pos: vec3<f32>, @location(1) size: f32, @location(2) axis: vec3<f32>, @location(3) len: f32, @location(4) col: vec4<f32>, @location(5) misc: vec4<f32> };
struct QOut { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) col: vec4<f32>, @location(2) world: vec3<f32>, @location(3) @interpolate(flat) misc: vec4<f32> };
fn corner(i: u32) -> vec2<f32> {
  var q = array<vec2<f32>, 6>(vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0));
  return q[i % 6u];
}
@vertex fn vs_sprite(v: QIn) -> QOut {
  var o: QOut;
  let q = corner(v.i);
  var w = v.pos;
  if (v.len > 0.0) { // stretched along a direction
    let side = normalize(cross(v.axis, v.pos) + vec3<f32>(1e-5, 0.0, 0.0));
    w += v.axis * (q.y * v.len * 0.5) + side * (q.x * v.size * 0.5);
  } else {
    let f = normalize(v.pos); var r = normalize(cross(f, S.up.xyz)); let u = cross(r, f);
    let s = sin(v.misc.z); let c = cos(v.misc.z);
    w += (r * (c * q.x - s * q.y) + u * (s * q.x + c * q.y)) * v.size * 0.5;
  }
  o.clip = S.view_proj * vec4<f32>(w, 1.0);
  o.uv = q * vec2<f32>(0.5, -0.5) + 0.5; o.col = v.col; o.world = w; o.misc = v.misc;
  return o;
}
@fragment fn fs_sprite(i: QOut) -> @location(0) vec4<f32> {
  let t = textureSample(mats, rep, i.uv, i32(i.misc.x + 0.5));
  let dist = length(i.world);
  let ext = exp(-air(i.world) * 0.8);
  if (i.misc.y > 0.5) { return vec4<f32>(i.col.rgb * i.col.a * t.a * mix(ext, 1.0, 0.12), 0.0); }
  var c = i.col.rgb * t.rgb + vec3<f32>(0.5, 0.55, 0.7) * S.ambient.w * 0.5;
  c = haze(c, i.world, 0.97);
  let a = i.col.a * t.a;
  return vec4<f32>(enc(c) * a, a);
}

// ---------- a closed layer of cloud, seen from below or above ----------
@vertex fn vs_sheet(@builtin(vertex_index) i: u32) -> TOut {
  var o: TOut;
  let q = corner(i) * 0.5 + 0.5; let cell = i / 6u;
  let ring = f32(cell / 48u) + q.y; let seg = f32(cell % 48u) + q.x;
  let r = 60000.0 * pow(ring / 24.0, 2.4); let a = seg / 48.0 * 6.2831853;
  let w = vec3<f32>(cos(a) * r, O.extra.x - r * r / 12742017.0, sin(a) * r);
  o.clip = S.view_proj * vec4<f32>(w, 1.0);
  o.world = w; o.uv = w.xz + O.uv_rect.xy; o.nrm = vec3<f32>(0.0, 1.0, 0.0); o.grid = o.uv; o.misc = vec2<f32>(r, 0.0);
  return o;
}
@fragment fn fs_sheet(i: TOut) -> @location(0) vec4<f32> {
  let a = textureSample(mats, rep, i.uv / 9000.0, DETAIL).r;
  let b = textureSample(mats, rep, i.uv / 2100.0 + 0.37, DETAIL).r;
  let c = textureSample(mats, rep, i.uv / 520.0 + 0.71, DETAIL).r;
  let bump = a * 0.5 + b * 0.35 + c * 0.15;
  let sx = textureSample(mats, rep, i.uv / 2100.0 + 0.37 + S.sun.xz * 0.03, DETAIL).r;
  let top = O.extra.y;
  let shade = mix(0.72 + 0.62 * (bump - 0.2), 0.75 + 0.55 * bump + (b - sx) * 1.6, top);
  var col = O.tint.rgb * clamp(shade, 0.35, 1.5);
  col = haze(col, i.world, 0.93);
  let alpha = O.tint.a * (1.0 - smoothstep(45000.0, 60000.0, i.misc.x)) * smoothstep(0.12, 0.34, bump) * smoothstep(5.0, 120.0, length(i.world));
  return vec4<f32>(enc(col) * alpha, alpha);
}

// ---------- rain and snow close to the viewer ----------
@vertex fn vs_fall(@builtin(vertex_index) i: u32) -> QOut {
  var o: QOut;
  let q = corner(i); let id = f32(i / 6u);
  let B = 46.0;
  let h = vec3<f32>(hash11(id + 0.37), hash11(id * 1.37 + 5.1), hash11(id * 1.91 + 9.7));
  var p = (fract(h + O.uv_rect.xyz) - 0.5) * B;
  let snow = O.extra.w > 0.5;
  if (snow) { p += vec3<f32>(sin(S.fog.z * 1.7 + id), 0.0, cos(S.fog.z * 1.3 + id * 1.7)) * 0.35; }
  let ax = O.extra.xyz; let size = max(O.uv_rect.w, length(p) * O.model[0].x * select(0.75, 1.1, snow)); // never thinner than a pixel
  let side = normalize(cross(ax, p) + vec3<f32>(1e-5, 0.0, 0.0));
  let up = select(vec3<f32>(0.0), S.up.xyz * size, snow);
  let w = p + ax * (q.y * 0.5) + up * q.y + side * (q.x * size);
  o.clip = S.view_proj * vec4<f32>(w, 1.0);
  o.uv = q; o.world = w; o.misc = vec4<f32>(0.0);
  let d = length(p);
  o.col = vec4<f32>(O.tint.rgb, O.tint.a * smoothstep(1.0, 4.0, d) * (1.0 - smoothstep(15.0, 23.0, d)));
  return o;
}
@fragment fn fs_fall(i: QOut) -> @location(0) vec4<f32> {
  let a = i.col.a * (1.0 - i.uv.x * i.uv.x) * (1.0 - i.uv.y * i.uv.y);
  return vec4<f32>(enc(i.col.rgb) * a, a);
}

// ---------- from the drawing to the window ----------
struct Post { look: vec4<f32>, a: vec4<f32>, b: vec4<f32> }; // look: brightness, contrast, saturation, warmth; a: vignette, grain, bloom, time; b: blackout, redout, rain on the glass, mono tint
@group(0) @binding(0) var bt: texture_2d<f32>;
@group(0) @binding(1) var bs: sampler;
@group(0) @binding(2) var<uniform> P: Post;
@group(0) @binding(3) var bloom: texture_2d<f32>;
struct BOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs_blit(@builtin(vertex_index) i: u32) -> BOut {
  var p = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
  var o: BOut;
  o.pos = vec4<f32>(p[i], 0.0, 1.0);
  o.uv = vec2<f32>((p[i].x + 1.0) * 0.5, 1.0 - (p[i].y + 1.0) * 0.5);
  return o;
}
// drops on the windscreen: each cell may hold one that slides down now and then
fn drops(uv: vec2<f32>, n: f32) -> vec2<f32> {
  let sz = vec2<f32>(textureDimensions(bt)); let g = uv * vec2<f32>(sz.x / sz.y, 1.0) * n; let id = floor(g); let h = hash21(id);
  let t = P.a.w * (0.15 + 0.35 * h) + h * 9.0; let live = fract(t);
  let c = vec2<f32>(0.25 + 0.5 * hash21(id + 3.0 + floor(t)), 0.25 + 0.5 * live);
  let q = fract(g) - c; let r = 0.10 + 0.14 * hash21(id + 8.0 + floor(t));
  let d = length(q * vec2<f32>(1.0, 0.8));
  return q * (1.0 - smoothstep(r * 0.75, r, d)) * step(0.5, hash21(id + floor(t) * 1.7)) * (1.0 - live * 0.5);
}
fn graded(uv0: vec2<f32>) -> vec3<f32> {
  var uv = uv0;
  if (P.b.z > 0.01) { uv -= (drops(uv, 9.0) * 0.10 + drops(uv + 0.37, 21.0) * 0.05) * P.b.z; }
  var c = textureSampleLevel(bt, bs, uv, 0.0).rgb;
  c += textureSampleLevel(bloom, bs, uv, 0.0).rgb * P.a.z;
  c = (c - 0.5) * P.look.y + 0.5 + P.look.x;
  let l = lum(c);
  c = mix(vec3<f32>(l), c, P.look.z);
  c = mix(c, vec3<f32>(l) * vec3<f32>(1.09, 0.95, 0.74), P.b.w);
  c *= vec3<f32>(1.0 + P.look.w * 0.12, 1.0 + P.look.w * 0.02, 1.0 - P.look.w * 0.14);
  let q = uv0 - 0.5; let r = length(q * vec2<f32>(1.0, 0.9));
  c *= 1.0 - P.a.x * smoothstep(0.35, 0.85, r);
  c += (hash21(uv0 * 913.0 + fract(P.a.w)) - 0.5) * P.a.y;
  let tunnel = smoothstep(1.05 - P.b.x, 1.35 - P.b.x, r + 0.35);
  c = mix(c, vec3<f32>(lum(c)), clamp(P.b.x * 1.6, 0.0, 1.0)) * (1.0 - tunnel * clamp(P.b.x * 1.5, 0.0, 1.0));
  c = mix(c, vec3<f32>(lum(c) * 0.9 + 0.12, 0.04, 0.03), clamp(P.b.y, 0.0, 0.85));
  return clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
}
@fragment fn fs_blit(i: BOut) -> @location(0) vec4<f32> { return vec4<f32>(graded(i.uv), 1.0); }
@fragment fn fs_blit_linear(i: BOut) -> @location(0) vec4<f32> { return vec4<f32>(pow(graded(i.uv), vec3<f32>(2.2)), 1.0); }
// the glow round bright things: keep the bright parts, then blur sideways and downwards
@fragment fn fs_bright(i: BOut) -> @location(0) vec4<f32> {
  let px = 1.0 / vec2<f32>(textureDimensions(bt)); var c = vec3<f32>(0.0);
  for (var y = -1; y <= 1; y += 2) { for (var x = -1; x <= 1; x += 2) { let s = textureSampleLevel(bt, bs, i.uv + vec2<f32>(f32(x), f32(y)) * px, 0.0).rgb; c += s * smoothstep(0.86, 1.0, max(s.r, max(s.g, s.b))); } }
  return vec4<f32>(c * 0.25, 1.0);
}
fn blur(uv: vec2<f32>, d: vec2<f32>) -> vec4<f32> {
  let px = d / vec2<f32>(textureDimensions(bt)); var c = textureSampleLevel(bt, bs, uv, 0.0).rgb * 0.16;
  for (var k = 1; k < 8; k++) { let w = 0.16 * exp(-f32(k * k) / 18.0); let o = px * (f32(k) * 1.5); c += (textureSampleLevel(bt, bs, uv + o, 0.0).rgb + textureSampleLevel(bt, bs, uv - o, 0.0).rgb) * w; }
  return vec4<f32>(c * 0.92, 1.0);
}
@fragment fn fs_blur_x(i: BOut) -> @location(0) vec4<f32> { return blur(i.uv, vec2<f32>(1.0, 0.0)); }
@fragment fn fs_blur_y(i: BOut) -> @location(0) vec4<f32> { return blur(i.uv, vec2<f32>(0.0, 1.0)); }
