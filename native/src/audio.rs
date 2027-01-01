//! Sound. There are no sound files: every sound is made from maths while the game runs, from what the plane is doing
//! (engine speed, airspeed, wheels on the ground, warnings), so it always follows the flight exactly.
//!
//! `Synth` is the sound maker: it turns the plane's state (`Params`) plus one-off events (`Cue`) into samples. It knows
//! nothing about the sound card, so it is tested by rendering it and measuring the result. The sound card side is small:
//! Windows uses cpal (WASAPI); Linux and the Steam Deck use PulseAudio, loaded when the game starts, so the program does not
//! need any sound library to be installed to run (without one the game is simply silent).
use std::f32::consts::{PI, TAU};
use std::sync::{mpsc, Arc, Mutex};

/// What the plane and the camera are doing right now. The game fills this in every frame.
#[derive(Clone, Copy, Debug)]
pub struct Params {
    /// 0..1 from the volume setting
    pub master: f32,
    /// false in the menu and while paused: the sound fades out
    pub active: bool,
    /// camera in the cockpit: engine close and a little muffled, wind quieter
    pub inside: bool,
    pub jet: bool,
    pub cylinders: u32,
    pub blades: u32,
    pub engine_on: bool,
    /// propeller speed in revolutions per second
    pub rev_hz: f32,
    /// jet core speed 0..1
    pub n1: f32,
    /// throttle 0..1
    pub load: f32,
    pub reverse: bool,
    /// air speed and ground speed in m/s
    pub ias: f32,
    pub gs: f32,
    pub on_ground: bool,
    pub brake: f32,
    pub stall_warn: bool,
    pub overspeed: bool,
    pub buffet: f32,
    /// gear or flaps moving right now, 0..1
    pub motors: f32,
    /// how far the gear and flaps hang out in the air stream, 0..1 (more whistle)
    pub drag_bits: f32,
    /// 0..1, how bumpy the air is
    pub gust: f32,
    /// camera to plane in metres, and how fast that is growing (m/s): for loudness and Doppler
    pub distance: f32,
    pub radial: f32,
}

impl Default for Params {
    fn default() -> Params {
        Params {
            master: 0.7, active: true, inside: false, jet: false, cylinders: 4, blades: 2, engine_on: true, rev_hz: 0.0,
            n1: 0.0, load: 0.0, reverse: false, ias: 0.0, gs: 0.0, on_ground: true, brake: 0.0, stall_warn: false, overspeed: false,
            buffet: 0.0, motors: 0.0, drag_bits: 0.0, gust: 0.0, distance: 8.0, radial: 0.0,
        }
    }
}

/// One-off sounds
#[derive(Clone, Copy, Debug)]
pub enum Cue {
    /// wheels touch the runway; the number is the sink rate in feet per minute
    Touchdown(f32),
    Scrape,
    Crash,
    /// achievement
    Chime,
    /// the gear arrives at the end of its travel
    Thunk,
    /// flaps lever
    Click,
    /// autopilot switched off: three beeps
    ApOff,
    /// something is wrong: two low notes
    Warn,
    /// the countdown, and its end
    Beep,
    Go,
    /// a mission done: a small fanfare
    Win,
    /// the radio opens
    Squelch,
    Thunder,
    /// a firework bursts
    Boom,
    /// the camera of photo mode
    Shutter,
}

// ------------------------------------------------------------------------------------------------------------------
// small building blocks

struct Rng(u32);
impl Rng {
    fn noise(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / 2_147_483_648.0 - 1.0
    }
}

/// one-pole low-pass filter
#[derive(Clone, Copy, Default)]
struct Lp(f32);
impl Lp {
    fn run(&mut self, x: f32, a: f32) -> f32 {
        self.0 += a * (x - self.0);
        self.0
    }
    /// same, scaled so white noise keeps the same loudness whatever the cut-off
    fn norm(&mut self, x: f32, a: f32) -> f32 {
        self.run(x, a) * ((2.0 - a) / a).sqrt()
    }
}

fn coef(fc: f32, fs: f32) -> f32 {
    1.0 - (-TAU * fc.min(fs * 0.45) / fs).exp()
}

/// a value that glides to its target
#[derive(Clone, Copy, Default)]
struct Sm(f32);
impl Sm {
    fn to(&mut self, target: f32, k: f32) -> f32 {
        self.0 += k * (target - self.0);
        self.0
    }
}

fn tau_k(seconds: f32, fs: f32) -> f32 {
    1.0 - (-1.0 / (seconds * fs)).exp()
}

fn wrap(p: f32) -> f32 {
    if p >= TAU { p - TAU } else { p }
}

// ------------------------------------------------------------------------------------------------------------------
// the one-off sounds

struct Voice {
    cue: Cue,
    t: f32,
    ph: f32,
    a: Lp,
    b: Lp,
}

impl Voice {
    fn new(cue: Cue) -> Voice {
        Voice { cue, t: 0.0, ph: 0.0, a: Lp(0.0), b: Lp(0.0) }
    }

    /// next sample, None when it is over
    fn next(&mut self, rng: &mut Rng, fs: f32) -> Option<f32> {
        let dt = 1.0 / fs;
        let t = self.t;
        self.t += dt;
        let n = rng.noise();
        let s = match self.cue {
            Cue::Touchdown(fpm) => {
                if t > 1.2 { return None; }
                let a = 0.35 + (fpm / 700.0).clamp(0.0, 1.0) * 0.65;
                self.ph = wrap(self.ph + TAU * (40.0 + 55.0 * (-t * 20.0).exp()) * dt);
                let thump = self.ph.sin() * (-t * 9.0).exp() * a;
                // the tyres chirp as they spin up
                let band = self.a.norm(n, coef(1900.0, fs)) - self.b.norm(n, coef(600.0, fs));
                let chirp = band * (-t * 12.0).exp() * 0.28 * a;
                thump * 0.9 + chirp
            }
            Cue::Scrape => {
                if t > 0.7 { return None; }
                let env = (t * 60.0).min(1.0) * (1.0 - t / 0.7);
                let grit = n - self.a.run(n, coef(1500.0, fs));
                self.ph = wrap(self.ph + TAU * 95.0 * dt);
                (grit * 0.4 + (self.ph / PI - 1.0) * 0.12) * env
            }
            Cue::Crash => {
                if t > 4.0 { return None; }
                let fc = 180.0 + 4200.0 * (-t * 2.4).exp();
                let roar = self.a.norm(n, coef(fc, fs)) * (-t * 1.0).exp() * 0.8;
                self.ph = wrap(self.ph + TAU * 36.0 * dt);
                let boom = self.ph.sin() * (-t * 1.5).exp() * 0.8;
                let crackle = if rng.noise() > 0.72 { n } else { 0.0 } * (-t * 3.0).exp() * 0.5;
                roar + boom + crackle
            }
            Cue::Chime => {
                if t > 1.8 { return None; }
                let bell = |f: f32, t: f32, d: f32| -> f32 {
                    if t < 0.0 { return 0.0; }
                    ((TAU * f * t).sin() + 0.35 * (TAU * f * 2.76 * t).sin()) * (-t * d).exp()
                };
                (bell(880.0, t, 3.0) + bell(1318.5, t - 0.16, 2.6)) * 0.16
            }
            Cue::Thunk => {
                if t > 0.4 { return None; }
                self.ph = wrap(self.ph + TAU * 58.0 * dt);
                self.ph.sin() * (-t * 26.0).exp() * 0.5 + n * (-t * 150.0).exp() * 0.25
            }
            Cue::Click => {
                if t > 0.12 { return None; }
                let hp = n - self.a.run(n, coef(2500.0, fs));
                hp * (-t * 380.0).exp() * 0.45 + (TAU * 1700.0 * t).sin() * (-t * 300.0).exp() * 0.12
            }
            Cue::ApOff => {
                if t > 0.8 { return None; }
                let on = t < 0.72 && (t % 0.24) < 0.12;
                let g = if on { ((t % 0.24) * 400.0).min(1.0) * (((0.12 - t % 0.24) * 400.0).min(1.0)) } else { 0.0 };
                (TAU * 1000.0 * t).sin() * g * 0.22
            }
            Cue::Warn => {
                if t > 0.62 { return None; }
                let (f, u) = if t < 0.3 { (523.0, t) } else { (392.0, t - 0.3) };
                let w = (TAU * f * u).sin() + 0.4 * (TAU * f * 2.0 * u).sin() + 0.25 * (TAU * f * 3.0 * u).sin();
                w * (u * 90.0).min(1.0) * (-u * 7.0).exp() * 0.2
            }
            Cue::Beep => { if t > 0.16 { return None; } (TAU * 660.0 * t).sin() * (t * 200.0).min(1.0) * ((0.16 - t) * 60.0).min(1.0) * 0.24 }
            Cue::Go => { if t > 0.6 { return None; } ((TAU * 1320.0 * t).sin() + 0.3 * (TAU * 2640.0 * t).sin()) * (t * 200.0).min(1.0) * ((0.6 - t) * 6.0).min(1.0) * 0.22 }
            Cue::Win => {
                if t > 2.4 { return None; }
                let mut s = 0.0; // c e g c, and the chord stays
                for (i, f) in [523.25f32, 659.25, 783.99, 1046.5].iter().enumerate() { let u = t - i as f32 * 0.13; if u > 0.0 { let b = (TAU * f * u).sin() + 0.45 * (TAU * f * 2.0 * u).sin() + 0.2 * (TAU * f * 3.0 * u).sin(); s += b * (u * 120.0).min(1.0) * (-u * 2.1).exp(); } }
                s * 0.1
            }
            Cue::Squelch => { if t > 0.17 { return None; } let b = self.a.run(n, coef(3200.0, fs)) - self.b.run(n, coef(900.0, fs)); b * (t * 300.0).min(1.0) * if t < 0.1 { 1.0 } else { (0.17 - t) / 0.07 } * 0.5 }
            Cue::Thunder => {
                if t > 6.0 { return None; }
                let u = (t - 0.4).max(0.0); let roll = 0.6 + 0.4 * (t * 9.0 + (t * 2.3).sin() * 3.0).sin();
                let low = self.a.norm(n, coef(60.0 + 260.0 * (-u * 1.1).exp(), fs)) * (u * 6.0).min(1.0) * (-u * 0.75).exp() * roll;
                let crack = (n - self.b.run(n, coef(900.0, fs))) * (-(t - 0.4).abs() * 14.0).exp() * 0.25;
                low * 0.75 + crack
            }
            Cue::Boom => {
                if t > 1.4 { return None; }
                let thud = self.a.norm(n, coef(90.0 + 700.0 * (-t * 12.0).exp(), fs)) * (-t * 4.5).exp() * 0.42;
                let fizz = if t > 0.18 && rng.noise() > 0.93 { n * 0.4 * (-(t - 0.18) * 3.0).exp() } else { 0.0 };
                thud + fizz
            }
            Cue::Shutter => { if t > 0.16 { return None; } let u = if t < 0.07 { t } else { t - 0.07 }; let hp = n - self.a.run(n, coef(1800.0, fs)); hp * (-u * 160.0).exp() * 0.5 }
        };
        Some(s)
    }
}

// ------------------------------------------------------------------------------------------------------------------
// the sound maker

const HARM: usize = 20;

pub struct Synth {
    fs: f32,
    rng: Rng,
    voices: Vec<Voice>,
    // smoothed controls
    master: Sm, inside: Sm, rev: Sm, n1: Sm, load: Sm, wind: Sm, roll: Sm, dop: Sm, stall: Sm, over: Sm, motors: Sm, buffet: Sm, dist_g: Sm, dist_fc: Sm, brake: Sm,
    // oscillators
    fire_ph: f32, blade_ph: f32, whine: [f32; 2], horn_ph: f32, horn_am: f32, clack: f32, motor_ph: f32, joint_ph: f32, thump_ph: f32, thump_env: f32, whistle_ph: f32,
    // filters
    mech: [Lp; 2], roar: Lp, roar2: Lp, hiss: [Lp; 2], rumble: Lp, windl: [Lp; 2], windr: [Lp; 2], gustf: Lp, rollrum: Lp, rolltex: [Lp; 2], buff: Lp,
    squeal: [Lp; 2], inl: Lp, inr: Lp, dl: Lp, dr: Lp, hp_l: Lp, hp_r: Lp,
}

impl Synth {
    pub fn new(sample_rate: f32) -> Synth {
        Synth {
            fs: sample_rate, rng: Rng(0x1234_5678), voices: Vec::new(),
            master: Sm(0.0), inside: Sm(0.0), rev: Sm(0.0), n1: Sm(0.0), load: Sm(0.0), wind: Sm(0.0), roll: Sm(0.0), dop: Sm(1.0), stall: Sm(0.0), over: Sm(0.0),
            motors: Sm(0.0), buffet: Sm(0.0), dist_g: Sm(1.0), dist_fc: Sm(12_000.0), brake: Sm(0.0),
            fire_ph: 0.0, blade_ph: 0.0, whine: [0.0; 2], horn_ph: 0.0, horn_am: 0.0, clack: 0.0, motor_ph: 0.0, joint_ph: 0.0, thump_ph: 0.0, thump_env: 0.0, whistle_ph: 0.0,
            mech: [Lp(0.0); 2], roar: Lp(0.0), roar2: Lp(0.0), hiss: [Lp(0.0); 2], rumble: Lp(0.0), windl: [Lp(0.0); 2], windr: [Lp(0.0); 2], gustf: Lp(0.0),
            rollrum: Lp(0.0), rolltex: [Lp(0.0); 2], buff: Lp(0.0), squeal: [Lp(0.0); 2], inl: Lp(0.0), inr: Lp(0.0), dl: Lp(0.0), dr: Lp(0.0), hp_l: Lp(0.0), hp_r: Lp(0.0),
        }
    }

    pub fn cue(&mut self, c: Cue) {
        if self.voices.len() < 16 { self.voices.push(Voice::new(c)); }
    }

    /// Fills `out` (left, right, left, right ...) with the next stretch of sound.
    pub fn render(&mut self, p: &Params, out: &mut [f32]) {
        let fs = self.fs;
        let k_fast = tau_k(0.02, fs);
        let k_mid = tau_k(0.08, fs);
        let k_slow = tau_k(0.35, fs);
        let engine_live = p.engine_on && p.active;

        // the engine's harmonics for this stretch (they depend on the cylinders and the load)
        let cyl = p.cylinders.max(1) as usize;
        let mut amp = [0.0f32; HARM + 1];
        let mut norm = 0.0;
        for (k, a) in amp.iter_mut().enumerate().skip(1) {
            *a = if k % cyl == 0 { 1.0 / (k / cyl) as f32 } else { 0.2 / (1.0 + 0.15 * k as f32) };
            if k >= cyl { *a *= 1.0 + p.load * 0.8; }
            norm += *a;
        }
        let drive = 1.4 + p.load * 0.8;
        let inv_norm = 1.0 / (norm * 0.5);

        let a_rumble = coef(48.0, fs);
        let a_rollrum = coef(95.0, fs);
        let a_wind_hi = coef(1800.0, fs);
        let a_wind_lo = coef(200.0, fs);
        let a_mech_hi = coef(2600.0, fs);
        let a_mech_lo = coef(700.0, fs);
        let a_gust = coef(0.9, fs);
        let a_buff = coef(70.0, fs);
        let a_in = coef(2300.0, fs);
        let a_hp = coef(35.0, fs);

        for frame in out.chunks_mut(2) {
            let g_master = self.master.to(if p.active { p.master * p.master } else { 0.0 }, if p.active { k_mid } else { k_fast });
            let inside = self.inside.to(if p.inside { 1.0 } else { 0.0 }, k_mid);
            let dop = self.dop.to((343.0 / (343.0 + p.radial)).clamp(0.75, 1.35), k_slow);
            let dist = p.distance.max(1.0);
            let dist_g = self.dist_g.to((15.0 / dist.max(15.0)).powf(0.8), k_mid);
            let dist_fc = self.dist_fc.to(12_000.0 / (1.0 + dist / 90.0), k_mid);
            let rev = self.rev.to(if engine_live { p.rev_hz } else { 0.0 }, tau_k(0.05, fs));
            let n1 = self.n1.to(if engine_live { p.n1 } else { 0.0 }, tau_k(0.05, fs));
            let load = self.load.to(p.load, k_mid);
            let wind_t = ((p.ias / 85.0).powi(2)).min(1.4) * (1.0 + p.drag_bits * 0.35);
            let wind = self.wind.to(if p.on_ground { wind_t * 0.4 } else { wind_t }, k_mid);
            let roll = self.roll.to(if p.on_ground { (p.gs / 35.0).clamp(0.0, 1.2) } else { 0.0 }, k_mid);
            let brake = self.brake.to(if p.on_ground && p.gs > 4.0 { p.brake } else { 0.0 }, k_mid);
            let stall = self.stall.to(if p.stall_warn && p.active { 1.0 } else { 0.0 }, k_fast);
            let over = self.over.to(if p.overspeed && p.active { 1.0 } else { 0.0 }, k_fast);
            let motors = self.motors.to(p.motors, k_mid);
            let buffet = self.buffet.to(p.buffet.clamp(0.0, 1.0), k_mid);
            let n = self.rng.noise();
            let n2 = self.rng.noise();

            // ---------------- the engine
            let mut eng = 0.0;
            if !p.jet {
                if rev > 0.5 {
                    let cyc = rev * 0.5 * dop; // the engine's four strokes repeat every two turns
                    self.fire_ph = wrap(self.fire_ph + TAU * cyc / fs);
                    let mut s = 0.0;
                    for k in 1..=HARM { s += amp[k] * (k as f32 * self.fire_ph).sin(); }
                    s = (s * inv_norm * drive).tanh();
                    self.blade_ph = wrap(self.blade_ph + TAU * p.blades as f32 * rev * dop / fs);
                    let blade = self.blade_ph.sin() + 0.4 * (2.0 * self.blade_ph).sin();
                    let mech = self.mech[0].norm(n, a_mech_hi) - self.mech[1].norm(n, a_mech_lo);
                    let speed = (rev / 45.0).clamp(0.0, 1.0);
                    let vol = 0.18 + 0.5 * load + 0.2 * speed;
                    eng = (0.75 * s + 0.2 * blade * (0.3 + 0.7 * load) + mech * 0.06 * (0.4 + load)) * vol;
                }
            } else if n1 > 0.01 {
                let a = coef(120.0 + 1100.0 * n1, fs);
                let mut roar = self.roar.norm(n, a) * n1.powf(1.4) * 0.6;
                roar += self.roar2.norm(n2, coef(60.0 + 300.0 * n1, fs)) * n1 * 0.25;
                if p.reverse { roar *= 1.8; }
                let hiss = (self.hiss[0].norm(n, coef(5200.0, fs)) - self.hiss[1].norm(n, coef(1500.0, fs))) * n1 * n1 * 0.1;
                self.whine[0] = wrap(self.whine[0] + TAU * (1700.0 + 5200.0 * n1) * dop / fs);
                self.whine[1] = wrap(self.whine[1] + TAU * (1700.0 + 5200.0 * n1) * 1.011 * dop / fs);
                let whine = (self.whine[0].sin() + self.whine[1].sin()) * 0.5 * (0.012 + 0.06 * n1) * (1.0 + inside * 1.3);
                let rumble = self.rumble.norm(n2, a_rumble) * n1 * 0.12;
                eng = roar + hiss + whine + rumble;
            }
            let eng_gain = inside * 1.15 + (1.0 - inside) * dist_g * 0.85;
            eng *= eng_gain;

            // ---------------- air rushing past, bumpy air
            let gustm = 1.0 + p.gust * 0.7 * self.gustf.norm(n2, a_gust);
            let wl = (self.windl[0].norm(n, a_wind_hi) - self.windl[1].norm(n, a_wind_lo)) * wind * 0.3 * gustm.max(0.2);
            let wr = (self.windr[0].norm(n2, a_wind_hi) - self.windr[1].norm(n2, a_wind_lo)) * wind * 0.3 * gustm.max(0.2);
            let wind_gain = inside * 0.5 + (1.0 - inside) * 0.14;
            // a thin whistle when the gear and flaps are hanging out
            self.whistle_ph = wrap(self.whistle_ph + TAU * (780.0 + 40.0 * wind) / fs);
            let whistle = self.whistle_ph.sin() * p.drag_bits * wind * wind * 0.02 * inside;

            // ---------------- wheels on the runway
            let jm = 0.5 + 0.5 * (p.gs / 70.0).min(1.0);
            self.joint_ph += p.gs / 25.0 / fs; // a slab joint every 25 metres
            if self.joint_ph >= 1.0 { self.joint_ph -= 1.0; self.thump_env = roll.min(1.0) * 0.5 * jm; self.thump_ph = 0.0; }
            self.thump_ph = wrap(self.thump_ph + TAU * 62.0 / fs);
            self.thump_env *= 1.0 - 14.0 / fs;
            let rumble = self.rollrum.norm(n2, a_rollrum) * roll * 0.1 + self.thump_ph.sin() * self.thump_env * 0.4;
            let tex = (self.rolltex[0].norm(n, coef(900.0, fs)) - self.rolltex[1].norm(n, coef(250.0, fs))) * roll * 0.05;
            let squeal = (self.squeal[0].norm(n2, coef(3200.0, fs)) - self.squeal[1].norm(n2, coef(1800.0, fs))) * brake * (p.gs / 40.0).min(1.0) * 0.07;
            let ground = (rumble + tex + squeal) * (inside * 0.9 + (1.0 - inside) * dist_g * 0.6);

            // ---------------- shaking, warnings, motors
            let shake = self.buff.norm(n, a_buff) * buffet * 0.28 * (inside * 0.9 + 0.1);
            self.horn_ph = wrap(self.horn_ph + TAU * 1050.0 / fs);
            self.horn_am = wrap(self.horn_am + TAU * 24.0 / fs);
            let horn = (self.horn_ph.sin() + 0.5 * (2.0 * self.horn_ph).sin() + 0.33 * (3.0 * self.horn_ph).sin()) * (0.65 + 0.35 * self.horn_am.sin()) * stall * 0.1;
            self.clack = (self.clack + 7.0 / fs).fract();
            let clack = if self.clack < 0.45 { (TAU * 740.0 * self.clack / 7.0).sin() + 0.6 * (TAU * 925.0 * self.clack / 7.0).sin() } else { 0.0 } * over * 0.11;
            self.motor_ph = wrap(self.motor_ph + TAU * (430.0 + 35.0 * (self.joint_ph * TAU).sin()) / fs);
            let motor = (self.motor_ph.sin() * 0.6 + (n * 0.15)) * motors * 0.05 * (inside + 0.35);
            let warn = (horn + clack) * (inside * 0.9 + 0.35) + motor;

            // ---------------- one-off sounds
            let mut cues = 0.0;
            for v in self.voices.iter_mut() { if let Some(s) = v.next(&mut self.rng, fs) { cues += s; } else { v.t = f32::MAX; } }
            self.voices.retain(|v| v.t < f32::MAX);

            // ---------------- mix. The cockpit muffles the highs, far away muffles them more.
            let mono = eng + ground + shake + warn + whistle;
            let mut l = mono + wl * wind_gain;
            let mut r = mono + wr * wind_gain;
            l = self.inl.run(l, a_in) * inside + l * (1.0 - inside);
            r = self.inr.run(r, a_in) * inside + r * (1.0 - inside);
            let a_far = coef(dist_fc, fs);
            let (fl, fr) = (self.dl.run(l, a_far), self.dr.run(r, a_far));
            l = fl * (1.0 - inside) + l * inside;
            r = fr * (1.0 - inside) + r * inside;
            // slow drift out (no sound at 0 Hz), then the cues, then a gentle limiter
            l -= self.hp_l.run(l, a_hp);
            r -= self.hp_r.run(r, a_hp);
            frame[0] = ((l + cues) * g_master * 0.85).tanh();
            if frame.len() > 1 { frame[1] = ((r + cues) * g_master * 0.85).tanh(); }
        }
    }
}

// ------------------------------------------------------------------------------------------------------------------
// the game side

/// What the engine of each plane sounds like: cylinders and propeller blades
pub fn engine_kind(plane_id: &str) -> (u32, u32) {
    match plane_id {
        "aero" => (6, 3),
        _ => (4, 2),
    }
}

struct Shared {
    params: Mutex<Params>,
    rx: Mutex<mpsc::Receiver<Cue>>,
}

pub struct Audio {
    shared: Arc<Shared>,
    tx: mpsc::Sender<Cue>,
    /// false when there is no sound card or sound system
    pub working: Arc<std::sync::atomic::AtomicBool>,
}

impl Audio {
    pub fn start() -> Audio {
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(Shared { params: Mutex::new(Params { active: false, ..Params::default() }), rx: Mutex::new(rx) });
        let working = Arc::new(std::sync::atomic::AtomicBool::new(false));
        backend::start(shared.clone(), working.clone());
        Audio { shared, tx, working }
    }
    pub fn off() -> Audio {
        let (tx, rx) = mpsc::channel();
        Audio { shared: Arc::new(Shared { params: Mutex::new(Params::default()), rx: Mutex::new(rx) }), tx, working: Arc::new(std::sync::atomic::AtomicBool::new(false)) }
    }
    pub fn set(&self, p: Params) {
        if let Ok(mut g) = self.shared.params.lock() { *g = p; }
    }
    pub fn cue(&self, c: Cue) {
        let _ = self.tx.send(c);
    }
    pub fn is_working(&self) -> bool { self.working.load(std::sync::atomic::Ordering::Relaxed) }
}

/// next stretch of sound for a backend: takes the newest settings and any new cues
fn fill(synth: &mut Synth, shared: &Shared, last: &mut Params, out: &mut [f32]) {
    if let Ok(g) = shared.params.try_lock() { *last = *g; }
    if let Ok(rx) = shared.rx.try_lock() { while let Ok(c) = rx.try_recv() { synth.cue(c); } }
    synth.render(last, out);
}

// ------------------------------------------------------------------------------------------------------------------
// wav files and a demo, for tests and for hearing the sound without playing

pub fn wav_bytes(samples: &[f32], rate: u32) -> Vec<u8> {
    let mut b = Vec::with_capacity(44 + samples.len() * 2);
    let data = (samples.len() * 2) as u32;
    b.extend_from_slice(b"RIFF"); b.extend_from_slice(&(36 + data).to_le_bytes()); b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes()); b.extend_from_slice(&1u16.to_le_bytes()); b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&rate.to_le_bytes()); b.extend_from_slice(&(rate * 4).to_le_bytes()); b.extend_from_slice(&4u16.to_le_bytes()); b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data"); b.extend_from_slice(&data.to_le_bytes());
    for s in samples { b.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()); }
    b
}

/// A 50 second scripted flight for listening: a propeller plane takes off, climbs, flies past, stalls and lands; then a jet
/// takes off, with its gear and flaps, and lands with reverse thrust. Returns the settings at time `t` and the cues that start then.
pub fn demo(t: f32) -> (Params, Vec<Cue>) {
    let mut p = Params::default();
    let mut cues = Vec::new();
    let ramp = |a: f32, b: f32, t0: f32, t1: f32| a + (b - a) * ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
    if t < 25.0 {
        p.cylinders = 4; p.blades = 2;
        // 0-2 idle, 2-8 take-off roll, 8-9 lift off, 9-15 climb (cockpit), 15-19 fly-by (outside), 19-21 stall, 21-25 landing and roll-out
        let (rpm, load, gs, ias, ground) = if t < 2.0 { (850.0, 0.0, 0.0, 0.0, true) }
            else if t < 8.0 { (ramp(850.0, 2650.0, 2.0, 3.5), 1.0, ramp(0.0, 33.0, 2.0, 8.0), ramp(0.0, 33.0, 2.0, 8.0), true) }
            else if t < 21.0 { (2500.0, 0.85, 45.0, 45.0, false) }
            else if t < 22.5 { (ramp(2500.0, 1100.0, 21.0, 22.0), 0.1, 38.0, 38.0, false) }
            else { (900.0, 0.0, ramp(30.0, 0.0, 22.5, 25.0), ramp(30.0, 0.0, 22.5, 25.0), true) };
        p.rev_hz = rpm / 60.0; p.load = load; p.gs = gs; p.ias = ias; p.on_ground = ground;
        p.inside = !(15.0..19.0).contains(&t);
        if (15.0..19.0).contains(&t) { p.distance = 40.0 + ((t - 17.0).abs() * 60.0).powf(1.2) * 0.5; p.radial = ramp(-55.0, 55.0, 15.0, 19.0); }
        p.stall_warn = (19.0..21.0).contains(&t);
        p.buffet = if p.stall_warn { 0.7 } else { 0.0 };
        p.brake = if t > 23.0 { 0.8 } else { 0.0 };
        p.gust = 0.3;
        if (t - 22.4).abs() < 0.01 { cues.push(Cue::Touchdown(220.0)); }
        if (t - 8.5).abs() < 0.01 { cues.push(Cue::Chime); }
    } else {
        let t = t - 25.0;
        p.jet = true; p.inside = true;
        let (n1, gs, ias, ground, reverse) = if t < 3.0 { (0.25, 0.0, 0.0, true, false) }
            else if t < 11.0 { (ramp(0.25, 1.0, 3.0, 7.0), ramp(0.0, 80.0, 3.0, 11.0), ramp(0.0, 80.0, 3.0, 11.0), true, false) }
            else if t < 22.0 { (0.9, 130.0, 130.0, false, false) }
            else { (ramp(0.4, 0.8, 22.0, 24.0), ramp(70.0, 5.0, 22.0, 25.0), ramp(70.0, 5.0, 22.0, 25.0), true, t > 22.4) };
        p.n1 = n1; p.load = n1; p.gs = gs; p.ias = ias; p.on_ground = ground; p.reverse = reverse;
        p.motors = if (13.0..16.0).contains(&t) || (18.0..20.0).contains(&t) { 1.0 } else { 0.0 };
        p.drag_bits = if t > 18.0 { 0.8 } else { 0.0 };
        p.brake = if t > 23.0 { 0.9 } else { 0.0 };
        p.gust = 0.2;
        if (t - 22.4).abs() < 0.01 { cues.push(Cue::Touchdown(380.0)); }
        if (t - 16.0).abs() < 0.01 { cues.push(Cue::Thunk); }
        if (t - 19.5).abs() < 0.01 { cues.push(Cue::Click); }
        if (t - 5.0).abs() < 0.01 { cues.push(Cue::ApOff); }
    }
    (p, cues)
}

/// renders `demo` to samples
pub fn render_demo(rate: f32, seconds: f32) -> Vec<f32> {
    let mut s = Synth::new(rate);
    let block = 480usize;
    let mut out = vec![0.0f32; block * 2];
    let mut all = Vec::new();
    let mut t = 0.0f32;
    let mut sent: Vec<u32> = Vec::new();
    while t < seconds {
        let (p, cues) = demo(t);
        for c in cues {
            let key = (t * 100.0) as u32;
            if !sent.contains(&key) { sent.push(key); s.cue(c); }
        }
        s.render(&p, &mut out);
        all.extend_from_slice(&out);
        t += block as f32 / rate;
    }
    all
}

/// plays the demo through the sound card (--sound-test)
pub fn play_demo() {
    let audio = Audio::start();
    std::thread::sleep(std::time::Duration::from_millis(600));
    let start = std::time::Instant::now();
    let mut sent: Vec<u32> = Vec::new();
    loop {
        let t = start.elapsed().as_secs_f32();
        if t > 50.0 { break; }
        let (p, cues) = demo(t);
        audio.set(p);
        for c in cues {
            let key = (t * 100.0) as u32;
            if !sent.contains(&key) { sent.push(key); audio.cue(c); }
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    if !audio.is_working() { eprintln!("no sound system found"); }
}

// ------------------------------------------------------------------------------------------------------------------
// sound card backends

#[cfg(windows)]
mod backend {
    use super::*;
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{FromSample, Sample, SampleFormat, SizedSample};
    use std::sync::atomic::{AtomicBool, Ordering};

    pub fn start(shared: Arc<Shared>, working: Arc<AtomicBool>) {
        // the stream lives on its own thread (it is not allowed to move between threads)
        let _ = std::thread::Builder::new().name("audio".into()).spawn(move || {
            let host = cpal::default_host();
            let Some(device) = host.default_output_device() else { crate::diag::log("sound: no output device"); return; };
            let Ok(config) = device.default_output_config() else { crate::diag::log("sound: no output format"); return; };
            let format = config.sample_format();
            let cfg: cpal::StreamConfig = config.into();
            crate::diag::log(&format!("sound: {} Hz, {} channels, {format:?}", cfg.sample_rate, cfg.channels));
            let result = match format {
                SampleFormat::F32 => run::<f32>(&device, cfg, shared),
                SampleFormat::I16 => run::<i16>(&device, cfg, shared),
                SampleFormat::U16 => run::<u16>(&device, cfg, shared),
                SampleFormat::I32 => run::<i32>(&device, cfg, shared),
                other => { crate::diag::log(&format!("sound: format {other:?} not supported")); return; }
            };
            match result {
                Ok(stream) => { working.store(true, Ordering::Relaxed); loop { std::thread::sleep(std::time::Duration::from_secs(3600)); let _ = &stream; } }
                Err(e) => crate::diag::log(&format!("sound: could not start ({e})")),
            }
        });
    }

    fn run<T>(device: &cpal::Device, cfg: cpal::StreamConfig, shared: Arc<Shared>) -> Result<cpal::Stream, Box<dyn std::error::Error>>
    where T: SizedSample + FromSample<f32> {
        let channels = cfg.channels as usize;
        let mut synth = Synth::new(cfg.sample_rate as f32);
        let mut last = Params { active: false, ..Params::default() };
        let mut scratch: Vec<f32> = Vec::new();
        let stream = device.build_output_stream(
            cfg,
            move |data: &mut [T], _| {
                let frames = data.len() / channels.max(1);
                scratch.resize(frames * 2, 0.0);
                fill(&mut synth, &shared, &mut last, &mut scratch);
                for (i, frame) in data.chunks_mut(channels.max(1)).enumerate() {
                    let (l, r) = (scratch[i * 2], scratch[i * 2 + 1]);
                    for (c, s) in frame.iter_mut().enumerate() {
                        *s = T::from_sample(if channels == 1 { (l + r) * 0.5 } else if c == 0 { l } else if c == 1 { r } else { 0.0 });
                    }
                }
            },
            |e| crate::diag::log(&format!("sound: {e}")),
            None,
        )?;
        stream.play()?;
        Ok(stream)
    }
    #[allow(dead_code)]
    fn _unused<T: Sample>() {}
}

#[cfg(target_os = "linux")]
mod backend {
    use super::*;
    use std::ffi::{c_char, c_int, c_void, CString};
    use std::sync::atomic::{AtomicBool, Ordering};

    #[repr(C)]
    struct SampleSpec { format: c_int, rate: u32, channels: u8 }
    #[repr(C)]
    struct BufferAttr { maxlength: u32, tlength: u32, prebuf: u32, minreq: u32, fragsize: u32 }

    type NewFn = unsafe extern "C" fn(*const c_char, *const c_char, c_int, *const c_char, *const c_char, *const SampleSpec, *const c_void, *const BufferAttr, *mut c_int) -> *mut c_void;
    type WriteFn = unsafe extern "C" fn(*mut c_void, *const c_void, usize, *mut c_int) -> c_int;
    type FreeFn = unsafe extern "C" fn(*mut c_void);

    const RATE: u32 = 48_000;
    const BLOCK: usize = 960; // 20 ms

    pub fn start(shared: Arc<Shared>, working: Arc<AtomicBool>) {
        let _ = std::thread::Builder::new().name("audio".into()).spawn(move || {
            if let Err(e) = run(shared, working) { crate::diag::log(&format!("sound: {e}")); }
        });
    }

    fn run(shared: Arc<Shared>, working: Arc<AtomicBool>) -> Result<(), String> {
        unsafe {
            // PulseAudio (also what PipeWire answers to on the Steam Deck), loaded now so nothing has to be installed to build or run
            let lib = ["libpulse-simple.so.0", "libpulse-simple.so"].iter().find_map(|n| libloading::Library::new(n).ok()).ok_or("no PulseAudio library on this system")?;
            let pa_new: libloading::Symbol<NewFn> = lib.get(b"pa_simple_new\0").map_err(|e| e.to_string())?;
            let pa_write: libloading::Symbol<WriteFn> = lib.get(b"pa_simple_write\0").map_err(|e| e.to_string())?;
            let pa_free: libloading::Symbol<FreeFn> = lib.get(b"pa_simple_free\0").map_err(|e| e.to_string())?;
            let spec = SampleSpec { format: 3 /* PA_SAMPLE_S16LE */, rate: RATE, channels: 2 };
            // a short buffer so the sound follows the plane closely (about 80 ms)
            let attr = BufferAttr { maxlength: u32::MAX, tlength: (RATE as usize * 4 * 80 / 1000) as u32, prebuf: u32::MAX, minreq: u32::MAX, fragsize: u32::MAX };
            let name = CString::new("Flying Simulator").unwrap();
            let stream_name = CString::new("flight").unwrap();
            let mut err: c_int = 0;
            let s = pa_new(std::ptr::null(), name.as_ptr(), 1 /* playback */, std::ptr::null(), stream_name.as_ptr(), &spec, std::ptr::null(), &attr, &mut err);
            if s.is_null() { return Err(format!("could not open the sound output (PulseAudio error {err})")); }
            crate::diag::log("sound: PulseAudio, 48000 Hz, stereo");
            working.store(true, Ordering::Relaxed);
            let mut synth = Synth::new(RATE as f32);
            let mut last = Params { active: false, ..Params::default() };
            let mut buf = vec![0.0f32; BLOCK * 2];
            let mut pcm = vec![0i16; BLOCK * 2];
            loop {
                fill(&mut synth, &shared, &mut last, &mut buf);
                for (o, i) in pcm.iter_mut().zip(buf.iter()) { *o = (i.clamp(-1.0, 1.0) * 32767.0) as i16; }
                if pa_write(s, pcm.as_ptr() as *const c_void, pcm.len() * 2, &mut err) < 0 {
                    working.store(false, Ordering::Relaxed);
                    pa_free(s);
                    return Err(format!("sound output stopped (PulseAudio error {err})"));
                }
            }
        }
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod backend {
    use super::*;
    pub fn start(_: Arc<Shared>, _: Arc<std::sync::atomic::AtomicBool>) {}
}

// ------------------------------------------------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn render(p: &Params, seconds: f32, cues: &[Cue]) -> Vec<f32> {
        let mut s = Synth::new(48_000.0);
        for c in cues { s.cue(*c); }
        let mut out = vec![0.0; (48_000.0 * seconds) as usize * 2];
        // twice, so the smoothing has settled; measure the second half
        let half = out.len() / 2;
        let (a, b) = out.split_at_mut(half);
        s.render(p, a);
        s.render(p, b);
        b.to_vec()
    }
    fn rms(x: &[f32]) -> f32 { (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt() }
    /// power of the left channel at one frequency
    fn power_at(x: &[f32], hz: f32) -> f32 {
        let (mut re, mut im) = (0.0f64, 0.0f64);
        let n = x.len() / 2;
        for i in 0..n {
            let ph = std::f64::consts::TAU * hz as f64 * i as f64 / 48_000.0;
            re += x[i * 2] as f64 * ph.cos(); im += x[i * 2] as f64 * ph.sin();
        }
        ((re * re + im * im) / (n as f64 * n as f64)) as f32
    }
    fn prop(rev: f32, load: f32) -> Params { Params { rev_hz: rev, load, ias: 40.0, on_ground: false, inside: true, ..Params::default() } }

    #[test]
    fn silent_when_nothing_is_going_on() {
        let x = render(&Params { engine_on: false, ..Params::default() }, 1.0, &[]);
        assert!(rms(&x) < 0.001, "{}", rms(&x));
        let m = render(&Params { active: false, ..prop(40.0, 1.0) }, 1.0, &[]);
        assert!(rms(&m) < 0.001, "silent in the menu: {}", rms(&m));
    }

    #[test]
    fn every_sample_is_a_real_number_inside_the_range() {
        let all = render_demo(48_000.0, 50.0);
        assert!(all.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
        assert!(rms(&all) > 0.02, "the demo should be audible: {}", rms(&all));
        assert!(all.iter().fold(0.0f32, |m, v| m.max(v.abs())) < 0.99, "it must not clip hard");
    }

    #[test]
    fn engine_note_follows_the_engine_speed() {
        // 4 cylinders: two firings per turn. 40 turns a second is 80 Hz; 30 turns a second is 60 Hz.
        let fast = render(&prop(40.0, 0.8), 1.5, &[]);
        let slow = render(&prop(30.0, 0.8), 1.5, &[]);
        assert!(power_at(&fast, 80.0) > 8.0 * power_at(&fast, 60.0), "fast engine");
        assert!(power_at(&slow, 60.0) > 8.0 * power_at(&slow, 80.0), "slow engine");
    }

    #[test]
    fn more_throttle_is_louder_and_a_jet_spools_up() {
        assert!(rms(&render(&prop(40.0, 1.0), 1.0, &[])) > 1.3 * rms(&render(&prop(40.0, 0.0), 1.0, &[])));
        let jet = |n1: f32| Params { jet: true, n1, load: n1, inside: true, ..Params::default() };
        let (idle, full) = (render(&jet(0.25), 1.0, &[]), render(&jet(1.0), 1.0, &[]));
        assert!(rms(&full) > 2.0 * rms(&idle), "{} vs {}", rms(&full), rms(&idle));
        // the compressor whine rises with the core speed
        assert!(power_at(&full, 6900.0) + power_at(&full, 6900.0 * 1.011) > 2.0 * (power_at(&idle, 6900.0) + power_at(&idle, 6900.0 * 1.011)));
    }

    #[test]
    fn wind_grows_with_speed_and_wheels_only_roll_on_the_ground() {
        let air = |ias: f32| Params { engine_on: false, ias, on_ground: false, inside: true, ..Params::default() };
        assert!(rms(&render(&air(90.0), 1.0, &[])) > 3.0 * rms(&render(&air(30.0), 1.0, &[])));
        let ground = Params { engine_on: false, gs: 30.0, on_ground: true, inside: true, ..Params::default() };
        let flying = Params { on_ground: false, ..ground };
        assert!(rms(&render(&ground, 1.0, &[])) > 3.0 * rms(&render(&flying, 1.0, &[])) );
    }

    #[test]
    fn stall_horn_is_a_tone_near_1050_hz() {
        let p = Params { engine_on: false, stall_warn: true, inside: true, on_ground: false, ias: 25.0, ..Params::default() };
        let x = render(&p, 1.0, &[]);
        assert!(power_at(&x, 1050.0) > 20.0 * power_at(&x, 1500.0));
    }

    #[test]
    fn events_make_a_sound_and_then_end() {
        let quiet = Params { engine_on: false, ..Params::default() };
        for cue in [Cue::Touchdown(300.0), Cue::Scrape, Cue::Crash, Cue::Chime, Cue::Thunk, Cue::Click, Cue::ApOff] {
            let mut s = Synth::new(48_000.0);
            s.render(&quiet, &mut vec![0.0; 48_000]); // let the volume settle first
            s.cue(cue);
            let mut out = vec![0.0; 48_000 * 2 / 2];
            s.render(&quiet, &mut out);
            let peak = out.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!(peak > 0.02, "{cue:?} should be heard: peak {peak}");
            let mut tail = vec![0.0; 48_000 * 2 * 6];
            s.render(&quiet, &mut tail);
            let end = &tail[tail.len() - 4800..];
            assert!(rms(end) < 0.001, "{cue:?} should be over after a few seconds");
            assert!(s.voices.is_empty());
        }
    }

    #[test]
    fn a_hard_landing_is_louder_than_a_soft_one() {
        let quiet = Params { engine_on: false, ..Params::default() };
        let thud = |fpm: f32| { let mut s = Synth::new(48_000.0); s.render(&quiet, &mut vec![0.0; 48_000]); s.cue(Cue::Touchdown(fpm)); let mut o = vec![0.0; 48_000]; s.render(&quiet, &mut o); rms(&o) };
        assert!(thud(700.0) > 1.4 * thud(60.0));
    }

    #[test]
    fn flying_past_bends_the_pitch() {
        // moving away is lower, coming closer is higher (Doppler)
        let near = |radial: f32| Params { radial, distance: 40.0, inside: false, ..prop(40.0, 0.8) };
        let away = render(&near(60.0), 1.5, &[]);
        let toward = render(&near(-60.0), 1.5, &[]);
        let f = |x: &[f32]| (60..110).map(|h| (h, power_at(x, h as f32))).fold((0, 0.0), |m, v| if v.1 > m.1 { v } else { m }).0;
        assert!(f(&toward) > f(&away) + 8, "toward {} away {}", f(&toward), f(&away));
    }

    #[test]
    fn far_away_is_quieter_than_close() {
        let at = |d: f32| rms(&render(&Params { distance: d, inside: false, ..prop(40.0, 0.8) }, 1.0, &[]));
        assert!(at(20.0) > 2.0 * at(300.0));
    }

    #[test]
    fn wav_file_has_a_valid_header() {
        let w = wav_bytes(&[0.0, 0.5, -0.5, 1.0], 48_000);
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(&w[8..16], b"WAVEfmt ");
        assert_eq!(w.len(), 44 + 8);
    }
}
