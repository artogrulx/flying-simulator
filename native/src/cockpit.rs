//! The inside of the planes: a dashboard, window frames, seats and doors in 3D, and the instruments on the panel, drawn
//! live where the panel is seen on the screen. Round gauges in the propeller planes, glass screens in the jets.
use crate::geo::*;
use crate::physics::Aircraft;
use crate::planes::Engine;
use crate::texgen::*;
use crate::things::{mat, Mat, SMesh};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Pos2, Shape, Stroke};
use glam::{DQuat, DVec3, Vec2, Vec3};

/// mesh ids of the four interiors
pub const INSIDE: u64 = 30;
/// how far ahead of the eye the panel stands, and how far below it begins (metres)
const AHEAD: f32 = 0.76;
struct Spec { l: f32, r: f32, roof: f32, dash: f32, mid: Option<f32>, bubble: bool, dark: f32 }
fn spec(canopy: &str) -> Spec { match canopy { "cabin" => Spec { l: -0.33, r: 0.89, roof: 0.36, dash: -0.185, mid: None, bubble: false, dark: 1.0 }, "bubble" => Spec { l: -0.40, r: 0.40, roof: 0.42, dash: -0.20, mid: None, bubble: true, dark: 0.9 }, "jet" => Spec { l: -0.42, r: 1.32, roof: 0.40, dash: -0.20, mid: Some(0.45), bubble: false, dark: 0.85 }, _ => Spec { l: -0.80, r: 1.90, roof: 0.52, dash: -0.215, mid: Some(0.55), bubble: false, dark: 0.8 } } }

/// everything round the pilot's eye (the eye is at 0, 0, 0)
pub fn interior(canopy: &str) -> SMesh {
    let s = spec(canopy); let mut m = SMesh::default(); let v = Vec3::new; let g = |k: f32| [0.30 * k * s.dark, 0.32 * k * s.dark, 0.35 * k * s.dark];
    let panel = mat(g(1.7), PANEL, 0.5); let shell = mat(g(2.3), FABRIC, 0.6); let trim = mat(g(1.1), FABRIC, 0.3); let frame = mat(g(1.9), METAL, 1.5); let seat = mat(if s.bubble { [0.42, 0.10, 0.09] } else { [0.24, 0.27, 0.34] }, CLOTH, 0.5); let black = mat([0.05; 3], FLAT, 1.0);
    let (z, y) = (-AHEAD, s.dash); let w = s.r - s.l;
    let two = |m: &mut SMesh, p: [Vec3; 4], a: &Mat| { m.quad(p, a); m.quad([p[1], p[0], p[3], p[2]], a); };
    // the instrument panel, and the padded top of the dashboard that bulges over it
    two(&mut m, [v(s.l, y - 0.62, z), v(s.r, y - 0.62, z), v(s.r, y + 0.02, z), v(s.l, y + 0.02, z)], &panel);
    let prof = [(z + 0.055, y - 0.012), (z + 0.062, y + 0.004), (z + 0.045, y + 0.018), (z - 0.04, y + 0.030), (z - 0.18, y + 0.026), (z - 0.36, y - 0.02)]; let n = 18;
    for i in 0..n { let (x0, x1) = (s.l + w * i as f32 / n as f32, s.l + w * (i + 1) as f32 / n as f32); let bulge = |x: f32| { let t = (x - s.l) / w * 2.0 - 1.0; 0.02 * (1.0 - t * t) }; for k in 0..prof.len() - 1 { let (a, b) = (prof[k], prof[k + 1]); two(&mut m, [v(x0, a.1 + bulge(x0), a.0), v(x1, a.1 + bulge(x1), a.0), v(x1, b.1 + bulge(x1), b.0), v(x0, b.1 + bulge(x0), b.0)], &trim); } two(&mut m, [v(x0, prof[0].1 + bulge(x0) - 0.004, prof[0].0), v(x1, prof[0].1 + bulge(x1) - 0.004, prof[0].0), v(x1, y + 0.012, z), v(x0, y + 0.012, z)], &black); }
    let beam = |m: &mut SMesh, a: Vec3, b: Vec3, t: f32, d: f32| { let ax = (b - a).normalize(); let sx = ax.cross(Vec3::Z).normalize_or(Vec3::X) * t / 2.0; let sz = sx.cross(ax).normalize() * d / 2.0; let c = [a - sx - sz, a + sx - sz, a + sx + sz, a - sx + sz]; let e = b - a; for k in 0..4 { let (p, q) = (c[k], c[(k + 1) % 4]); two(m, [p, q, q + e, p + e], &frame); } };
    let floor = y - 0.80; let back = 1.25f32; let front = z - 0.34;
    if s.bubble { // a slim hoop behind the windscreen, low sills, and the sky all round
        let (rx, ry, yb) = (0.43, 0.50, y); let k = 20; let p = |i: usize, r: f32, z: f32| { let a = std::f32::consts::PI * i as f32 / k as f32; v(-a.cos() * rx * r, yb + a.sin() * ry * r, z) };
        for i in 0..k { two(&mut m, [p(i, 1.0, -0.40), p(i + 1, 1.0, -0.40), p(i + 1, 1.0, -0.365), p(i, 1.0, -0.365)], &frame); two(&mut m, [p(i, 1.0, -0.365), p(i + 1, 1.0, -0.365), p(i + 1, 1.05, -0.365), p(i, 1.05, -0.365)], &frame); }
        for x in [s.l, s.r] { two(&mut m, [v(x, floor, front), v(x, floor, back), v(x, y + 0.01, back), v(x, y + 0.01, front)], &shell); let o = if x < 0.0 { -0.06 } else { 0.06 }; two(&mut m, [v(x, y + 0.01, front), v(x + o, y, front), v(x + o, y, back), v(x, y + 0.01, back)], &frame); }
        m.rod(v(0.0, floor, -0.42), v(0.0, y - 0.28, -0.36), 0.014, &frame); m.rod(v(0.0, y - 0.29, -0.36), v(0.0, y - 0.17, -0.345), 0.021, &black); // the stick
    } else {
        let rail = s.roof; let sill = y - 0.01;
        for (x, o) in [(s.l, -1.0f32), (s.r, 1.0)] {
            two(&mut m, [v(x, floor, front), v(x, floor, back), v(x, sill - 0.02, back), v(x, sill - 0.02, front)], &shell); two(&mut m, [v(x, sill - 0.02, z), v(x - 0.05 * o, sill - 0.05, z), v(x - 0.05 * o, sill - 0.05, back), v(x, sill - 0.02, back)], &trim); // wall, arm rest
            beam(&mut m, v(x, sill - 0.02, front), v(x - 0.07 * o, rail, z + 0.30), 0.055, 0.05); beam(&mut m, v(x, sill - 0.02, 0.18), v(x - 0.07 * o, rail, 0.10), 0.07, 0.05); beam(&mut m, v(x - 0.07 * o, rail, z + 0.30), v(x - 0.07 * o, rail, back), 0.06, 0.06);
            two(&mut m, [v(x, sill, 0.62), v(x, sill, back), v(x - 0.07 * o, rail, back), v(x - 0.07 * o, rail, 0.58)], &shell);
        }
        let (xl, xr) = (s.l + 0.07, s.r - 0.07); two(&mut m, [v(xl, rail, z + 0.30), v(xr, rail, z + 0.30), v(xr, rail + 0.05, back), v(xl, rail + 0.05, back)], &shell); beam(&mut m, v(xl, rail, z + 0.30), v(xr, rail, z + 0.30), 0.05, 0.06);
        if let Some(c) = s.mid { beam(&mut m, v(c, y + 0.01, front), v(c, rail, z + 0.30), 0.045, 0.05); let o = mat(g(0.8), PANEL, 0.4); two(&mut m, [v(c - 0.28, rail - 0.01, z + 0.42), v(c + 0.28, rail - 0.01, z + 0.42), v(c + 0.28, rail - 0.03, 0.05), v(c - 0.28, rail - 0.03, 0.05)], &o); // the switches overhead
            m.boxy(v(c, floor, -0.35), Vec2::new(0.13, 0.42), 0.34, &panel, &panel); for x in [-0.03f32, 0.03] { m.rod(v(c + x, floor + 0.34, -0.42), v(c + x, floor + 0.47, -0.45), 0.012, &frame); m.boxy(v(c + x, floor + 0.46, -0.455), Vec2::new(0.02, 0.016), 0.03, &black, &black); } }
        else { m.rod(v(0.28, y - 0.40, z), v(0.28, y - 0.40, z + 0.09), 0.010, &frame); m.boxy(v(0.28, y - 0.42, z + 0.10), Vec2::new(0.018, 0.012), 0.04, &black, &black); }
        for x in [0.0, if s.mid.is_some() { s.mid.unwrap() * 2.0 } else { 0.56 }] { // the yokes, low enough to leave the gauges free
            let c = v(x, y - 0.47, z + 0.20); m.rod(v(x, y - 0.47, z), c, 0.016, &frame); for d in [-1.0f32, 1.0] { m.rod(c, c + v(0.12 * d, 0.0, 0.0), 0.014, &black); m.rod(c + v(0.12 * d, -0.01, 0.0), c + v(0.145 * d, 0.10, 0.01), 0.015, &black); } }
    }
    for x in if s.bubble { vec![0.0f32] } else { vec![0.0, if let Some(c) = s.mid { c * 2.0 } else { 0.56 }] } { m.boxy(v(x, floor + 0.12, 0.10), Vec2::new(0.23, 0.25), 0.14, &seat, &seat); m.boxy(v(x, floor + 0.20, 0.38), Vec2::new(0.22, 0.05), if s.bubble { 0.55 } else { 0.72 }, &seat, &seat); }
    two(&mut m, [v(s.l, floor, front), v(s.r, floor, front), v(s.r, floor, back), v(s.l, floor, back)], &trim); two(&mut m, [v(s.l, floor, back), v(s.r, floor, back), v(s.r, if s.bubble { y } else { s.roof + 0.05 }, back), v(s.l, if s.bubble { y } else { s.roof + 0.05 }, back)], &shell);
    m
}

/// where points of the world are on the screen
#[derive(Clone, Copy)]
pub struct Proj { pub c: Pos2, pub f: f64, pub r: DVec3, pub u: DVec3, pub d: DVec3 }
impl Proj {
    pub fn new(rect: egui::Rect, fwd: DVec3, up: DVec3, fov: f64) -> Proj { let r = fwd.cross(up).normalize(); Proj { c: rect.center(), f: rect.height() as f64 / 2.0 / (fov / 2.0).tan(), r, u: r.cross(fwd), d: fwd } }
    /// `v` is relative to the camera
    pub fn at(&self, v: DVec3) -> Option<Pos2> { let z = v.dot(self.d); if z < 0.03 * v.length() { return None; } Some(self.c + vec2((v.dot(self.r) / z * self.f) as f32, (-v.dot(self.u) / z * self.f) as f32)) }
}

/// what the screens and gauges show besides the plane itself
pub struct Extra<'a> { pub ap: Option<(f64, f64, f64, bool)>, pub dark: f32, pub time: f64, pub near: Vec<(f64, f64, &'a str, f64, f64)>, pub way: Vec<(f64, f64)>, pub ils: Option<(f64, f64)>, pub burn: bool, pub range: f64 }
// ap: heading, altitude, speed, flying the route; near: airports as (east, south) metres with name, runway heading and length; way: the route the same way; ils: dots right and up

struct P<'a> { g: &'a egui::Painter, pr: Proj, q: DQuat, ox: f32, oy: f32, m: f32, lit: f32 }
const INK: Color32 = Color32::from_rgb(236, 240, 244);
const FACE: Color32 = Color32::from_rgb(13, 15, 18);
impl P<'_> {
    fn p(&self, x: f32, y: f32) -> Pos2 { self.pr.at(self.q * DVec3::new((self.ox + x) as f64, (self.oy + y) as f64, -AHEAD as f64 + 0.004)).unwrap_or(pos2(-9999.0, -9999.0)) }
    fn col(&self, c: Color32) -> Color32 { let k = self.lit; Color32::from_rgba_unmultiplied((c.r() as f32 * k) as u8, (c.g() as f32 * k) as u8, (c.b() as f32 * k) as u8, c.a()) }
    fn line(&self, a: (f32, f32), b: (f32, f32), w: f32, c: Color32) { self.g.line_segment([self.p(a.0, a.1), self.p(b.0, b.1)], Stroke::new((w * self.m).max(0.6), self.col(c))); }
    fn poly(&self, pts: &[(f32, f32)], c: Color32) { self.g.add(Shape::convex_polygon(pts.iter().map(|q| self.p(q.0, q.1)).collect(), self.col(c), Stroke::NONE)); }
    fn disc(&self, x: f32, y: f32, r: f32, c: Color32) { let v: Vec<_> = (0..36).map(|i| { let a = i as f32 / 36.0 * std::f32::consts::TAU; (x + a.cos() * r, y + a.sin() * r) }).collect(); self.poly(&v, c); }
    fn ring(&self, x: f32, y: f32, r: f32, w: f32, c: Color32) { self.g.add(Shape::closed_line((0..40).map(|i| { let a = i as f32 / 40.0 * std::f32::consts::TAU; self.p(x + a.cos() * r, y + a.sin() * r) }).collect(), Stroke::new((w * self.m).max(0.8), self.col(c)))); }
    fn arc(&self, x: f32, y: f32, r: f32, a0: f32, a1: f32, w: f32, c: Color32) { let n = 24; self.g.add(Shape::line((0..=n).map(|i| { let a = (a0 + (a1 - a0) * i as f32 / n as f32) * DEG as f32; self.p(x + a.sin() * r, y + a.cos() * r) }).collect(), Stroke::new((w * self.m).max(0.8), self.col(c)))); }
    fn text(&self, x: f32, y: f32, s: impl ToString, h: f32, c: Color32) { let size = (h * self.m).clamp(5.0, 90.0); self.g.text(self.p(x, y), Align2::CENTER_CENTER, s.to_string(), FontId::proportional(size), self.col(c)); }
    fn bezel(&self, x: f32, y: f32, r: f32) { self.disc(x, y, r * 1.14, Color32::from_rgb(38, 42, 47)); self.ring(x, y, r * 1.14, 0.0015, Color32::from_rgb(88, 94, 102)); self.disc(x, y, r, FACE); }
    /// a needle at `deg` clockwise from the top
    fn needle(&self, x: f32, y: f32, deg: f32, r: f32, w: f32, c: Color32) { let (s, k) = (deg * DEG as f32).sin_cos(); let (nx, ny) = (k * w, -s * w); self.poly(&[(x - s * r * 0.18 + nx, y - k * r * 0.18 + ny), (x + s * r * 0.82 + nx * 0.8, y + k * r * 0.82 + ny * 0.8), (x + s * r, y + k * r), (x + s * r * 0.82 - nx * 0.8, y + k * r * 0.82 - ny * 0.8), (x - s * r * 0.18 - nx, y - k * r * 0.18 - ny)], c); }
    fn ticks(&self, x: f32, y: f32, r: f32, from: f32, to: f32, n: usize, big: usize) { for i in 0..=n { let a = (from + (to - from) * i as f32 / n as f32) * DEG as f32; let (s, c) = a.sin_cos(); let l = if i % big == 0 { 0.16 } else { 0.08 }; self.line((x + s * r * 0.97, y + c * r * 0.97), (x + s * r * (0.97 - l), y + c * r * (0.97 - l)), if i % big == 0 { 0.0016 } else { 0.0009 }, INK); } }
    /// an artificial horizon in a circle (r) or a rectangle (half sizes)
    fn horizon(&self, x: f32, y: f32, hx: f32, hy: f32, round: bool, pitch: f32, bank: f32, per_deg: f32) {
        let sky = Color32::from_rgb(38, 118, 200); let earth = Color32::from_rgb(120, 78, 38); let outline: Vec<Vec2> = if round { (0..32).map(|i| { let a = i as f32 / 32.0 * std::f32::consts::TAU; Vec2::new(a.cos() * hx, a.sin() * hx) }).collect() } else { vec![Vec2::new(-hx, -hy), Vec2::new(hx, -hy), Vec2::new(hx, hy), Vec2::new(-hx, hy)] };
        let (s, c) = (bank * DEG as f32).sin_cos(); let up = Vec2::new(-s, c); let off = -pitch.clamp(-60.0, 60.0) * per_deg; // the horizon line: dot(p, up) = off
        let cut = |keep: f32| { let mut out = vec![]; let n = outline.len(); for i in 0..n { let (a, b) = (outline[i], outline[(i + 1) % n]); let (da, db) = ((a.dot(up) - off) * keep, (b.dot(up) - off) * keep); if da >= 0.0 { out.push(a); } if (da > 0.0) != (db > 0.0) { out.push(a + (b - a) * (da / (da - db))); } } out.into_iter().map(|p: Vec2| (x + p.x, y + p.y)).collect::<Vec<_>>() };
        for (k, col) in [(1.0, sky), (-1.0, earth)] { let v = cut(k); if v.len() > 2 { self.poly(&v, col); } }
        let side = Vec2::new(c, s); let inside = |p: Vec2| if round { p.length() < hx * 0.96 } else { p.x.abs() < hx * 0.98 && p.y.abs() < hy * 0.97 };
        for d in (-90i32..=90).step_by(5) { let h = if d == 0 { hx * 2.0 } else if d % 10 == 0 { hx * 0.36 } else { hx * 0.18 }; let m = up * (d as f32 * per_deg + off); let (mut a, mut b) = (m - side * h, m + side * h); if d == 0 { let mut k = h; while k > 0.0 && !inside(m - side * k) { k -= 0.004; } a = m - side * k; let mut k = h; while k > 0.0 && !inside(m + side * k) { k -= 0.004; } b = m + side * k; } if inside(a) && inside(b) { self.line((x + a.x, y + a.y), (x + b.x, y + b.y), if d == 0 { 0.0016 } else { 0.001 }, INK); if d % 10 == 0 && d != 0 && !round { self.text(x + b.x + side.x * 0.010, y + b.y + side.y * 0.010, d.abs(), 0.0085, INK); } } }
        let a = Color32::from_rgb(255, 205, 50); self.line((x - hx * 0.55, y), (x - hx * 0.2, y), 0.003, a); self.line((x + hx * 0.2, y), (x + hx * 0.55, y), 0.003, a); self.disc(x, y, 0.0022, a);
    }
}

/// all instruments of the plane on its panel
pub fn draw(g: &egui::Painter, pr: Proj, q: DQuat, a: &Aircraft, x: &Extra) {
    let sp = spec(a.def.model.canopy); let d = &a.d; let m = (pr.f / AHEAD as f64) as f32; let p = P { g, pr, q, ox: 0.0, oy: sp.dash, m, lit: 1.0 - 0.25 * x.dark };
    if (q * DVec3::NEG_Z).dot(pr.d) < 0.25 { return; } // looking back
    let (ias, alt, vs) = ((d.ias * KT) as f32, (d.alt * FT) as f32, (d.vs * FPM) as f32); let df = &a.def;
    let (green, amber, red, white, mag) = (Color32::from_rgb(40, 190, 90), Color32::from_rgb(255, 176, 40), Color32::from_rgb(240, 50, 45), INK, Color32::from_rgb(255, 110, 255));
    if df.engine == Engine::Prop {
        let s = if sp.bubble { 0.92 } else { 1.0 }; let r = 0.050 * s; let gx = 0.128 * s; let (y0, y1) = (-0.080, -0.205);
        // airspeed
        { let (cx, cy) = (-gx, y0); p.bezel(cx, cy, r); let top = ((df.vne * 1.12 / 20.0).ceil() * 20.0) as f32; let an = |v: f32| 20.0 + 320.0 * (v / top).clamp(0.0, 1.0);
          p.arc(cx, cy, r * 0.93, an(df.vs1 as f32), an(df.vno as f32), 0.004, green); p.arc(cx, cy, r * 0.93, an(df.vno as f32), an(df.vne as f32), 0.004, amber); p.arc(cx, cy, r * 0.84, an(df.vs0 as f32), an(df.vfe as f32), 0.003, white); p.arc(cx, cy, r * 0.93, an(df.vne as f32), an(df.vne as f32) + 3.0, 0.008, red);
          let n = (top / 20.0) as usize; p.ticks(cx, cy, r, 20.0, 340.0, n * 2, 2); for i in (0..=n).step_by(if n > 9 { 2 } else { 1 }) { let t = an(i as f32 * 20.0) * DEG as f32; p.text(cx + t.sin() * r * 0.66, cy + t.cos() * r * 0.66, i * 20, 0.0105 * s, white); } p.text(cx, cy + r * 0.28, "KNOTS", 0.007, white); p.needle(cx, cy, an(ias), r * 0.86, 0.0016, white); p.disc(cx, cy, r * 0.09, Color32::from_gray(60)); }
        // horizon
        { let (cx, cy) = (0.0, y0); p.bezel(cx, cy, r); p.horizon(cx, cy, r * 0.97, r * 0.97, true, d.pitch as f32, d.bank as f32, r / 26.0); for b in [-60, -30, -20, -10, 0, 10, 20, 30, 60] { let t = (b as f32) * DEG as f32; p.line((cx + t.sin() * r * 0.97, cy + t.cos() * r * 0.97), (cx + t.sin() * r * 0.86, cy + t.cos() * r * 0.86), 0.0012, white); } p.needle(cx, cy, -d.bank as f32, r * 0.84, 0.0007, amber); }
        // altitude: the long hand counts hundreds, the short one thousands
        { let (cx, cy) = (gx, y0); p.bezel(cx, cy, r); p.ticks(cx, cy, r, 0.0, 360.0, 50, 5); for i in 0..10 { let t = i as f32 * 36.0 * DEG as f32; p.text(cx + t.sin() * r * 0.68, cy + t.cos() * r * 0.68, i, 0.0125 * s, white); } p.poly(&[(cx - 0.016, cy - 0.022), (cx + 0.016, cy - 0.022), (cx + 0.016, cy - 0.011), (cx - 0.016, cy - 0.011)], Color32::BLACK); p.text(cx, cy - 0.0165, format!("{:.0}", (alt / 10.0).round() * 10.0), 0.0105, green); p.needle(cx, cy, alt / 10_000.0 * 360.0, r * 0.52, 0.0026, white); p.needle(cx, cy, alt % 1000.0 / 1000.0 * 360.0, r * 0.88, 0.0014, white); p.disc(cx, cy, r * 0.09, Color32::from_gray(60)); }
        // turn and slip
        { let (cx, cy) = (-gx, y1); p.bezel(cx, cy, r); let t = (d.turn as f32 / 3.0 * 20.0).clamp(-38.0, 38.0) * DEG as f32; let (sn, cs) = t.sin_cos(); let w = r * 0.72; p.line((cx - cs * w, cy + sn * w), (cx + cs * w, cy - sn * w), 0.0030, white); p.line((cx, cy), (cx + sn * r * 0.22, cy + cs * r * 0.22), 0.0026, white); p.disc(cx, cy, r * 0.10, white); for b in [-110.0f32, -90.0, 90.0, 110.0] { let t = b * DEG as f32; p.line((cx + t.sin() * r * 0.95, cy + t.cos() * r * 0.95), (cx + t.sin() * r * 0.78, cy + t.cos() * r * 0.78), 0.0024, white); }
          p.line((cx - r * 0.45, cy - r * 0.50), (cx + r * 0.45, cy - r * 0.50), 0.010, Color32::from_rgb(200, 205, 190)); p.disc(cx + d.slip as f32 * r * 0.36, cy - r * 0.50, 0.0046, Color32::BLACK); for k in [-0.13f32, 0.13] { p.line((cx + r * k, cy - r * 0.40), (cx + r * k, cy - r * 0.60), 0.0010, Color32::BLACK); } p.text(cx, cy - r * 0.78, "2 MIN", 0.0068, white); }
        rose(&p, 0.0, y1, r, d.hdg as f32, x.ap.map(|a| a.0 as f32), true);
        // climb
        { let (cx, cy) = (gx, y1); p.bezel(cx, cy, r); let an = |v: f32| -90.0 + (v / 2000.0).clamp(-1.05, 1.05) * 160.0; p.ticks(cx, cy, r, -250.0, 70.0, 20, 5); for (v, t) in [(0, "0"), (1000, "10"), (2000, "20"), (-1000, "10"), (-2000, "20")] { let t_ = an(v as f32) * DEG as f32; p.text(cx + t_.sin() * r * 0.66, cy + t_.cos() * r * 0.66, t, 0.0105 * s, white); } p.text(cx + r * 0.22, cy, "FT/MIN", 0.0062, white); p.needle(cx, cy, an(vs), r * 0.88, 0.0015, white); p.disc(cx, cy, r * 0.09, Color32::from_gray(60)); }
        // engine speed, fuel, and on the aerobatic plane a g meter
        let ex = gx * 2.05; if sp.r > ex + r { let (cx, cy) = (ex, y0); p.bezel(cx, cy, r); let an = |v: f32| -120.0 + 240.0 * (v / 3000.0).clamp(0.0, 1.0); p.ticks(cx, cy, r, -120.0, 120.0, 30, 5); for i in (0..=30).step_by(5) { let t = an(i as f32 * 100.0) * DEG as f32; p.text(cx + t.sin() * r * 0.66, cy + t.cos() * r * 0.66, i, 0.0105, white); } p.arc(cx, cy, r * 0.93, an(2000.0), an(2600.0), 0.004, green); p.arc(cx, cy, r * 0.93, an(2700.0), an(2760.0), 0.007, red); p.text(cx, cy - r * 0.45, "RPM x100", 0.0066, white); p.needle(cx, cy, an(a.rpm as f32), r * 0.86, 0.0015, white); p.disc(cx, cy, r * 0.09, Color32::from_gray(60));
            let cy = y1; p.bezel(cx, cy, r); if sp.bubble { let an = |g: f32| -90.0 + g / 8.0 * 200.0; for g in -4..=8 { let t = an(g as f32) * DEG as f32; p.text(cx + t.sin() * r * 0.74, cy + t.cos() * r * 0.74, g, 0.0098, if g > 6 || g < -3 { red } else { white }); } p.text(cx, cy - r * 0.42, "G", 0.011, white); p.needle(cx, cy, an(d.g as f32), r * 0.6, 0.0015, white); } else { fuel(&p, cx, cy, r, a.fuel as f32, x.burn); } }
        if sp.bubble { let (cx, cy) = (-ex, y1); p.bezel(cx, cy, r); fuel(&p, cx, cy, r, a.fuel as f32, x.burn); let (cx, cy) = (-ex, y0); p.bezel(cx, cy, r); let t = x.time; for (k, l, w) in [(t / 43_200.0, 0.5, 0.002), (t / 3600.0, 0.8, 0.0014)] { p.needle(cx, cy, (k.fract() * 360.0) as f32, r * l, w, white); } p.ticks(cx, cy, r, 0.0, 360.0, 12, 3); }
        else { nav_screen(&p, 0.475, -0.142, 0.118, 0.112, a, x, false); }
        let lamps = [("FLAPS", a.flap > 0.5, amber), ("PARK", a.park, red), ("STALL", a.stall_warn, red), ("AP", x.ap.is_some(), green)]; for (i, (t, on, c)) in lamps.iter().enumerate() { let cx = -0.10 * s + i as f32 * 0.066 * s; let (w, h) = (0.028 * s, 0.0085); p.poly(&[(cx - w, -0.276 - h), (cx + w, -0.276 - h), (cx + w, -0.276 + h), (cx - w, -0.276 + h)], if *on { *c } else { Color32::from_rgb(28, 30, 33) }); p.text(cx, -0.276, t, 0.0092, if *on { Color32::BLACK } else { Color32::from_gray(110) }); }
        return;
    }
    // ---- glass screens: flight display, map, engines; the same again for the other seat
    let seats = if let Some(c) = sp.mid { vec![0.0, c * 2.0] } else { vec![0.0] };
    for (i, sx) in seats.iter().enumerate() { let s = if i == 0 { 1.0 } else { -1.0 }; flight_screen(&p, *sx, -0.135, 0.112, 0.112, a, x, mag); nav_screen(&p, sx + 0.238 * s, -0.135, 0.112, 0.112, a, x, true); }
    if let Some(c) = sp.mid { let (cx, cy, h) = (if c < 0.5 { c + 0.0 } else { c }, -0.135, 0.100); let w = if c < 0.5 { 0.088 } else { 0.160 }; p.poly(&[(cx - w, cy - h), (cx + w, cy - h), (cx + w, cy + h), (cx - w, cy + h)], Color32::from_rgb(6, 9, 12));
        let n = a.n1 as f32; for k in [-0.5f32, 0.5] { let gx = cx + w * k; let gy = cy + 0.05; p.arc(gx, gy, 0.034, -120.0, 100.0, 0.0016, white); p.arc(gx, gy, 0.034, 92.0, 100.0, 0.004, red); p.needle(gx, gy, -120.0 + n.clamp(0.0, 105.0) * 2.1, 0.033, 0.0013, if a.fail.engine { red } else { white }); p.text(gx, gy - 0.018, format!("{n:.0}"), 0.016, if a.engine_on { green } else { amber }); } p.text(cx, cy + 0.088, "N1 %", 0.011, white);
        let t = [("FUEL", format!("{:.0} %", a.fuel * 100.0), if a.fuel < 0.12 { red } else { white }), ("FLAPS", df.flap_names[a.flap_idx].to_string(), if a.fail.flaps { red } else { white }), ("GEAR", if a.gear > 0.98 { "DOWN".into() } else if a.gear < 0.02 { "UP".into() } else { "...".into() }, if a.gear > 0.98 { green } else if a.gear < 0.02 { white } else { amber }), ("SPOILER", if a.spoiler > 0.05 { "OUT".into() } else if a.armed { "ARMED".into() } else { "IN".to_string() }, if a.spoiler > 0.05 { amber } else { white })];
        for (i, (k, v, c)) in t.iter().enumerate() { let y = cy - 0.012 - i as f32 * 0.021; p.text(cx - w * 0.42, y, k, 0.0108, Color32::from_gray(150)); p.text(cx + w * 0.42, y, v, 0.0120, *c); } }
}
fn fuel(p: &P, cx: f32, cy: f32, r: f32, f: f32, burn: bool) { let an = |v: f32| -60.0 + 120.0 * v; p.ticks(cx, cy, r, -60.0, 60.0, 8, 4); p.arc(cx, cy, r * 0.92, an(0.0), an(0.12), 0.005, Color32::from_rgb(240, 50, 45)); for (v, t) in [(0.0, "E"), (0.5, "1/2"), (1.0, "F")] { let a = an(v) * DEG as f32; p.text(cx + a.sin() * r * 0.68, cy + a.cos() * r * 0.68, t, 0.0105, INK); } p.text(cx, cy - r * 0.45, "FUEL", 0.009, INK); p.needle(cx, cy, an(if burn { f } else { 1.0 }), r * 0.84, 0.0016, INK); p.disc(cx, cy, r * 0.09, Color32::from_gray(60)); }
/// a turning compass card
fn rose(p: &P, cx: f32, cy: f32, r: f32, hdg: f32, bug: Option<f32>, bezel: bool) {
    if bezel { p.bezel(cx, cy, r); } for i in 0..36 { let a = (i as f32 * 10.0 - hdg) * DEG as f32; let (s, c) = a.sin_cos(); let big = i % 3 == 0; p.line((cx + s * r * 0.96, cy + c * r * 0.96), (cx + s * r * if big { 0.82 } else { 0.89 }, cy + c * r * if big { 0.82 } else { 0.89 }), 0.0011, INK); if big { let t = match i { 0 => "N".to_string(), 9 => "E".into(), 18 => "S".into(), 27 => "W".into(), _ => i.to_string() }; p.text(cx + s * r * 0.68, cy + c * r * 0.68, t, r * 0.21, if i % 9 == 0 { Color32::from_rgb(255, 205, 50) } else { INK }); } }
    if let Some(b) = bug { let a = (b - hdg) * DEG as f32; let (s, c) = a.sin_cos(); p.disc(cx + s * r * 0.92, cy + c * r * 0.92, r * 0.06, Color32::from_rgb(255, 110, 255)); }
    let a = Color32::from_rgb(255, 205, 50); p.line((cx, cy + r * 0.34), (cx, cy - r * 0.30), 0.0020, a); p.line((cx - r * 0.24, cy + r * 0.04), (cx + r * 0.24, cy + r * 0.04), 0.0020, a); p.line((cx - r * 0.10, cy - r * 0.26), (cx + r * 0.10, cy - r * 0.26), 0.0016, a); p.line((cx, cy + r), (cx, cy + r * 0.84), 0.0022, a);
}
fn frame(p: &P, x: f32, y: f32, hx: f32, hy: f32) { let b = 0.008; p.poly(&[(x - hx - b, y - hy - b), (x + hx + b, y - hy - b), (x + hx + b, y + hy + b), (x - hx - b, y + hy + b)], Color32::from_rgb(34, 37, 41)); p.poly(&[(x - hx, y - hy), (x + hx, y - hy), (x + hx, y + hy), (x - hx, y + hy)], Color32::from_rgb(6, 9, 12)); }
#[allow(clippy::too_many_arguments)]
fn flight_screen(p: &P, x: f32, y: f32, hx: f32, hy: f32, a: &Aircraft, e: &Extra, mag: Color32) {
    frame(p, x, y, hx, hy); let d = &a.d; let (ias, alt) = (d.ias * KT, d.alt * FT); let green = Color32::from_rgb(70, 230, 120); let cy = y + hy * 0.14; let (ax, ay) = (hx * 0.56, hy * 0.62);
    p.horizon(x, cy, ax, ay, false, d.pitch as f32, d.bank as f32, ay / 20.0);
    for b in [-45, -30, -20, -10, 0, 10, 20, 30, 45] { let t = b as f32 * DEG as f32; let r = ay * 0.98; p.line((x + t.sin() * r, cy + t.cos() * r), (x + t.sin() * r * 0.92, cy + t.cos() * r * 0.92), 0.001, INK); } p.needle(x, cy, -d.bank as f32, ay * 0.90, 0.0006, Color32::from_rgb(255, 205, 50));
    // tapes for speed and height
    let tape = |tx: f32, v: f64, step: f64, per: f32, sel: Option<f64>, right: bool, label: String, col: Color32| { let w = hx * 0.20; p.poly(&[(tx - w, cy - ay), (tx + w, cy - ay), (tx + w, cy + ay), (tx - w, cy + ay)], Color32::from_rgb(30, 34, 40)); let b = (v / step).round(); for k in -4..=4 { let q = (b + k as f64) * step; let dy = ((q - v) / step) as f32 * per; if dy.abs() > ay * 0.93 || q < 0.0 { continue; } let s = if right { -1.0 } else { 1.0 }; p.line((tx + s * w, cy + dy), (tx + s * w * 0.72, cy + dy), 0.0009, INK); p.text(tx - s * w * 0.12, cy + dy, format!("{q:.0}"), 0.0098, Color32::from_gray(190)); }
        if let Some(q) = sel { let dy = (((q - v) / step) as f32 * per).clamp(-ay, ay); p.line((tx - w, cy + dy), (tx + w, cy + dy), 0.0022, mag); } p.poly(&[(tx - w * 1.05, cy - 0.0095), (tx + w * 1.05, cy - 0.0095), (tx + w * 1.05, cy + 0.0095), (tx - w * 1.05, cy + 0.0095)], Color32::BLACK); p.text(tx, cy, label, 0.0150, col); };
    tape(x - hx * 0.78, ias, 10.0, 0.0175, e.ap.map(|q| q.2 * KT), false, format!("{ias:.0}"), if a.stall_warn || ias > a.def.vne { Color32::from_rgb(255, 80, 70) } else { green });
    tape(x + hx * 0.78, alt, 200.0, 0.0175, e.ap.map(|q| q.1 * FT), true, format!("{:.0}", (alt / 10.0).round() * 10.0), green);
    p.text(x + hx * 0.80, cy - ay - 0.010, format!("{:+.0}", (d.vs * FPM / 50.0).round() * 50.0), 0.0112, INK); p.text(x - hx * 0.78, cy - ay - 0.010, format!("M {:.2}", d.mach), 0.0105, INK);
    if d.agl < 750.0 { p.text(x, cy - ay * 0.80, format!("{:.0}", d.agl * FT), 0.0140, Color32::from_rgb(255, 205, 50)); }
    if let Some((l, g)) = e.ils { let (lx, gx) = ((l.clamp(-2.2, 2.2) / 2.5) as f32, (g.clamp(-2.2, 2.2) / 2.5) as f32); for k in [-2.0f32, -1.0, 1.0, 2.0] { p.ring(x + k / 2.5 * ax * 0.8, cy - ay - 0.006, 0.0016, 0.0008, INK); p.ring(x + ax + 0.006, cy + k / 2.5 * ay * 0.8, 0.0016, 0.0008, INK); } p.disc(x + lx * ax * 0.8, cy - ay - 0.006, 0.0030, mag); p.disc(x + ax + 0.006, cy + gx * ay * 0.8, 0.0030, mag); }
    // the lower part of the compass
    let (ry, r) = (y - hy * 0.98, hx * 0.42); for i in 0..36 { let t = wrap180(i as f64 * 10.0 - d.hdg) as f32; if t.abs() > 78.0 { continue; } let (s, c) = (t * DEG as f32).sin_cos(); let k = if i % 3 == 0 { 0.84 } else { 0.92 }; p.line((x + s * r, ry + c * r), (x + s * r * k, ry + c * r * k), 0.0010, INK); if i % 3 == 0 { p.text(x + s * r * 0.70, ry + c * r * 0.70, i, 0.0100, INK); } } p.text(x, ry + r * 0.26, format!("{:03.0}°", d.hdg), 0.0135, green);
    if let Some(q) = e.ap { p.text(x, y + hy * 0.90, if q.3 { "AP  NAV  ALT" } else { "AP  HDG  ALT" }, 0.0115, green); }
}
#[allow(clippy::too_many_arguments)]
fn nav_screen(p: &P, x: f32, y: f32, hx: f32, hy: f32, a: &Aircraft, e: &Extra, jet: bool) {
    frame(p, x, y, hx, hy); let d = &a.d; let r = hx.min(hy) * 0.90; let k = r / e.range as f32; let (s, c) = ((d.hdg * DEG).sin() as f32, (d.hdg * DEG).cos() as f32);
    let at = |ea: f64, so: f64| { let (e_, n) = (ea as f32 * k, -so as f32 * k); Vec2::new(e_ * c - n * s, n * c + e_ * s) }; let inside = |q: Vec2| q.x.abs() < hx * 0.97 && q.y.abs() < hy * 0.95; let cy = y - hy * 0.06;
    p.ring(x, cy, r, 0.0008, Color32::from_rgb(70, 80, 92)); p.ring(x, cy, r * 0.5, 0.0006, Color32::from_rgb(52, 60, 70));
    for i in 0..12 { let t = (i as f32 * 30.0 - d.hdg as f32) * DEG as f32; let q = Vec2::new(t.sin(), t.cos()) * r; p.text(x + q.x * 0.91, cy + q.y * 0.91, match i { 0 => "N".to_string(), 3 => "E".into(), 6 => "S".into(), 9 => "W".into(), _ => (i * 3).to_string() }, 0.0098, INK); }
    for (ea, so, name, h, l) in &e.near { let q = at(*ea, *so); if !inside(q) { continue; } let t = ((h - d.hdg) * DEG) as f32; let half = (*l as f32 * k / 2.0).max(0.004); let v = Vec2::new(t.sin(), t.cos()) * half; let col = Color32::from_rgb(90, 200, 255); if inside(q + v) && inside(q - v) { p.line((x + q.x - v.x, cy + q.y - v.y), (x + q.x + v.x, cy + q.y + v.y), 0.0024, col); } let t = q + Vec2::new(0.0, 0.009); if inside(t) { p.text(x + t.x, cy + t.y, name, 0.0088, col); } }
    let mut last = Some(Vec2::ZERO); for (ea, so) in &e.way { let q = at(*ea, *so); if inside(q) { if let Some(l) = last { p.line((x + l.x, cy + l.y), (x + q.x, cy + q.y), 0.0016, Color32::from_rgb(255, 110, 255)); } p.ring(x + q.x, cy + q.y, 0.003, 0.0012, Color32::from_rgb(255, 110, 255)); last = Some(q); } else { if let Some(l) = last { let mut t = 1.0; while t > 0.0 && !inside(l + (q - l) * t) { t -= 0.02; } let m = l + (q - l) * t; p.line((x + l.x, cy + l.y), (x + m.x, cy + m.y), 0.0016, Color32::from_rgb(255, 110, 255)); } last = None; } }
    p.poly(&[(x, cy + 0.008), (x - 0.006, cy - 0.007), (x + 0.006, cy - 0.007)], Color32::from_rgb(255, 205, 50)); p.text(x - hx * 0.70, y - hy * 0.92, format!("{:.0} km", e.range / 1000.0), 0.0100, Color32::from_gray(170)); p.text(x + hx * 0.66, y - hy * 0.92, format!("GS {:.0}", d.gs * KT), 0.0100, INK); let _ = jet;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interiors_surround_the_pilot() { for c in ["cabin", "bubble", "jet", "liner"] { let m = interior(c); assert!(m.i.len() > 600 && m.radius() < 3.0, "{c} {}", m.radius()); for v in &m.v { assert!(Vec3::from(v.pos).length() > 0.25, "{c}: something in the pilot's face {:?}", v.pos); } } }
    #[test]
    fn the_panel_is_below_the_horizon() { let r = egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(1920.0, 1080.0)); let p = Proj::new(r, DVec3::NEG_Z, DVec3::Y, 68.0 * DEG); let q = p.at(DVec3::new(0.0, -0.2, -AHEAD as f64)).unwrap(); assert!((q.x - 960.0).abs() < 0.1 && q.y > 700.0 && q.y < 800.0, "{q:?}"); assert!(p.at(DVec3::Z).is_none()); }
}
