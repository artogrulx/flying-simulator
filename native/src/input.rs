//! Keyboard and game controller, with the same keys and buttons as the web version.
use eframe::egui::{self, Key};
use gilrs::{Axis, Button, EventType, Gilrs};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action { Gear, FlapsUp, FlapsDown, FlapsSet(usize), Spoilers, Park, Ap, Lights, View(i32), Pause, Restart, Engine, Reverse, Smoke, Drop, Checklist, Map, NavMode, Replay, Photo, Picture, Hud, Warp(i32), Dest }

/// what a controller does in the menus
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Nav { Up, Down, Left, Right, Accept, Back, X, Y, Start, Prev, Next }

#[derive(Default)]
pub struct Input {
    pub nav: Vec<Nav>,
    pub e: f64, pub a: f64, pub r: f64, pub brake: bool,
    pub throttle_step: f64,       // per second, -1..1 (held keys and triggers)
    pub throttle_set: Option<f64>,
    pub trim: f64,                // per second
    pub look: (f32, f32),
    pub zoom: f32,                // the triggers, for the map and photo mode
    pub move_: (f32, f32),        // the left stick, for the map and photo mode
    pub actions: Vec<Action>,
    pub pad: Option<String>,
    pub any_stick: bool,
}

pub struct InputState {
    ke: f64, ka: f64, kr: f64,
    gilrs: Option<Gilrs>,
    pad: Input, stick_nav: (f32, Option<Nav>), // the controller, read once a frame before anything else
    pub used: bool, // the controller was the last thing touched
    pub trigger_layout: bool,
    pub invert_pitch: bool,
    pub mouse: bool,
}

fn dz(v: f32) -> f64 { let a = v.abs(); if a < 0.09 { 0.0 } else { (v.signum() * (a - 0.09) / 0.91) as f64 } }

impl InputState {
    pub fn new() -> InputState {
        InputState { ke: 0.0, ka: 0.0, kr: 0.0, gilrs: Gilrs::new().ok(), pad: Input::default(), stick_nav: (0.0, None), used: false, trigger_layout: true, invert_pitch: false, mouse: false }
    }

    /// Before each frame: read the controller. In menus (`menu`) its buttons become the arrow keys, Enter and Escape, so that
    /// everything that works with the keyboard works with a controller. Gives the buttons that were pressed.
    pub fn before(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput, menu: bool, typing: bool, dt: f32, extra: Vec<Nav>) -> Vec<Nav> {
        self.pad = Input::default(); self.read_pad(); self.pad.nav.extend(extra);
        if raw.events.iter().any(|e| matches!(e, egui::Event::PointerMoved(_) | egui::Event::Key { .. })) { self.used = false; }
        // the left stick moves through the menus too, with repeats while it is held
        let (x, y) = self.pad.move_; let dir = if y.abs() > 0.6 && y.abs() >= x.abs() { Some(if y > 0.0 { Nav::Up } else { Nav::Down }) } else if x.abs() > 0.6 { Some(if x > 0.0 { Nav::Right } else { Nav::Left }) } else { None };
        if dir != self.stick_nav.1 { self.stick_nav = (0.38, dir); if let Some(d) = dir { self.pad.nav.push(d); } } else if let Some(d) = dir { self.stick_nav.0 -= dt; if self.stick_nav.0 < 0.0 { self.stick_nav.0 = 0.13; self.pad.nav.push(d); } }
        let nav = self.pad.nav.clone(); if !nav.is_empty() { self.used = true; }
        if menu { self.to_keys(ctx, raw, &nav, typing); }
        nav
    }
    fn to_keys(&self, ctx: &egui::Context, raw: &mut egui::RawInput, nav: &[Nav], typing: bool) {
        let chosen = ctx.memory(|m| m.focused()).is_some(); let mut add = |k: Key, shift: bool| for pressed in [true, false] { raw.events.push(egui::Event::Key { key: k, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers { shift, ..Default::default() } }); };
        for n in nav { match n {
            Nav::Accept => add(Key::Enter, false), Nav::Back => add(Key::Escape, false),
            Nav::Up | Nav::Down | Nav::Left | Nav::Right if !chosen => add(Key::Tab, false),
            Nav::Up if typing => add(Key::Tab, true), Nav::Down if typing => add(Key::Tab, false),
            Nav::Up => add(Key::ArrowUp, false), Nav::Down => add(Key::ArrowDown, false), Nav::Left => add(Key::ArrowLeft, false), Nav::Right => add(Key::ArrowRight, false), _ => {}
        } }
        // the arrow keys of the keyboard: the first press chooses something
        if !chosen && !typing { for e in &mut raw.events { if let egui::Event::Key { key: key @ (Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight), .. } = e { *key = Key::Tab; } } }
    }

    pub fn poll(&mut self, ctx: &egui::Context, dt: f64, typing: bool) -> Input {
        let mut o = std::mem::take(&mut self.pad);
        let ramp = |cur: f64, target: f64, rate: f64, back: f64| -> f64 {
            if target != 0.0 { (cur + (target - cur).signum() * (target - cur).abs().min(rate * dt)).clamp(-1.0, 1.0) } else { cur - cur.signum() * cur.abs().min(back * dt) }
        };
        if !typing {
            ctx.input(|i| {
                let k = |key: Key| i.key_down(key);
                let sh = i.modifiers.shift;
                let ke = (k(Key::ArrowDown) || k(Key::S)) as i32 as f64 - (k(Key::ArrowUp) || k(Key::W)) as i32 as f64;
                let ka = (k(Key::ArrowRight) || k(Key::D)) as i32 as f64 - (k(Key::ArrowLeft) || k(Key::A)) as i32 as f64;
                let kr = (k(Key::E) && !sh) as i32 as f64 - k(Key::Q) as i32 as f64;
                self.ke = ramp(self.ke, ke * 0.62, 1.5, 3.0);
                self.ka = ramp(self.ka, ka * 0.8, 3.0, 4.0);
                self.kr = ramp(self.kr, kr, 2.5, 3.0);
                if k(Key::F3) || k(Key::Equals) || k(Key::Plus) { o.throttle_step += 0.5; }
                if k(Key::F2) || k(Key::Minus) { o.throttle_step -= 0.5; }
                if k(Key::T) { o.trim -= 0.35; }
                if k(Key::Y) { o.trim += 0.35; }
                if (k(Key::B) && !sh) || k(Key::Period) && !sh { o.brake = true; }
                let p = |key: Key| i.key_pressed(key);
                if p(Key::F1) { o.throttle_set = Some(0.0); }
                if p(Key::F4) { o.throttle_set = Some(1.0); }
                if p(Key::F5) { o.actions.push(Action::FlapsSet(0)); }
                if p(Key::F6) || p(Key::OpenBracket) { o.actions.push(Action::FlapsUp); }
                if p(Key::F7) || p(Key::CloseBracket) { o.actions.push(Action::FlapsDown); }
                if p(Key::F8) { o.actions.push(Action::FlapsSet(99)); }
                if p(Key::G) { o.actions.push(Action::Gear); }
                if p(Key::B) && sh || p(Key::Period) && sh { o.actions.push(Action::Park); }
                if p(Key::Slash) { o.actions.push(Action::Spoilers); }
                if p(Key::Z) { o.actions.push(Action::Ap); }
                if p(Key::L) { o.actions.push(Action::Lights); }
                if p(Key::C) { o.actions.push(Action::View(if sh { -1 } else { 1 })); }
                for (i, n) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6].iter().enumerate() { if p(*n) { o.actions.push(Action::View(100 + i as i32)); } }
                for (k, a) in [(Key::O, Action::Smoke), (Key::X, Action::Drop), (Key::J, Action::Checklist), (Key::M, Action::Map), (Key::N, Action::NavMode), (Key::V, Action::Replay), (Key::K, Action::Photo), (Key::F9, Action::Picture), (Key::H, Action::Hud), (Key::PageUp, Action::Warp(1)), (Key::PageDown, Action::Warp(-1)), (Key::U, Action::Dest)] { if p(k) { o.actions.push(a); } }
                if p(Key::P) || p(Key::Escape) { o.actions.push(Action::Pause); }
                if p(Key::R) && sh { o.actions.push(Action::Restart); }
                if p(Key::E) && sh { o.actions.push(Action::Engine); }
                if p(Key::R) && !sh { o.actions.push(Action::Reverse); }
            });
        } else { self.ke = 0.0; self.ka = 0.0; self.kr = 0.0; }
        o.e += self.ke; o.a += self.ka; o.r += self.kr;

        if self.mouse && !typing && let Some((x, y)) = ctx.input(|i| i.pointer.hover_pos().map(|q| { let c = ctx.content_rect(); ((q.x - c.center().x) / (c.height() * 0.42), (q.y - c.center().y) / (c.height() * 0.42)) })) { let f = |v: f32| { let a = (v.abs() - 0.05).max(0.0).min(1.0) as f64; a * v.signum() as f64 }; o.a += f(x); o.e += f(y); }
        if self.invert_pitch { o.e = -o.e; }
        o.any_stick = o.e.abs() > 0.05 || o.a.abs() > 0.05;
        o.e = o.e.clamp(-1.0, 1.0); o.a = o.a.clamp(-1.0, 1.0); o.r = o.r.clamp(-1.0, 1.0);
        o
    }

    fn read_pad(&mut self) {
        let o = &mut self.pad;
        if let Some(g) = &mut self.gilrs {
            while let Some(ev) = g.next_event() {
                if let EventType::ButtonPressed(b, _) | EventType::ButtonRepeated(b, _) = ev.event {
                    let repeat = matches!(ev.event, EventType::ButtonRepeated(..));
                    match b {
                        Button::DPadUp => o.nav.push(Nav::Up),
                        Button::DPadDown => o.nav.push(Nav::Down),
                        Button::DPadLeft => o.nav.push(Nav::Left),
                        Button::DPadRight => o.nav.push(Nav::Right),
                        Button::South if !repeat => o.nav.push(Nav::Accept),
                        Button::East if !repeat => o.nav.push(Nav::Back),
                        Button::West if !repeat => o.nav.push(Nav::X),
                        Button::North if !repeat => o.nav.push(Nav::Y),
                        Button::Start if !repeat => o.nav.push(Nav::Start),
                        Button::LeftTrigger if !repeat => o.nav.push(Nav::Prev),
                        Button::RightTrigger if !repeat => o.nav.push(Nav::Next),
                        _ => {}
                    }
                    if repeat { continue; }
                    match b {
                        Button::East => o.actions.push(Action::FlapsDown),
                        Button::West => o.actions.push(Action::FlapsUp),
                        Button::North => o.actions.push(Action::Gear),
                        Button::Start => o.actions.push(Action::Pause),
                        Button::Mode | Button::Select => o.actions.push(Action::View(1)),
                        Button::LeftThumb => o.actions.push(Action::Ap),
                        Button::DPadLeft => o.actions.push(Action::View(-1)),
                        Button::DPadRight => o.actions.push(Action::View(1)),
                        Button::RightThumb => o.actions.push(Action::Spoilers),
                        _ => {}
                    }
                }
            }
            if let Some((_, pad)) = g.gamepads().find(|(_, p)| p.is_connected()) {
                o.pad = Some(pad.name().to_string());
                let ax = |a: Axis| pad.value(a);
                o.a += dz(ax(Axis::LeftStickX));
                o.e -= dz(ax(Axis::LeftStickY));
                let trig = |b: Button| -> f32 { pad.button_data(b).map(|d| d.value()).unwrap_or(if pad.is_pressed(b) { 1.0 } else { 0.0 }) };
                let (up, down, rud) = if self.trigger_layout {
                    (trig(Button::RightTrigger2), trig(Button::LeftTrigger2), trig(Button::RightTrigger) - trig(Button::LeftTrigger))
                } else {
                    (trig(Button::RightTrigger), trig(Button::LeftTrigger), trig(Button::RightTrigger2) - trig(Button::LeftTrigger2))
                };
                if rud.abs() > 0.05 { o.r += rud as f64; }
                let k = if self.trigger_layout { 0.35 + 0.65 * up as f64 } else { 1.0 };
                if up > 0.08 { o.throttle_step += 0.7 * k; }
                let k = if self.trigger_layout { 0.35 + 0.65 * down as f64 } else { 1.0 };
                if down > 0.08 { o.throttle_step -= 0.7 * k; }
                if pad.is_pressed(Button::South) { o.brake = true; }
                if pad.is_pressed(Button::DPadUp) { o.trim -= 0.4; }
                if pad.is_pressed(Button::DPadDown) { o.trim += 0.4; }
                o.zoom = trig(Button::RightTrigger2) - trig(Button::LeftTrigger2); o.move_ = (dz(ax(Axis::LeftStickX)) as f32, dz(ax(Axis::LeftStickY)) as f32);
                o.look = (dz(ax(Axis::RightStickX)) as f32, dz(ax(Axis::RightStickY)) as f32);
            }
        }
    }
}
