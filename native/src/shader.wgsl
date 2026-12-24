struct Scene {
  view_proj: mat4x4<f32>,
  right: vec4<f32>, up: vec4<f32>, fwd: vec4<f32>,
  sun: vec4<f32>, sun_col: vec4<f32>, zenith: vec4<f32>, horizon: vec4<f32>,
  ambient: vec4<f32>, ground_amb: vec4<f32>, fog: vec4<f32>,
};
struct Obj { model: mat4x4<f32>, uv_rect: vec4<f32>, tint: vec4<f32>, extra: vec4<f32> };
@group(0) @binding(0) var<uniform> S: Scene;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;
@group(2) @binding(0) var<uniform> O: Obj;

fn hash21(p: vec2<f32>) -> f32 { return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453); }
fn enc(c: vec3<f32>) -> vec3<f32> {
  let m = c / (1.0 + max(c - vec3<f32>(0.85), vec3<f32>(0.0)) * 0.8);
  return pow(clamp(m, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2));
}
fn lin(c: vec3<f32>) -> vec3<f32> { return pow(c, vec3<f32>(2.2)); }

fn sky_col(d: vec3<f32>) -> vec3<f32> {
  let e = d.y;
  let t = pow(clamp(e, 0.0, 1.0), 0.45);
  var c = mix(S.horizon.rgb, S.zenith.rgb, t);
  c = mix(c, S.horizon.rgb * 0.75, smoothstep(0.0, -0.1, e));
  let sd = max(dot(d, S.sun.xyz), 0.0);
  let glow = S.sun_col.rgb * S.sun.w;
  c += glow * (pow(sd, 30000.0) * 60.0 + pow(sd, 60.0) * 0.35 + pow(sd, 6.0) * 0.1 * (1.0 - clamp(e, 0.0, 1.0)));
  let night = S.fog.y;
  if (night > 0.02 && e > 0.0) {
    let g = floor(d * 900.0);
    let h = hash21(g.xy + g.z * 7.0);
    let tw = 0.5 + 0.5 * hash21(g.yz + 3.0);
    c += vec3<f32>(step(0.9992, h) * night * tw * smoothstep(0.0, 0.12, e));
  }
  return c;
}
fn haze_col(d: vec3<f32>) -> vec3<f32> {
  let dh = normalize(vec3<f32>(d.x, 0.02, d.z));
  let sd = max(dot(dh, S.sun.xyz), 0.0);
  return S.horizon.rgb + S.sun_col.rgb * S.sun.w * pow(sd, 6.0) * 0.2;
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
@fragment fn fs_sky(i: SkyOut) -> @location(0) vec4<f32> {
  let d = normalize(S.fwd.xyz + S.right.xyz * (i.ndc.x * S.right.w) + S.up.xyz * (i.ndc.y * S.up.w));
  return vec4<f32>(enc(sky_col(d)), 1.0);
}

// ---------- terrain ----------
struct TIn { @location(0) pos: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) nrm: vec3<f32> };
struct TOut { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) nrm: vec3<f32>, @location(2) world: vec3<f32> };
@vertex fn vs_terrain(v: TIn) -> TOut {
  var o: TOut;
  let w = (O.model * vec4<f32>(v.pos, 1.0)).xyz;
  o.clip = S.view_proj * vec4<f32>(w, 1.0);
  o.uv = O.uv_rect.xy + v.uv * O.uv_rect.zw;
  o.nrm = (O.model * vec4<f32>(v.nrm, 0.0)).xyz;
  o.world = w;
  return o;
}
@fragment fn fs_terrain(i: TOut) -> @location(0) vec4<f32> {
  let alb = textureSample(tex, samp, i.uv).rgb;
  let n = normalize(i.nrm);
  let flat_l = max(S.sun.y, 0.0);
  let ndl = mix(flat_l, max(dot(n, S.sun.xyz), 0.0), 0.55);
  let hemi = mix(S.ground_amb.rgb, S.ambient.rgb, n.y * 0.5 + 0.5);
  var c = alb * (hemi + S.sun_col.rgb * S.sun.w * ndl * 0.8);
  let dist = length(i.world);
  let f = 1.0 - exp(-dist * S.fog.x);
  c = mix(c, haze_col(i.world / max(dist, 1.0)), clamp(f, 0.0, 0.97));
  return vec4<f32>(enc(c), 1.0);
}

// ---------- runways and shadows ----------
@vertex fn vs_runway(v: TIn) -> TOut {
  var o: TOut;
  var w = (O.model * vec4<f32>(v.pos, 1.0)).xyz;
  let d = length(w);
  w = w - normalize(w) * (0.35 + 0.0016 * d);
  o.clip = S.view_proj * vec4<f32>(w, 1.0);
  o.uv = v.uv;
  o.nrm = vec3<f32>(0.0, 1.0, 0.0);
  o.world = w;
  return o;
}
fn stripe(x: f32, period: f32, on: f32) -> f32 { return step(abs(fract(x / period) - 0.5) * period, on * 0.5); }
@fragment fn fs_runway(i: TOut) -> @location(0) vec4<f32> {
  let len = O.extra.x; let wid = O.extra.y;
  let al = i.uv.x; let cr = i.uv.y;
  let e = len * 0.5 - abs(al);
  let ac = abs(cr);
  var c = vec3<f32>(0.2, 0.2, 0.21) * (0.85 + 0.3 * hash21(floor(i.uv * 0.7)));
  c = c * (0.85 + 0.15 * hash21(floor(i.uv * 6.0)));
  var paint = 0.0;
  // edge lines and dashed centreline
  paint = max(paint, step(abs(ac - (wid * 0.5 - 0.7)), 0.22) * step(2.0, e));
  paint = max(paint, step(ac, 0.28) * step(14.0, e) * (1.0 - step(30.0, ((al + len * 0.5) % 50.0))));
  // threshold bars
  let tb = step(6.0, e) * (1.0 - step(36.0, e)) * step(1.6, ac) * step(ac, wid * 0.5 - 2.2) * step(0.5, fract(floor(cr / 1.7) * 0.5));
  paint = max(paint, tb);
  // aiming point and touchdown marks
  let ap = step(300.0, e) * (1.0 - step(345.0, e)) * step(ac, 9.5) * step(6.0, ac);
  paint = max(paint, ap * step(wid, 70.0));
  let tz = step(150.0, e) * (1.0 - step(172.0, e)) * step(ac, 7.5) * step(3.5, ac);
  paint = max(paint, tz);
  c = mix(c, vec3<f32>(0.8, 0.8, 0.78), paint * 0.88);
  // lights at night: edges and ends
  let night = S.fog.y;
  let edge = step(abs(ac - (wid * 0.5 - 0.35)), 0.6) * (1.0 - step(1.4, (abs(al) % 60.0)));
  let endl = step(e, 1.8) * step(ac, wid * 0.5 - 1.0) * (1.0 - step(0.8, fract(cr / 3.0)));
  let green = step(len * 0.5 - 1.8, -al) * 0.0;
  c = c * (S.ambient.rgb * 1.6 + S.sun_col.rgb * S.sun.w * max(S.sun.y, 0.0) * 0.8);
  let lamp = (edge + endl) * night;
  c = c + vec3<f32>(1.0, 0.92, 0.7) * lamp * 2.2 + vec3<f32>(0.0, green, 0.0);
  let dist = length(i.world);
  c = mix(c, haze_col(i.world / max(dist, 1.0)), clamp(1.0 - exp(-dist * S.fog.x), 0.0, 0.97));
  return vec4<f32>(enc(c), 1.0);
}
@fragment fn fs_shadow(i: TOut) -> @location(0) vec4<f32> {
  let r = length(i.uv);
  let a = (1.0 - smoothstep(0.35, 1.0, r)) * O.tint.a;
  return vec4<f32>(0.0, 0.0, 0.0, a);
}

// ---------- planes ----------
struct PIn { @location(0) pos: vec3<f32>, @location(1) nrm: vec3<f32>, @location(2) col: vec4<f32> };
struct POut { @builtin(position) clip: vec4<f32>, @location(0) nrm: vec3<f32>, @location(1) col: vec4<f32>, @location(2) world: vec3<f32> };
@vertex fn vs_plane(v: PIn) -> POut {
  var o: POut;
  let w = (O.model * vec4<f32>(v.pos, 1.0)).xyz;
  o.clip = S.view_proj * vec4<f32>(w, 1.0);
  o.nrm = (O.model * vec4<f32>(v.nrm, 0.0)).xyz;
  o.col = v.col;
  o.world = w;
  return o;
}
fn plane_light(i: POut, front: bool) -> vec4<f32> {
  let base = lin(i.col.rgb * O.tint.rgb);
  let shin = i.col.a;
  let v = normalize(-i.world);
  var n = normalize(i.nrm);
  if (dot(n, v) < 0.0) { n = -n; }
  if (shin > 1.5) { return vec4<f32>(enc(base * 3.0 * (0.6 + 0.4 * sin(S.fog.z * 6.0))), 1.0); }
  let l = S.sun.xyz;
  let ndl = max(dot(n, l), 0.0);
  let hemi = mix(S.ground_amb.rgb * 1.4, S.ambient.rgb * 1.3, n.y * 0.5 + 0.5);
  let h = normalize(l + v);
  let spec = pow(max(dot(n, h), 0.0), 60.0) * shin * 0.9 * step(0.001, ndl);
  let rim = pow(1.0 - max(dot(n, v), 0.0), 3.0) * 0.08 * S.ambient.b;
  var c = base * (hemi + S.sun_col.rgb * S.sun.w * ndl * 0.9) + S.sun_col.rgb * S.sun.w * spec + vec3<f32>(rim);
  let dist = length(i.world);
  c = mix(c, haze_col(i.world / max(dist, 1.0)), clamp(1.0 - exp(-dist * S.fog.x), 0.0, 0.9));
  return vec4<f32>(enc(c), 1.0);
}
@fragment fn fs_plane(i: POut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> { return plane_light(i, front); }
@fragment fn fs_disc(i: POut) -> @location(0) vec4<f32> { return vec4<f32>(enc(lin(i.col.rgb)), i.col.a * O.tint.a); }

// ---------- blit ----------
@group(0) @binding(0) var bt: texture_2d<f32>;
@group(0) @binding(1) var bs: sampler;
struct BOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs_blit(@builtin(vertex_index) i: u32) -> BOut {
  var p = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
  var o: BOut;
  o.pos = vec4<f32>(p[i], 0.0, 1.0);
  o.uv = vec2<f32>((p[i].x + 1.0) * 0.5, 1.0 - (p[i].y + 1.0) * 0.5);
  return o;
}
@fragment fn fs_blit(i: BOut) -> @location(0) vec4<f32> { return vec4<f32>(textureSample(bt, bs, i.uv).rgb, 1.0); }
@fragment fn fs_blit_linear(i: BOut) -> @location(0) vec4<f32> { return vec4<f32>(pow(textureSample(bt, bs, i.uv).rgb, vec3<f32>(2.2)), 1.0); }
