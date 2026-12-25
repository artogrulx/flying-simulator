//! Keyboard and game controller, with the same keys and buttons as the web version.
use eframe::egui::{self, Key};
use gilrs::{Axis, Button, EventType, Gilrs};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action { Gear, FlapsUp, FlapsDown, FlapsSet(usize), Spoilers, Park, Ap, Lights, View(i32), Pause, Restart, Engine, Reverse }

/// what a controller does in the menus
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Nav { Up, Down, Left, Right, Accept, Back, X, Y, Start }

#[derive(Default)]
pub struct Input {
    pub nav: Vec<Nav>,
    pub e: f64, pub a: f64, pub r: f64, pub brake: bool,
    pub throttle_step: f64,       // per second, -1..1 (held keys and triggers)
    pub throttle_set: Option<f64>,
    pub trim: f64,                // per second
    pub look: (f32, f32),
    pub actions: Vec<Action>,
    pub pad: Option<String>,
    pub any_stick: bool,
}

pub struct InputState {
    ke: f64, ka: f64, kr: f64,
    gilrs: Option<Gilrs>,
    pub trigger_layout: bool,
    pub invert_pitch: bool,
}

fn dz(v: f32) -> f64 { let a = v.abs(); if a < 0.09 { 0.0 } else { (v.signum() * (a - 0.09) / 0.91) as f64 } }

impl InputState {
    pub fn new() -> InputState {
        InputState { ke: 0.0, ka: 0.0, kr: 0.0, gilrs: Gilrs::new().ok(), trigger_layout: true, invert_pitch: false }
    }

    pub fn poll(&mut self, ctx: &egui::Context, dt: f64, typing: bool) -> Input {
        let mut o = Input::default();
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
                if p(Key::Num1) { o.actions.push(Action::View(100)); }
                if p(Key::Num2) { o.actions.push(Action::View(101)); }
                if p(Key::Num3) { o.actions.push(Action::View(102)); }
                if p(Key::P) || p(Key::Escape) { o.actions.push(Action::Pause); }
                if p(Key::R) && sh { o.actions.push(Action::Restart); }
                if p(Key::E) && sh { o.actions.push(Action::Engine); }
                if p(Key::R) && !sh { o.actions.push(Action::Reverse); }
            });
        } else { self.ke = 0.0; self.ka = 0.0; self.kr = 0.0; }
        o.e += self.ke; o.a += self.ka; o.r += self.kr;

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
                o.look = (dz(ax(Axis::RightStickX)) as f32, dz(ax(Axis::RightStickY)) as f32);
            }
        }
        if self.invert_pitch { o.e = -o.e; }
        o.any_stick = o.e.abs() > 0.05 || o.a.abs() > 0.05;
        o.e = o.e.clamp(-1.0, 1.0); o.a = o.a.clamp(-1.0, 1.0); o.r = o.r.clamp(-1.0, 1.0);
        o
    }
}
