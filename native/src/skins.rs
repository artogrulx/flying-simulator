//! The planes' paint: 19 liveries (the same as the web version), drawn into one picture per plane with windows, doors, panel
//! lines, rivets, soot, names and registrations. The left half of the picture is wrapped round the fuselage, the right half
//! holds the fin and the top and underside of the wings.
use crate::draw2d::{Canvas, Contour, Rgb};
use crate::planes::{hex, PlaneDef};

pub struct Livery { pub name: &'static str, pub style: &'static str, pub colors: [&'static str; 3], pub title: &'static str, pub wing: &'static str }
const fn l(name: &'static str, style: &'static str, colors: [&'static str; 3], title: &'static str, wing: &'static str) -> Livery { Livery { name, style, colors, title, wing } }
pub const LIVERIES: [&[Livery]; 4] = [
    &[l("Classic", "stripe", ["#f4f5f7", "#c62828", "#1d3557"], "", ""), l("Sunrise", "wave", ["#fff3df", "#ff8a1f", "#8a1c5c"], "", ""), l("Flight school", "checker", ["#ffd23f", "#e8a400", "#15181d"], "", ""),
        l("Coastal", "twotone", ["#f1f8fb", "#2a86b5", "#0a3550"], "", ""), l("Night owl", "stripe", ["#232a33", "#18e0ff", "#9af2ff"], "", "")],
    &[l("Sunburst", "sunburst", ["#ffd23f", "#e63946", "#14213d"], "", ""), l("Redline", "cheat", ["#e8e9ec", "#d9202f", "#101319"], "", ""), l("Race checks", "checker", ["#f4f4f5", "#e63946", "#111317"], "", ""),
        l("Stealth", "solid", ["#1d2127", "#ff5a1f", "#ffb089"], "", ""), l("Glacier", "wave", ["#e9f6ff", "#2f9bff", "#0a2a63"], "", "")],
    &[l("Swift blue", "cheat", ["#f6f7f9", "#1b4f9c", "#0d2240"], "", "#e9ecf0"), l("Executive", "twotone", ["#f4efe4", "#9b7a3c", "#3b2c14"], "", "#ece6d8"), l("Black and gold", "cheat", ["#1a1d23", "#d8b24a", "#f5dd8c"], "", "#262a31"),
        l("Crimson", "wave", ["#f6f7f9", "#cf2231", "#3d0a10"], "", "#e9ecf0"), l("Emerald", "solid", ["#eef3f1", "#0f8a63", "#0a3d2d"], "", "#dfe7e3")],
    &[l("Albatross", "tail", ["#f7f8fa", "#2a62c9", "#0f2a5c"], "ALBATROSS", "#cfd4db"), l("Solara", "tail", ["#fbf4ea", "#f06a1d", "#6b2a0c"], "SOLARA", "#d9d2c8"), l("Meridian", "tail", ["#f1f5f8", "#0e7c6b", "#073f37"], "MERIDIAN", "#cfd6da"),
        l("Graphite", "twotone", ["#f3f4f6", "#4a5360", "#1b1f26"], "ALBATROSS", "#bfc5cc")],
];
pub fn livery(plane: usize, i: usize) -> &'static Livery { let l = LIVERIES[plane.min(3)]; &l[i.min(l.len() - 1)] }

// where things are in the picture (0..1)
pub fn uv_body(round: f32, along: f32) -> [f32; 2] { [0.0008 + round * 0.4984, along.clamp(0.001, 0.999)] }
pub fn uv_fin(chord: f32, h: f32) -> [f32; 2] { [0.502 + 0.496 * chord.clamp(0.0, 1.0), (1.0 - h.clamp(0.0, 1.0)) * 0.46 + 0.002] }
pub fn uv_wing(span: f32, chord: f32, top: bool) -> [f32; 2] { [0.502 + 0.496 * span.clamp(0.0, 1.0), if top { 0.502 } else { 0.752 } + 0.246 * chord.clamp(0.0, 1.0)] }
pub const UV_WHITE: [f32; 2] = [0.75, 0.482];

fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
fn smooth(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }

struct Side<'a> { c: &'a mut Canvas, s: f32, w: f32, flip: bool }
impl Side<'_> {
    fn u(&self, th: f32) -> f32 { let x = th / 360.0 * self.w; if self.flip { self.w - x } else { x } }
    fn map(&self, p: &[[f32; 2]]) -> Contour { p.iter().map(|q| [self.u(q[0]), q[1] * self.s]).collect() }
    /// a shape given as (degrees round from the top, position along the body 0..1)
    fn poly(&mut self, p: &[[f32; 2]], c: Rgb, mask: f32) { let m = self.map(p); self.c.fill(&[m], c, 1.0, mask); }
    /// a stripe along the body that rises by `up` degrees toward the tail
    fn band(&mut self, th0: f32, th1: f32, t0: f32, t1: f32, up: f32, c: Rgb) {
        let (mut a, mut b) = (vec![], vec![]);
        for i in 0..=24 { let t = lerp(t0, t1, i as f32 / 24.0); let r = smooth(0.6, 1.0, t) * up; a.push([th0 - r, t]); b.push([th1 - r, t]); }
        b.reverse(); a.extend(b); self.poly(&a, c, 1.0);
    }
    fn round_rect(&mut self, th: f32, t: f32, along: f32, high: f32, c: Rgb, mask: f32) { // sizes in picture points
        let (x, y) = (self.u(th), t * self.s); let r = along.min(high) * 0.42; let (hx, hy) = (high / 2.0, along / 2.0);
        let mut p = vec![];
        for (cx, cy, a0) in [(hx - r, hy - r, 0.0f32), (-hx + r, hy - r, 1.0), (-hx + r, -hy + r, 2.0), (hx - r, -hy + r, 3.0)] { for k in 0..=4 { let a = (a0 + k as f32 / 4.0) * std::f32::consts::FRAC_PI_2; p.push([x + cx + a.cos() * r, y + cy + a.sin() * r]); } }
        self.c.fill(&[p], c, 1.0, mask);
    }
}

/// draw one plane's paint; the picture is `size` x `size`
pub fn paint(d: &PlaneDef, lv: &Livery, size: usize) -> Canvas {
    let m = &d.model;
    let s = size as f32; let w = s / 2.0;
    let (len, rad) = (m.len as f32, m.rad as f32);
    let (base, accent, dark) = (hex(lv.colors[0]), hex(lv.colors[1]), hex(lv.colors[2]));
    let wing = if lv.wing.is_empty() { base } else { hex(lv.wing) };
    let (mu, mt) = (w / (std::f32::consts::TAU * rad), s / len); // points per metre round and along
    let mut cv = Canvas::new(size, size, base, 1.0);
    let (liner, jet, cabin, bubble) = (m.canopy == "liner", m.canopy == "jet", m.canopy == "cabin", m.canopy == "bubble");
    let ink: Rgb = [0.15, 0.19, 0.23];
    if liner { cv.rect(125.0 / 360.0 * w, 0.0, 110.0 / 360.0 * w, s, [0.765, 0.784, 0.812], 1.0); }
    for flip in [false, true] {
        let mut g = Side { c: &mut cv, s, w, flip };
        match lv.style {
            "stripe" => { g.band(97.0, 105.0, 0.03, 1.0, 26.0, accent); g.band(106.0, 109.0, 0.03, 1.0, 26.0, dark); }
            "sunburst" => {
                let c = [96.0f32, 0.3f32];
                for i in (0..14).step_by(2) {
                    let r = |q: f32, k: f32| [c[0] + q.cos() * 70.0 * k, c[1] + q.sin() * 0.5 * k];
                    let (a, b) = (i as f32 / 14.0 * std::f32::consts::TAU, (i + 1) as f32 / 14.0 * std::f32::consts::TAU);
                    g.poly(&[r(a, 0.12), r(a, 1.0), r(b, 1.0), r(b, 0.12)], accent, 1.0);
                }
                let e: Vec<[f32; 2]> = (0..32).map(|i| { let a = i as f32 / 32.0 * std::f32::consts::TAU; [c[0] + a.cos() * 7.0, c[1] + a.sin() * 0.045] }).collect();
                g.poly(&e, accent, 1.0); g.band(150.0, 156.0, 0.02, 1.0, 0.0, dark);
            }
            "wave" => { g.band(99.0, 108.0, 0.02, 1.0, 42.0, accent); g.band(110.0, 113.0, 0.02, 1.0, 58.0, dark); g.band(94.0, 96.5, 0.02, 1.0, 26.0, accent); }
            "twotone" => { g.band(103.0, 182.0, 0.035, 1.0, 0.0, accent); g.band(100.5, 103.0, 0.035, 1.0, 0.0, dark); }
            "solid" => { g.band(96.0, 99.5, 0.03, 1.0, 0.0, accent); g.band(100.5, 101.5, 0.03, 1.0, 0.0, dark); }
            "checker" => {
                let dth = 11.0f32; let cell = dth / 360.0 * std::f32::consts::TAU * rad / len;
                g.band(80.0, 82.0, 0.05, 1.0, 0.0, accent); g.band(104.0, 106.0, 0.05, 1.0, 0.0, accent);
                for r in 0..2 { let (mut k, mut t) = (0, 0.08f32); while t < 0.97 { if (k + r) % 2 == 1 { let a = 82.0 + r as f32 * dth; g.poly(&[[a, t], [a + dth, t], [a + dth, t + cell], [a, t + cell]], dark, 1.0); } k += 1; t += cell; } }
            }
            "cheat" => { g.band(92.0, 99.0, 0.02, 1.0, 30.0, accent); g.band(100.0, 102.5, 0.02, 1.0, 30.0, dark); }
            _ => { g.band(90.0, 96.0, 0.04, 0.97, 35.0, accent); g.band(97.0, 99.0, 0.04, 0.97, 35.0, dark); }
        }
    }
    // rows of rivets and panel lines
    let step = if liner { 1.06 } else { 0.6 };
    let mut z = 0.6; while z < len { cv.line([0.0, z * mt], [w, z * mt], (s / 1400.0).max(1.0), ink, 0.16); z += step; }
    for th in [40.0, 140.0, 220.0, 320.0] { let x = th / 360.0 * w; cv.line([x, 0.0], [x, s], (s / 1400.0).max(1.0), ink, 0.16); }
    if size >= 2048 {
        let gap = if liner { 0.16 } else { 0.075 }; let mut z = 0.6;
        while z < len { let mut x = 3.0; let y = ((z * mt) as usize + 4).min(size - 1); while x < w { cv.blend(x as usize, y, ink, 0.2, 1.0); x += gap * mu; } z += step; }
    }
    let glass: Rgb = [0.05, 0.075, 0.11];
    for flip in [false, true] {
        let mut g = Side { c: &mut cv, s, w, flip };
        let door = |g: &mut Side, t: f32, wm: f32, hm: f32, th: f32| { let (x, y, hx, hy) = (g.u(th), t * s, hm * mu / 2.0, wm * mt / 2.0); g.c.outline(&[[x - hx, y - hy], [x + hx, y - hy], [x + hx, y + hy], [x - hx, y + hy]], (s / 1000.0).max(1.0), ink, 0.5); };
        if cabin {
            for p in [&[[0.0, 0.243], [50.0, 0.24], [62.0, 0.33], [0.0, 0.335]][..], &[[62.0, 0.345], [62.0, 0.47], [88.0, 0.465], [86.0, 0.35]], &[[64.0, 0.48], [64.0, 0.6], [80.0, 0.585], [86.0, 0.48]], &[[0.0, 0.575], [34.0, 0.575], [26.0, 0.64], [0.0, 0.645]]] { g.poly(p, glass, 0.5); }
            door(&mut g, 0.41, 1.02, 1.0, 104.0);
        }
        if bubble { g.poly(&[[0.0, 0.40], [55.0, 0.41], [62.0, 0.5], [55.0, 0.62], [0.0, 0.64]], [0.11, 0.137, 0.17], 1.0); }
        if jet {
            for p in [&[[6.0, 0.088], [30.0, 0.084], [32.0, 0.118], [6.0, 0.123]][..], &[[33.0, 0.084], [52.0, 0.09], [55.0, 0.13], [35.0, 0.118]], &[[57.0, 0.105], [74.0, 0.11], [74.0, 0.14], [58.0, 0.143]]] { g.poly(p, glass, 0.5); }
            for i in 0..7 { let t = 0.24 + i as f32 * 0.054; g.round_rect(74.0, t, 0.40 * mt, 0.50 * mu, [0.55, 0.58, 0.62], 1.0); g.round_rect(74.0, t, 0.33 * mt, 0.42 * mu, glass, 0.0); }
            door(&mut g, 0.2, 0.75, 1.35, 88.0);
        }
        if liner {
            for p in [&[[5.0, 0.036], [38.0, 0.033], [40.0, 0.056], [5.0, 0.06]][..], &[[41.0, 0.035], [58.0, 0.044], [60.0, 0.068], [42.0, 0.057]], &[[61.0, 0.052], [70.0, 0.058], [70.0, 0.075], [62.0, 0.073]]] { g.poly(p, glass, 0.5); }
            let mut t = 0.19; while t < 0.86 { if (t - 0.43f32).abs() > 0.012 && (t - 0.47f32).abs() > 0.012 { g.round_rect(77.0, t, 0.29 * mt, 0.40 * mu, [0.66, 0.69, 0.73], 1.0); g.round_rect(77.0, t, 0.22 * mt, 0.32 * mu, glass, 0.0); } t += 0.53 / len; }
            door(&mut g, 0.115, 0.82, 1.85, 88.0); door(&mut g, 0.88, 0.82, 1.85, 88.0); door(&mut g, 0.43, 0.5, 0.95, 80.0); door(&mut g, 0.47, 0.5, 0.95, 80.0); door(&mut g, 0.3, 1.8, 1.25, 122.0);
        }
        if m.engine == "nose" { // air inlets, exhaust and its soot
            g.poly(&[[40.0, 0.012], [70.0, 0.014], [70.0, 0.03], [42.0, 0.028]], [0.09, 0.1, 0.12], 1.0); g.poly(&[[150.0, 0.07], [160.0, 0.07], [160.0, 0.1], [150.0, 0.1]], [0.09, 0.1, 0.12], 1.0);
            for k in 0..14 { let t = 0.1 + k as f32 * 0.016; let p = g.map(&[[150.0 - k as f32 * 0.4, t], [161.0, t], [161.0, t + 0.017], [150.0 - k as f32 * 0.4, t + 0.017]]); g.c.fill(&[p], [0.08, 0.08, 0.08], 0.34 * (1.0 - k as f32 / 14.0), 1.0); }
        }
        // names: the letters run from nose to tail on the left side and the other way on the right, so they never read backwards
        let text = |g: &mut Side, str: &str, th: f32, t: f32, hm: f32, c: Rgb, bold: f32| {
            let (_, wd) = crate::draw2d::outline(str, false); let (cx, cy) = (g.u(th), t * s);
            let flip = g.flip;
            g.c.text(str, bold, c, 1.0, &|x, y| { let (a, b) = ((x - wd / 2.0) * hm * mt, (y - 0.5) * hm * mu); if flip { [cx + b, cy + a] } else { [cx - b, cy - a] } });
        };
        let reg = ["FS-TRN", "FS-KXA", "FS-SWJ", "FS-ALB"][match d.id { "trainer" => 0, "aero" => 1, "bizjet" => 2, _ => 3 }];
        let light = base[0] + base[1] + base[2] < 1.2;
        text(&mut g, reg, if liner { 70.0 } else if cabin { 88.0 } else { 86.0 }, if liner { 0.9 } else { 0.76 }, if liner { 0.42 } else { 0.26 }, if light { [0.92, 0.93, 0.95] } else { dark }, 0.05);
        if !lv.title.is_empty() { text(&mut g, lv.title, 58.0, 0.42, 1.05, accent, 0.075); }
    }
    fin(&mut cv, lv, base, accent, dark, size);
    wings(&mut cv, wing, accent, m.engine != "nose", lv.style, size);
    // a plain white patch for parts that bring their own colour
    cv.rect(w, s * 0.465, w, s * 0.034, [1.0; 3], 1.0);
    cv
}

fn fin(cv: &mut Canvas, lv: &Livery, base: Rgb, accent: Rgb, dark: Rgb, size: usize) {
    let s = size as f32;
    let at = |c: f32, h: f32| { let q = uv_fin(c, h); [q[0] * s, q[1] * s] };
    let bg = if lv.style == "tail" { accent } else { base };
    cv.rect(s / 2.0, 0.0, s / 2.0, s * 0.47, bg, 1.0);
    let quad = |cv: &mut Canvas, a: [f32; 4], c: Rgb| { let mut p = vec![at(0.0, a[0])]; p.push(at(1.0, a[1])); p.push(at(1.0, a[2])); p.push(at(0.0, a[3])); cv.poly(&p, c); };
    let ell = |cv: &mut Canvas, x: f32, y: f32, rx: f32, ry: f32, c: Rgb| { let p: Vec<[f32; 2]> = (0..48).map(|i| { let a = i as f32 / 48.0 * std::f32::consts::TAU; at(x + a.cos() * rx, y + a.sin() * ry) }).collect(); cv.poly(&p, c); };
    match lv.style {
        "tail" => { // a round badge with a flying bird, and a stripe at the foot
            ell(cv, 0.42, 0.56, 0.21, 0.19, [1.0; 3]);
            let mut p = vec![]; for i in 0..=16 { let t = i as f32 / 16.0; p.push(at(0.24 + 0.36 * t, 0.53 + 0.13 * (t * std::f32::consts::TAU).sin().abs().powf(0.8))); }
            for i in 0..=16 { let t = 1.0 - i as f32 / 16.0; p.push(at(0.24 + 0.36 * t, 0.50 + 0.07 * (t * std::f32::consts::TAU).sin().abs().powf(0.8))); }
            cv.poly(&p, accent); quad(cv, [0.05, 0.05, 0.11, 0.11], dark); quad(cv, [0.9, 0.86, 1.0, 1.0], dark);
        }
        "cheat" => { quad(cv, [0.60, 0.60, 0.72, 0.72], accent); quad(cv, [0.54, 0.54, 0.58, 0.58], dark); }
        "checker" => { for j in 0..3 { for i in 0..5 { if (i + j) % 2 == 0 { let (x, y) = (i as f32 / 5.0, 0.62 + j as f32 * 0.1); let p = [at(x, y), at(x + 0.2, y), at(x + 0.2, y + 0.1), at(x, y + 0.1)]; cv.poly(&p, dark); } } } }
        _ => { quad(cv, [0.25, 0.55, 0.7, 0.4], accent); quad(cv, [0.43, 0.73, 0.79, 0.49], dark); }
    }
    for h in [0.2, 0.4, 0.6, 0.8] { cv.line(at(0.0, h), at(1.0, h), (s / 1400.0).max(1.0), [0.15, 0.19, 0.23], 0.2); }
}

fn wings(cv: &mut Canvas, col: Rgb, accent: Rgb, jet: bool, style: &str, size: usize) {
    let s = size as f32; let ink: Rgb = [0.12, 0.15, 0.19]; let lw = (s / 1400.0).max(1.0);
    cv.rect(s / 2.0, s / 2.0, s / 2.0, s / 2.0, col, 1.0);
    for top in [true, false] {
        let at = |f: f32, c: f32| { let q = uv_wing(f, c, top); [q[0] * s, q[1] * s] };
        let box_ = |cv: &mut Canvas, f0: f32, f1: f32, c0: f32, c1: f32, c: Rgb, a: f32| cv.fill(&[vec![at(f0, c0), at(f1, c0), at(f1, c1), at(f0, c1)]], c, a, 1.0);
        if !top { box_(cv, 0.0, 1.0, 0.0, 1.0, [0.1, 0.1, 0.12], 0.1); }
        if jet { box_(cv, 0.0, 1.0, 0.0, 0.045, [0.86, 0.88, 0.9], 0.9); } // bare metal along the front
        if !jet && style != "solid" { box_(cv, 0.86, 1.0, 0.0, 1.0, accent, 1.0); box_(cv, 0.82, 0.845, 0.0, 1.0, accent, 1.0); }
        let n = if jet { 26 } else { 15 };
        for i in 1..n { let f = i as f32 / n as f32; cv.line(at(f, 0.02), at(f, 1.0), lw, ink, 0.2); }
        for c in [0.12, 0.28, 0.5, 0.735] { cv.line(at(0.0, c), at(1.0, c), lw, ink, if c > 0.7 { 0.55 } else { 0.22 }); }
        for i in 0..260 { let f = i as f32 / 260.0; for c in [0.135, 0.265, 0.295, 0.485, 0.515] { let p = at(f, c); cv.blend(p[0] as usize, p[1] as usize, ink, 0.22, 1.0); } }
        // soot and hydraulic stains running back from the hinges
        for i in 0..18 { let f = 0.05 + 0.9 * crate::geo::hash2(i, 3) as f32; let l = 0.05 + 0.16 * crate::geo::hash2(i, 9) as f32; box_(cv, f, f + 0.004, 0.735, 0.735 + l, [0.1, 0.09, 0.08], 0.16); }
        if jet && top { // where it is safe to walk
            let (a, b) = (at(0.09, 0.2), at(0.5, 0.2)); cv.line(a, b, lw * 1.6, ink, 0.6); let (a, b) = (at(0.09, 0.62), at(0.5, 0.62)); cv.line(a, b, lw * 1.6, ink, 0.6); let (a, b) = (at(0.5, 0.2), at(0.5, 0.62)); cv.line(a, b, lw * 1.6, ink, 0.6);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_livery_paints_differently() {
        let defs = crate::planes::all(); let mut seen = vec![];
        for (i, d) in defs.iter().enumerate() { for lv in LIVERIES[i] {
            let c = paint(d, lv, 256);
            let mean: f32 = c.px.iter().map(|p| p[0] * 3.0 + p[1] * 5.0 + p[2] * 7.0).sum::<f32>() / c.px.len() as f32;
            assert!(seen.iter().all(|m: &f32| (m - mean).abs() > 1e-4), "{} {}", d.id, lv.name); seen.push(mean);
            assert!(c.px[(0.482 * 256.0) as usize * 256 + 192][0] > 0.98, "white patch");
            let glass = c.px.iter().filter(|p| p[3] < 0.6).count(); assert_eq!(glass > 20, d.model.canopy != "bubble", "{} {glass}", d.id);
        } }
        assert_eq!(seen.len(), 19);
    }
}
