//! The look of the menus and the flight display: colours, letters, icons, cards, buttons and rows. Everything can be
//! reached with the arrow keys or a controller, and shows clearly when it is chosen.
use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, FontFamily, FontId, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2};

pub const TEXT: Color32 = Color32::from_rgb(232, 241, 255);
pub const DIM: Color32 = Color32::from_rgb(159, 179, 204);
pub const FAINT: Color32 = Color32::from_rgb(104, 124, 150);
pub const AMBER: Color32 = Color32::from_rgb(255, 184, 77);
pub const GREEN: Color32 = Color32::from_rgb(77, 255, 136);
pub const BLUE: Color32 = Color32::from_rgb(89, 184, 255);
pub const RED: Color32 = Color32::from_rgb(255, 93, 93);
pub const PINK: Color32 = Color32::from_rgb(255, 120, 255);
pub const INK: Color32 = Color32::from_rgb(26, 18, 4);
pub const GLASS: Color32 = Color32::from_rgba_premultiplied(9, 18, 30, 226);
pub const CARD: Color32 = Color32::from_rgb(19, 34, 54);
pub const CARD_UP: Color32 = Color32::from_rgb(28, 48, 74);
pub const CARD_ON: Color32 = Color32::from_rgb(44, 62, 88);
pub const LINE: Color32 = Color32::from_rgb(44, 64, 90);

pub fn semi() -> FontFamily { FontFamily::Name("semi".into()) }
pub fn black() -> FontFamily { FontFamily::Name("black".into()) }
pub fn reg(s: f32) -> FontId { FontId::proportional(s) }
pub fn bold(s: f32) -> FontId { FontId::new(s, semi()) }
pub fn heavy(s: f32) -> FontId { FontId::new(s, black()) }

pub fn setup(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    for (n, b) in [("inter", &include_bytes!("../assets/fonts/Inter-Regular.otf")[..]), ("inter-semi", &include_bytes!("../assets/fonts/Inter-SemiBold.otf")[..]), ("inter-black", &include_bytes!("../assets/fonts/Inter-ExtraBold.otf")[..])] { f.font_data.insert(n.into(), std::sync::Arc::new(egui::FontData::from_static(b))); }
    let old = f.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    for (fam, n) in [(FontFamily::Proportional, "inter"), (semi(), "inter-semi"), (black(), "inter-black")] { let mut l = vec![n.to_string()]; l.extend(old.clone()); f.families.insert(fam, l); }
    ctx.set_fonts(f);
    let mut v = egui::Visuals::dark(); let r: CornerRadius = 8.0.into();
    v.window_corner_radius = 14.0.into(); v.window_fill = GLASS; v.window_stroke = Stroke::new(1.0, LINE); v.panel_fill = Color32::TRANSPARENT; v.extreme_bg_color = Color32::from_rgb(7, 14, 24); v.override_text_color = Some(TEXT);
    v.selection.bg_fill = Color32::from_rgb(70, 108, 160); v.selection.stroke = Stroke::new(1.5, AMBER);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] { w.corner_radius = r; }
    v.widgets.inactive.bg_fill = CARD_UP; v.widgets.inactive.weak_bg_fill = CARD; v.widgets.hovered.bg_fill = CARD_ON; v.widgets.hovered.weak_bg_fill = CARD_UP; v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    ctx.set_visuals(v);
    let mut st = (*ctx.global_style()).clone(); st.spacing.item_spacing = vec2(8.0, 8.0); st.spacing.button_padding = vec2(12.0, 6.0); st.spacing.scroll = egui::style::ScrollStyle::solid(); st.spacing.scroll.bar_width = 8.0;
    st.text_styles.insert(egui::TextStyle::Body, reg(14.0)); st.text_styles.insert(egui::TextStyle::Button, bold(14.0)); st.text_styles.insert(egui::TextStyle::Small, reg(11.5)); st.text_styles.insert(egui::TextStyle::Heading, heavy(22.0));
    ctx.set_global_style(st);
}

// ---- painting
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 { let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t.clamp(0.0, 1.0)) as u8; Color32::from_rgba_premultiplied(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()), f(a.a(), b.a())) }
pub fn fade(c: Color32, k: f32) -> Color32 { c.gamma_multiply(k.clamp(0.0, 1.0)) }
/// letters with a soft shadow, readable over any scenery
pub fn hud(p: &Painter, at: Pos2, a: Align2, s: impl ToString, f: FontId, c: Color32) -> Rect { let s = s.to_string(); let k = c.a() as f32 / 255.0; for o in [vec2(1.0, 1.0), vec2(0.0, 1.5)] { p.text(at + o, a, &s, f.clone(), Color32::from_black_alpha((120.0 * k) as u8)); } p.text(at, a, s, f, c) }
pub fn panel(p: &Painter, r: Rect, round: f32, k: f32) { p.rect(r, round, fade(GLASS, k), Stroke::new(1.0, fade(LINE, k)), StrokeKind::Inside); }
/// a rectangle that goes from one colour to another, left to right
pub fn blend(p: &Painter, r: Rect, a: Color32, b: Color32) { let mut m = egui::Mesh::default(); for (q, c) in [(r.left_top(), a), (r.right_top(), b), (r.right_bottom(), b), (r.left_bottom(), a)] { m.colored_vertex(q, c); } m.add_triangle(0, 1, 2); m.add_triangle(0, 2, 3); p.add(Shape::mesh(m)); }
pub fn star(p: &Painter, c: Pos2, r: f32, col: Color32) { let pt = |i: i32, k: f32| { let a = (i as f32 * 36.0 - 90.0).to_radians(); c + vec2(a.cos(), a.sin()) * r * k }; for i in 0..5 { p.add(Shape::convex_polygon(vec![c, pt(i * 2 - 1, 0.42), pt(i * 2, 1.0), pt(i * 2 + 1, 0.42)], col, Stroke::NONE)); } }
pub fn stars(p: &Painter, left: Pos2, n: u8, of: u8, r: f32) { for i in 0..of { star(p, left + vec2(r + i as f32 * r * 2.35, 0.0), r, if i < n { AMBER } else { Color32::from_rgb(52, 68, 92) }); } }
pub fn bar(p: &Painter, r: Rect, f: f32, c: Color32) { let k = r.height() / 2.0; p.rect_filled(r, k, Color32::from_rgb(6, 12, 22)); if f > 0.0 { p.rect_filled(Rect::from_min_size(r.min, vec2((r.width() * f.min(1.0)).max(r.height()), r.height())), k, c); } }
/// text that may take several lines; gives its size
pub fn para(p: &Painter, at: Pos2, s: &str, f: FontId, c: Color32, w: f32) -> Vec2 { let g = p.layout(s.to_string(), f, c, w); let z = g.size(); p.galley(at, g, c); z }
/// one line, cut with … when it is too long
pub fn short(p: &Painter, at: Pos2, a: Align2, s: &str, f: FontId, c: Color32, w: f32) -> Rect { let mut j = egui::text::LayoutJob::simple_singleline(s.to_string(), f, c); j.wrap = egui::text::TextWrapping::truncate_at_width(w.max(10.0)); let g = p.layout_job(j); let r = a.anchor_size(at, g.size()); p.galley(r.min, g, c); r }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Icon { Compass, Rings, Runway, Flag, Book, Medal, Gear, Pad, Plane, Map, Calendar, Chart, Star }
pub fn icon(p: &Painter, r: Rect, i: Icon, c: Color32) {
    let s = r.width().min(r.height()); let o = r.center(); let st = Stroke::new((s * 0.085).max(1.4), c); let q = |x: f32, y: f32| o + vec2(x, y) * s; let l = |a: Pos2, b: Pos2| { p.line_segment([a, b], st); }; let fill = |v: Vec<Pos2>| { p.add(Shape::convex_polygon(v, c, Stroke::NONE)); };
    match i {
        Icon::Compass => { p.circle_stroke(o, s * 0.44, st); p.add(Shape::closed_line(vec![q(0.2, -0.2), q(0.07, 0.07), q(-0.2, 0.2), q(-0.07, -0.07)], Stroke::new(st.width * 0.8, c))); }
        Icon::Rings => { for (x, k) in [(0.0, 0.15f32), (0.0, 0.07)] { p.add(Shape::closed_line((0..28).map(|i| { let a = i as f32 / 28.0 * std::f32::consts::TAU; q(x + a.cos() * k, a.sin() * if k > 0.1 { 0.44 } else { 0.28 }) }).collect(), Stroke::new(st.width * 0.9, c))); } l(q(-0.5, 0.0), q(-0.28, 0.0)); l(q(0.28, 0.0), q(0.5, 0.0)); }
        Icon::Runway => { p.add(Shape::closed_line(vec![q(-0.16, -0.42), q(0.16, -0.42), q(0.4, 0.42), q(-0.4, 0.42)], st)); for y in [-0.27, -0.02, 0.23] { l(q(0.0, y), q(0.0, y + 0.1)); } }
        Icon::Flag => { l(q(-0.34, -0.44), q(-0.34, 0.46)); p.add(Shape::line(vec![q(-0.34, -0.38), q(0.38, -0.38), q(0.2, -0.14), q(0.38, 0.1), q(-0.34, 0.1)], st)); }
        Icon::Book => { p.rect_stroke(Rect::from_center_size(o, vec2(s * 0.68, s * 0.84)), s * 0.07, st, StrokeKind::Middle); l(q(-0.16, -0.42), q(-0.16, 0.42)); l(q(0.0, -0.18), q(0.2, -0.18)); l(q(0.0, 0.0), q(0.2, 0.0)); }
        Icon::Medal => { l(q(-0.24, -0.46), q(-0.05, -0.08)); l(q(0.24, -0.46), q(0.05, -0.08)); p.circle_stroke(q(0.0, 0.16), s * 0.26, st); star(p, q(0.0, 0.16), s * 0.13, c); }
        Icon::Gear => { p.circle_stroke(o, s * 0.28, st); p.circle_filled(o, s * 0.09, c); for k in 0..8 { let a = k as f32 * std::f32::consts::FRAC_PI_4; let d = vec2(a.cos(), a.sin()); p.line_segment([o + d * s * 0.3, o + d * s * 0.46], Stroke::new(st.width * 1.5, c)); } }
        Icon::Pad => { p.rect_stroke(Rect::from_center_size(o, vec2(s * 0.94, s * 0.56)), s * 0.24, st, StrokeKind::Middle); l(q(-0.32, 0.0), q(-0.12, 0.0)); l(q(-0.22, -0.1), q(-0.22, 0.1)); p.circle_filled(q(0.16, 0.07), s * 0.055, c); p.circle_filled(q(0.3, -0.07), s * 0.055, c); }
        Icon::Plane => { fill(vec![q(-0.055, -0.36), q(0.0, -0.5), q(0.055, -0.36), q(0.055, 0.4), q(-0.055, 0.4)]); for k in [-1.0f32, 1.0] { fill(vec![q(0.03 * k, -0.14), q(0.48 * k, 0.12), q(0.48 * k, 0.22), q(0.03 * k, 0.1)]); fill(vec![q(0.03 * k, 0.28), q(0.19 * k, 0.4), q(0.19 * k, 0.47), q(0.03 * k, 0.42)]); } }
        Icon::Map => { p.add(Shape::closed_line(vec![q(-0.44, -0.3), q(-0.15, -0.42), q(0.15, -0.3), q(0.44, -0.42), q(0.44, 0.3), q(0.15, 0.42), q(-0.15, 0.3), q(-0.44, 0.42)], st)); l(q(-0.15, -0.4), q(-0.15, 0.3)); l(q(0.15, -0.3), q(0.15, 0.4)); }
        Icon::Calendar => { p.rect_stroke(Rect::from_center_size(q(0.0, 0.04), vec2(s * 0.8, s * 0.74)), s * 0.08, st, StrokeKind::Middle); l(q(-0.4, -0.12), q(0.4, -0.12)); l(q(-0.2, -0.46), q(-0.2, -0.26)); l(q(0.2, -0.46), q(0.2, -0.26)); star(p, q(0.0, 0.14), s * 0.15, c); }
        Icon::Chart => { l(q(-0.42, 0.42), q(0.44, 0.42)); for (x, h) in [(-0.28, 0.3), (0.0, 0.55), (0.28, 0.78)] { p.line_segment([q(x, 0.34), q(x, 0.34 - h)], Stroke::new(s * 0.15, c)); } }
        Icon::Star => star(p, o, s * 0.48, c),
    }
}

// ---- widgets
/// outline and scrolling for the chosen thing
fn focus(ui: &Ui, r: &Response, round: f32) { if r.gained_focus() { r.scroll_to_me(None); } if r.has_focus() { ui.painter().rect_stroke(r.rect.expand(2.5), round + 2.5, Stroke::new(2.5, AMBER), StrokeKind::Middle); } }
fn look(r: &Response, on: bool) -> Color32 { if on { CARD_ON } else if r.hovered() || r.has_focus() { CARD_UP } else { CARD } }
/// a card of this size; `paint` draws what is on it
pub fn card(ui: &mut Ui, size: Vec2, on: bool, paint: impl FnOnce(&Painter, Rect, Color32)) -> Response {
    let (rect, r) = ui.allocate_exact_size(size, Sense::click()); if ui.is_rect_visible(rect) { let c = look(&r, on); ui.painter().rect(rect, 11.0, c, Stroke::new(if on { 2.0 } else { 1.0 }, if on { AMBER } else if r.hovered() { mix(LINE, TEXT, 0.35) } else { LINE }), StrokeKind::Inside); paint(&ui.painter().with_clip_rect(rect.intersect(ui.clip_rect())), rect, c); }
    focus(ui, &r, 11.0); r.on_hover_cursor(egui::CursorIcon::PointingHand)
}
/// the one big button of a page
pub fn go(ui: &mut Ui, text: &str, w: f32) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(w, 46.0), Sense::click()); if ui.is_rect_visible(rect) { let up = r.hovered() || r.has_focus(); ui.painter().rect_filled(rect, 11.0, if r.is_pointer_button_down_on() { Color32::from_rgb(232, 150, 30) } else if up { Color32::from_rgb(255, 204, 120) } else { AMBER }); ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, heavy(16.5), INK); }
    if r.gained_focus() { r.scroll_to_me(None); } if r.has_focus() { ui.painter().rect_stroke(rect.expand(3.5), 14.0, Stroke::new(2.5, TEXT), StrokeKind::Middle); } r.on_hover_cursor(egui::CursorIcon::PointingHand)
}
/// a small button; `on` shows a choice that is taken
pub fn chip(ui: &mut Ui, text: &str, on: bool) -> Response { let w = ui.painter().layout_no_wrap(text.into(), bold(13.0), TEXT).size().x + 24.0; chip_w(ui, text, on, w) }
pub fn chip_w(ui: &mut Ui, text: &str, on: bool, w: f32) -> Response {
    let (rect, r) = ui.allocate_exact_size(vec2(w, 32.0), Sense::click()); if ui.is_rect_visible(rect) { ui.painter().rect(rect, 8.0, if on { AMBER } else { look(&r, false) }, Stroke::new(1.0, if on { AMBER } else { LINE }), StrokeKind::Inside); short(ui.painter(), rect.center(), Align2::CENTER_CENTER, text, bold(13.0), if on { INK } else { TEXT }, w - 10.0); }
    focus(ui, &r, 8.0); r.on_hover_cursor(egui::CursorIcon::PointingHand)
}
/// a row of chips for one choice out of a few; true when it changed
pub fn choice(ui: &mut Ui, v: &mut usize, names: &[&str]) -> bool { let mut ch = false; ui.horizontal_wrapped(|ui| for (i, n) in names.iter().enumerate() { if chip(ui, n, *v == i).clicked() && *v != i { *v = i; ch = true; } }); ch }
/// one row: a name on the left, < value > on the right. Left and right change it. Gives -1, 0 or 1.
pub fn step(ui: &mut Ui, name: &str, value: &str) -> i32 {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click()); let mut d = 0;
    if r.has_focus() { ui.memory_mut(|m| m.set_focus_lock_filter(r.id, egui::EventFilter { horizontal_arrows: true, ..Default::default() })); d = ui.input(|i| i.num_presses(egui::Key::ArrowRight) as i32 - i.num_presses(egui::Key::ArrowLeft) as i32).signum(); }
    let p = ui.painter(); p.rect(rect, 8.0, look(&r, false), Stroke::new(1.0, LINE), StrokeKind::Inside); p.text(rect.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, name, reg(13.5), DIM);
    let w = (rect.width() * 0.58).min(rect.width() - 110.0); let m = Rect::from_min_max(pos2(rect.right() - w, rect.top()), rect.max); short(p, m.center(), Align2::CENTER_CENTER, value, bold(14.0), TEXT, w - 64.0);
    for (k, x) in [(-1.0f32, m.left() + 16.0), (1.0, m.right() - 16.0)] { let c = pos2(x, rect.center().y); let over = ui.input(|i| i.pointer.hover_pos()).is_some_and(|q| r.hovered() && Rect::from_center_size(c, vec2(36.0, 36.0)).contains(q)); p.add(Shape::convex_polygon(vec![c + vec2(5.0 * k, 0.0), c + vec2(-4.0 * k, -6.0), c + vec2(-4.0 * k, 6.0)], if over || r.has_focus() { AMBER } else { DIM }, Stroke::NONE)); }
    if r.clicked() { d = match r.interact_pointer_pos() { Some(q) if q.x < m.center().x && q.x > m.left() => -1, _ => 1 }; } focus(ui, &r, 8.0); d
}
/// the same for a list of names; true when it changed
pub fn pick(ui: &mut Ui, name: &str, v: &mut usize, names: &[&str]) -> bool { let d = step(ui, name, names.get(*v).copied().unwrap_or("")); if d != 0 { *v = (*v as i32 + d).rem_euclid(names.len() as i32) as usize; } d != 0 }
/// a bar to drag, or to move with left and right; true when it changed
pub fn slide(ui: &mut Ui, name: &str, v: &mut f64, lo: f64, hi: f64, by: f64, show: impl Fn(f64) -> String) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click_and_drag()); let old = *v; let m = Rect::from_min_max(pos2(rect.left() + rect.width() * 0.40, rect.center().y - 3.0), pos2(rect.right() - 86.0, rect.center().y + 3.0));
    if r.has_focus() { ui.memory_mut(|m| m.set_focus_lock_filter(r.id, egui::EventFilter { horizontal_arrows: true, ..Default::default() })); let d = ui.input(|i| i.num_presses(egui::Key::ArrowRight) as i32 - i.num_presses(egui::Key::ArrowLeft) as i32); *v += d as f64 * by; }
    if (r.dragged() || r.clicked()) && let Some(q) = r.interact_pointer_pos() && q.x > m.left() - 14.0 { *v = lo + ((q.x - m.left()) / m.width()).clamp(0.0, 1.0) as f64 * (hi - lo); *v = (*v / by).round() * by; } *v = v.clamp(lo, hi);
    let p = ui.painter(); let f = ((*v - lo) / (hi - lo)) as f32; p.rect(rect, 8.0, look(&r, false), Stroke::new(1.0, LINE), StrokeKind::Inside); p.text(rect.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, name, reg(13.5), DIM); bar(p, m, f, mix(BLUE, AMBER, f)); p.circle_filled(pos2(m.left() + m.width() * f, m.center().y), 7.5, TEXT); p.text(rect.right_center() - vec2(12.0, 0.0), Align2::RIGHT_CENTER, show(*v), bold(13.5), TEXT);
    focus(ui, &r, 8.0); (*v - old).abs() > 1e-9
}
/// a switch; true when it changed
pub fn toggle(ui: &mut Ui, name: &str, v: &mut bool) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::click()); if r.clicked() { *v = !*v; }
    let p = ui.painter(); p.rect(rect, 8.0, look(&r, false), Stroke::new(1.0, LINE), StrokeKind::Inside); short(p, rect.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, name, reg(13.5), if *v { TEXT } else { DIM }, rect.width() - 76.0);
    let k = ui.ctx().animate_bool(r.id, *v); let s = Rect::from_center_size(rect.right_center() - vec2(33.0, 0.0), vec2(40.0, 21.0)); p.rect_filled(s, 10.5, mix(Color32::from_rgb(8, 16, 28), AMBER, k)); p.circle_filled(pos2(s.left() + 10.5 + k * 19.0, s.center().y), 7.5, TEXT); focus(ui, &r, 8.0); r.clicked()
}
pub fn title(ui: &mut Ui, s: &str) { ui.add_space(4.0); ui.label(egui::RichText::new(s).font(bold(15.5)).color(TEXT)); }
pub fn note(ui: &mut Ui, s: impl Into<String>) { ui.label(egui::RichText::new(s).font(reg(12.0)).color(DIM)); }
/// a little coloured label, as on the mission cards; gives its right edge
pub fn tag(p: &Painter, at: Pos2, s: &str, c: Color32) -> f32 { let g = p.layout_no_wrap(s.to_uppercase(), bold(9.5), c); let r = Rect::from_min_size(at, g.size() + vec2(12.0, 5.0)); p.rect_filled(r, r.height() / 2.0, fade(c, 0.18)); p.galley(r.min + vec2(6.0, 2.5), g, c); r.right() }
/// how many columns of at least `w` fit, and how wide each one is
pub fn columns(ui: &Ui, w: f32) -> (usize, f32) { let a = ui.available_width(); let gap = ui.spacing().item_spacing.x; let n = ((a + gap) / (w + gap)).floor().max(1.0); (n as usize, (a - gap * (n - 1.0)) / n - 0.01) }
