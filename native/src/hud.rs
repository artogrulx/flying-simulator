//! Flight display drawn with egui on top of the 3D view.
use crate::geo::*;
use crate::physics::Aircraft;
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Pos2, Rect, Shape, Stroke};

const GREEN: Color32 = Color32::from_rgb(120, 255, 150);
const AMBER: Color32 = Color32::from_rgb(255, 190, 60);
const RED: Color32 = Color32::from_rgb(255, 80, 70);
const WHITE: Color32 = Color32::from_rgb(235, 240, 245);

pub struct HudInfo<'a> {
    pub p: &'a Aircraft, pub ap_on: bool, pub ap_hdg: f64, pub ap_alt: f64, pub ap_spd: f64, pub cockpit: bool,
    pub cam: (glam::DVec3, glam::DVec3, f64), pub time: f64, pub nearest: Option<(String, f64, f64)>, pub rwy: Option<(String, f64, f64)>, // name, distance m, bearing
}

fn text(p: &egui::Painter, pos: Pos2, a: Align2, s: impl ToString, size: f32, c: Color32) {
    p.text(pos + vec2(1.0, 1.0), a, s.to_string(), FontId::monospace(size), Color32::from_black_alpha(160));
    p.text(pos, a, s.to_string(), FontId::monospace(size), c);
}

pub fn draw(ui: &egui::Ui, r: Rect, h: &HudInfo) {
    let p = ui.painter_at(r);
    let a = h.p;
    let d = &a.d;
    let c = r.center();
    let s = (r.height() / 720.0).clamp(0.7, 2.0);
    // --- pitch ladder and horizon, drawn the way the camera really sees them (works in every view)
    let (cf, cu, fov) = h.cam;
    let cr = cf.cross(cu).normalize();
    let cam_pitch = cf.y.clamp(-1.0, 1.0).asin() * RAD;
    let cam_bank = (-cr.y).atan2(cu.y);
    let focal = (r.height() as f64 / 2.0) / (fov / 2.0).tan();
    let deg_px = (focal * DEG) as f32;
    let bank = cam_bank;
    let rot = |v: egui::Vec2| -> egui::Vec2 { let (sn, cs) = (bank.sin() as f32, bank.cos() as f32); vec2(v.x * cs + v.y * sn, -v.x * sn + v.y * cs) };
    let horizon = c + rot(vec2(0.0, (cam_pitch as f32) * deg_px));
    let project = |dir: glam::DVec3| -> Option<Pos2> {
        let z = dir.dot(cf);
        if z < 0.05 { return None; }
        Some(c + vec2((dir.dot(cr) / z * focal) as f32, (-dir.dot(cu) / z * focal) as f32))
    };
    let line = |off: f32, half: f32, col: Color32, w: f32| {
        let m = horizon + rot(vec2(0.0, -off * deg_px));
        p.line_segment([m + rot(vec2(-half, 0.0)), m + rot(vec2(half, 0.0))], Stroke::new(w, col));
    };
    line(0.0, r.width() * 0.3, Color32::from_rgba_unmultiplied(235, 240, 245, 150), 1.5 * s);
    for k in (-6..=6).filter(|k| *k != 0) {
        let deg = k as f32 * 5.0;
        let half = if k % 2 == 0 { 60.0 * s } else { 32.0 * s };
        let m = horizon + rot(vec2(0.0, -deg * deg_px));
        if (m - c).length() > r.height() * 0.42 { continue; }
        let col = if deg > 0.0 { Color32::from_rgba_unmultiplied(120, 255, 150, 170) } else { Color32::from_rgba_unmultiplied(255, 200, 120, 170) };
        line(deg, half, col, 1.2 * s);
        if k % 2 == 0 { text(&p, m + rot(vec2(half + 14.0 * s, 0.0)), Align2::CENTER_CENTER, format!("{}", deg.abs() as i32), 11.0 * s, col); }
    }
    // where the nose points
    let w = 22.0 * s;
    let q = a.quat;
    let nose = project(q * glam::DVec3::new(0.0, 0.0, -1.0)).unwrap_or(c);
    let wing = (q * glam::DVec3::X).y as f32; // keeps the wings level with the plane's own bank
    let _ = wing;
    let pb = d.bank * DEG - cam_bank;
    let prot = |v: egui::Vec2| -> egui::Vec2 { let (sn, cs) = (pb.sin() as f32, pb.cos() as f32); vec2(v.x * cs + v.y * sn, -v.x * sn + v.y * cs) };
    let nm = |x: f32, y: f32| nose + prot(vec2(x, y));
    p.add(Shape::line(vec![nm(-w * 1.8, 0.0), nm(-w * 0.7, 0.0), nm(-w * 0.35, w * 0.35), nm(0.0, 0.0), nm(w * 0.35, w * 0.35), nm(w * 0.7, 0.0), nm(w * 1.8, 0.0)], Stroke::new(2.0 * s, GREEN)));
    // where the plane is really going
    if d.tas > 15.0 {
        let vel = a.vel.normalize_or_zero();
        if let Some(fp) = project(vel) {
            p.circle_stroke(fp, 7.0 * s, Stroke::new(2.0 * s, WHITE));
            p.line_segment([fp + vec2(-16.0 * s, 0.0), fp + vec2(-7.0 * s, 0.0)], Stroke::new(2.0 * s, WHITE));
            p.line_segment([fp + vec2(7.0 * s, 0.0), fp + vec2(16.0 * s, 0.0)], Stroke::new(2.0 * s, WHITE));
            p.line_segment([fp + vec2(0.0, -7.0 * s), fp + vec2(0.0, -14.0 * s)], Stroke::new(2.0 * s, WHITE));
        }
    }
    // --- speed (left) and altitude (right)
    let ias = d.ias * KT;
    let box_w = 92.0 * s;
    let sx = r.left() + r.width() * 0.2;
    let ay = c.y;
    let warn = a.stall_warn;
    p.rect_filled(Rect::from_center_size(pos2(sx, ay), vec2(box_w, 36.0 * s)), 6.0, Color32::from_black_alpha(130));
    text(&p, pos2(sx, ay), Align2::CENTER_CENTER, format!("{:.0}", ias), 26.0 * s, if warn { RED } else { GREEN });
    text(&p, pos2(sx, ay - 30.0 * s), Align2::CENTER_CENTER, "IAS kt", 11.0 * s, WHITE);
    text(&p, pos2(sx, ay + 34.0 * s), Align2::CENTER_CENTER, format!("GS {:.0}   M {:.2}", d.gs * KT, d.mach), 12.0 * s, WHITE);
    if h.ap_on { text(&p, pos2(sx, ay + 50.0 * s), Align2::CENTER_CENTER, format!("SEL {:.0}", h.ap_spd * KT), 12.0 * s, Color32::from_rgb(255, 120, 255)); }
    // speed marks
    let df = &a.def;
    for (v, name, col) in [(df.vs0, "Vs0", AMBER), (df.vfe, "Vfe", AMBER), (df.vne, "Vne", RED)] {
        let dy = ((ias - v) as f32 * 2.0 * s).clamp(-130.0 * s, 130.0 * s);
        if dy.abs() < 128.0 * s { p.line_segment([pos2(sx + box_w / 2.0, ay + dy), pos2(sx + box_w / 2.0 + 12.0 * s, ay + dy)], Stroke::new(2.0, col)); text(&p, pos2(sx + box_w / 2.0 + 16.0 * s, ay + dy), Align2::LEFT_CENTER, name, 10.0 * s, col); }
    }
    let ax = r.right() - r.width() * 0.2;
    let alt_ft = d.alt * FT;
    p.rect_filled(Rect::from_center_size(pos2(ax, ay), vec2(box_w + 10.0 * s, 36.0 * s)), 6.0, Color32::from_black_alpha(130));
    text(&p, pos2(ax, ay), Align2::CENTER_CENTER, format!("{:.0}", alt_ft), 26.0 * s, GREEN);
    text(&p, pos2(ax, ay - 30.0 * s), Align2::CENTER_CENTER, "ALT ft", 11.0 * s, WHITE);
    let vs = d.vs * FPM;
    text(&p, pos2(ax, ay + 34.0 * s), Align2::CENTER_CENTER, format!("VS {:+.0} fpm", vs), 13.0 * s, if vs < -1500.0 && d.agl < 300.0 { RED } else { WHITE });
    if d.agl < 800.0 { text(&p, pos2(ax, ay + 52.0 * s), Align2::CENTER_CENTER, format!("AGL {:.0} ft", d.agl * FT), 13.0 * s, AMBER); }
    if h.ap_on { text(&p, pos2(ax, ay + 68.0 * s), Align2::CENTER_CENTER, format!("SEL {:.0}", h.ap_alt * FT), 12.0 * s, Color32::from_rgb(255, 120, 255)); }
    // --- heading
    let hx = c.x;
    let hy = r.top() + 38.0 * s;
    p.rect_filled(Rect::from_center_size(pos2(hx, hy), vec2(300.0 * s, 28.0 * s)), 6.0, Color32::from_black_alpha(120));
    for k in -6..=6 {
        let base = (d.hdg / 5.0).round() * 5.0 + k as f64 * 5.0;
        let off = ((base - d.hdg) * 5.0 * s as f64) as f32;
        if off.abs() > 145.0 * s { continue; }
        let hh = wrap360(base);
        let big = (hh % 10.0).abs() < 0.1;
        p.line_segment([pos2(hx + off, hy + 14.0 * s), pos2(hx + off, hy + (if big { 6.0 } else { 9.0 }) * s)], Stroke::new(1.0, WHITE));
        if (hh % 30.0).abs() < 0.1 { let lab = match hh as i32 { 0 => "N".to_string(), 90 => "E".to_string(), 180 => "S".to_string(), 270 => "W".to_string(), v => format!("{}", v / 10) }; text(&p, pos2(hx + off, hy - 4.0 * s), Align2::CENTER_CENTER, lab, 12.0 * s, WHITE); }
    }
    p.add(Shape::convex_polygon(vec![pos2(hx, hy + 15.0 * s), pos2(hx - 5.0 * s, hy + 23.0 * s), pos2(hx + 5.0 * s, hy + 23.0 * s)], GREEN, Stroke::NONE));
    text(&p, pos2(hx, hy + 38.0 * s), Align2::CENTER_CENTER, format!("{:03.0}°", d.hdg), 16.0 * s, GREEN);
    if h.ap_on {
        let off = (wrap180(h.ap_hdg - d.hdg) as f32 * 5.0 * s).clamp(-145.0 * s, 145.0 * s);
        p.add(Shape::convex_polygon(vec![pos2(hx + off, hy + 14.0 * s), pos2(hx + off - 5.0 * s, hy + 4.0 * s), pos2(hx + off + 5.0 * s, hy + 4.0 * s)], Color32::from_rgb(255, 120, 255), Stroke::NONE));
    }
    // --- bottom row: engine, flaps, gear and so on
    let by = r.bottom() - 46.0 * s;
    let thr = a.thr;
    let bw = 160.0 * s;
    let bx = r.left() + 26.0 * s;
    p.rect_filled(Rect::from_min_size(pos2(bx, by), vec2(bw, 12.0 * s)), 4.0, Color32::from_black_alpha(130));
    p.rect_filled(Rect::from_min_size(pos2(bx, by), vec2(bw * thr as f32, 12.0 * s)), 4.0, if thr > 0.95 { AMBER } else { GREEN });
    text(&p, pos2(bx, by - 8.0 * s), Align2::LEFT_BOTTOM, format!("THR {:.0}%", thr * 100.0), 12.0 * s, WHITE);
    let rpm = if a.def.engine == crate::planes::Engine::Prop { format!("RPM {:.0}", a.rpm) } else { format!("N1 {:.0}%", a.n1) };
    text(&p, pos2(bx + bw + 14.0 * s, by + 6.0 * s), Align2::LEFT_CENTER, rpm, 12.0 * s, WHITE);
    let mut st = vec![format!("FLAPS {}", a.def.flap_names[a.flap_idx])];
    if a.def.gear_retract { st.push(if a.gear > 0.98 { "GEAR DOWN".into() } else if a.gear < 0.02 { "GEAR UP".into() } else { "GEAR…".into() }); }
    if a.spoiler > 0.05 { st.push("SPOILERS".into()); }
    if a.park { st.push("PARK BRAKE".into()); } else if a.brake > 0.1 { st.push("BRAKES".into()); }
    if a.reverse { st.push("REVERSE".into()); }
    text(&p, pos2(bx, by + 24.0 * s), Align2::LEFT_CENTER, st.join("  ·  "), 13.0 * s, WHITE);
    text(&p, pos2(r.right() - 26.0 * s, by + 6.0 * s), Align2::RIGHT_CENTER, format!("G {:.1}   AOA {}   TRIM {:+.2}", d.g, if a.on_ground { "–".to_string() } else { format!("{:.0}°", d.aoa) }, a.trim), 13.0 * s, WHITE);
    if h.ap_on { text(&p, pos2(r.right() - 26.0 * s, by + 24.0 * s), Align2::RIGHT_CENTER, "AUTOPILOT   (A/D heading · W/S altitude · +/- speed · Z off)", 12.0 * s, Color32::from_rgb(255, 120, 255)); }
    // --- nearest runway
    if let Some((n, dist, brg)) = &h.rwy {
        text(&p, pos2(r.left() + 26.0 * s, r.top() + 26.0 * s), Align2::LEFT_CENTER, format!("{}   {:.1} km   brg {:03.0}°", n, dist / 1000.0, brg), 13.0 * s, WHITE);
    } else if let Some((n, dist, brg)) = &h.nearest {
        text(&p, pos2(r.left() + 26.0 * s, r.top() + 26.0 * s), Align2::LEFT_CENTER, format!("{}   {:.0} km   brg {:03.0}°", n, dist / 1000.0, brg), 13.0 * s, WHITE);
    }
    // --- warnings
    let flash = (h.time * 5.0).sin() > 0.0;
    let mut y = c.y - r.height() * 0.30;
    let mut warn_line = |t: &str, col: Color32, blink: bool| { if !blink || flash { text(&p, pos2(c.x, y), Align2::CENTER_CENTER, t, 30.0 * s, col); } y += 34.0 * s; };
    if a.stall_warn { warn_line("STALL", RED, true); }
    if d.agl < 150.0 && d.vs < -3.0 && !a.on_ground && d.agl > 6.0 && (d.agl / -d.vs) < 6.0 { warn_line("PULL UP", RED, true); }
    if a.def.gear_retract && a.gear < 0.9 && d.agl < 250.0 && ias < a.def.vfe && !a.on_ground && d.vs < 0.0 && a.thr < 0.5 { warn_line("GEAR", AMBER, true); }
    if ias > a.def.vne * 0.98 { warn_line("OVERSPEED", RED, true); }
    if a.def.has_spoilers && !a.engine_on { warn_line("ENGINE OUT", AMBER, false); }
}
