//! A small painter on a picture in memory: filled shapes with smooth edges, and letters from the interface's font. The planes'
//! paint, the runway numbers and the signs are drawn with it, so the game ships no picture files.
use eframe::epaint::{self};
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::MetadataProvider;

pub type Rgb = [f32; 3];
pub type Contour = Vec<[f32; 2]>;

/// colours 0..1 as on screen (sRGB) and a fourth value that the shaders use as a mask
pub struct Canvas { pub w: usize, pub h: usize, pub px: Vec<[f32; 4]> }

impl Canvas {
    pub fn new(w: usize, h: usize, c: Rgb, mask: f32) -> Canvas { Canvas { w, h, px: vec![[c[0], c[1], c[2], mask]; w * h] } }
    /// fill closed outlines (holes run the other way round), blended by `a`; `mask` is what the fourth value becomes
    pub fn fill(&mut self, shapes: &[Contour], c: Rgb, a: f32, mask: f32) {
        const SUB: usize = 4;
        let (mut y0, mut y1) = (f32::MAX, f32::MIN);
        for s in shapes { for p in s { y0 = y0.min(p[1]); y1 = y1.max(p[1]); } }
        let (r0, r1) = (y0.floor().max(0.0) as usize, (y1.ceil().max(0.0) as usize).min(self.h));
        let mut cov = vec![0f32; self.w + 1];
        let mut xs: Vec<(f32, i32)> = vec![];
        for row in r0..r1 {
            cov.fill(0.0);
            let mut any = false;
            for sub in 0..SUB {
                let y = row as f32 + (sub as f32 + 0.5) / SUB as f32;
                xs.clear();
                for s in shapes { for i in 0..s.len() {
                    let (p, q) = (s[i], s[(i + 1) % s.len()]);
                    if (p[1] <= y) != (q[1] <= y) { xs.push((p[0] + (y - p[1]) / (q[1] - p[1]) * (q[0] - p[0]), if q[1] > p[1] { 1 } else { -1 })); }
                } }
                xs.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut wind = 0;
                for k in 0..xs.len().saturating_sub(1) {
                    wind += xs[k].1;
                    if wind == 0 { continue; }
                    let (a, b) = (xs[k].0.clamp(0.0, self.w as f32), xs[k + 1].0.clamp(0.0, self.w as f32));
                    if b <= a { continue; }
                    any = true;
                    let (ia, ib) = (a as usize, b as usize);
                    if ia == ib { cov[ia] += b - a; } else { cov[ia] += 1.0 - (a - ia as f32); for v in &mut cov[ia + 1..ib] { *v += 1.0; } cov[ib] += b - ib as f32; }
                }
            }
            if !any { continue; }
            for (x, v) in cov[..self.w].iter().enumerate() { if *v > 0.0 { self.blend(x, row, c, (v / SUB as f32).min(1.0) * a, mask); } }
        }
    }
    #[inline]
    pub fn blend(&mut self, x: usize, y: usize, c: Rgb, k: f32, mask: f32) {
        let p = &mut self.px[y * self.w + x];
        for i in 0..3 { p[i] += (c[i] - p[i]) * k; }
        p[3] += (mask - p[3]) * k;
    }
    pub fn poly(&mut self, p: &[[f32; 2]], c: Rgb) { self.fill(&[p.to_vec()], c, 1.0, 1.0); }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgb, a: f32) { let m = 1.0; self.fill(&[vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]]], c, a, m); }
    pub fn line(&mut self, a: [f32; 2], b: [f32; 2], w: f32, c: Rgb, k: f32) {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = dx.hypot(dy).max(1e-6);
        let (nx, ny) = (-dy / l * w / 2.0, dx / l * w / 2.0);
        self.fill(&[vec![[a[0] + nx, a[1] + ny], [b[0] + nx, b[1] + ny], [b[0] - nx, b[1] - ny], [a[0] - nx, a[1] - ny]]], c, k, 1.0);
    }
    pub fn outline(&mut self, p: &[[f32; 2]], w: f32, c: Rgb, k: f32) { for i in 0..p.len() { self.line(p[i], p[(i + 1) % p.len()], w, c, k); } }
    /// words, placed by `f` from letter units (1 = the letter height, x to the right, y up from the baseline)
    pub fn text(&mut self, s: &str, bold: f32, c: Rgb, a: f32, f: &dyn Fn(f32, f32) -> [f32; 2]) {
        let (shapes, _) = outline(s, false);
        let dirs: &[(f32, f32)] = if bold > 0.0 { &[(0.0, 0.0), (1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (0.7, 0.7), (-0.7, 0.7), (0.7, -0.7), (-0.7, -0.7)] } else { &[(0.0, 0.0)] };
        for (dx, dy) in dirs {
            let m: Vec<Contour> = shapes.iter().map(|s| s.iter().map(|p| f(p[0] + dx * bold, p[1] + dy * bold)).collect()).collect();
            self.fill(&m, c, a, 1.0);
        }
    }
    pub fn bytes(&self) -> Vec<u8> { let mut v = Vec::with_capacity(self.px.len() * 4); for p in &self.px { for c in p { v.push((c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8); } } v }
}

struct Pen { out: Vec<Contour>, cur: Contour, k: f32, x: f32 }
impl Pen { fn at(&self, x: f32, y: f32) -> [f32; 2] { [x * self.k + self.x, y * self.k] } fn end(&mut self) { if self.cur.len() > 2 { self.out.push(std::mem::take(&mut self.cur)); } else { self.cur.clear(); } } }
impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) { self.end(); let p = self.at(x, y); self.cur.push(p); }
    fn line_to(&mut self, x: f32, y: f32) { let p = self.at(x, y); self.cur.push(p); }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let (a, c, b) = (*self.cur.last().unwrap_or(&[0.0; 2]), self.at(cx, cy), self.at(x, y));
        for i in 1..=6 { let t = i as f32 / 6.0; let u = 1.0 - t; self.cur.push([u * u * a[0] + 2.0 * u * t * c[0] + t * t * b[0], u * u * a[1] + 2.0 * u * t * c[1] + t * t * b[1]]); }
    }
    fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) { self.quad_to(ax * 0.75 + bx * 0.25, ay * 0.75 + by * 0.25, (ax + bx) / 2.0, (ay + by) / 2.0); self.quad_to(ax * 0.25 + bx * 0.75, ay * 0.25 + by * 0.75, x, y); }
    fn close(&mut self) { self.end(); }
}

/// the outlines of a word (capital letters are about 1 high) and how wide it is
pub fn outline(s: &str, mono: bool) -> (Vec<Contour>, f32) {
    static FONTS: std::sync::OnceLock<epaint::text::FontDefinitions> = std::sync::OnceLock::new();
    let defs = FONTS.get_or_init(epaint::text::FontDefinitions::default);
    let Some(data) = defs.font_data.get(if mono { "Hack" } else { "Ubuntu-Light" }) else { return (vec![], 0.0) };
    let Ok(font) = skrifa::FontRef::new((*data.font).as_ref()) else { return (vec![], 0.0) };
    let (map, glyphs) = (font.charmap(), font.outline_glyphs());
    let metrics = font.glyph_metrics(Size::new(1000.0), LocationRef::default());
    let k = 1.0 / 700.0; // capitals are about 0.7 em high
    let mut pen = Pen { out: vec![], cur: vec![], k, x: 0.0 };
    for ch in s.chars() {
        let Some(g) = map.map(ch) else { continue };
        if let Some(o) = glyphs.get(g) { let _ = o.draw(DrawSettings::unhinted(Size::new(1000.0), LocationRef::default()), &mut pen); pen.end(); }
        pen.x += metrics.advance_width(g).unwrap_or(500.0) * k;
    }
    (pen.out, pen.x)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fills_shapes_with_soft_edges() {
        let mut c = Canvas::new(20, 20, [0.0; 3], 0.0);
        c.rect(2.5, 3.0, 10.0, 5.0, [1.0; 3], 1.0);
        let at = |x: usize, y: usize| c.px[y * 20 + x][0];
        assert!((at(5, 5) - 1.0).abs() < 1e-3 && at(1, 5) == 0.0 && (at(2, 5) - 0.5).abs() < 0.01 && at(5, 9) == 0.0);
        let sum: f32 = c.px.iter().map(|p| p[0]).sum(); assert!((sum - 50.0).abs() < 0.1, "{sum}");
    }
    #[test]
    fn letters_have_outlines_and_holes() {
        let (o, w) = outline("AB8", false);
        assert!(o.len() >= 3 + 2 + 2 && w > 1.2 && w < 3.5, "{} {w}", o.len());
        let mut c = Canvas::new(60, 60, [0.0; 3], 0.0);
        c.text("0", 0.0, [1.0; 3], 1.0, &|x, y| [10.0 + x * 40.0, 50.0 - y * 40.0]);
        let ink = c.px.iter().filter(|p| p[0] > 0.5).count(); assert!(ink > 60 && ink < 900, "{ink}");
        assert!(c.px[30 * 60 + 25][0] < 0.5, "the middle of the 0 is open");
    }
}
