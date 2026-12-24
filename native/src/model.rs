//! Plane bodies built from their dimensions (nothing is loaded from a file): fuselage, wings, tail, engines, gear, propeller.
//! Body axes: x to the right wing, y up, z backward (the nose points to -z).
use crate::planes::{hex, PlaneDef};
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use std::f32::consts::PI;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct PVertex { pub pos: [f32; 3], pub nrm: [f32; 3], pub col: [f32; 4] } // col.a: 0..1 shininess, 2 = glows

#[derive(Default, Clone)]
pub struct Mesh { pub v: Vec<PVertex>, pub i: Vec<u32> }

pub struct PlaneMeshes { pub body: Mesh, pub gear: Mesh, pub prop: Mesh, pub disc: Mesh, pub prop_at: Vec3 }

fn c4(c: [f32; 3], a: f32) -> [f32; 4] { [c[0], c[1], c[2], a] }

impl Mesh {
    fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, col: [f32; 4]) {
        let n = (b - a).cross(c - a).normalize_or_zero();
        let base = self.v.len() as u32;
        for p in [a, b, c] { self.v.push(PVertex { pos: p.to_array(), nrm: n.to_array(), col }); }
        self.i.extend_from_slice(&[base, base + 1, base + 2]);
    }
    fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, col: [f32; 4]) { self.tri(a, b, c, col); self.tri(a, c, d, col); }
    /// a smooth grid of points (rows x cols), wound so the normal faces out
    fn grid(&mut self, p: &[Vec3], rows: usize, cols: usize, col: &dyn Fn(usize, usize) -> [f32; 4], closed: bool) {
        let base = self.v.len() as u32;
        let at = |r: usize, c: usize| p[r * cols + c % cols];
        for r in 0..rows { for c in 0..cols {
            let (r0, r1) = (r.saturating_sub(1), (r + 1).min(rows - 1));
            let (c0, c1) = if closed { ((c + cols - 1) % cols, (c + 1) % cols) } else { (c.saturating_sub(1), (c + 1).min(cols - 1)) };
            let n = (at(r1, c) - at(r0, c)).cross(at(r, c1) - at(r, c0)).normalize_or_zero();
            self.v.push(PVertex { pos: at(r, c).to_array(), nrm: n.to_array(), col: col(r, c) });
        } }
        let cn = if closed { cols } else { cols - 1 };
        for r in 0..rows - 1 { for c in 0..cn {
            let (a, b) = ((r * cols + c) as u32, (r * cols + (c + 1) % cols) as u32);
            let (a2, b2) = (a + cols as u32, b + cols as u32);
            self.i.extend_from_slice(&[base + a, base + a2, base + b, base + b, base + a2, base + b2]);
        } }
    }
    /// flip the winding and normals so that an inside-out grid faces the other way
    fn flip_from(&mut self, v0: usize, i0: usize) {
        for v in &mut self.v[v0..] { v.nrm = [-v.nrm[0], -v.nrm[1], -v.nrm[2]]; }
        for t in self.i[i0..].chunks_exact_mut(3) { t.swap(1, 2); }
    }
    fn ellipsoid(&mut self, c: Vec3, r: Vec3, col: [f32; 4], seg: usize) {
        let (rows, cols) = (seg, seg * 2);
        let mut p = vec![];
        for i in 0..rows { let th = PI * i as f32 / (rows - 1) as f32; for j in 0..cols {
            let ph = 2.0 * PI * j as f32 / cols as f32;
            p.push(c + Vec3::new(r.x * th.sin() * ph.cos(), r.y * th.cos(), r.z * th.sin() * ph.sin()));
        } }
        let (v0, i0) = (self.v.len(), self.i.len());
        self.grid(&p, rows, cols, &|_, _| col, true);
        // a grid built top to bottom around y faces inward with this winding; make it face out
        let probe = &self.v[v0 + cols * 2 + 1];
        let out = (Vec3::from(probe.pos) - c).dot(Vec3::from(probe.nrm));
        if out < 0.0 { self.flip_from(v0, i0); }
    }
    /// a cylinder or cone between two points with end caps
    fn tube(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, col: [f32; 4], seg: usize, caps: bool) {
        let ax = (b - a).normalize_or_zero();
        let u = if ax.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
        let s = ax.cross(u).normalize();
        let t = ax.cross(s).normalize();
        let mut p = vec![];
        for (k, r) in [(a, ra), (b, rb)] { for j in 0..seg { let ph = 2.0 * PI * j as f32 / seg as f32; p.push(k + (s * ph.cos() + t * ph.sin()) * r); } }
        let (v0, i0) = (self.v.len(), self.i.len());
        self.grid(&p, 2, seg, &|_, _| col, true);
        let probe = &self.v[v0];
        if (Vec3::from(probe.pos) - a).dot(Vec3::from(probe.nrm)) < 0.0 { self.flip_from(v0, i0); }
        if caps {
            for j in 0..seg {
                let (j1, ph0, ph1) = ((j + 1) % seg, 0, 0); let _ = (ph0, ph1);
                self.tri(a, p[j1], p[j], col);
                self.tri(b, p[seg + j], p[seg + j1], col);
            }
        }
    }
    fn boxy(&mut self, c: Vec3, h: Vec3, col: [f32; 4]) {
        let p = |x: f32, y: f32, z: f32| c + Vec3::new(x * h.x, y * h.y, z * h.z);
        self.quad(p(1., -1., -1.), p(1., 1., -1.), p(1., 1., 1.), p(1., -1., 1.), col);
        self.quad(p(-1., -1., 1.), p(-1., 1., 1.), p(-1., 1., -1.), p(-1., -1., -1.), col);
        self.quad(p(-1., 1., -1.), p(-1., 1., 1.), p(1., 1., 1.), p(1., 1., -1.), col);
        self.quad(p(-1., -1., 1.), p(-1., -1., -1.), p(1., -1., -1.), p(1., -1., 1.), col);
        self.quad(p(1., -1., 1.), p(1., 1., 1.), p(-1., 1., 1.), p(-1., -1., 1.), col);
        self.quad(p(-1., -1., -1.), p(-1., 1., -1.), p(1., 1., -1.), p(1., -1., -1.), col);
    }
}

/// a tapered, swept panel with an airfoil section, built outward from `root` along `dir` (unit, in the xy plane)
/// `up` is the thickness direction.
fn panel(m: &mut Mesh, root: Vec3, tip: Vec3, c_root: f32, c_tip: f32, t_root: f32, t_tip: f32, sweep: f32, up: Vec3, col: [f32; 4], col_low: [f32; 4]) {
    const N: usize = 9;
    let chord = |f: f32| -> f32 { // thickness along the chord, 0 at the edges
        let x = f.clamp(0.0, 1.0);
        (0.2969 * x.sqrt() - 0.126 * x - 0.3516 * x * x + 0.2843 * x.powi(3) - 0.1015 * x.powi(4)) / 0.0782 * 0.5
    };
    let sec = |p: Vec3, c: f32, t: f32, sw: f32, side: f32| -> Vec<Vec3> {
        // from the trailing edge over the top to the nose and back under: 2N points, z grows backward
        let mut v = vec![];
        for k in 0..N { let f = 1.0 - k as f32 / (N - 1) as f32; v.push(p + Vec3::new(0.0, 0.0, 0.0) + Vec3::Z * (sw + f * c) + up * (side * chord(f) * t)); }
        for k in (0..N - 1).rev() { let f = 1.0 - k as f32 / (N - 1) as f32; v.push(p + Vec3::Z * (sw + f * c) - up * (side * chord(f) * t)); }
        v
    };
    let a = sec(root, c_root, t_root, 0.0, 1.0);
    let b = sec(tip, c_tip, t_tip, sweep, 1.0);
    let cols = a.len();
    let mut p = a; p.extend(b);
    let (v0, i0) = (m.v.len(), m.i.len());
    m.grid(&p, 2, cols, &|_, c| if c < N { col } else { col_low }, false);
    let probe = &m.v[v0 + N / 2];
    if probe.nrm[1] * up.y + probe.nrm[0] * up.x + probe.nrm[2] * up.z < 0.0 { m.flip_from(v0, i0); }
    // end caps
    let (ra, rb) = (&p[..cols], &p[cols..]);
    for k in 1..cols - 1 { m.tri(ra[0], ra[k + 1], ra[k], col_low); m.tri(rb[0], rb[k], rb[k + 1], col_low); }
}

pub fn build(d: &PlaneDef, body_rgb: [[f32; 3]; 3], wing_rgb: Option<[f32; 3]>) -> PlaneMeshes {
    let md = &d.model;
    let (len, rad) = (md.len as f32, md.rad as f32);
    let [c0, c1, c2] = body_rgb;
    let wing_c = wing_rgb.unwrap_or(c0);
    let glass = [0.03, 0.05, 0.08, 1.0];
    let metal = [0.55, 0.57, 0.6, 0.8];
    let mut body = Mesh::default();
    let prop_front = md.engine == "nose";

    // fuselage
    let (rows, cols) = (44usize, 28usize);
    let radius = |t: f32| -> f32 {
        let nose_end = if prop_front { 0.2 } else { 0.17 };
        let r0 = if prop_front { 0.42 } else { 0.1 };
        let ss = |a: f32, b: f32, x: f32| { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
        let nose = r0 + (1.0 - r0) * (1.0 - (1.0 - (t / nose_end).min(1.0)).powi(2)).sqrt();
        let tail = 1.0 - 0.9 * ss(if md.engine == "wing" { 0.66 } else { 0.58 }, 1.0, t);
        rad * nose.min(1.0) * tail
    };
    let mut p = vec![];
    for r in 0..rows {
        let t = r as f32 / (rows - 1) as f32;
        let z = -len / 2.0 + len * t;
        let rr = radius(t);
        // the tail lifts a little, as on most planes
        let lift = if md.engine == "wing" || md.engine == "rear" { rad * 0.28 * ((t - 0.65).max(0.0) / 0.35).powi(2) } else { rad * 0.12 * ((t - 0.7).max(0.0) / 0.3).powi(2) };
        for c in 0..cols {
            let a = 2.0 * PI * c as f32 / cols as f32;
            let sy = if c as f32 / cols as f32 > 0.5 { 0.9 } else { 1.0 };
            p.push(Vec3::new(rr * a.sin(), rr * a.cos() * sy + lift, z));
        }
    }
    let band = |r: usize, c: usize| -> [f32; 4] {
        let t = r as f32 / (rows - 1) as f32;
        let a = 2.0 * PI * c as f32 / cols as f32;
        let side = a.sin().abs();
        if prop_front && t < 0.1 { return c4(c2, 0.5); }
        if t > 0.9 && md.engine != "nose" { return c4(c2, 0.5); }
        if a.cos() < -0.55 { return c4(if md.engine == "wing" || md.engine == "rear" { [0.8, 0.82, 0.85] } else { c0 }, 0.5); }
        if side > 0.9 && (0.3..0.88).contains(&t) { return c4(c1, 0.55); }
        if (0.22..0.56).contains(&t) && a.cos() > 0.75 && md.canopy != "bubble" && md.canopy != "cabin" { return c4(c0, 0.5); }
        c4(c0, 0.55)
    };
    let (v0, i0) = (body.v.len(), body.i.len());
    body.grid(&p, rows, cols, &band, true);
    let probe = &body.v[v0 + (rows / 2) * cols];
    if (Vec3::from(probe.pos) - Vec3::new(0.0, 0.0, probe.pos[2])).dot(Vec3::from(probe.nrm)) < 0.0 { body.flip_from(v0, i0); }
    // cockpit glass
    let (cz, cl, ch) = match md.canopy {
        "cabin" => (-len * 0.05, len * 0.13, 0.5),
        "bubble" => (-len * 0.02, len * 0.15, 0.62),
        "jet" => (-len * 0.355, len * 0.06, 0.45),
        _ => (-len * 0.425, len * 0.05, 0.4),
    };
    body.ellipsoid(Vec3::new(0.0, rad * ch, cz), Vec3::new(rad * 0.82, rad * 0.5, cl), glass, 10);
    if md.canopy == "jet" || md.canopy == "liner" {
        // a row of cabin windows
        let n = if md.canopy == "liner" { 22 } else { 8 };
        for s in [-1.0f32, 1.0] { for k in 0..n {
            let z = -len * 0.3 + (len * 0.42) * k as f32 / n as f32;
            body.boxy(Vec3::new(s * rad * 0.985, rad * 0.22, z), Vec3::new(0.025, rad * 0.11, rad * 0.11), glass);
        } }
    }

    // wings
    let (span, wing_y, dih) = (md.span as f32 / 2.0, md.wing_y as f32, (md.dihedral as f32).to_radians().tan());
    let (cr, ct, sweep) = (md.cr as f32, md.ct as f32, md.sweep as f32);
    let le0 = md.wing_z as f32 - cr * 0.3;
    let (tr, tt) = (md.thick as f32, md.thick as f32 * ct / cr);
    let up_wing = Vec3::Y;
    for s in [-1.0f32, 1.0] {
        let root = Vec3::new(s * rad * 0.8, wing_y, le0);
        let tip = Vec3::new(s * span, wing_y + dih * span, le0);
        panel(&mut body, root, tip, cr, ct, tr, tt, sweep, up_wing, c4(wing_c, 0.55), c4([wing_c[0] * 0.8, wing_c[1] * 0.8, wing_c[2] * 0.82], 0.35));
        // wing-tip light: red on the left, green on the right
        let nav = if s < 0.0 { [1.0, 0.1, 0.1, 2.0] } else { [0.1, 1.0, 0.2, 2.0] };
        body.ellipsoid(tip + Vec3::new(0.0, 0.0, sweep + ct * 0.5), Vec3::splat(0.07 + rad * 0.03), nav, 5);
        if md.winglet > 0.0 {
            let h = md.winglet as f32;
            let wt = tip + Vec3::new(0.0, 0.0, sweep);
            panel(&mut body, wt, wt + Vec3::new(s * 0.1, h, h * 0.55), ct * 0.9, ct * 0.35, 0.05, 0.03, h * 0.5, Vec3::X * s, c4(c1, 0.5), c4(c1, 0.4));
        }
    }
    if md.strut {
        for s in [-1.0f32, 1.0] { body.tube(Vec3::new(s * rad * 0.7, -rad * 0.55, md.wing_z as f32 + 0.1), Vec3::new(s * span * 0.45, wing_y - 0.05, md.wing_z as f32 + 0.05), 0.035, 0.035, metal, 6, true); }
    }
    // tail
    let tz = md.tail_z as f32 - md.fcr as f32 * 0.5;
    let fin_base = rad * 0.45;
    let hy = if md.t_tail { fin_base + md.fin as f32 } else { rad * 0.3 + (if md.engine == "wing" || md.engine == "rear" { rad * 0.28 } else { rad * 0.1 }) };
    let (hspan, hcr, hct) = (md.hspan as f32 / 2.0, md.hcr as f32, md.hct as f32);
    for s in [-1.0f32, 1.0] {
        panel(&mut body, Vec3::new(s * 0.1, hy, tz + 0.2), Vec3::new(s * hspan, hy + 0.04 * hspan, tz + 0.2), hcr, hct, hcr * 0.08, hct * 0.07, hcr * 0.35, Vec3::Y, c4(c0, 0.5), c4(c0, 0.35));
    }
    let (fh, fcr, fct) = (md.fin as f32, md.fcr as f32, md.fct as f32);
    // the fin stands up from the tail; its panel is thin in x
    panel(&mut body, Vec3::new(0.0, fin_base, tz), Vec3::new(0.0, fin_base + fh, tz), fcr, fct, fcr * 0.08, fct * 0.07, fcr * 0.6, Vec3::X, c4(c2, 0.5), c4(c2, 0.5));
    body.ellipsoid(Vec3::new(0.0, fin_base + fh * 0.5, tz + fcr * 0.62 + fcr * 0.2), Vec3::new(0.07, 0.07, 0.07), [1.0, 1.0, 1.0, 2.0], 5);

    // engines
    match md.engine {
        "rear" => for s in [-1.0f32, 1.0] {
            let c = Vec3::new(s * rad * 1.35, rad * 0.55 + rad * 0.28 * 0.3, md.tail_z as f32 - 0.5);
            body.tube(c - Vec3::Z * rad * 1.3, c + Vec3::Z * rad * 1.3, rad * 0.46, rad * 0.4, metal, 14, true);
            body.tube(c - Vec3::Z * rad * 1.32, c - Vec3::Z * rad * 1.28, rad * 0.3, rad * 0.3, [0.02, 0.02, 0.03, 1.0], 14, true);
        },
        "wing" => for s in [-1.0f32, 1.0] {
            let r = rad * 0.52;
            let c = Vec3::new(s * span * 0.34, wing_y + dih * span * 0.34 - r * 1.15, le0 + sweep * 0.34 - 0.5);
            body.tube(c - Vec3::Z * r * 2.4, c + Vec3::Z * r * 2.2, r * 0.98, r * 0.78, [0.85, 0.87, 0.9, 0.7], 18, true);
            body.tube(c - Vec3::Z * r * 2.43, c - Vec3::Z * r * 2.38, r * 0.7, r * 0.7, [0.02, 0.02, 0.03, 1.0], 18, true);
            body.tube(c + Vec3::Z * r * 2.2, c + Vec3::Z * r * 2.9, r * 0.5, r * 0.18, metal, 12, true);
            // pylon
            body.boxy(c + Vec3::new(0.0, r * 0.95, 0.0), Vec3::new(0.08, r * 0.2, r * 1.5), c4(wing_c, 0.4));
        },
        _ => {
            body.tube(Vec3::new(0.0, 0.0, -len / 2.0 - 0.02), Vec3::new(0.0, 0.0, -len / 2.0 - rad * 0.55), rad * 0.36, 0.02, c4(c2, 0.9), 16, true);
        }
    }

    // gear
    let mut gear = Mesh::default();
    let tyre = [0.04, 0.04, 0.045, 0.1];
    let wr = d.wheel_r as f32;
    for (k, w) in [(d.nose, 0.0f32), (d.main, 1.0), (d.main, -1.0)] {
        let x = if w == 0.0 { k[0] as f32 } else { k[0] as f32 * w };
        let (cx, cy, cz) = (x, k[1] as f32 + wr, k[2] as f32);
        let top_y = if d.gear_retract { -rad * 0.6 } else { -rad * 0.5 };
        let top = if w == 0.0 { Vec3::new(cx, top_y, cz) } else if md.high { Vec3::new(cx * 0.7, -rad * 0.45, cz - 0.25) } else { Vec3::new(cx * 0.55, -rad * 0.5, cz - 0.1) };
        gear.tube(top, Vec3::new(cx, cy, cz), 0.05, 0.04, metal, 7, true);
        let hw = if d.mass > 20000.0 { 0.22 } else { wr * 0.5 };
        let tw = if d.mass > 20000.0 && w != 0.0 { 2 } else { 1 };
        for q in 0..tw {
            let dz = if tw == 2 { (q as f32 - 0.5) * wr * 2.4 } else { 0.0 };
            gear.tube(Vec3::new(cx - hw * 0.5, cy, cz + dz), Vec3::new(cx + hw * 0.5, cy, cz + dz), wr, wr, tyre, 14, true);
            gear.tube(Vec3::new(cx - hw * 0.52, cy, cz + dz), Vec3::new(cx + hw * 0.52, cy, cz + dz), wr * 0.55, wr * 0.55, metal, 10, true);
        }
    }
    // propeller: blades, and a faint disc for when it spins fast
    let mut prop = Mesh::default();
    let mut disc = Mesh::default();
    let mut prop_at = Vec3::ZERO;
    if prop_front {
        prop_at = Vec3::new(0.0, 0.0, -len / 2.0 - rad * 0.55);
        let pr = md.prop_r as f32;
        for k in 0..md.prop_n {
            let a = 2.0 * PI * k as f32 / md.prop_n as f32;
            let (s, c) = a.sin_cos();
            let dir = Vec3::new(s, c, 0.0);
            let side = Vec3::new(c, -s, 0.0);
            let (b0, b1) = (dir * 0.1, dir * pr);
            prop.quad(b0 - side * 0.06, b1 - side * 0.045, b1 + side * 0.045, b0 + side * 0.06, [0.05, 0.05, 0.06, 0.4]);
            prop.quad(b0 - side * 0.06, b0 + side * 0.06, b1 + side * 0.045, b1 - side * 0.045, [0.05, 0.05, 0.06, 0.4]);
            prop.quad(b0 - side * 0.06 + dir * (pr - 0.1), b1 - side * 0.045, b1 + side * 0.045, b0 + side * 0.06 + dir * (pr - 0.1), [0.9, 0.8, 0.1, 0.4]);
        }
        let n = 24;
        for j in 0..n {
            let (a0, a1) = (2.0 * PI * j as f32 / n as f32, 2.0 * PI * (j + 1) as f32 / n as f32);
            let col = [0.12, 0.12, 0.14, 0.38];
            let (p0, p1) = (Vec3::new(a0.sin() * pr, a0.cos() * pr, 0.0), Vec3::new(a1.sin() * pr, a1.cos() * pr, 0.0));
            disc.tri(Vec3::ZERO, p0, p1, col);
            disc.tri(Vec3::ZERO, p1, p0, col);
        }
    }
    let _ = hex;
    PlaneMeshes { body, gear, prop, disc, prop_at }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planes;
    #[test]
    fn bodies_have_the_right_size() {
        for d in planes::all() {
            let m = build(&d, [[1.0; 3]; 3], None);
            let (mut lo, mut hi) = (Vec3::splat(1e9), Vec3::splat(-1e9));
            for v in &m.body.v { lo = lo.min(v.pos.into()); hi = hi.max(v.pos.into()); }
            let span = hi.x - lo.x;
            assert!((span - d.b as f32).abs() < d.b as f32 * 0.12, "{}: span {span} vs {}", d.id, d.b);
            let l = hi.z - lo.z;
            assert!((l - d.model.len as f32).abs() < d.model.len as f32 * 0.2, "{}: length {l}", d.id);
            assert!(m.body.i.len() % 3 == 0 && m.body.i.iter().all(|&i| (i as usize) < m.body.v.len()));
            assert!(m.body.v.iter().all(|v| v.pos.iter().all(|x| x.is_finite()) && v.nrm.iter().all(|x| x.is_finite())));
            // the wheels reach the ground point the physics uses
            let mut glo = f32::MAX;
            for v in &m.gear.v { glo = glo.min(v.pos[1]); }
            assert!((glo - d.main[1] as f32).abs() < 0.08, "{}: wheels bottom {glo} vs {}", d.id, d.main[1]);
        }
    }
}
