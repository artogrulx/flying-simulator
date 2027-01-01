//! Plane bodies built from their dimensions (nothing is loaded from a file), the same shapes as the web version: lofted
//! fuselages, airfoil wings with hinged control surfaces, engines, wheels that fold away and propellers.
//! Body axes: x to the right wing, y up, z backward (the nose points to -z).
use crate::planes::{hex, PlaneDef};
use crate::skins::{uv_body, uv_fin, uv_wing, Livery, UV_WHITE};
use bytemuck::{Pod, Zeroable};
use glam::{Quat, Vec3};
use std::f32::consts::{PI, TAU};

/// col: colour (as on screen) and the material: 0..1 shininess of paint, 1.5 bare metal, 2 and more glows
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct PVertex { pub pos: [f32; 3], pub nrm: [f32; 3], pub uv: [f32; 2], pub col: [f32; 4] }

#[derive(Default, Clone)]
pub struct Mesh { pub v: Vec<PVertex>, pub i: Vec<u32> }

/// what makes a part move
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Move { Fixed, Outside, Flap, AilLeft, AilRight, Elevator, Rudder, Spoiler, GearNose, GearLeft, GearRight, Prop, Disc, Fan, Glass }
pub struct Part { pub mesh: Mesh, pub kind: Move, pub pivot: Vec3, pub axis: Vec3 }
/// where lights and smoke come from
#[derive(Clone, Default)]
pub struct Points { pub left: Vec3, pub right: Vec3, pub tail: Vec3, pub beacon: Vec3, pub nose: Vec3, pub smoke: Vec3, pub exhausts: Vec<Vec3> }
pub struct PlaneMeshes { pub parts: Vec<Part>, pub at: Points }

type Col = [f32; 4];
const METAL: Col = [0.56, 0.59, 0.63, 1.5];
const CHROME: Col = [0.84, 0.86, 0.88, 1.5];
const DARK: Col = [0.14, 0.16, 0.18, 0.15];
const TYRE: Col = [0.10, 0.10, 0.105, 0.05];
fn c4(c: [f32; 3], a: f32) -> Col { [c[0], c[1], c[2], a] }
fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }

impl Mesh {
    /// a surface through rings of points; a point given twice makes a sharp edge there. The faces are turned outwards.
    fn loft(&mut self, rings: &[Vec<Vec3>], uv: &dyn Fn(usize, usize) -> [f32; 2], col: &dyn Fn(usize, usize) -> Col, seam: bool, caps: bool) {
        let (k, n) = (rings[0].len(), rings.len());
        let base = self.v.len(); let i0 = self.i.len();
        for (i, r) in rings.iter().enumerate() { for (j, p) in r.iter().enumerate() { self.v.push(PVertex { pos: p.to_array(), nrm: [0.0; 3], uv: uv(i, j), col: col(i, j) }); } }
        let span = if seam { k - 1 } else { k };
        for i in 0..n - 1 { for j in 0..span { let (a, b) = ((base + i * k + j) as u32, (base + i * k + (j + 1) % k) as u32); let d = k as u32; self.i.extend_from_slice(&[a, a + d, b, b, a + d, b + d]); } }
        if caps { for i in [0, n - 1] {
            let b = self.v.len(); let c = rings[i].iter().copied().sum::<Vec3>() / k as f32; let u = uv(i, 0);
            self.v.push(PVertex { pos: c.to_array(), nrm: [0.0; 3], uv: u, col: col(i, 0) });
            for p in &rings[i] { self.v.push(PVertex { pos: p.to_array(), nrm: [0.0; 3], uv: u, col: col(i, 0) }); }
            for j in 0..k { let (x, y) = ((b + 1 + j) as u32, (b + 1 + (j + 1) % k) as u32); if i == 0 { self.i.extend_from_slice(&[b as u32, x, y]); } else { self.i.extend_from_slice(&[b as u32, y, x]); } }
        } }
        let at = |v: &Vec<PVertex>, i: u32| Vec3::from(v[i as usize].pos);
        let c = at(&self.v, base as u32);
        let vol: f32 = self.i[i0..].chunks_exact(3).map(|t| (at(&self.v, t[0]) - c).dot((at(&self.v, t[1]) - c).cross(at(&self.v, t[2]) - c))).sum();
        if vol < 0.0 { for t in self.i[i0..].chunks_exact_mut(3) { t.swap(1, 2); } }
        self.normals(base, i0);
        if seam { for i in 0..n { let (a, b) = (base + i * k, base + i * k + k - 1); let s = (Vec3::from(self.v[a].nrm) + Vec3::from(self.v[b].nrm)).normalize_or_zero().to_array(); self.v[a].nrm = s; self.v[b].nrm = s; } }
    }
    /// two meshes: the triangles whose middle passes the test, and the others
    fn split(&self, f: &dyn Fn(Vec3) -> bool) -> (Mesh, Mesh) {
        let mut out = [Mesh::default(), Mesh::default()]; let mut map = [vec![u32::MAX; self.v.len()], vec![u32::MAX; self.v.len()]];
        for t in self.i.chunks_exact(3) {
            let c = t.iter().map(|&i| Vec3::from(self.v[i as usize].pos)).sum::<Vec3>() / 3.0; let w = if f(c) { 0 } else { 1 };
            for &i in t { let m = &mut map[w][i as usize]; if *m == u32::MAX { *m = out[w].v.len() as u32; out[w].v.push(self.v[i as usize]); } out[w].i.push(*m); }
        }
        let [a, b] = out; (a, b)
    }
    fn normals(&mut self, v0: usize, i0: usize) {
        for t in i0 / 3..self.i.len() / 3 {
            let ix = [self.i[t * 3] as usize, self.i[t * 3 + 1] as usize, self.i[t * 3 + 2] as usize];
            let p = ix.map(|i| Vec3::from(self.v[i].pos)); let n = (p[1] - p[0]).cross(p[2] - p[0]);
            for i in ix { self.v[i].nrm = (Vec3::from(self.v[i].nrm) + n).to_array(); }
        }
        for v in &mut self.v[v0..] { let n = Vec3::from(v.nrm).normalize_or_zero(); v.nrm = if n == Vec3::ZERO { [0.0, 1.0, 0.0] } else { n.to_array() }; }
    }
    /// round shapes along z, or along x for wheels: a profile of (radius, position)
    fn lathe(&mut self, prof: &[[f32; 2]], c: Vec3, k: usize, wheel: bool, col: Col) {
        let rings: Vec<Vec<Vec3>> = prof.iter().map(|p| (0..k).map(|j| { let (s, co) = (j as f32 / k as f32 * TAU).sin_cos(); if wheel { c + Vec3::new(p[1], p[0] * co, p[0] * s) } else { c + Vec3::new(p[0] * co, p[0] * s, p[1]) } }).collect()).collect();
        self.loft(&rings, &|_, _| UV_WHITE, &|_, _| col, false, true);
    }
    fn rod(&mut self, a: Vec3, b: Vec3, r: f32, col: Col) {
        let ax = (b - a).normalize_or_zero(); if ax == Vec3::ZERO { return; }
        let s = ax.cross(if ax.y.abs() < 0.9 { Vec3::Y } else { Vec3::X }).normalize(); let t = ax.cross(s);
        let ring = |p: Vec3| (0..10).map(|j| { let (sn, cs) = (j as f32 / 10.0 * TAU).sin_cos(); p + (s * cs + t * sn) * r }).collect::<Vec<_>>();
        self.loft(&[ring(a), ring(b)], &|_, _| UV_WHITE, &|_, _| col, false, true);
    }
    fn ball(&mut self, c: Vec3, r: Vec3, col: Col, seg: usize, top_only: bool) {
        let end = if top_only { PI / 2.0 } else { PI };
        let rings: Vec<Vec<Vec3>> = (0..=seg).map(|i| { let (s, co) = (i as f32 / seg as f32 * end).sin_cos(); (0..=seg * 2).map(|j| { let (sj, cj) = (j as f32 / (seg * 2) as f32 * TAU).sin_cos(); c + Vec3::new(s * cj, co, s * sj) * r }).collect() }).collect();
        self.loft(&rings, &|_, _| UV_WHITE, &|_, _| col, true, false);
    }
    fn boxy(&mut self, c: Vec3, h: Vec3, col: Col) {
        for (n, u, v) in [(Vec3::X, Vec3::Y, Vec3::Z), (-Vec3::X, Vec3::Z, Vec3::Y), (Vec3::Y, Vec3::Z, Vec3::X), (-Vec3::Y, Vec3::X, Vec3::Z), (Vec3::Z, Vec3::X, Vec3::Y), (-Vec3::Z, Vec3::Y, Vec3::X)] {
            let b = self.v.len() as u32;
            for (a, d) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] { self.v.push(PVertex { pos: (c + (n + u * a + v * d) * h).to_array(), nrm: n.to_array(), uv: UV_WHITE, col }); }
            self.i.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
        }
    }
    fn disc(&mut self, c: Vec3, r: f32, n: Vec3, seg: usize, col: &dyn Fn(f32) -> Col, two: bool) {
        for side in if two { &[1.0f32, -1.0][..] } else { &[1.0f32][..] } {
            let b = self.v.len() as u32; let nn = n * *side;
            for ring in 0..=6 { for j in 0..=seg { let (s, co) = (j as f32 / seg as f32 * TAU).sin_cos(); let q = ring as f32 / 6.0; self.v.push(PVertex { pos: (c + Vec3::new(co, s, 0.0) * r * q).to_array(), nrm: nn.to_array(), uv: UV_WHITE, col: col(q) }); } }
            let w = seg as u32 + 1;
            for ring in 0..6u32 { for j in 0..seg as u32 { let a = b + ring * w + j; self.i.extend_from_slice(&[a, a + w, a + 1, a + 1, a + w, a + w + 1]); } }
        }
    }
}

/// a smooth curve through keys that never overshoots
fn pchip(xs: &[f32], ys: &[f32], x: f32) -> f32 {
    let n = xs.len(); let h = |i: usize| xs[i + 1] - xs[i]; let d = |i: usize| (ys[i + 1] - ys[i]) / h(i);
    let m = |i: usize| if i == 0 { d(0) } else if i == n - 1 { d(n - 2) } else if d(i - 1) * d(i) <= 0.0 { 0.0 } else { let (a, b) = (2.0 * h(i) + h(i - 1), h(i) + 2.0 * h(i - 1)); (a + b) / (a / d(i - 1) + b / d(i)) };
    let mut i = 0; while i < n - 2 && x > xs[i + 1] { i += 1; }
    let t = ((x - xs[i]) / h(i)).clamp(0.0, 1.0); let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * ys[i] + (t3 - 2.0 * t2 + t) * h(i) * m(i) + (-2.0 * t3 + 3.0 * t2) * ys[i + 1] + (t3 - t2) * h(i) * m(i + 1)
}
// fuselage cross-sections along the length (0 nose, 1 tail): half width, top, bottom and centre height, times the radius
type Keys = &'static [[f32; 5]];
const CABIN: Keys = &[[0., 0.30, 0.28, 0.30, -0.12], [0.02, 0.52, 0.45, 0.58, -0.12], [0.08, 0.68, 0.58, 0.82, -0.10], [0.18, 0.78, 0.64, 0.95, -0.06], [0.235, 0.80, 0.68, 0.98, -0.04], [0.33, 0.84, 1.42, 1., 0.], [0.45, 0.84, 1.48, 0.98, 0.], [0.56, 0.80, 1.40, 0.90, 0.02], [0.66, 0.66, 1.05, 0.70, 0.08], [0.80, 0.42, 0.70, 0.38, 0.22], [0.92, 0.24, 0.50, 0.15, 0.32], [1., 0.10, 0.36, 0.04, 0.38]];
const BUBBLE: Keys = &[[0., 0.28, 0.28, 0.28, -0.05], [0.03, 0.55, 0.55, 0.6, -0.05], [0.1, 0.75, 0.72, 0.85, -0.03], [0.25, 0.85, 0.8, 0.95, 0.], [0.4, 0.85, 0.82, 0.95, 0.], [0.55, 0.8, 0.8, 0.9, 0.02], [0.7, 0.58, 0.65, 0.62, 0.1], [0.85, 0.36, 0.5, 0.3, 0.2], [1., 0.1, 0.32, 0.05, 0.28]];
const JET: Keys = &[[0., 0.06, 0.06, 0.06, -0.25], [0.02, 0.35, 0.32, 0.36, -0.22], [0.05, 0.58, 0.55, 0.58, -0.18], [0.09, 0.76, 0.74, 0.78, -0.12], [0.14, 0.9, 0.92, 0.92, -0.04], [0.22, 0.98, 1., 0.98, 0.], [0.55, 1., 1., 1., 0.], [0.72, 0.9, 0.95, 0.82, 0.08], [0.85, 0.66, 0.78, 0.5, 0.22], [0.95, 0.38, 0.55, 0.22, 0.35], [1., 0.18, 0.4, 0.06, 0.4]];
const LINER: Keys = &[[0., 0.05, 0.05, 0.05, -0.3], [0.015, 0.32, 0.3, 0.34, -0.28], [0.035, 0.55, 0.52, 0.58, -0.22], [0.06, 0.74, 0.74, 0.78, -0.14], [0.09, 0.88, 0.92, 0.92, -0.06], [0.14, 0.97, 1., 0.98, 0.], [0.2, 1., 1., 1., 0.], [0.78, 1., 1., 1., 0.], [0.86, 0.88, 0.95, 0.72, 0.12], [0.93, 0.6, 0.78, 0.36, 0.3], [0.98, 0.3, 0.55, 0.1, 0.42], [1., 0.14, 0.45, 0.04, 0.46]];
struct Shape { hw: f32, top: f32, bot: f32, cy: f32, ex: f32 }
fn shape(d: &PlaneDef, t: f32) -> Shape {
    let (k, ex) = match d.model.canopy { "cabin" => (CABIN, 2.6), "bubble" => (BUBBLE, 2.3), "jet" => (JET, 2.05), _ => (LINER, 2.0) };
    let xs: Vec<f32> = k.iter().map(|k| k[0]).collect(); let r = d.model.rad as f32;
    let f = |j: usize| pchip(&xs, &k.iter().map(|k| k[j]).collect::<Vec<_>>(), t) * r;
    Shape { hw: f(1), top: f(2), bot: f(3), cy: f(4), ex }
}

/// one section of a wing: leading edge, chord, thickness direction, twist (nose down), thickness, camber
#[derive(Clone, Copy)]
struct St { f: f32, le: Vec3, c: f32, n: Vec3, tw: f32, tc: f32, m: f32 }
/// upper and lower height of a NACA four-digit section at a fraction of the chord
fn foil_y(x: f32, tc: f32, m: f32) -> (f32, f32) {
    let yt = 5.0 * tc * (0.2969 * x.max(0.0).sqrt() - 0.126 * x - 0.3516 * x * x + 0.2843 * x.powi(3) - 0.1036 * x.powi(4)); let p = 0.4;
    let yc = if m <= 0.0 { 0.0 } else if x < p { m / (p * p) * (2.0 * p * x - x * x) } else { m / (1.0 - p).powi(2) * (1.0 - 2.0 * p + 2.0 * p * x - x * x) };
    (yc + yt, yc - yt)
}
/// the way round a section between two chord fractions: (x, upper), corners given twice
fn foil_ring(f0: f32, f1: f32, n: usize) -> Vec<(f32, bool)> {
    let xs: Vec<f32> = (0..=n).map(|i| { let s = i as f32 / n as f32; if f0 < 0.001 { f1 * (1.0 - (PI * s / 2.0).cos()) } else { f0 + (f1 - f0) * (0.5 - 0.5 * (PI * s).cos()) } }).collect();
    let mut r = vec![];
    if f1 < 0.999 { r.push((f1, true)); }
    for i in (0..=n).rev() { r.push((xs[i], true)); }
    if f0 > 0.001 { r.push((f0, true)); r.push((f0, false)); }
    for x in &xs[if f0 > 0.001 { 0 } else { 1 }..] { r.push((*x, false)); }
    if f1 < 0.999 { r.push((f1, false)); }
    r
}
fn foil_point(s: &St, x: f32, up: bool) -> Vec3 {
    let (yu, yl) = foil_y(x, s.tc, s.m); let y = if up { yu } else { yl }; let dx = x - 0.25; let (sn, cs) = s.tw.sin_cos();
    s.le + s.n * ((dx * sn + y * cs) * s.c) + Vec3::Z * ((0.25 + dx * cs - y * sn) * s.c)
}
type UvOf<'a> = &'a dyn Fn(f32, f32, bool) -> [f32; 2]; // station, chord, upper
fn surface(m: &mut Mesh, st: &[St], f0: f32, f1: f32, uv: UvOf, col: Col) {
    let ring = foil_ring(f0, f1, 11);
    let rings: Vec<Vec<Vec3>> = st.iter().map(|s| ring.iter().map(|(x, up)| foil_point(s, *x, *up)).collect()).collect();
    m.loft(&rings, &|i, k| uv(st[i].f, ring[k].0, ring[k].1), &|_, _| col, false, true);
}
fn hinge(s: &St, x: f32) -> Vec3 { let (yu, yl) = foil_y(x, s.tc, s.m); s.le + s.n * ((yu + yl) / 2.0 * s.c) + Vec3::Z * (x * s.c) }

struct Builder { fixed: Mesh, parts: Vec<Part> }
impl Builder {
    fn moving(&mut self, kind: Move, pivot: Vec3, axis: Vec3, f: impl FnOnce(&mut Mesh)) { let mut m = Mesh::default(); f(&mut m); self.parts.push(Part { mesh: m, kind, pivot, axis }); }
    /// half a wing, half a tailplane or the fin, with its hinged surfaces
    #[allow(clippy::too_many_arguments)]
    fn lifting(&mut self, at: &dyn Fn(f32) -> St, hx: f32, breaks: &[f32], round_tip: bool, moving: &[(f32, f32, Move)], fixed: &[(f32, f32)], uv: UvOf, col: Col, col_cs: Col) {
        let stations = |a: f32, b: f32| { let mut v = vec![at(a)]; v.extend(breaks.iter().filter(|f| **f > a && **f < b).map(|f| at(*f))); v.push(at(b)); v };
        let mut main = stations(0.0, 1.0);
        if round_tip { // two shrinking sections past the tip
            let (a, b) = (main[main.len() - 2], main[main.len() - 1]); let u = (b.le - a.le).normalize_or_zero(); let t = b.c * b.tc;
            for (o, k, c) in [(0.35, 0.65, 0.97), (0.55, 0.22, 0.9)] { main.push(St { le: b.le + u * (t * o) + Vec3::Z * (b.c * (1.0 - c) * 0.3), c: b.c * c, tc: b.tc * k, ..b }); }
        }
        surface(&mut self.fixed, &main, 0.0, hx, uv, col);
        for (a, b, kind) in moving {
            let st = stations(*a, *b); let (p, q) = (hinge(&st[0], hx), hinge(&st[st.len() - 1], hx));
            let mut ax = (q - p).normalize_or_zero(); if ax.x < -0.5 { ax = -ax; } // the same turn means the same on both sides
            self.moving(*kind, p, ax, |m| surface(m, &st, hx, 1.0, uv, col_cs));
        }
        for (a, b) in fixed { let st = stations(*a, *b); surface(&mut self.fixed, &st, hx, 1.0, uv, col_cs); }
    }
}

pub fn build(d: &PlaneDef, lv: &Livery) -> PlaneMeshes {
    let m = &d.model; let f = |x: f64| x as f32;
    let (len, rad, span) = (f(m.len), f(m.rad), f(m.span));
    let (base, accent) = (hex(lv.colors[0]), hex(lv.colors[1])); let wing_c = if lv.wing.is_empty() { base } else { hex(lv.wing) };
    let paint = c4(base, 0.65); let white = [1.0, 1.0, 1.0, 0.6]; let white_cs = [0.95, 0.95, 0.95, 0.5];
    let (liner, jet, cabin, bubble) = (m.canopy == "liner", m.canopy == "jet", m.canopy == "cabin", m.canopy == "bubble");
    let mut b = Builder { fixed: Mesh::default(), parts: vec![] };
    let mut at = Points::default();
    // fuselage
    let (n, k) = (64usize, 48usize);
    let ts: Vec<f32> = (0..n).map(|i| 0.5 - 0.5 * (PI * i as f32 / (n - 1) as f32).cos()).collect();
    let rings: Vec<Vec<Vec3>> = ts.iter().map(|&t| { let s = shape(d, t); (0..=k).map(|j| { let (sn, cs) = (j as f32 / k as f32 * TAU).sin_cos(); let e = 2.0 / s.ex; let pw = |v: f32| if v.abs() < 1e-6 { 0.0 } else { v.signum() * v.abs().powf(e) }; Vec3::new(s.hw * pw(sn), s.cy + if cs >= 0.0 { s.top } else { s.bot } * pw(cs), (t - 0.5) * len) }).collect() }).collect();
    let mut hull = Mesh::default();
    hull.loft(&rings, &|i, j| uv_body(j as f32 / k as f32, ts[i]), &|_, _| [1.0, 1.0, 1.0, 0.75], true, true);
    // from the cockpit only the cowling in front is seen, so the rest is a part of its own
    let cowl = if m.engine == "nose" { f(d.eye[2]) - if cabin { 1.25 } else { 1.15 } } else { -1e9 };
    // cut along a ring of the hull (not through its triangles), and where it is still below the pilot's eyes
    let cowl = rings.iter().filter(|r| r[0].z < cowl && r.iter().map(|p| p.y).fold(f32::MIN, f32::max) < f(d.eye[1]) - 0.11).map(|r| r[0].z).fold(-1e9, f32::max);
    let (front, rest) = hull.split(&|c| c.z < cowl);
    b.fixed = front;
    b.parts.push(Part { mesh: rest, kind: Move::Outside, pivot: Vec3::ZERO, axis: Vec3::X });
    if bubble {
        let eye = Vec3::new(f(d.eye[0]), f(d.eye[1]), f(d.eye[2]));
        b.moving(Move::Outside, Vec3::ZERO, Vec3::X, |p| {
            p.ball(eye + Vec3::new(0.0, 0.02, 0.08), Vec3::splat(0.13), [0.95, 0.95, 0.95, 0.7], 10, false);
            p.ball(eye + Vec3::new(0.0, 0.01, -0.02), Vec3::new(0.105, 0.05, 0.05), [0.05, 0.06, 0.08, 1.0], 8, false);
            p.ball(eye + Vec3::new(0.0, -0.36, 0.12), Vec3::new(0.21, 0.27, 0.15), [0.17, 0.23, 0.33, 0.1], 10, false);
        });
        b.moving(Move::Glass, Vec3::ZERO, Vec3::X, |p| p.ball(eye + Vec3::new(0.0, -0.42, 0.05), Vec3::new(0.40, 0.74, 1.08), [0.25, 0.3, 0.34, 0.1], 18, true));
    }
    // wings
    let (half, tan) = (span / 2.0, f(m.dihedral).to_radians().tan());
    let (cr, ct, sweep, zw, wy) = (f(m.cr), f(m.ct), f(m.sweep), f(m.wing_z) - f(m.cr) * 0.3, f(m.wing_y));
    let ([tcr, tct], camber, washout) = match d.id { "trainer" => ([0.15, 0.12], 0.02, 2.0f32), "aero" => ([0.16, 0.12], 0.0, 0.0), "bizjet" => ([0.13, 0.1], 0.015, 2.0), _ => ([0.14, 0.1], 0.02, 3.0) };
    let kink = if liner { Some((0.34f32, 0.6f32)) } else { None };
    let chord = |q: f32| match kink { Some((a, r)) => if q < a { lerp(cr, cr * r, q / a) } else { lerp(cr * r, ct, (q - a) / (1.0 - a)) }, None => lerp(cr, ct, q) };
    let flap_end = if liner { 0.62 } else { 0.52 }; let wl = f(m.winglet);
    for s in [1.0f32, -1.0] {
        let dn = f(m.dihedral).to_radians();
        let st = |q: f32| St { f: q, le: Vec3::new(s * q * half, wy + tan * q * half, zw + sweep * q), c: chord(q), n: Vec3::new(-s * dn.sin(), dn.cos(), 0.0), tw: (washout * q).to_radians(), tc: lerp(tcr, tct, q), m: camber };
        let ail = if s > 0.0 { Move::AilRight } else { Move::AilLeft };
        let brk: &[f32] = if liner { &[0.34] } else { &[] };
        b.lifting(&st, 0.74, brk, wl <= 0.0, &[(0.1, flap_end, Move::Flap), (flap_end + 0.01, 0.95, ail)], &[(0.0, 0.1), (0.95, 1.0)], &|q, c, up| uv_wing(q, c, up), white, white_cs);
        if wl > 0.0 { // a blended winglet rising from the tip
            let t0 = st(1.0);
            let sts = [t0, St { le: t0.le + Vec3::new(s * wl * 0.12, wl * 0.3, t0.c * 0.25), c: t0.c * 0.72, n: Vec3::new(-s * 0.72, 0.69, 0.0), tw: 0.0, tc: 0.1, m: 0.0, ..t0 }, St { le: t0.le + Vec3::new(s * wl * 0.22, wl, t0.c * 0.75), c: t0.c * 0.36, n: Vec3::new(-s, 0.06, 0.0), tw: 0.0, tc: 0.08, m: 0.0, ..t0 }];
            surface(&mut b.fixed, &sts, 0.0, 1.0, &|_, _, _| UV_WHITE, c4(if lv.style == "tail" { accent } else { wing_c }, 0.6));
        }
        if d.has_spoilers { for (a, e) in [(0.14, 0.34), (0.36, 0.56)] { // panels on top of the wing
            let q = [st(a), st(e)];
            let rings: Vec<Vec<Vec3>> = q.iter().map(|z| { let top: Vec<Vec3> = (0..=6).map(|i| foil_point(z, lerp(0.52, 0.72, i as f32 / 6.0), true) + z.n * 0.002).collect(); let mut r = top.clone(); r.extend(top.iter().rev().map(|p| *p - z.n * (0.012 * z.c))); r }).collect();
            let (p0, p1) = (foil_point(&q[0], 0.52, true), foil_point(&q[1], 0.52, true)); let mut ax = (p1 - p0).normalize(); if ax.x < 0.0 { ax = -ax; }
            b.moving(Move::Spoiler, p0, ax, |mm| mm.loft(&rings, &|_, _| UV_WHITE, &|_, _| c4([wing_c[0] * 0.93, wing_c[1] * 0.93, wing_c[2] * 0.93], 0.45), false, true));
        } }
        // tailplane (on top of the fin for a T-tail)
        let (ty, tz) = if m.t_tail { (rad * 0.6 + f(m.fin) * 0.95, f(m.tail_z) - f(m.fcr) * 0.15) } else { (rad * 0.3, f(m.tail_z) - f(m.hcr) * 0.6) };
        let (hs, hcr, hct) = (f(m.hspan) / 2.0, f(m.hcr), f(m.hct)); let up = if m.t_tail { 0.0 } else { 3f32.to_radians().tan() };
        let th = |q: f32| St { f: q, le: Vec3::new(s * q * hs, ty + up * q * hs, tz + hcr * 0.45 * q), c: lerp(hcr, hct, q), n: Vec3::Y, tw: 0.0, tc: 0.1, m: 0.0 };
        let tc = if m.t_tail && lv.style == "tail" { c4(accent, 0.6) } else { paint };
        b.lifting(&th, 0.66, &[], true, &[(0.03, 0.97, Move::Elevator)], &[(0.97, 1.0)], &|_, _, _| UV_WHITE, tc, [tc[0] * 0.95, tc[1] * 0.95, tc[2] * 0.95, 0.5]);
        if m.strut {
            let (p, q) = (Vec3::new(s * rad * 0.75, -rad * 0.55, f(m.wing_z) + 0.05), Vec3::new(s * half * 0.55, wy + tan * half * 0.55 - 0.08, f(m.wing_z) + 0.25));
            let z = |le: Vec3| St { f: 0.0, le, c: 0.16, n: Vec3::Y, tw: 0.0, tc: 0.28, m: 0.0 }; surface(&mut b.fixed, &[z(p), z(q)], 0.0, 1.0, &|_, _, _| UV_WHITE, paint);
        }
        if liner { for q in [0.22, 0.42, 0.62] { // fairings over the flap tracks
            let c = chord(q) / 3.5; let z0 = zw + sweep * q + chord(q) * 0.62; let y0 = wy + tan * q * half - chord(q) * 0.04;
            b.fixed.lathe(&[[0.01 * c, z0], [0.16 * c, z0 + 0.4 * c], [0.2 * c, z0 + 1.2 * c], [0.14 * c, z0 + 2.0 * c], [0.01 * c, z0 + 2.6 * c]], Vec3::new(s * q * half, y0, 0.0), 10, false, c4(wing_c, 0.5));
        } }
        at.right = Vec3::new(half + 0.1, wy + tan * half, f(m.wing_z) - cr * 0.3 + sweep + ct * 0.3); at.left = Vec3::new(-at.right.x, at.right.y, at.right.z);
    }
    for (p, c) in [(at.left, [1.0, 0.12, 0.1, 2.0]), (at.right, [0.1, 1.0, 0.25, 2.0])] { b.fixed.ball(p - Vec3::new(p.x.signum() * 0.08, 0.0, 0.0), Vec3::new(0.05, 0.03, 0.09) * (1.0 + rad * 0.3), c, 5, false); }
    // fin
    let (fcr, fct, fz, fh) = (f(m.fcr), f(m.fct), f(m.tail_z) - f(m.fcr) * 0.75, f(m.fin) * if m.t_tail { 1.0 } else { 1.05 });
    let fin = |q: f32| St { f: q, le: Vec3::new(0.0, rad * 0.45 + q * fh, fz + fcr * 0.6 * q), c: lerp(fcr, fct, q), n: Vec3::X, tw: 0.0, tc: 0.11, m: 0.0 };
    b.lifting(&fin, 0.68, &[], !m.t_tail, &[(0.06, 0.94, Move::Rudder)], &[(0.0, 0.06), (0.94, 1.0)], &|q, c, _| uv_fin(c, q), white, white_cs);
    if liner || jet {
        let z = |q: f32| St { f: 0.02, le: Vec3::new(0.0, rad * 0.55 + q * fh, fz - fcr * (0.55 - q * 2.4)), c: fcr * (1.4 - q * 2.0), n: Vec3::X, tw: 0.0, tc: 0.05, m: 0.0 };
        surface(&mut b.fixed, &[z(0.0), z(0.18)], 0.0, 1.0, &|_, c, _| uv_fin(c, 0.02), white);
    }
    if liner { b.fixed.ball(Vec3::new(0.0, wy - rad * 0.15, f(m.wing_z) + cr * 0.1), Vec3::new(rad * 0.82, rad * 0.48, cr * 0.95), [0.765, 0.784, 0.812, 0.4], 16, false); }
    // engines
    if m.engine == "nose" {
        let (rs, z0) = (rad * 0.36, -len / 2.0 + 0.02); let c = Vec3::new(0.0, -0.12 * rad, 0.0);
        let hub = Vec3::new(0.0, -0.12 * rad, z0 - rs * 0.6); let pr = f(m.prop_r); let pitch = if cabin { 1.6 } else { 1.9 };
        b.moving(Move::Prop, hub, Vec3::Z, |p| {
            p.lathe(&[[rs, z0], [rs * 0.96, z0 - rs * 0.5], [rs * 0.78, z0 - rs * 1.15], [rs * 0.45, z0 - rs * 1.7], [0.01, z0 - rs * 2.05]], c, 20, false, c4(accent, 0.9));
            let ring = foil_ring(0.0, 1.0, 6);
            for q in 0..m.prop_n {
                let turn = Quat::from_rotation_z(q as f32 * TAU / m.prop_n as f32);
                let rings: Vec<Vec<Vec3>> = (0..=7).map(|i| { let t = i as f32 / 7.0; let r = lerp(rs * 0.6, pr, t); let beta = (pitch / (TAU * r)).atan(); let ch = pr * (0.1 + 0.07 * (PI * (t + 0.15).min(1.0)).sin()) * if i == 7 { 0.75 } else { 1.0 };
                    ring.iter().map(|(x, up)| { let (yu, yl) = foil_y(*x, 0.09, 0.03); let y = if *up { yu } else { yl } * ch; let xx = (x - 0.35) * ch; hub + turn * Vec3::new(xx * beta.cos() + y * beta.sin(), r, -xx * beta.sin() + y * beta.cos()) }).collect() }).collect();
                p.loft(&rings, &|_, _| UV_WHITE, &|i, _| if i == 7 || i == 6 { [0.95, 0.75, 0.1, 0.4] } else { [0.08, 0.08, 0.09, 0.4] }, false, true);
            }
        });
        b.moving(Move::Disc, hub, Vec3::Z, |p| p.disc(hub, pr, Vec3::Z, 40, &|q| { let a = if q < 0.15 { 0.0 } else if q < 0.86 { lerp(0.5, 0.32, q) } else if q < 0.99 { 0.5 } else { 0.0 }; if q > 0.8 { [0.9, 0.75, 0.2, a * 0.8] } else { [0.1, 0.1, 0.1, a] } }, true));
        for s in [1.0f32, -1.0] { let e = Vec3::new(s * rad * 0.45, -rad * 0.75, -len / 2.0 + len * 0.13); b.fixed.rod(e + Vec3::new(0.0, 0.09, -0.05), e + Vec3::new(0.0, -0.1, 0.06), 0.035, DARK); }
    } else {
        let rear = m.engine == "rear"; let (er, el) = if rear { (rad * 0.42, rad * 2.6) } else { (rad * 0.48, rad * 2.0) };
        for s in [1.0f32, -1.0] {
            let e = if rear { Vec3::new(s * rad * 1.45, rad * 0.35, len * 0.22) } else { Vec3::new(s * span * 0.17, wy - rad * 0.55, f(m.wing_z) - cr * 0.55) };
            let z0 = e.z - el / 2.0; let c = Vec3::new(e.x, e.y, 0.0); let p = |r: f32, q: f32| [r * er, z0 + q * el];
            let lip = b.fixed.v.len();
            b.fixed.lathe(&[p(0.8, 0.26), p(0.84, 0.1), p(0.9, 0.02), p(0.97, 0.0), p(1.02, 0.04), p(1.05, 0.14), p(1.05, 0.38), p(1.0, 0.6), p(0.9, 0.82), p(0.8, 0.97), p(0.77, 1.0), p(0.74, 0.97)], c, 32, false, if lv.style == "tail" { c4(accent, 0.7) } else { paint });
            for v in &mut b.fixed.v[lip..] { if v.pos[2] < z0 + el * 0.05 { v.col = CHROME; } } // the bright ring at the front
            let hub = Vec3::new(e.x, e.y, z0 + el * 0.26);
            b.moving(Move::Fan, hub, Vec3::Z, |q| {
                for i in 0..24 { let (a0, a1) = (i as f32 / 24.0 * TAU, (i as f32 + 0.72) / 24.0 * TAU); let g = if i % 2 == 0 { 0.62 } else { 0.46 };
                    let v = |a: f32, r: f32, z: f32| hub + Vec3::new(a.cos() * r * er, a.sin() * r * er, z); let ix = q.v.len() as u32; let nn = Vec3::new(-(a0.sin()) * 0.5, a0.cos() * 0.5, -0.85).normalize();
                    for pt in [v(a0, 0.2, 0.0), v(a0 + 0.3, 0.8, 0.0), v(a1 + 0.3, 0.8, 0.12 * er), v(a1, 0.2, 0.12 * er)] { q.v.push(PVertex { pos: pt.to_array(), nrm: nn.to_array(), uv: UV_WHITE, col: [g, g * 1.02, g * 1.06, 1.5] }); }
                    q.i.extend_from_slice(&[ix, ix + 2, ix + 1, ix, ix + 3, ix + 2]); }
                q.lathe(&[[er * 0.24, hub.z], [er * 0.2, z0 + el * 0.18], [er * 0.1, z0 + el * 0.12], [0.005, z0 + el * 0.09]], c, 16, false, [0.9, 0.91, 0.93, 0.6]);
                let ix = q.v.len() as u32; for (r, a) in [(0.05, 0.0f32), (0.21, 0.5), (0.2, 1.2), (0.06, 1.0)] { q.v.push(PVertex { pos: (Vec3::new(e.x, e.y, z0 + el * (0.105 + 0.11 * r / 0.22)) + Vec3::new(a.cos(), a.sin(), 0.0) * r * er).to_array(), nrm: [0.0, 0.0, -1.0], uv: UV_WHITE, col: [0.1, 0.1, 0.1, 0.3] }); } q.i.extend_from_slice(&[ix, ix + 2, ix + 1, ix, ix + 3, ix + 2]);
            });
            b.fixed.disc(Vec3::new(e.x, e.y, hub.z + 0.14 * er), er * 0.8, -Vec3::Z, 24, &|_| [0.05, 0.055, 0.06, 0.1], false);
            b.fixed.lathe(&[[er * 0.5, z0 + el * 0.9], [er * 0.45, z0 + el * 1.04], [er * 0.25, z0 + el * 1.16], [0.005, z0 + el * 1.22]], c, 16, false, METAL);
            b.fixed.disc(Vec3::new(e.x, e.y, z0 + el * 0.97), er * 0.74, Vec3::Z, 24, &|_| [0.06, 0.06, 0.065, 0.1], false);
            at.exhausts.push(Vec3::new(e.x, e.y, z0 + el * 1.25));
            let z = |le: Vec3, c: f32, n: Vec3, tc: f32| St { f: 0.0, le, c, n, tw: 0.0, tc, m: 0.0 };
            if rear { surface(&mut b.fixed, &[z(Vec3::new(s * rad * 0.6, e.y, z0 + el * 0.25), el * 0.55, Vec3::Y, 0.14), z(Vec3::new(e.x - s * er * 0.7, e.y, z0 + el * 0.3), el * 0.5, Vec3::Y, 0.14)], 0.0, 1.0, &|_, _, _| UV_WHITE, paint); }
            else { let q = e.x.abs() / half; surface(&mut b.fixed, &[z(Vec3::new(e.x, e.y + er * 0.8, z0 + el * 0.2), el * 0.85, Vec3::X, 0.1), z(Vec3::new(e.x, wy + tan * q * half, zw + sweep * q - 0.2), chord(q) * 0.85, Vec3::X, 0.1)], 0.0, 1.0, &|_, _, _| UV_WHITE, paint); }
        }
    }
    // wheels: each leg turns about its top to fold away
    let wr = f(d.wheel_r); let fixed_gear = !d.gear_retract;
    for (p, kind) in [(d.nose, Move::GearNose), (d.main, Move::GearRight), ([-d.main[0], d.main[1], d.main[2]], Move::GearLeft)] {
        let (x, y, z) = (f(p[0]), f(p[1]), f(p[2])); let nose = kind == Move::GearNose; let r = wr * if nose { 0.8 } else { 1.0 }; let side = if x < 0.0 { -1.0 } else { 1.0 };
        let sh = shape(d, ((z + len / 2.0) / len).clamp(0.0, 1.0));
        let top = Vec3::new(if nose { 0.0 } else if cabin || bubble { side * rad * 0.55 } else { x }, if nose { sh.cy - sh.bot * 0.85 } else if wy < 0.0 { wy - 0.05 } else { -rad * 0.8 }, z);
        let hub = Vec3::new(x, y + r, z); let pair: &[f32] = if liner || (nose && jet) { &[-0.55, 0.55] } else { &[0.0] };
        b.moving(kind, top, if nose { Vec3::X } else { Vec3::Z }, |g| {
            let wheel = |g: &mut Mesh, c: Vec3, w: f32| {
                g.lathe(&[[r * 0.6, -w / 2.0], [r * 0.9, -w / 2.0], [r * 0.98, -w * 0.38], [r, -w * 0.12], [r, w * 0.12], [r * 0.98, w * 0.38], [r * 0.9, w / 2.0], [r * 0.6, w / 2.0]], c, 20, true, TYRE);
                g.lathe(&[[r * 0.6, -w * 0.42], [r * 0.3, -w * 0.46], [r * 0.12, -w * 0.5], [r * 0.12, w * 0.5], [r * 0.3, w * 0.46], [r * 0.6, w * 0.42]], c, 16, true, METAL);
            };
            if fixed_gear { // spring legs and wheel fairings
                g.rod(top, hub, r * 0.13, if nose { CHROME } else { paint }); wheel(g, hub, r * 0.65);
                let v0 = g.v.len(); let pc = hub + Vec3::new(0.0, r * 0.15, 0.0);
                g.lathe(&[[0.02, -1.5], [0.55, -1.1], [0.75, -0.3], [0.7, 0.5], [0.45, 1.3], [0.02, 1.9]].map(|q: [f32; 2]| [q[0] * r * 1.05, q[1] * r]), Vec3::new(0.0, 0.0, 0.0), 16, false, if nose { c4(accent, 0.8) } else { paint });
                for v in &mut g.v[v0..] { v.pos = [v.pos[0] * 0.62 + pc.x, (v.pos[1] * 1.15).max(-r * 0.95) + pc.y, v.pos[2] + pc.z]; }
            } else {
                let o = Vec3::new(hub.x, hub.y + r * 0.6, z); let mid = Vec3::new(o.x, lerp(top.y, o.y, 0.45), z);
                g.rod(top, mid, r * 0.17, METAL); g.rod(mid, o, r * 0.11, CHROME); g.rod(o, hub, r * 0.1, METAL); g.rod(mid + Vec3::new(0.0, 0.0, r * 0.15), hub + Vec3::new(0.0, r * 0.3, r * 0.35), r * 0.05, DARK);
                for q in pair { wheel(g, hub + Vec3::new(q * r * 1.3, 0.0, 0.0), r * 0.62); }
                if pair.len() > 1 { g.rod(hub - Vec3::X * r * 0.8, hub + Vec3::X * r * 0.8, r * 0.08, METAL); }
                if nose { g.ball(Vec3::new(0.0, lerp(top.y, o.y, 0.6), z - r * 0.2), Vec3::splat(r * 0.12), [1.0, 0.96, 0.85, 2.0], 6, false); for q in [-1.0, 1.0] { g.boxy(Vec3::new(q * r * 0.9, top.y - r * 0.5, z - r), Vec3::new(0.015, r * 0.55, r * 1.4), paint); } }
                else { g.boxy(Vec3::new(hub.x + side * r * 0.9, lerp(top.y, o.y, 0.5), z), Vec3::new(0.015, (top.y - o.y).abs() * 0.4, r * 0.9), paint); }
            }
        });
    }
    // antennas, beacon, lights
    for (up, z, h) in [(1.0f32, len * 0.05, 1.0f32), (-1.0, len * 0.12, 0.8)] {
        let sh = shape(d, (z + len / 2.0) / len); let y = sh.cy + if up > 0.0 { sh.top } else { -sh.bot }; let q = |le: Vec3, c: f32| St { f: 0.0, le, c, n: Vec3::X, tw: 0.0, tc: 0.12, m: 0.0 };
        surface(&mut b.fixed, &[q(Vec3::new(0.0, y - up * 0.05, z), 0.2 + len * 0.004), q(Vec3::new(0.0, y + up * (0.18 + len * 0.006) * h, z + 0.12 + len * 0.003), 0.08 + len * 0.002)], 0.0, 1.0, &|_, _, _| UV_WHITE, DARK);
    }
    let ga = m.engine == "nose"; let s5 = shape(d, 0.5);
    at.beacon = if ga { Vec3::new(0.0, rad * 0.45 + fh + 0.06, fz + fcr * 0.6 + fct * 0.35) } else { Vec3::new(0.0, s5.top + s5.cy, len * 0.02) };
    b.fixed.ball(at.beacon, Vec3::splat(0.06 + len * 0.002), [0.7, 0.12, 0.08, 1.0], 8, true);
    let tail = shape(d, 0.985);
    at.tail = Vec3::new(0.0, rad * 0.3, len / 2.0); at.nose = Vec3::new(0.0, -rad * 0.4, -len / 2.0 - 0.3); at.smoke = Vec3::new(0.0, tail.cy, len * 0.49 + 0.3);
    b.parts.insert(0, Part { mesh: b.fixed, kind: Move::Fixed, pivot: Vec3::ZERO, axis: Vec3::X });
    PlaneMeshes { parts: b.parts, at }
}

/// how a plane's moving parts stand
#[derive(Clone, Copy, Debug, Default)]
pub struct Pose { pub flap: f32, pub aileron: f32, pub elevator: f32, pub rudder: f32, pub spoiler: f32, pub gear: f32, pub prop: f32, pub fan: f32 } // flap in degrees, the rest -1..1 or 0..1, prop and fan in radians
/// the angle (radians) a part has turned about its axis, or None when it is not to be drawn
pub fn angle(kind: Move, p: &Pose) -> Option<f32> {
    Some(match kind {
        Move::Fixed | Move::Outside | Move::Disc | Move::Glass => 0.0,
        Move::Flap => p.flap.to_radians(),
        Move::AilRight => -p.aileron * 0.38, Move::AilLeft => p.aileron * 0.38,
        Move::Elevator => -p.elevator * 0.42, Move::Rudder => p.rudder * 0.45,
        Move::Spoiler => -p.spoiler * 0.85,
        Move::GearNose | Move::GearLeft | Move::GearRight => { if p.gear < 0.02 { return None; } let a = (1.0 - p.gear) * 1.5; match kind { Move::GearRight => -a, _ => a } }
        Move::Prop => -p.prop, Move::Fan => p.fan,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planes;
    #[test]
    fn bodies_have_the_right_size() {
        for (i, d) in planes::all().iter().enumerate() {
            let m = build(d, crate::skins::livery(i, 0));
            let (mut lo, mut hi, mut glo) = (Vec3::splat(1e9), Vec3::splat(-1e9), f32::MAX);
            for p in &m.parts {
                assert!(p.mesh.i.len() % 3 == 0 && !p.mesh.i.is_empty() && p.mesh.i.iter().all(|&i| (i as usize) < p.mesh.v.len()), "{:?}", p.kind);
                for v in &p.mesh.v {
                    assert!(v.pos.iter().chain(&v.nrm).chain(&v.uv).all(|x| x.is_finite()), "{} {:?}", d.id, p.kind);
                    assert!((Vec3::from(v.nrm).length() - 1.0).abs() < 0.01);
                    if matches!(p.kind, Move::GearLeft | Move::GearRight) { glo = glo.min(v.pos[1]); } else if !matches!(p.kind, Move::GearNose | Move::Prop | Move::Disc) { lo = lo.min(v.pos.into()); hi = hi.max(v.pos.into()); }
                }
            }
            let (span, l) = (hi.x - lo.x, hi.z - lo.z);
            assert!((span - d.b as f32).abs() < d.b as f32 * 0.12, "{}: span {span} vs {}", d.id, d.b);
            assert!((l - d.model.len as f32).abs() < d.model.len as f32 * 0.2, "{}: length {l}", d.id);
            // the wheels reach the ground point the physics uses
            assert!((glo - d.main[1] as f32).abs() < 0.08, "{}: wheels bottom {glo} vs {}", d.id, d.main[1]);
            for k in [Move::Flap, Move::AilLeft, Move::AilRight, Move::Elevator, Move::Rudder] { assert!(m.parts.iter().any(|p| p.kind == k), "{} {k:?}", d.id); }
        }
    }
    #[test]
    fn surfaces_move_the_right_way() {
        let d = &planes::all()[0]; let m = build(d, crate::skins::livery(0, 0));
        // the back edge of a surface, after it has moved, compared with before
        let back = |k: Move, pose: Pose| { let p = m.parts.iter().filter(|p| p.kind == k).max_by(|a, b| a.pivot.x.total_cmp(&b.pivot.x)).unwrap(); let v = p.mesh.v.iter().max_by(|a, b| a.pos[2].total_cmp(&b.pos[2])).unwrap(); let q = Vec3::from(v.pos) - p.pivot; Quat::from_axis_angle(p.axis, angle(k, &pose).unwrap()) * q - q };
        assert!(back(Move::Flap, Pose { flap: 30.0, ..Default::default() }).y < -0.05, "flaps go down");
        assert!(back(Move::AilRight, Pose { aileron: 1.0, ..Default::default() }).y > 0.02, "rolling right lifts the right aileron");
        assert!(back(Move::AilLeft, Pose { aileron: 1.0, ..Default::default() }).y < -0.02);
        assert!(back(Move::Elevator, Pose { elevator: 1.0, ..Default::default() }).y > 0.02, "pulling lifts the elevator");
        assert!(back(Move::Rudder, Pose { rudder: 1.0, ..Default::default() }).x > 0.02);
        assert!(angle(Move::GearNose, &Pose::default()).is_none());
    }
}
