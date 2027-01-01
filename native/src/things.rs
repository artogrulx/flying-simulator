//! Shapes for everything that stands, floats or drives in the world, made of the game's textures: trees, houses, hangars,
//! terminals, towers, windsocks, signs, balloons, birds, crates, rings.
use crate::render::SVertex;
use crate::texgen::*;
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

pub type Rgb = [f32; 3];
/// how a surface looks: colour, glow (0 none, 1 windows lit at night, 2+ a lamp), texture, size of the texture in metres
#[derive(Clone, Copy)]
pub struct Mat { pub c: Rgb, pub glow: f32, pub layer: f32, pub m: Vec2 }
pub fn mat(c: Rgb, layer: usize, m: f32) -> Mat { Mat { c, glow: 0.0, layer: layer as f32, m: Vec2::splat(m) } }
impl Mat { pub fn glow(mut self, g: f32) -> Mat { self.glow = g; self } pub fn tint(mut self, n: u32) -> Mat { self.layer += 100.0 * n as f32; self } pub fn size(mut self, x: f32, y: f32) -> Mat { self.m = Vec2::new(x, y); self } }

#[derive(Default, Clone)]
pub struct SMesh { pub v: Vec<SVertex>, pub i: Vec<u32> }
impl SMesh {
    pub fn vert(&mut self, p: Vec3, n: Vec3, uv: Vec2, m: &Mat, shade: f32) -> u32 { self.v.push(SVertex { pos: p.to_array(), nrm: n.to_array(), uv: uv.to_array(), col: [m.c[0] * shade, m.c[1] * shade, m.c[2] * shade, m.glow], layer: m.layer }); self.v.len() as u32 - 1 }
    /// four corners, the texture running along the first side (u) and up (v)
    pub fn quad(&mut self, p: [Vec3; 4], m: &Mat) { let w = (p[1] - p[0]).length() / m.m.x; let h = (p[3] - p[0]).length() / m.m.y; self.quad_uv(p, [Vec2::new(0.0, 0.0), Vec2::new(w, 0.0), Vec2::new(w, -h), Vec2::new(0.0, -h)], m); }
    pub fn quad_uv(&mut self, p: [Vec3; 4], uv: [Vec2; 4], m: &Mat) { let n = (p[1] - p[0]).cross(p[3] - p[0]).normalize_or(Vec3::Y); let b = self.v.len() as u32; for k in 0..4 { self.vert(p[k], n, uv[k], m, 1.0); } self.i.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]); }
    pub fn tri(&mut self, p: [Vec3; 3], uv: [Vec2; 3], m: &Mat) { let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(Vec3::Y); let b = self.v.len() as u32; for k in 0..3 { self.vert(p[k], n, uv[k], m, 1.0); } self.i.extend_from_slice(&[b, b + 1, b + 2]); }
    /// a box standing on y0: walls and a lid
    pub fn boxy(&mut self, c: Vec3, half: Vec2, h: f32, wall: &Mat, top: &Mat) {
        let q = |x: f32, y: f32, z: f32| c + Vec3::new(x * half.x, y * h, z * half.y);
        for (a, b) in [((-1.0, 1.0), (1.0, 1.0)), ((1.0, 1.0), (1.0, -1.0)), ((1.0, -1.0), (-1.0, -1.0)), ((-1.0, -1.0), (-1.0, 1.0))] { self.quad([q(a.0, 0.0, a.1), q(b.0, 0.0, b.1), q(b.0, 1.0, b.1), q(a.0, 1.0, a.1)], wall); }
        self.quad([q(-1.0, 1.0, 1.0), q(1.0, 1.0, 1.0), q(1.0, 1.0, -1.0), q(-1.0, 1.0, -1.0)], top);
    }
    /// a round shape from (radius, height) steps
    pub fn lathe(&mut self, c: Vec3, prof: &[Vec2], k: usize, m: &Mat, col: &dyn Fn(usize, f32) -> Rgb) {
        let b = self.v.len() as u32; let hmin = prof[0].y; let span = (prof[prof.len() - 1].y - hmin).abs().max(1e-3);
        for (i, p) in prof.iter().enumerate() {
            let (a, z) = (prof[i.saturating_sub(1)], prof[(i + 1).min(prof.len() - 1)]); let t = (z - a).normalize_or(Vec2::Y);
            for j in 0..=k { let (s, co) = (j as f32 / k as f32 * TAU).sin_cos(); let n = Vec3::new(co * t.y, -t.x, s * t.y).normalize_or(Vec3::Y); let u = j as f32 / k as f32; let mut mm = *m; mm.c = col(j, u); self.vert(c + Vec3::new(co * p.x, p.y, s * p.x), n, Vec2::new(u * TAU * 1.0 / m.m.x, -(p.y - hmin) / span / m.m.y), &mm, 1.0); }
        }
        let w = k as u32 + 1;
        for i in 0..prof.len() as u32 - 1 { for j in 0..k as u32 { let a = b + i * w + j; self.i.extend_from_slice(&[a, a + w, a + 1, a + 1, a + w, a + w + 1]); } }
    }
    pub fn rod(&mut self, a: Vec3, b: Vec3, r: f32, m: &Mat) {
        let ax = (b - a).normalize_or(Vec3::Y); let s = ax.cross(if ax.y.abs() < 0.9 { Vec3::Y } else { Vec3::X }).normalize(); let t = ax.cross(s); let base = self.v.len() as u32;
        for j in 0..=6 { let (sn, cs) = (j as f32 / 6.0 * TAU).sin_cos(); let n = s * cs + t * sn; self.vert(a + n * r, n, Vec2::new(j as f32 / 6.0, 0.0), m, 1.0); self.vert(b + n * r, n, Vec2::new(j as f32 / 6.0, 1.0), m, 1.0); }
        for j in 0..6u32 { let q = base + j * 2; self.i.extend_from_slice(&[q, q + 1, q + 2, q + 2, q + 1, q + 3]); }
    }
    pub fn torus(&mut self, r: f32, tube: f32, k: usize, m: &Mat) { // stands upright, its hole along z
        let b = self.v.len() as u32; let q = 14u32;
        for i in 0..=k { let (s, c) = (i as f32 / k as f32 * TAU).sin_cos(); for j in 0..=q { let (st, ct) = (j as f32 / q as f32 * TAU).sin_cos(); let n = Vec3::new(c * ct, s * ct, st); let mut mm = *m; if (i / 4) % 2 == 1 { mm.c = mm.c.map(|v| v * 0.62 + 0.36); } self.vert(Vec3::new(c * r, s * r, 0.0) + n * tube, n, Vec2::new(i as f32 / 6.0, j as f32 / q as f32), &mm, 1.0); } }
        let w = q + 1; for i in 0..k as u32 { for j in 0..q { let a = b + i * w + j; self.i.extend_from_slice(&[a, a + 1, a + w, a + 1, a + w + 1, a + w]); } }
    }
    pub fn add(&mut self, o: &SMesh, at: Vec3, yaw: f32) {
        let b = self.v.len() as u32; let (s, c) = yaw.sin_cos(); let r = |p: [f32; 3]| [c * p[0] + s * p[2], p[1], c * p[2] - s * p[0]];
        for v in &o.v { let p = r(v.pos); self.v.push(SVertex { pos: [p[0] + at.x, p[1] + at.y, p[2] + at.z], nrm: r(v.nrm), ..*v }); }
        self.i.extend(o.i.iter().map(|i| i + b));
    }
    pub fn radius(&self) -> f32 { self.v.iter().map(|v| Vec3::from(v.pos).length()).fold(0.0, f32::max) }
}
const WHITE: Rgb = [1.0; 3];
const V: fn(f32, f32, f32) -> Vec3 = Vec3::new;

// ---- trees and houses (one metre high or wide: scaled at every place) ----
pub fn conifer() -> SMesh {
    let mut m = SMesh::default(); let bark = mat([0.30, 0.22, 0.15], WOOD, 1.0);
    m.rod(V(0.0, -0.05, 0.0), V(0.0, 0.3, 0.0), 0.022, &bark);
    let k = 9; let lf = mat(WHITE, NEEDLE, 1.0).tint(1);
    for (y0, y1, r) in [(0.10, 0.52, 0.225), (0.30, 0.75, 0.175), (0.55, 1.0, 0.115)] {
        for j in 0..k { let (a, b) = (j as f32 / k as f32 * TAU, (j + 1) as f32 / k as f32 * TAU); let mid = (a + b) / 2.0;
            let p = [V(a.cos() * r, y0, a.sin() * r), V(b.cos() * r, y0, b.sin() * r), V(0.0, y1, 0.0)]; let (u0, u1) = (j as f32 / k as f32 * 2.0, (j + 1) as f32 / k as f32 * 2.0);
            let base = m.v.len() as u32; let n = V(mid.cos(), 0.55, mid.sin()).normalize();
            for (q, uv) in p.iter().zip([Vec2::new(u0, 0.98), Vec2::new(u1, 0.98), Vec2::new((u0 + u1) / 2.0, 0.02)]) { let sh = 0.62 + 0.5 * q.y; m.vert(*q, n, uv, &lf, sh); }
            m.i.extend_from_slice(&[base, base + 2, base + 1]);
        }
    }
    m
}
pub fn broadleaf(near: bool) -> SMesh {
    let mut m = SMesh::default(); let bark = mat([0.33, 0.27, 0.2], WOOD, 1.0); let lf = mat(WHITE, LEAF, 1.0).tint(1);
    if near { m.rod(V(0.0, -0.05, 0.0), V(0.0, 0.48, 0.0), 0.035, &bark); }
    // a few clumps of leaves near by, one far away
    const NEAR: [(Vec3, f32); 4] = [(Vec3::new(0.0, 0.69, 0.0), 0.31), (Vec3::new(0.2, 0.55, 0.08), 0.2), (Vec3::new(-0.18, 0.56, 0.12), 0.21), (Vec3::new(0.02, 0.53, -0.22), 0.2)];
    const FAR: [(Vec3, f32); 1] = [(Vec3::new(0.0, 0.62, 0.0), 0.38)];
    for (c, r) in if near { &NEAR[..] } else { &FAR[..] } {
        let (c, r) = (*c, *r); let (n, k) = if near { (4usize, 7usize) } else { (3, 6) }; let b = m.v.len() as u32;
        for i in 0..=n { let (s, co) = (i as f32 / n as f32 * PI).sin_cos(); for j in 0..=k { let (sj, cj) = (j as f32 / k as f32 * TAU).sin_cos(); let d = V(s * cj, co, s * sj); let p = c + d * r * V(1.0, 0.95, 1.0); m.vert(p, (d + V(0.0, 0.25, 0.0)).normalize(), Vec2::new(j as f32 / k as f32 * 2.0 + c.x * 3.0, i as f32 / n as f32 + c.z * 3.0), &lf, 0.55 + 0.5 * p.y); } }
        let w = k as u32 + 1; for i in 0..n as u32 { for j in 0..k as u32 { let a = b + i * w + j; m.i.extend_from_slice(&[a, a + 1, a + w, a + 1, a + w + 1, a + w]); } }
    }
    m
}
/// a small house: 1 x 1 on the ground, walls 1 high, the ridge at 1.55
pub fn house() -> SMesh {
    let mut m = SMesh::default(); let wall = mat(WHITE, HOUSE, 1.0).tint(1).glow(1.0); let gable = mat(WHITE, FABRIC, 1.0).tint(1); let roof = mat(WHITE, TILES, 1.0).tint(2);
    let c = [V(-0.5, 0.0, 0.5), V(0.5, 0.0, 0.5), V(0.5, 0.0, -0.5), V(-0.5, 0.0, -0.5)];
    for i in 0..4 { let (a, b) = (c[i], c[(i + 1) % 4]); let dn = V(0.0, -0.6, 0.0); m.quad_uv([a, b, b + Vec3::Y, a + Vec3::Y], [Vec2::new(0.0, 0.5), Vec2::new(1.0, 0.5), Vec2::new(1.0, 0.0), Vec2::ZERO], &wall); m.quad([a + dn, b + dn, b, a], &gable); }
    let (r0, r1) = (V(-0.5, 1.55, 0.0), V(0.5, 1.55, 0.0)); let o = 0.06; let e = |x: f32, z: f32| V(x * (1.0 + o), 0.94, z * (1.0 + o * 1.8));
    let (r0e, r1e) = (r0 - V(o / 2.0, 0.0, 0.0), r1 + V(o / 2.0, 0.0, 0.0)); let uv = [Vec2::new(0.0, 1.0), Vec2::new(2.0, 1.0), Vec2::new(2.0, 0.0), Vec2::ZERO];
    m.quad_uv([e(-0.5, 0.5), e(0.5, 0.5), r1e, r0e], uv, &roof); m.quad_uv([e(0.5, -0.5), e(-0.5, -0.5), r0e, r1e], uv, &roof);
    m.tri([V(0.5, 1.0, 0.5), V(0.5, 1.0, -0.5), r1], [Vec2::ZERO, Vec2::X, Vec2::Y], &gable); m.tri([V(-0.5, 1.0, -0.5), V(-0.5, 1.0, 0.5), r0], [Vec2::ZERO, Vec2::X, Vec2::Y], &gable);
    m.boxy(V(0.22, 1.2, -0.18), Vec2::new(0.05, 0.05), 0.5, &mat([0.8, 0.62, 0.55], BRICK, 1.0), &mat([0.3; 3], CONCRETE, 1.0));
    m
}

// ---- airport buildings (metres) ----
pub fn hangar(w: f32, l: f32, h: f32, col: Rgb) -> SMesh {
    let mut m = SMesh::default(); let sheet = mat(col, METAL, 6.0); let roof = mat([col[0] * 0.85, col[1] * 0.87, col[2] * 0.9], METAL, 5.0); let dark = mat([0.42, 0.45, 0.5], METAL, 9.0); let conc = mat([0.7; 3], CONCRETE, 12.0);
    m.boxy(V(0.0, -2.5, 0.0), Vec2::new(w / 2.0, l / 2.0), h * 0.62 + 2.5, &sheet, &roof);
    // a curved roof, and the round ends
    let n = 14; let arc = |i: usize| { let a = i as f32 / n as f32 * PI; V(-a.cos() * w / 2.0 * 1.01, h * 0.62 + a.sin() * h * 0.38, 0.0) };
    for i in 0..n { let (a, b) = (arc(i), arc(i + 1)); let z = V(0.0, 0.0, l / 2.0 + 0.3); m.quad([b + z, b - z, a - z, a + z], &roof); for s in [1.0f32, -1.0] { let z = V(0.0, 0.0, l / 2.0 * s); let c = V(0.0, h * 0.62, 0.0) + z; let q = |p: Vec3| Vec2::new(p.x / 6.0, -p.y / 6.0); if s > 0.0 { m.tri([c, b + z, a + z], [q(c), q(b), q(a)], &sheet); } else { m.tri([c, a + z, b + z], [q(c), q(a), q(b)], &sheet); } } }
    // sliding doors at the front, lamps above them, a stripe
    let dz = l / 2.0 + 0.12; let dh = h * 0.6; for i in 0..4 { let x0 = -w * 0.42 + i as f32 * w * 0.21; m.quad([V(x0, 0.0, dz + (i % 2) as f32 * 0.25), V(x0 + w * 0.205, 0.0, dz + (i % 2) as f32 * 0.25), V(x0 + w * 0.205, dh, dz + (i % 2) as f32 * 0.25), V(x0, dh, dz + (i % 2) as f32 * 0.25)], &dark); }
    for i in 0..3 { m.boxy(V((i as f32 - 1.0) * w * 0.28, dh + 0.7, dz + 0.2), Vec2::new(0.5, 0.15), 0.25, &mat([1.0, 0.9, 0.7], FLAT, 1.0).glow(2.2), &conc); }
    m.boxy(V(w * 0.38, 0.0, -l * 0.1 + dz * 0.0), Vec2::new(w * 0.14, l * 0.28), 3.2, &mat([0.85, 0.83, 0.8], HOUSE, 12.0).glow(1.0), &conc);
    m
}
pub fn terminal(w: f32, l: f32, h: f32) -> SMesh {
    let mut m = SMesh::default(); let glass = mat(WHITE, FACADE, 1.0).size(24.0, 12.0).glow(1.0); let conc = mat([0.86, 0.87, 0.9], CONCRETE, 10.0); let trim = mat([0.88, 0.9, 0.93], METAL, 30.0); let office = mat([0.92, 0.93, 0.95], OFFICE, 1.0).size(28.0, 28.0).glow(1.0);
    m.boxy(V(0.0, -2.5, 0.0), Vec2::new(w / 2.0, l / 2.0), 3.7, &conc, &conc); m.boxy(V(0.0, 1.2, 0.0), Vec2::new(w / 2.0 - 0.4, l / 2.0 - 0.4), h - 1.2, &glass, &conc);
    // a wing-like roof that sticks out over the front
    let n = 16; let r = |i: usize| { let t = i as f32 / n as f32; V(0.0, h + 0.4 + (t * PI).sin() * h * 0.28 + t * 1.4, lerp(-l / 2.0 - 3.0, l / 2.0 + 7.0, t)) };
    for i in 0..n { let (a, b) = (r(i), r(i + 1)); let x = V(w / 2.0 + 2.5, 0.0, 0.0); m.quad([b - x, b + x, a + x, a - x], &trim); m.quad([a - x - Vec3::Y * 0.5, a + x - Vec3::Y * 0.5, b + x - Vec3::Y * 0.5, b - x - Vec3::Y * 0.5], &conc); for s in [-1.0f32, 1.0] { let xx = x * s; m.quad([a + xx - Vec3::Y * 0.5, b + xx - Vec3::Y * 0.5, b + xx, a + xx], &trim); let y0 = h; m.quad([V(s * w * 0.499, y0, a.z.clamp(-l / 2.0, l / 2.0)), V(s * w * 0.499, y0, b.z.clamp(-l / 2.0, l / 2.0)), V(s * w * 0.499, b.y - 0.5, b.z.clamp(-l / 2.0, l / 2.0)), V(s * w * 0.499, a.y - 0.5, a.z.clamp(-l / 2.0, l / 2.0))], &trim); } }
    m.quad([r(n) - V(w / 2.0 + 2.5, 0.5, 0.0), r(n) + V(w / 2.0 + 2.5, -0.5, 0.0), r(n) + V(w / 2.0 + 2.5, 0.0, 0.0), r(n) - V(w / 2.0 + 2.5, 0.0, 0.0)], &trim);
    m.quad([V(-w / 2.0 + 0.4, h, l / 2.0 - 0.4), V(w / 2.0 - 0.4, h, l / 2.0 - 0.4), V(w / 2.0 - 0.4, h + 3.3, l / 2.0 - 0.4), V(-w / 2.0 + 0.4, h + 3.3, l / 2.0 - 0.4)], &glass);
    m.boxy(V(-w * 0.32, 0.0, -l / 2.0 - 9.0), Vec2::new(w * 0.14, 9.0), h * 1.5, &office, &conc);
    for i in -4..=4 { m.rod(V(i as f32 * w / 9.0, 0.0, l / 2.0 + 5.0), V(i as f32 * w / 9.0, h + 1.2, l / 2.0 + 5.0), 0.28, &trim); }
    // boarding bridges on the apron side
    let k = ((w / 48.0) as i32).max(1); for i in 0..k { let x = (i as f32 - (k - 1) as f32 / 2.0) * 48.0; let z = l / 2.0; let br = mat([0.8, 0.82, 0.85], METAL, 8.0); m.boxy(V(x, 3.4, z + 11.0), Vec2::new(1.6, 11.0), 2.8, &br, &br); m.boxy(V(x, 3.2, z + 23.0), Vec2::new(2.4, 2.2), 3.2, &br, &br); m.boxy(V(x, 0.0, z + 21.0), Vec2::new(0.7, 0.7), 3.4, &conc, &conc); m.boxy(V(x, 6.3, z + 24.0), Vec2::new(1.0, 0.1), 0.3, &mat([1.0, 0.9, 0.7], FLAT, 1.0).glow(2.0), &br); }
    m
}
fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
pub fn tower(h: f32) -> SMesh {
    let mut m = SMesh::default(); let conc = mat([0.9, 0.91, 0.93], CONCRETE, 1.0); let white = |_: usize, _: f32| -> Rgb { [0.9, 0.91, 0.93] };
    m.lathe(Vec3::ZERO, &[Vec2::new(4.0, -2.5), Vec2::new(3.2, h * 0.3), Vec2::new(2.8, h * 0.75), Vec2::new(4.4, h * 0.82), Vec2::new(5.6, h * 0.84)], 20, &conc, &white);
    m.lathe(Vec3::ZERO, &[Vec2::new(5.6, h * 0.84), Vec2::new(6.6, h)], 20, &mat(WHITE, FACADE, 1.0).size(1.6, 4.0).glow(0.8), &|_, _| WHITE); // the glass cab
    m.lathe(Vec3::ZERO, &[Vec2::new(7.2, h), Vec2::new(7.2, h + 0.7), Vec2::new(4.0, h + 1.5), Vec2::new(0.02, h + 1.8)], 20, &conc, &white);
    m.rod(V(0.0, h + 1.6, 0.0), V(0.0, h + 7.0, 0.0), 0.12, &mat([0.85, 0.2, 0.15], FLAT, 1.0)); m.boxy(V(2.0, h + 1.6, 1.0), Vec2::new(1.4, 0.2), 0.8, &mat([0.9, 0.4, 0.1], METAL, 3.0), &conc);
    m.boxy(V(9.0, -2.5, 0.0), Vec2::new(6.0, 5.0), 7.0, &mat([0.93, 0.92, 0.9], HOUSE, 16.0).glow(1.0), &conc);
    m
}
pub fn fuel_tank() -> SMesh { let mut m = SMesh::default(); m.lathe(Vec3::ZERO, &[Vec2::new(5.0, -1.0), Vec2::new(5.0, 7.0), Vec2::new(4.6, 7.4), Vec2::new(0.02, 8.0)], 22, &mat(WHITE, METAL, 1.0), &|_, _| [0.92, 0.93, 0.95]); m }
/// a tank lorry, a bus or a little baggage tractor
pub fn lorry(kind: u32) -> SMesh {
    let mut m = SMesh::default(); let tyre = mat([0.12; 3], FLAT, 1.0); let glass = mat([0.25, 0.32, 0.4], FLAT, 1.0); let lamp = mat([1.0, 0.95, 0.8], FLAT, 1.0).glow(2.0);
    let (l, body): (f32, Rgb) = match kind { 0 => (8.5, [0.93, 0.93, 0.95]), 1 => (11.0, [0.95, 0.8, 0.15]), _ => (3.4, [0.95, 0.55, 0.1]) }; let b = mat(body, FABRIC, 3.0);
    for (x, z) in [(-1.05, -l * 0.33), (1.05, -l * 0.33), (-1.05, l * 0.33), (1.05, l * 0.33)] { m.rod(V(x - 0.15, 0.45, z), V(x + 0.15, 0.45, z), 0.45, &tyre); }
    match kind {
        0 => { m.boxy(V(0.0, 0.5, -l * 0.36), Vec2::new(1.2, 1.1), 2.1, &b, &b); m.boxy(V(0.0, 1.5, -l * 0.36 - 1.12), Vec2::new(1.05, 0.02), 0.9, &glass, &glass); let k = V(0.0, 1.75, l * 0.12); m.rod(k - V(0.0, 0.0, l * 0.32), k + V(0.0, 0.0, l * 0.36), 1.05, &mat([0.82, 0.12, 0.12], METAL, 6.0)); }
        1 => { m.boxy(V(0.0, 0.45, 0.0), Vec2::new(1.3, l / 2.0), 2.6, &b, &mat(WHITE, FABRIC, 3.0)); m.boxy(V(0.0, 1.5, 0.0), Vec2::new(1.32, l / 2.0 - 0.3), 1.0, &glass, &glass); }
        _ => { m.boxy(V(0.0, 0.35, 0.0), Vec2::new(0.85, l / 2.0), 0.8, &b, &b); m.boxy(V(0.0, 1.1, 0.3), Vec2::new(0.6, 0.5), 0.9, &glass, &b); }
    }
    for x in [-0.8, 0.8] { m.boxy(V(x, 0.8, -l / 2.0 - 0.05), Vec2::new(0.14, 0.05), 0.2, &lamp, &lamp); }
    m
}
/// words on a board with two sides
pub fn sign(text: &str, bg: Rgb, fg: Rgb) -> SMesh {
    let mut m = SMesh::default(); let n = text.chars().count() as f32; let (w, h) = (0.42 * n + 0.5, 1.0); let b = mat(bg, FLAT, 1.0).glow(0.0); let post = mat([0.5; 3], METAL, 1.0);
    m.boxy(V(0.0, 0.35, 0.0), Vec2::new(w / 2.0, 0.12), h, &b, &post); for x in [-0.35, 0.35] { m.rod(V(x * w, -0.5, 0.0), V(x * w, 0.4, 0.0), 0.05, &post); }
    for s in [1.0f32, -1.0] { for (i, c) in text.chars().enumerate() { let Some(k) = CHARS.chars().position(|q| q == c) else { continue }; let x0 = (i as f32 - n / 2.0) * 0.42 + 0.02; let z = 0.135 * s;
        let (u, v) = ((k % 8) as f32 / 8.0, (k / 8) as f32 / 5.0); let uv = [Vec2::new(u, v + 0.2), Vec2::new(u + 0.125, v + 0.2), Vec2::new(u + 0.125, v), Vec2::new(u, v)];
        let mm = Mat { c: fg, glow: 0.0, layer: LETTERS as f32 + 300.0, m: Vec2::ONE }; let p = |x: f32, y: f32| V((x0 + x) * s, 0.42 + y, z); m.quad_uv([p(0.0, 0.0), p(0.38, 0.0), p(0.38, 0.86), p(0.0, 0.86)], uv, &mm); } }
    m
}
pub fn sock_pole() -> SMesh { let mut m = SMesh::default(); m.rod(V(0.0, -0.5, 0.0), V(0.0, 6.0, 0.0), 0.09, &mat([0.9, 0.35, 0.15], FLAT, 1.0)); m.rod(V(0.0, 5.7, 0.0), V(0.35, 5.7, 0.0), 0.04, &mat([0.8; 3], METAL, 1.0)); m }
/// the cloth of a windsock, blowing toward +x
pub fn sock() -> SMesh {
    let mut m = SMesh::default(); let k = 12usize;
    for i in 0..5 { let (x0, x1) = (0.3 + i as f32 * 0.68, 0.3 + (i + 1) as f32 * 0.68); let r = |x: f32| lerp(0.45, 0.22, (x - 0.3) / 3.4); let mm = mat(if i % 2 == 0 { [0.96, 0.35, 0.1] } else { [0.96, 0.96, 0.93] }, FABRIC, 1.0);
        for j in 0..k { let (s0, c0) = (j as f32 / k as f32 * TAU).sin_cos(); let (s1, c1) = ((j + 1) as f32 / k as f32 * TAU).sin_cos(); m.quad([V(x0, c0 * r(x0), s0 * r(x0)), V(x1, c0 * r(x1), s0 * r(x1)), V(x1, c1 * r(x1), s1 * r(x1)), V(x0, c1 * r(x0), s1 * r(x0))], &mm); } }
    m
}

// ---- in the air ----
pub fn balloon(k: usize) -> SMesh {
    const P: [[Rgb; 3]; 5] = [[[0.90, 0.22, 0.27], [1.0, 0.82, 0.25], [0.95, 0.98, 0.93]], [[0.11, 0.44, 0.85], [1.0; 3], [1.0, 0.54, 0.12]], [[0.48, 0.18, 0.97], [1.0, 0.35, 0.82], [1.0, 0.82, 0.25]], [[0.05, 0.62, 0.43], [0.96, 0.95, 0.87], [0.88, 0.48, 0.37]], [[0.07, 0.09, 0.15], [0.96, 0.62, 0.04], [0.94, 0.27, 0.27]]];
    let p = P[k % 5]; let mut m = SMesh::default(); let n = 26;
    let prof: Vec<Vec2> = (0..=n).map(|i| { let t = i as f32 / n as f32; let a = t * PI; Vec2::new((8.6 * a.sin() * (1.0 - 0.28 * (1.0 - t) * a.sin()) + if t < 0.12 { 1.2 } else { 0.0 }).max(0.12), -8.0 + 17.5 * (0.5 - 0.5 * a.cos()) + 8.0) }).collect();
    // sixteen cloth panels, with a band of the third colour
    let g = 16usize; for i in 0..g { let (a0, a1) = (i as f32 / g as f32 * TAU, (i + 1) as f32 / g as f32 * TAU);
        for j in 0..n { let t = j as f32 / n as f32; let band = match k % 3 { 0 => { let s = 0.42 + (i % 4) as f32 * 0.06; t > s && t < s + 0.1 } 1 => (t - 0.55).abs() < 0.12 * (1.0 - ((i % 2) as f32)), _ => t > 0.34 && t < 0.42 }; let mm = mat(if band { p[2] } else { p[i % 2] }, CLOTH, 1.0);
            for s in 0..2 { let (b0, b1) = (lerp(a0, a1, s as f32 / 2.0), lerp(a0, a1, (s + 1) as f32 / 2.0)); let q = |a: f32, v: Vec2| V(a.cos() * v.x, v.y, a.sin() * v.x); let (u0, u1) = ((i as f32 + s as f32 / 2.0) / 8.0, (i as f32 + (s + 1) as f32 / 2.0) / 8.0);
                m.quad_uv([q(b1, prof[j]), q(b0, prof[j]), q(b0, prof[j + 1]), q(b1, prof[j + 1])], [Vec2::new(u1, -t * 2.0), Vec2::new(u0, -t * 2.0), Vec2::new(u0, -(t + 1.0 / n as f32) * 2.0), Vec2::new(u1, -(t + 1.0 / n as f32) * 2.0)], &mm); } } }
    // smooth normals: straight out from the middle
    for v in &mut m.v { let c = V(0.0, 9.0, 0.0); v.nrm = (Vec3::from(v.pos) - c).normalize().to_array(); }
    let wick = mat(WHITE, WICKER, 1.4); m.boxy(V(0.0, -5.2, 0.0), Vec2::new(0.85, 0.85), 1.2, &wick, &mat([0.3, 0.2, 0.12], FLAT, 1.0)); let rope = mat([0.33, 0.32, 0.3], FLAT, 1.0);
    for (x, z) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] { m.rod(V(x * 0.8, -4.1, z * 0.8), V(x * 1.0, 0.6, z * 1.0), 0.035, &rope); }
    for (x, z) in [(0.35, 0.3), (-0.3, -0.2)] { m.boxy(V(x, -4.6, z), Vec2::new(0.16, 0.16), 1.2, &mat([0.2, 0.3, 0.6], FABRIC, 1.0), &mat([0.85, 0.65, 0.5], FLAT, 1.0)); }
    m
}
/// a bird with its wings at one point of the beat (-1 down to 1 up)
pub fn bird(beat: f32) -> SMesh {
    let mut m = SMesh::default(); let c = mat([0.23, 0.23, 0.26], FLAT, 1.0); let y = beat * 0.62; let z2 = Vec2::ZERO;
    m.tri([V(-0.07, 0.0, 0.0), V(0.07, 0.0, 0.0), V(0.0, 0.0, -0.45)], [z2; 3], &c); m.tri([V(-0.07, 0.0, 0.0), V(0.0, 0.0, 0.5), V(0.07, 0.0, 0.0)], [z2; 3], &c);
    for s in [1.0f32, -1.0] { m.tri([V(0.0, 0.0, -0.28), V(0.0, 0.0, 0.2), V(s * 0.55, y * 0.55, 0.0)], [z2; 3], &c); m.tri([V(s * 0.55, y * 0.55, -0.14), V(s * 0.55, y * 0.55, 0.12), V(s * 1.1, y * 0.8, 0.22)], [z2; 3], &c); }
    m
}
pub fn crate_box() -> SMesh { let mut m = SMesh::default(); let w = mat(WHITE, WOOD, 1.5).size(1.5, 1.3); m.boxy(V(0.0, -0.65, 0.0), Vec2::splat(0.75), 1.3, &w, &mat(WHITE, WOOD, 1.5)); m.quad([V(-0.75, -0.65, -0.75), V(0.75, -0.65, -0.75), V(0.75, -0.65, 0.75), V(-0.75, -0.65, 0.75)], &w);
    let red = mat([0.85, 0.12, 0.12], FLAT, 1.0); for (a, b) in [(0.12, 0.38), (0.38, 0.12)] { m.quad([V(-a, -b, 0.76), V(a, -b, 0.76), V(a, b, 0.76), V(-a, b, 0.76)], &red); m.quad([V(a, -b, -0.76), V(-a, -b, -0.76), V(-a, b, -0.76), V(a, b, -0.76)], &red); m.quad([V(-a, 0.66, b), V(a, 0.66, b), V(a, 0.66, -b), V(-a, 0.66, -b)], &red); } m }
pub fn chute() -> SMesh {
    let mut m = SMesh::default(); let (k, n) = (12usize, 6usize); let r = 4.2; let dome = |i: f32, a: f32| { let b = i / n as f32 * PI * 0.42; let puff = 1.0; V(a.cos() * b.sin() * r * puff, 5.0 + b.cos() * r, a.sin() * b.sin() * r * puff) };
    for i in 0..k { let mm = mat(if i % 2 == 0 { [0.98, 0.42, 0.1] } else { [0.97, 0.97, 0.95] }, FABRIC, 2.0); let (a0, a1) = (i as f32 / k as f32 * TAU, (i + 1) as f32 / k as f32 * TAU);
        for j in 0..n { let (p, q) = (j as f32, j as f32 + 1.0); m.quad_uv([dome(q, a0), dome(q, a1), dome(p, a1), dome(p, a0)], [Vec2::new(0.0, q / 3.0), Vec2::new(1.0, q / 3.0), Vec2::new(1.0, p / 3.0), Vec2::new(0.0, p / 3.0)], &mm); }
        m.rod(V(0.0, 0.7, 0.0), dome(n as f32, a0), 0.015, &mat([0.85; 3], FLAT, 1.0)); }
    m
}
pub fn ring(tube: f32) -> SMesh { let mut m = SMesh::default(); m.torus(1.0, tube, 56, &mat(WHITE, FABRIC, 1.0).glow(0.0)); m }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shapes_are_sound() {
        for (n, m, r) in [("conifer", conifer(), (0.9, 1.1)), ("broadleaf", broadleaf(true), (0.9, 1.1)), ("broadleaf far", broadleaf(false), (0.9, 1.1)), ("house", house(), (1.4, 1.9)), ("hangar", hangar(40.0, 46.0, 13.0, [0.8; 3]), (28.0, 40.0)), ("terminal", terminal(150.0, 34.0, 13.0), (75.0, 95.0)), ("tower", tower(38.0), (40.0, 48.0)), ("tank", fuel_tank(), (7.0, 9.0)),
            ("lorry", lorry(0), (4.0, 6.0)), ("sign", sign("09L-27R", [0.8, 0.1, 0.1], WHITE), (1.0, 3.0)), ("sock", sock(), (3.0, 4.0)), ("balloon", balloon(1), (15.0, 19.0)), ("bird", bird(0.5), (0.9, 1.4)), ("crate", crate_box(), (1.0, 1.4)), ("chute", chute(), (8.0, 10.0)), ("ring", ring(0.08), (1.0, 1.2))] {
            assert!(!m.i.is_empty() && m.i.len() % 3 == 0 && m.i.iter().all(|i| (*i as usize) < m.v.len()), "{n}");
            assert!(m.v.iter().all(|v| v.pos.iter().chain(&v.nrm).chain(&v.uv).all(|x| x.is_finite()) && (Vec3::from(v.nrm).length() - 1.0).abs() < 0.01), "{n}");
            assert!(m.radius() > r.0 && m.radius() < r.1, "{n} {}", m.radius());
        }
    }
}
