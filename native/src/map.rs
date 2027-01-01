//! The map: the same satellite photos as the ground, drawn flat, with airports, runways, the route and everybody in the air.
//! A big one to drag and zoom, a small one in the menus, and the round one next to the flight display.
use crate::airports::Airports;
use crate::geo::*;
use crate::terrain::{Key, Terrain, SAT_MAX_Z};
use crate::ui::{self, *};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Painter, Pos2, Rect, Shape, Stroke, TextureHandle, Ui, Vec2};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq)]
pub enum MarkKind { Dot, Ring, Plane(f64), Small(f64), Goal }
#[derive(Clone)]
pub struct Mark { pub lat: f64, pub lon: f64, pub text: String, pub col: Color32, pub kind: MarkKind }
impl Mark { pub fn new(at: (f64, f64), text: impl Into<String>, col: Color32, kind: MarkKind) -> Mark { Mark { lat: at.0, lon: at.1, text: text.into(), col, kind } } }
/// what a map shows on top of the photos
#[derive(Default, Clone)]
pub struct Over { pub marks: Vec<Mark>, pub lines: Vec<(Vec<(f64, f64)>, Color32)> }

/// the middle of a map, its size (0: the whole world in 256 points, +1: twice as large) and how far it is turned (degrees)
#[derive(Clone, Copy, Debug)]
pub struct View { pub lat: f64, pub lon: f64, pub zoom: f64, pub turn: f64 }
impl View {
    /// a view that holds all these places
    pub fn fit(pts: &[(f64, f64)], size: Vec2, most: f64) -> View {
        let lon0 = pts.first().map(|p| p.1).unwrap_or(0.0); let w = |p: &(f64, f64)| (tile_xf(lon0 + wrap180(p.1 - lon0), 0), tile_yf(p.0.clamp(-84.0, 84.0), 0)); let (mut a, mut b) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
        for p in pts { let q = w(p); a = (a.0.min(q.0), a.1.min(q.1)); b = (b.0.max(q.0), b.1.max(q.1)); } if pts.is_empty() { return View { lat: 20.0, lon: 0.0, zoom: 1.0, turn: 0.0 }; }
        let k = ((size.x as f64 * 0.72) / (b.0 - a.0).max(1e-9)).min((size.y as f64 * 0.66) / (b.1 - a.1).max(1e-9)); View { lat: tile_lat((a.1 + b.1) / 2.0, 0), lon: tile_lon((a.0 + b.0) / 2.0, 0), zoom: (k / 256.0).log2().clamp(1.0, most), turn: 0.0 }
    }
    fn px(&self) -> f64 { 256.0 * self.zoom.exp2() }
    fn spin(&self, x: f64, y: f64) -> Vec2 { let (s, c) = (-self.turn * DEG).sin_cos(); vec2((x * c - y * s) as f32, (x * s + y * c) as f32) }
    /// a place on the paper, from the middle
    pub fn at(&self, lat: f64, lon: f64) -> Vec2 { let mut dx = tile_xf(lon, 0) - tile_xf(self.lon, 0); dx -= dx.round(); self.spin(dx * self.px(), (tile_yf(lat.clamp(-85.0, 85.0), 0) - tile_yf(self.lat, 0)) * self.px()) }
    pub fn back(&self, v: Vec2) -> (f64, f64) { let (s, c) = (self.turn * DEG).sin_cos(); let (x, y) = (v.x as f64, v.y as f64); let (x, y) = (x * c - y * s, x * s + y * c); (tile_lat((tile_yf(self.lat, 0) + y / self.px()).clamp(0.02, 0.98), 0), wrap180(tile_lon(tile_xf(self.lon, 0) + x / self.px(), 0))) }
    pub fn metres(&self) -> f64 { 2.0 * std::f64::consts::PI * R_EARTH * (self.lat * DEG).cos() / self.px() }
}

/// keep the part of a polygon that lies inside another (convex, drawn clockwise on the screen)
fn clip(mut v: Vec<Vec2>, by: &[Vec2]) -> Vec<Vec2> {
    for i in 0..by.len() { let (a, b) = (by[i], by[(i + 1) % by.len()]); let n = vec2(a.y - b.y, b.x - a.x); let d = |p: Vec2| (p - a).dot(n); let mut out = vec![]; for j in 0..v.len() { let (p, q) = (v[j], v[(j + 1) % v.len()]); let (dp, dq) = (d(p), d(q)); if dp >= 0.0 { out.push(p); } if (dp > 0.0 && dq < 0.0) || (dp < 0.0 && dq > 0.0) { out.push(p + (q - p) * (dp / (dp - dq))); } } v = out; if v.len() < 3 { return vec![]; } }
    v
}

#[derive(Default)]
pub struct Map { tex: HashMap<Key, (TextureHandle, u64)>, n: u64, pub view: Option<View>, drag: bool }
impl Map {
    /// once a frame: forget photos that were not shown for a while
    pub fn tidy(&mut self) { self.n += 1; if self.tex.len() > 180 { let n = self.n; self.tex.retain(|_, t| n - t.1 < 240); } }
    fn photo(&mut self, p: &Painter, k: Key, t: &mut Terrain) -> Option<(Key, egui::TextureId)> {
        t.request_sat(k); let (kk, s) = t.best_sat(k)?; let n = self.n;
        let e = self.tex.entry(kk).or_insert_with(|| (p.ctx().load_texture(format!("map{kk:?}"), egui::ColorImage::from_rgba_unmultiplied([256, 256], &s.mips[0]), egui::TextureOptions::LINEAR), n)); e.1 = n; Some((kk, e.0.id()))
    }
    /// the photos, cut to the shape `edge` (around `c`)
    pub fn paper(&mut self, p: &Painter, c: Pos2, edge: &[Vec2], v: &View, t: &mut Terrain, light: f32) {
        let z = (v.zoom + 0.35).round().clamp(0.0, SAT_MAX_Z as f64) as u8; let n = 1i64 << z; let reach = edge.iter().map(|e| e.length()).fold(0.0, f32::max) as f64; let size = v.px() / n as f64; let (cx, cy) = (tile_xf(v.lon, z), tile_yf(v.lat, z)); let r = reach / size;
        let g = (light.clamp(0.0, 1.0) * 255.0) as u8; let tint = Color32::from_rgb(g, g, g); p.add(Shape::convex_polygon(edge.iter().map(|e| c + *e).collect(), Color32::from_rgb(10, 24, 42), Stroke::NONE));
        for y in (cy - r).floor() as i64..=(cy + r).floor() as i64 { if y < 0 || y >= n { continue; } for x in (cx - r).floor() as i64..=(cx + r).floor() as i64 {
            let k = Key { z, x: x.rem_euclid(n) as u32, y: y as u32 }; let q = |i: f64, j: f64| v.spin((x as f64 + i - cx) * size, (y as f64 + j - cy) * size); let quad = clip(vec![q(0.0, 0.0), q(1.0, 0.0), q(1.0, 1.0), q(0.0, 1.0)], edge); if quad.is_empty() { continue; }
            let Some((kk, id)) = self.photo(p, k, t) else { continue }; let f = (1u64 << (z - kk.z)) as f64; let (s, co) = (v.turn * DEG).sin_cos(); let mut m = egui::Mesh::with_texture(id);
            for q in &quad { let (a, b) = (q.x as f64, q.y as f64); let (a, b) = (a * co - b * s, a * s + b * co); let (u, w) = ((cx + a / size - x as f64 + k.x as f64) / f - kk.x as f64, (cy + b / size - y as f64 + k.y as f64) / f - kk.y as f64); m.vertices.push(egui::epaint::Vertex { pos: c + *q, uv: pos2(u as f32, w as f32), color: tint }); }
            for i in 1..quad.len() as u32 - 1 { m.add_triangle(0, i, i + 1); } p.add(Shape::mesh(m));
        } }
    }
    fn extras(&self, p: &Painter, c: Pos2, v: &View, ap: &Airports, o: &Over, r: Rect, names: bool) {
        for (l, col) in &o.lines { let pts: Vec<Pos2> = l.iter().map(|q| c + v.at(q.0, q.1)).collect(); for w in pts.windows(2) { if (w[1] - w[0]).length() < 20_000.0 { p.line_segment([w[0], w[1]], Stroke::new(4.0, Color32::from_black_alpha(110))); p.line_segment([w[0], w[1]], Stroke::new(2.4, *col)); } } }
        for a in &ap.list { if !a.large && v.zoom < 7.3 { continue; } let q = c + v.at(a.lat, a.lon); if !r.expand(40.0).contains(q) { continue; }
            if v.zoom > 9.6 { for w in &a.runways { let (e, f) = (c + v.at(w.lat1, w.lon1), c + v.at(w.lat2, w.lon2)); p.line_segment([e, f], Stroke::new(((w.width / v.metres()) as f32).max(3.6) + 1.6, Color32::from_black_alpha(150))); p.line_segment([e, f], Stroke::new(((w.width / v.metres()) as f32).max(3.0), TEXT)); } } else { p.circle(q, if a.large { 3.6 } else { 2.6 }, if a.large { AMBER } else { BLUE }, Stroke::new(1.0, Color32::from_black_alpha(170))); }
            if names && (v.zoom > if a.large { 4.8 } else { 8.3 }) { hud(p, q + vec2(0.0, if v.zoom > 9.6 { 14.0 } else { 9.0 }), Align2::CENTER_CENTER, if v.zoom > 7.5 && a.large { format!("{}  {}", a.ident, a.city) } else { a.ident.clone() }, bold(11.0), TEXT); } }
        for m in &o.marks { let q = c + v.at(m.lat, m.lon); if !r.expand(60.0).contains(q) { continue; } match m.kind { MarkKind::Dot => { p.circle(q, 6.0, m.col, Stroke::new(2.0, INK)); } MarkKind::Ring => { p.circle_stroke(q, 5.0, Stroke::new(2.0, m.col)); } MarkKind::Goal => { p.circle_filled(q, 9.0, fade(m.col, 0.35)); p.circle(q, 5.0, m.col, Stroke::new(1.5, INK)); } MarkKind::Plane(h) => plane(p, q, 15.0, h - v.turn, m.col), MarkKind::Small(h) => plane(p, q, 9.0, h - v.turn, m.col) } if !m.text.is_empty() { hud(p, q - vec2(0.0, 15.0), Align2::CENTER_CENTER, &m.text, bold(12.0), m.col); } }
    }
    fn words(p: &Painter, r: Rect, v: &View) { // a scale and the thanks
        let mut l = 1.0; for k in [1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0] { if k * 1000.0 / v.metres() < 130.0 { l = k; } } let w = (l * 1000.0 / v.metres()) as f32; if w < 200.0 { let a = pos2(r.right() - 14.0 - w, r.bottom() - 12.0); p.line_segment([a, a + vec2(w, 0.0)], Stroke::new(3.0, TEXT)); hud(p, a + vec2(w / 2.0, -9.0), Align2::CENTER_CENTER, format!("{l:.0} km"), bold(10.5), TEXT); }
        hud(p, r.left_bottom() + vec2(10.0, -8.0), Align2::LEFT_BOTTOM, "Sentinel-2 cloudless by EOX", reg(9.5), fade(TEXT, 0.75));
    }
    /// a still map for the menus
    pub fn still(&mut self, ui: &Ui, r: Rect, v: View, t: &mut Terrain, ap: &Airports, o: &Over) { let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect())); self.paper(&p, r.center(), &corners(r), &v, t, 0.92); self.extras(&p, r.center(), &v, ap, o, r, true); Self::words(&p, r, &v); ui.painter().rect_stroke(r, 10.0, Stroke::new(1.0, LINE), egui::StrokeKind::Inside); }
    /// the big one: drag to move, wheel to zoom (or the arrow keys and + -). Gives the airport that was clicked.
    pub fn big(&mut self, ui: &mut Ui, r: Rect, start: View, t: &mut Terrain, ap: &Airports, o: &Over, push: (Vec2, f32, bool)) -> Option<usize> {
        let mut v = *self.view.get_or_insert(start); let re = ui.interact(r, ui.id().with("bigmap"), egui::Sense::click_and_drag()); let c = r.center();
        let (scroll, hover, keys, zoom) = ui.input(|i| { let k = |k: egui::Key| i.key_down(k) as i32 as f32; (i.smooth_scroll_delta().y, i.pointer.hover_pos(), vec2(k(egui::Key::ArrowRight) - k(egui::Key::ArrowLeft), k(egui::Key::ArrowDown) - k(egui::Key::ArrowUp)), k(egui::Key::Plus) + k(egui::Key::Equals) - k(egui::Key::Minus) + (i.zoom_delta() - 1.0) * 20.0) });
        let dt = ui.input(|i| i.stable_dt).min(0.05); let mv = (keys + push.0) * 620.0 * dt; if re.dragged() || mv != Vec2::ZERO { let g = v.back(mv - re.drag_delta()); v.lat = g.0.clamp(-83.0, 83.0); v.lon = g.1; }
        let dz = scroll as f64 * 0.006 + ((zoom + push.1) * 2.2 * dt) as f64; if dz != 0.0 { let q = hover.filter(|q| r.contains(*q) && scroll != 0.0).map(|q| q - c).unwrap_or(Vec2::ZERO); let g = v.back(q); v.zoom = (v.zoom + dz).clamp(2.0, 15.5); let e = v.at(g.0, g.1) - q; let n = v.back(e); v.lat = n.0.clamp(-83.0, 83.0); v.lon = n.1; }
        self.view = Some(v); let p = ui.painter().with_clip_rect(r); self.paper(&p, c, &corners(r), &v, t, 1.0); self.extras(&p, c, &v, ap, o, r, true); Self::words(&p, r, &v); if push.2 { for d in [vec2(1.0, 0.0), vec2(0.0, 1.0)] { for k in [-1.0, 1.0] { p.line_segment([c + d * 6.0 * k, c + d * 18.0 * k], Stroke::new(2.0, AMBER)); } } }
        let near = |q: Pos2| ap.list.iter().enumerate().filter(|(_, a)| a.large || v.zoom >= 7.3).map(|(i, a)| ((c + v.at(a.lat, a.lon) - q).length(), i)).filter(|x| x.0 < 26.0).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1);
        if let Some(q) = hover.filter(|q| re.hovered() && r.contains(*q)) && let Some(i) = near(q) { let a = &ap.list[i]; let s = c + v.at(a.lat, a.lon); p.circle_stroke(s, 11.0, Stroke::new(2.0, AMBER)); let g = p.layout_no_wrap(format!("{}  {}, {}", a.ident, a.name, a.city), bold(13.0), TEXT); let b = Rect::from_center_size(s - vec2(0.0, 30.0), g.size() + vec2(20.0, 12.0)); ui::panel(&p, b, 8.0, 1.0); p.galley(b.min + vec2(10.0, 6.0), g, TEXT); ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
        if re.clicked() { re.interact_pointer_pos().and_then(near) } else if push.2 && ui.input(|i| i.key_pressed(egui::Key::Enter)) { near(c) } else { None }
    }
    /// the round map, turned so that the plane flies up
    pub fn round(&mut self, p: &Painter, c: Pos2, r: f32, v: View, t: &mut Terrain, ap: &Airports, o: &Over, k: f32) {
        let edge: Vec<Vec2> = (0..44).map(|i| { let a = i as f32 / 44.0 * std::f32::consts::TAU; vec2(a.cos(), a.sin()) * r }).collect(); self.paper(p, c, &edge, &v, t, 0.85); let s = r / 80.0;
        for a in ap.near(v.lat, v.lon, r as f64 * v.metres() + 3000.0) { for w in &ap.list[a].runways { seg(p, c, r, v.at(w.lat1, w.lon1), v.at(w.lat2, w.lon2), Stroke::new(3.0 * s, TEXT)); } }
        for (l, col) in &o.lines { for w in l.windows(2) { seg(p, c, r, v.at(w[0].0, w[0].1), v.at(w[1].0, w[1].1), Stroke::new(2.0 * s, *col)); } }
        for m in &o.marks { let mut q = v.at(m.lat, m.lon); let out = q.length() > r - 7.0 * s; if out { if m.kind == MarkKind::Goal || m.kind == MarkKind::Dot { q = q.normalized() * (r - 7.0 * s); } else { continue; } } match m.kind { MarkKind::Small(h) => plane(p, c + q, 7.0 * s, h - v.turn, m.col), MarkKind::Ring => { p.circle_stroke(c + q, 3.5 * s, Stroke::new(1.6 * s, m.col)); } MarkKind::Plane(_) => {} _ => { p.circle(c + q, 4.2 * s, m.col, Stroke::new(1.2, INK)); } } }
        p.circle_stroke(c, r, Stroke::new(2.5 * s, fade(Color32::from_rgb(14, 26, 42), k))); p.circle_stroke(c, r + 1.5 * s, Stroke::new(1.0, LINE)); for (n, d) in [("N", 0.0), ("E", 90.0), ("S", 180.0), ("W", 270.0)] { let a = ((d - v.turn) * DEG) as f32; hud(p, c + vec2(a.sin(), -a.cos()) * (r - 9.0 * s), Align2::CENTER_CENTER, n, bold(if n == "N" { 11.5 } else { 9.0 } * s), if n == "N" { AMBER } else { TEXT }); } plane(p, c, 10.0 * s, 0.0, TEXT);
    }
}
fn corners(r: Rect) -> [Vec2; 4] { let h = r.size() / 2.0; [vec2(-h.x, -h.y), vec2(h.x, -h.y), h, vec2(-h.x, h.y)] }
/// a line cut off at the edge of a circle
fn seg(p: &Painter, c: Pos2, r: f32, a: Vec2, b: Vec2, s: Stroke) { let d = b - a; let (qa, qb, qc) = (d.dot(d), 2.0 * a.dot(d), a.dot(a) - r * r); if qa < 1e-6 { return; } let k = qb * qb - 4.0 * qa * qc; if k <= 0.0 { return; } let k = k.sqrt(); let (t0, t1) = (((-qb - k) / (2.0 * qa)).max(0.0), ((-qb + k) / (2.0 * qa)).min(1.0)); if t1 > t0 { p.line_segment([c + a + d * t0, c + a + d * t1], s); } }
/// a small plane pointing along `deg`
pub fn plane(p: &Painter, c: Pos2, s: f32, deg: f64, col: Color32) { let (sn, cs) = ((deg * DEG) as f32).sin_cos(); let q = |x: f32, y: f32| c + vec2(x * cs - y * sn, x * sn + y * cs) * s; for (k, cc) in [(1.28, Color32::from_black_alpha(170)), (1.0, col)] { for v in [vec![q(0.0, -1.0 * k), q(0.14 * k, -0.6), q(0.14 * k, 0.8 * k), q(-0.14 * k, 0.8 * k), q(-0.14 * k, -0.6)], vec![q(0.0, -0.3 * k), q(0.95 * k, 0.22), q(0.95 * k, 0.4 * k), q(-0.95 * k, 0.4 * k), q(-0.95 * k, 0.22)], vec![q(0.0, 0.5), q(0.4 * k, 0.82 * k), q(0.4 * k, 0.95 * k), q(-0.4 * k, 0.95 * k), q(-0.4 * k, 0.82 * k)]] { p.add(Shape::convex_polygon(v, cc, Stroke::NONE)); } } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn places_go_to_the_paper_and_back() { let v = View { lat: 47.4, lon: 179.9, zoom: 11.0, turn: 70.0 }; for (la, lo) in [(47.5, 179.8), (47.3, -179.9), (47.4, 179.9)] { let q = v.back(v.at(la, lo)); assert!((q.0 - la).abs() < 1e-3 && wrap180(q.1 - lo).abs() < 1e-3, "{q:?}"); } let n = View { turn: 90.0, ..v }.at(47.5, 179.9); assert!(n.x < -50.0 && n.y.abs() < 1.0, "heading east, north is on the left: {n:?}"); }
    #[test]
    fn a_route_fits_the_window() { let s = vec2(400.0, 300.0); let v = View::fit(&[(47.46, 8.55), (46.24, 6.11)], s, 13.0); for p in [(47.46, 8.55), (46.24, 6.11)] { let q = v.at(p.0, p.1); assert!(q.x.abs() < 200.0 && q.y.abs() < 150.0 && q.length() > 50.0); } }
    #[test]
    fn tiles_are_cut_to_the_circle() { let e: Vec<Vec2> = (0..44).map(|i| { let a = i as f32 / 44.0 * std::f32::consts::TAU; vec2(a.cos(), a.sin()) * 50.0 }).collect(); let q = clip(vec![vec2(0.0, 0.0), vec2(100.0, 0.0), vec2(100.0, 100.0), vec2(0.0, 100.0)], &e); assert!(q.len() > 8 && q.iter().all(|p| p.length() < 50.1)); assert!(clip(vec![vec2(80.0, 80.0), vec2(90.0, 80.0), vec2(90.0, 90.0)], &e).is_empty()); }
}
