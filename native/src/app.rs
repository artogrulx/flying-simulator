use crate::airports::{Airport, Airports};
use crate::autopilot::Autopilot;
use crate::geo::*;
use crate::hud::{self, HudInfo};
use crate::input::{Action, InputState, Nav};
use crate::physics::{Aircraft, Controls, Env, Event, Surface};
use crate::planes::{self, PlaneDef};
use crate::render::{PlaneInst, Renderer, SceneCallback, SceneInput};
use crate::settings::Settings;
use crate::terrain::{Key, Terrain, World};
use crate::update::{self, State as UpState, Updater};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, RichText, Stroke};
use eframe::egui_wgpu;
use glam::{DMat3, DQuat, DVec3};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, PartialEq)]
pub enum Screen { Menu, Fly, Pause, Down }
#[derive(Clone, Copy, PartialEq)]
pub enum StartKind { Runway, Air, Final }
#[derive(Clone, Copy, PartialEq)]
pub enum Mode { Free, Landing }

#[derive(Default, Clone)]
pub struct Args {
    pub shot: Option<String>, pub after: u64, pub airport: Option<String>, pub plane: Option<usize>, pub hour: Option<f64>, pub view: Option<usize>,
    pub start: Option<String>, pub size: Option<(f32, f32)>, pub wait_tiles: bool, pub menu: bool, pub selftest: bool, pub quality: Option<u8>, pub script: Option<String>, pub fullscreen: bool, pub sound_wav: Option<String>, pub sound_test: bool,
}

pub struct App {
    terrain: Arc<Mutex<Terrain>>, airports: Arc<Airports>, world: World,
    defs: Vec<PlaneDef>, sel_plane: usize,
    plane: Aircraft, frame: Frame,
    screen: Screen, mode: Mode, start: StartKind,
    settings: Settings, input: InputState, ap: Autopilot, updater: Updater,
    search: String, sel_airport: usize, sel_end: usize, sel_rw: usize,
    view: usize, look: (f64, f64), cam_pos: DVec3, cam_hdg: f64, cam_pitch: f64, tower: Option<DVec3>, orbit: f64,
    time: f64, fps: f64, prop_angle: f64, toast: Option<(String, f64)>, down_text: String, landed: Option<String>,
    args: Args, frames: u64, shot_done: bool, quit: bool, gpu: String, last_leaves: Vec<Key>, threshold_t: f64,
    day: f64, started_at: f64, shot_flag: Arc<std::sync::atomic::AtomicBool>, next_check: f64,
    steam: crate::steam::Steam, ach: crate::achievements::Achievements,
    audio: crate::audio::Audio, audio_on: bool, last_dist: f32, radial: f32, gear_moving: bool, was_ap: bool, last_flap_idx: usize,
    menu_row: usize, down_since: f64, pad: Option<String>, big_airports: Vec<usize>, applied_fullscreen: bool,
}

fn today() -> f64 {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    // day of the year from days since 1970 (good enough for the sun's height)
    let days = (secs / 86400) as i64;
    let (mut y, mut d) = (1970i64, days);
    loop { let len = if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 366 } else { 365 }; if d < len { break; } d -= len; y += 1; }
    d as f64 + 1.0
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, args: Args) -> App {
        let mut settings = Settings::load();
        if let Some(q) = args.quality { settings.quality = q; }
        if let Some(h) = args.hour { settings.hour = h; }
        let airports = Arc::new(Airports::load());
        let terrain = Arc::new(Mutex::new(Terrain::new(8)));
        let rs = cc.wgpu_render_state.as_ref().expect("a graphics card with DirectX 12 or Vulkan is needed");
        let info = rs.adapter.get_info();
        let gpu = format!("{} ({:?})", info.name, info.backend);
        crate::diag::log(&format!("graphics: {gpu}, driver {} {}", info.driver, info.driver_info));
        let renderer = Renderer::new(rs, terrain.clone(), airports.clone());
        rs.renderer.write().callback_resources.insert(renderer);
        let defs = planes::all();
        let world = World { terrain: terrain.clone(), airports: airports.clone() };
        let ident = args.airport.clone().unwrap_or_else(|| settings.airport.clone());
        let sel_airport = airports.list.iter().position(|a| a.ident.eq_ignore_ascii_case(&ident)).or_else(|| airports.list.iter().position(|a| a.ident == "LSZH")).unwrap_or(0);
        let sel_plane = args.plane.unwrap_or(settings.plane).min(defs.len() - 1);
        let mut input = InputState::new();
        input.trigger_layout = settings.trigger_layout; input.invert_pitch = settings.invert_pitch;
        let auto = settings.auto_update;
        let steam = if (args.selftest || args.shot.is_some()) && std::env::var_os("FLYSIM_STEAM_INIT").is_none() { crate::steam::Steam::start_offline() } else { crate::steam::Steam::start() };
        if steam.on_deck || args.fullscreen { settings.fullscreen = true; }
        let ach = crate::achievements::Achievements::new(settings.unlocked.clone(), settings.flown.clone(), settings.landed_at.clone(), defs.len());
        // the airports a controller steps through: the large ones, by city
        let mut big_airports: Vec<usize> = airports.list.iter().enumerate().filter(|(_, a)| a.large && !a.runways.is_empty()).map(|(i, _)| i).collect();
        big_airports.sort_by(|a, b| airports.list[*a].city.cmp(&airports.list[*b].city).then(airports.list[*a].ident.cmp(&airports.list[*b].ident)));
        let audio_on = !(args.selftest || args.shot.is_some()) || std::env::var_os("FLYSIM_AUDIO").is_some();
        let audio = if audio_on { crate::audio::Audio::start() } else { crate::audio::Audio::off() };
        let mut app = App {
            terrain, airports, world, plane: Aircraft::new(defs[sel_plane].clone()), frame: Frame::new(47.0, 8.0), defs, sel_plane,
            screen: Screen::Menu, mode: Mode::Free, start: StartKind::Runway, settings, input, ap: Autopilot::default(), updater: Updater::new(auto && !args.selftest && args.shot.is_none()),
            search: String::new(), sel_airport, sel_end: 0, sel_rw: 0, view: args.view.unwrap_or(0), look: (0.0, 0.0), cam_pos: DVec3::ZERO, cam_hdg: 0.0, cam_pitch: 0.0, tower: None, orbit: 0.0,
            time: 0.0, fps: 60.0, prop_angle: 0.0, toast: None, down_text: String::new(), landed: None, args: args.clone(), frames: 0, shot_done: false, quit: false, gpu,
            last_leaves: vec![], threshold_t: 0.0, day: today(), started_at: 0.0, shot_flag: Arc::new(std::sync::atomic::AtomicBool::new(false)), next_check: 3.0 * 3600.0,
            steam, ach, audio, audio_on, last_dist: 0.0, radial: 0.0, gear_moving: false, was_ap: false, last_flap_idx: 0, menu_row: 7, down_since: 0.0, pad: None, big_airports, applied_fullscreen: args.fullscreen,
        };
        app.longest_runway();
        app.place(match args.start.as_deref() { Some("air") => StartKind::Air, Some("final") => StartKind::Final, _ => StartKind::Runway });
        if args.shot.is_some() && !args.menu { app.screen = Screen::Fly; app.set_free_start(); }
        app.style(&cc.egui_ctx);
        app
    }

    fn style(&self, ctx: &egui::Context) {
        let mut v = egui::Visuals::dark();
        v.window_corner_radius = 12.0.into();
        v.widgets.noninteractive.corner_radius = 8.0.into(); v.widgets.inactive.corner_radius = 8.0.into(); v.widgets.hovered.corner_radius = 8.0.into(); v.widgets.active.corner_radius = 8.0.into();
        v.selection.bg_fill = Color32::from_rgb(40, 120, 220);
        v.window_fill = Color32::from_rgba_unmultiplied(14, 20, 30, 235);
        v.panel_fill = Color32::from_rgba_unmultiplied(10, 16, 26, 210);
        ctx.set_visuals(v);
        let mut st = (*ctx.global_style()).clone();
        st.spacing.item_spacing = vec2(8.0, 7.0); st.spacing.button_padding = vec2(12.0, 6.0);
        ctx.set_global_style(st);
    }

    fn set_free_start(&mut self) { self.mode = Mode::Free; }

    fn airport(&self) -> &Airport { &self.airports.list[self.sel_airport] }
    fn longest_runway(&mut self) {
        let a = &self.airports.list[self.sel_airport];
        self.sel_rw = a.runways.iter().enumerate().max_by(|x, y| x.1.len.partial_cmp(&y.1.len).unwrap()).map(|r| r.0).unwrap_or(0);
        self.sel_end = 0;
    }

    /// put a fresh plane at the chosen airport
    pub fn place(&mut self, kind: StartKind) {
        self.start = kind;
        self.ach.new_flight();
        let def = self.defs[self.sel_plane].clone();
        let (rw_len, hdg1, along_thr, sign);
        let (lat, lon, elev, hdg, alt, v, gamma_deg);
        {
            let ap = &self.airports.list[self.sel_airport];
            let rw = &ap.runways[self.sel_rw.min(ap.runways.len() - 1)];
            rw_len = rw.len; hdg1 = rw.hdg1;
            sign = if self.sel_end == 0 { 1.0 } else { -1.0 }; // +1: traveling toward end 2
            along_thr = -sign * rw_len / 2.0;
            hdg = if self.sel_end == 0 { hdg1 } else { wrap360(hdg1 + 180.0) };
            elev = rw.elev;
            match kind {
                StartKind::Runway => { let (a, b) = rw.point_at(along_thr + sign * 35.0, 0.0); lat = a; lon = b; alt = 0.0; v = 0.0; gamma_deg = 0.0; }
                StartKind::Air => {
                    let (a, b) = rw.point_at(0.0, 0.0); lat = a; lon = b;
                    alt = if def.engine == planes::Engine::Jet { 2500.0 } else { 900.0 };
                    v = (def.vcruise.min(def.vno) * if def.engine == planes::Engine::Jet && alt < 3500.0 { 0.62 } else { 0.85 }).max(1.3 * def.vs1) / KT; gamma_deg = 0.0;
                }
                StartKind::Final => {
                    let d = 7500.0;
                    let (a, b) = rw.point_at(along_thr - sign * d, 0.0); lat = a; lon = b;
                    alt = (d + 300.0) * (3.0 * DEG).tan(); v = def.vapp * 1.05 / KT; gamma_deg = -3.0;
                }
            }
        }
        let mut p = Aircraft::new(def.clone());
        p.env = Env { wind_speed: self.settings.wind_kt / KT, wind_dir: self.settings.wind_dir, gust: 0.25, turb: self.settings.turbulence };
        self.frame = Frame::new(lat, lon);
        let h = elev + alt;
        match kind {
            StartKind::Runway => {
                let gh = self.world.ground(lat, lon).h;
                p.pos = DVec3::new(0.0, gh - def.main[1] - def.compress * 0.9, 0.0);
                p.set_heading(hdg, 0.0, 0.0);
                p.thr = 0.0; p.park = true; p.flap_idx = def.takeoff_flaps; p.flap = def.flaps[def.takeoff_flaps]; p.on_ground = true; p.settle_engine();
                p.d.alt = gh;
            }
            _ => {
                if def.gear_retract { let down = kind == StartKind::Final; p.gear = if down { 1.0 } else { 0.0 }; p.gear_cmd = p.gear; }
                if kind == StartKind::Final { p.flap_idx = def.approach_flaps; p.flap = def.flaps[def.approach_flaps]; }
                p.d.alt = h;
                let (alpha, thr, trim) = p.trim_for(v, gamma_deg, h);
                p.pos = DVec3::new(0.0, h, 0.0);
                p.set_heading(hdg, alpha * RAD + gamma_deg, 0.0);
                let hr = hdg * DEG; let g = gamma_deg * DEG;
                p.vel = DVec3::new(hr.sin() * g.cos(), g.sin(), -hr.cos() * g.cos()) * v + p.env.wind_at(h, alt.max(30.0), 0.0);
                p.thr = thr; p.trim = trim; p.on_ground = false; p.air_time = 10.0; p.settle_engine();
            }
        }
        self.plane = p;
        self.plane.sense(&self.frame, &self.world);
        self.plane.simulate(0.0, Controls::default(), &self.frame, &self.world);
        self.ap = Autopilot::default();
        self.landed = None; self.tower = None; self.look = (0.0, 0.0);
        self.cam_hdg = hdg; self.cam_pitch = 0.0;
        self.cam_pos = self.plane.pos;
        self.started_at = self.time;
    }

    fn sun(&self) -> DVec3 {
        let (lat, _, _) = self.frame.to_geo(self.plane.pos);
        let dec = 23.44 * DEG * ((360.0 / 365.0 * (self.day - 81.0)) * DEG).sin();
        let ha = (self.settings.hour - 12.0) * 15.0 * DEG;
        let la = lat * DEG;
        let sin_el = la.sin() * dec.sin() + la.cos() * dec.cos() * ha.cos();
        let el = sin_el.clamp(-1.0, 1.0).asin();
        let north = dec.sin() * la.cos() - dec.cos() * la.sin() * ha.cos();
        let east = -dec.cos() * ha.sin();
        let az = east.atan2(north);
        DVec3::new(el.cos() * az.sin(), el.sin(), -el.cos() * az.cos())
    }

    fn rebase(&mut self) {
        let old = self.frame;
        if let Some(nf) = self.plane.rebase(&old, 6000.0) {
            let mv = |p: DVec3| nf.to_local(old.to_ecef(p));
            self.cam_pos = mv(self.cam_pos);
            if let Some(t) = self.tower { self.tower = Some(mv(t)); }
            self.frame = nf;
        }
    }

    fn act(&mut self, a: Action) {
        let d = self.defs[self.sel_plane].clone();
        let p = &mut self.plane;
        match a {
            Action::Gear => if d.gear_retract && !p.on_ground { p.gear_cmd = if p.gear_cmd > 0.5 { 0.0 } else { 1.0 }; } else if d.gear_retract { self.toast("The gear stays down on the ground", 2.0); },
            Action::FlapsUp => p.flap_idx = p.flap_idx.saturating_sub(1),
            Action::FlapsDown => p.flap_idx = (p.flap_idx + 1).min(d.flaps.len() - 1),
            Action::FlapsSet(i) => p.flap_idx = i.min(d.flaps.len() - 1),
            Action::Spoilers => if d.has_spoilers { if p.armed && !p.on_ground { p.spoiler_cmd = if p.spoiler_cmd > 0.5 { 0.0 } else { 1.0 }; } else { p.armed = !p.armed; p.spoiler_cmd = 0.0; } },
            Action::Park => p.park = !p.park,
            Action::Ap => { if self.ap.on { self.ap.on = false; self.toast("Autopilot off", 1.5); } else if !p.on_ground { self.ap.engage(p); self.toast("Autopilot on: holding heading, altitude and speed", 2.5); } },
            Action::Lights => p.lights = !p.lights,
            Action::View(v) => { if v >= 100 { self.view = (v - 100) as usize; } else { self.view = ((self.view as i32 + v).rem_euclid(4)) as usize; } self.tower = None; }
            Action::Pause => { if self.screen == Screen::Fly { self.screen = Screen::Pause; } else if self.screen == Screen::Pause { self.screen = Screen::Fly; } }
            Action::Restart => { let k = self.start; self.place(k); self.screen = Screen::Fly; }
            Action::Engine => { p.engine_on = !p.engine_on; }
            Action::Reverse => if d.has_reverse { p.reverse = !p.reverse; },
        }
    }
    fn toast(&mut self, s: &str, secs: f64) { self.toast = Some((s.to_string(), self.time + secs)); }

    fn step_game(&mut self, dt: f64, ctx: &egui::Context) {
        let typing = ctx.egui_wants_keyboard_input();
        let mut inp = self.input.poll(ctx, dt, typing);
        self.pad = inp.pad.clone();
        if self.args.script.is_some() && self.screen == Screen::Fly { self.scripted(&mut inp); }
        for a in &inp.actions { self.act(*a); }
        // pause and crash windows with a controller: A = go on, Y = start again, X = menu
        let ready = self.time - self.down_since > 1.0;
        if self.screen == Screen::Pause || (self.screen == Screen::Down && ready) {
            for n in &inp.nav {
                match n {
                    Nav::Accept if self.screen == Screen::Pause => self.screen = Screen::Fly,
                    Nav::Accept | Nav::Y => { let k = self.start; self.place(k); self.screen = Screen::Fly; break; }
                    Nav::X => { self.screen = Screen::Menu; self.place(StartKind::Runway); break; }
                    _ => {}
                }
            }
        }
        if self.screen != Screen::Fly { return; }
        let p = &mut self.plane;
        if let Some(t) = inp.throttle_set { p.thr = t; self.ap.int_thr_hint(t); }
        let (mut e, mut a) = (inp.e, inp.a);
        if self.ap.on {
            // the keys move the autopilot's targets
            self.ap.hdg = wrap360(self.ap.hdg + a * 14.0 * dt);
            self.ap.alt += -e * 9.0 * dt * 3.0;
            self.ap.speed = (self.ap.speed + inp.throttle_step * 14.0 * dt).clamp(p.def.vs1 / KT * 1.2, p.def.vne / KT);
            let (ce, ca) = self.ap.step(p, dt);
            e = ce; a = ca;
        } else {
            p.thr = (p.thr + inp.throttle_step * dt).clamp(0.0, 1.0);
        }
        p.trim = (p.trim + inp.trim * dt).clamp(-1.0, 1.0);
        p.brake = if inp.brake { 1.0 } else { 0.0 };
        let mut stick = p.stick(e, a);
        stick.r = inp.r;
        p.simulate(dt, stick, &self.frame, &self.world);
        self.look.0 += inp.look.0 as f64 * dt * 2.0; self.look.1 += inp.look.1 as f64 * dt * 1.5;
        if !self.ap.on && self.plane.on_ground { self.ap.on = false; }
        for ev in std::mem::take(&mut self.plane.events) {
            match ev {
                Event::Touchdown { vs, bank, speed, .. } => {
                    let fpm = -vs * FPM;
                    let grade = if fpm < 150.0 { "Smooth landing" } else if fpm < 300.0 { "Good landing" } else if fpm < 500.0 { "Firm landing" } else { "Hard landing" };
                    let (la, lo, _) = self.frame.to_geo(self.plane.pos);
                    let mut where_ = String::new();
                    if let Some(rw) = self.airports.runway_at(la, lo) {
                        let (al, cr) = rw.local(la, lo);
                        let past = (al + rw.len / 2.0 * if (wrap180(self.plane.d.hdg - rw.hdg1)).abs() < 90.0 { 1.0 } else { -1.0 }) * if (wrap180(self.plane.d.hdg - rw.hdg1)).abs() < 90.0 { 1.0 } else { -1.0 };
                        where_ = format!(" · {:.0} m off the centreline · {:.0} m past the threshold", cr.abs(), past);
                    }
                    let mut on_rwy = None;
                    if let Some(rw) = self.airports.runway_at(la, lo) {
                        let (al, cr) = rw.local(la, lo);
                        let fwd = (wrap180(self.plane.d.hdg - rw.hdg1)).abs() < 90.0;
                        on_rwy = Some((cr, (al + rw.len / 2.0 * if fwd { 1.0 } else { -1.0 }) * if fwd { 1.0 } else { -1.0 }));
                    }
                    let ident = self.airports.list[self.sel_airport].ident.clone();
                    self.audio.cue(crate::audio::Cue::Touchdown(fpm as f32));
                    self.ach.touchdown(fpm, on_rwy, crate::achievements::is_night(self.settings.hour), &ident);
                    let msg = format!("{grade}: {fpm:.0} fpm, {:.0}° bank, {:.0} kt{where_}", bank.abs(), speed * KT);
                    self.landed = Some(msg.clone());
                    self.toast = Some((msg, self.time + 7.0));
                }
                Event::Crash(why) => { self.audio.cue(crate::audio::Cue::Crash); self.down_text = why; self.screen = Screen::Down; self.down_since = self.time; }
                Event::Scrape => { self.audio.cue(crate::audio::Cue::Scrape); self.toast("Scraping along the ground", 1.5) }
            }
        }
        let d = &self.plane.d;
        self.ach.tick(self.sel_plane, self.plane.on_ground, d.agl, d.gs, d.alt * FT, dt);
        self.deliver_achievements();
        self.rebase();
    }

    /// new achievements: a message on screen, the settings file, and Steam
    /// full screen, interface size (bigger on the Steam Deck's small screen), F11 / Alt+Enter
    fn window_options(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.key_pressed(egui::Key::F11) || (i.modifiers.alt && i.key_pressed(egui::Key::Enter))) { self.settings.fullscreen = !self.settings.fullscreen; }
        if self.settings.fullscreen != self.applied_fullscreen {
            self.applied_fullscreen = self.settings.fullscreen;
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.settings.fullscreen));
        }
        let z = self.settings.ui_scale.clamp(0.7, 2.0) * if self.steam.on_deck { 1.2 } else { 1.0 };
        if (ctx.zoom_factor() - z).abs() > 0.001 { ctx.set_zoom_factor(z); }
    }

    /// tell the sound maker what is going on
    fn update_audio(&mut self, cam: DVec3, dt: f64) {
        if !self.audio_on { return; }
        let p = &self.plane;
        let d = &p.d;
        let dist = (cam - p.pos).length() as f32;
        if self.last_dist > 0.0 && dt > 0.0 { self.radial += (((dist - self.last_dist) / dt as f32) - self.radial) * 0.2; }
        self.last_dist = dist;
        let (cylinders, blades) = crate::audio::engine_kind(p.def.id);
        let jet = p.def.engine == planes::Engine::Jet;
        let flap_max = p.def.flaps.iter().cloned().fold(0.01, f64::max);
        let flap_target = p.def.flaps.get(p.flap_idx).copied().unwrap_or(0.0);
        let moving = (p.gear > 0.001 && p.gear < 0.999) || (p.flap - flap_target).abs() > 0.01;
        // the gear reaching the end of its travel
        let gear_moving = p.gear > 0.001 && p.gear < 0.999;
        if self.gear_moving && !gear_moving { self.audio.cue(crate::audio::Cue::Thunk); }
        self.gear_moving = gear_moving;
        if p.flap_idx != self.last_flap_idx { self.audio.cue(crate::audio::Cue::Click); self.last_flap_idx = p.flap_idx; }
        if self.was_ap && !self.ap.on && self.screen == Screen::Fly { self.audio.cue(crate::audio::Cue::ApOff); }
        self.was_ap = self.ap.on;
        self.audio.set(crate::audio::Params {
            master: self.settings.volume.clamp(0.0, 1.0),
            active: self.screen == Screen::Fly || self.screen == Screen::Down,
            inside: self.view == 1,
            jet, cylinders, blades,
            engine_on: p.engine_on && p.crashed.is_none(),
            rev_hz: (p.rpm / 60.0) as f32,
            n1: (p.n1 / 100.0) as f32,
            load: p.thr as f32,
            reverse: p.reverse,
            ias: d.ias as f32, gs: d.gs as f32,
            on_ground: p.on_ground,
            brake: p.brake as f32,
            stall_warn: p.stall_warn,
            overspeed: d.ias * KT > p.def.vne * 0.98,
            buffet: p.buffet as f32,
            motors: if moving { 1.0 } else { 0.0 },
            drag_bits: ((p.gear as f32) * 0.5 + (p.flap / flap_max) as f32 * 0.5).clamp(0.0, 1.0),
            gust: self.settings.turbulence as f32,
            distance: dist, radial: self.radial,
        });
    }

    fn deliver_achievements(&mut self) {
        let new = self.ach.take_new();
        if new.is_empty() { return; }
        for d in &new {
            self.toast(&format!("Achievement: {} — {}", d.title, d.text), 6.0);
            self.audio.cue(crate::audio::Cue::Chime);
            self.steam.unlock(d.id);
        }
        self.settings.unlocked = self.ach.done.clone();
        self.settings.flown = self.ach.flown().to_vec();
        self.settings.landed_at = self.ach.airports().to_vec();
        self.settings.save();
    }

    /// a pilot made of code, for testing the whole game loop without anyone at the keys: takes off and climbs
    fn scripted(&mut self, inp: &mut crate::input::Input) {
        if self.time - self.started_at < 0.3 { inp.throttle_set = Some(1.0); self.plane.park = false; }
        let p = &self.plane;
        let (ias, agl) = (p.d.ias * KT, p.d.agl);
        let rot = ias > p.def.vr * 0.98 || !p.on_ground;
        if rot { inp.e = clamp((9.0 - p.d.pitch) * 0.05, -0.3, 0.5); inp.a = clamp(-p.d.bank * 0.03, -0.3, 0.3); }
        else { inp.r = clamp((self.frame.to_geo(p.pos).1 * 0.0) - 0.0, -1.0, 1.0); }
        if agl > 25.0 && p.def.gear_retract && p.gear_cmd > 0.5 { inp.actions.push(Action::Gear); }
        if agl > 120.0 && p.flap_idx > 0 { inp.actions.push(Action::FlapsUp); }
    }

    // ---------------- camera ----------------
    fn camera(&mut self, dt: f64, ctx: &egui::Context) -> (DVec3, DVec3, DVec3, f64) {
        let p = &self.plane;
        let q = p.quat;
        let def = &p.def;
        let fov = self.settings.fov * DEG;
        // drag with the mouse to look around
        let drag = ctx.input(|i| if i.pointer.primary_down() && !ctx.egui_wants_pointer_input() { i.pointer.delta() } else { egui::Vec2::ZERO });
        self.look.0 += drag.x as f64 * 0.006; self.look.1 = (self.look.1 + drag.y as f64 * 0.005).clamp(-1.2, 1.2);
        if drag == egui::Vec2::ZERO && ctx.input(|i| !i.pointer.primary_down()) { let k = (-dt * 1.2).exp(); if self.view != 2 { self.look.0 *= k; self.look.1 *= k; } }
        match self.view {
            1 => {
                let eye = p.pos + q * DVec3::from(def.eye);
                let lq = q * DQuat::from_rotation_y(-self.look.0) * DQuat::from_rotation_x(-self.look.1);
                (eye, lq * DVec3::new(0.0, 0.0, -1.0), lq * DVec3::Y, fov * 1.05)
            }
            3 => {
                // a camera on the ground that the plane flies past
                let need = match self.tower { None => true, Some(t) => (t - p.pos).length() > 1100.0 };
                if need {
                    let f = DVec3::new((p.d.track * DEG).sin(), 0.0, -(p.d.track * DEG).cos());
                    let side = DVec3::new(-f.z, 0.0, f.x);
                    let mut pos = p.pos + f * (p.d.gs.max(25.0) * 7.0).min(700.0) + side * if p.d.agl < 250.0 { 90.0 } else { 60.0 + p.def.len * 2.0 };
                    pos.y = if p.d.agl < 250.0 { p.pos.y - p.d.agl + 6.0 } else { p.pos.y - 12.0 };
                    self.tower = Some(pos);
                }
                let t = self.tower.unwrap();
                let look = (p.pos - t).normalize();
                (t, look, DVec3::Y, fov * 0.55)
            }
            v => {
                // chase (0) or orbit (2)
                let dist = def.len * 1.25 + 5.0 + if def.engine == planes::Engine::Jet { 2.0 } else { 0.0 };
                let (yaw, pitch);
                if v == 0 {
                    let k = 1.0 - (-dt * 3.2).exp();
                    self.cam_hdg += wrap180(p.d.hdg - self.cam_hdg) * k;
                    self.cam_pitch += (p.d.pitch * 0.5 - self.cam_pitch) * k;
                    yaw = self.cam_hdg * DEG + self.look.0; pitch = self.cam_pitch * DEG + self.look.1 + 0.12;
                } else {
                    self.orbit += dt * 0.12;
                    yaw = self.orbit + self.look.0 + p.d.hdg * DEG + 2.4; pitch = 0.18 + self.look.1;
                }
                let dirq = DQuat::from_euler(glam::EulerRot::YXZ, -yaw, pitch, 0.0);
                let behind = dirq * DVec3::new(0.0, 0.0, dist);
                let mut pos = p.pos + behind;
                pos.y += def.len * 0.05;
                let target = p.pos + DVec3::new(0.0, def.rad_y(), 0.0);
                // stay out of the ground
                let (_, _, alt) = self.frame.to_geo(pos);
                let gh = self.world.ground(self.frame.to_geo(pos).0, self.frame.to_geo(pos).1).h;
                if alt - gh < 2.5 { pos.y += 2.5 - (alt - gh); }
                let look = (target - pos).normalize();
                self.cam_pos = pos;
                (pos, look, DVec3::Y, fov)
            }
        }
    }

    fn update_terrain(&mut self, cam: DVec3, zmax: u8) -> Vec<Key> {
        let (lat, lon, alt) = self.frame.to_geo(cam);
        let (plat, plon, _) = self.frame.to_geo(self.plane.pos);
        let mut t = self.terrain.lock().unwrap();
        t.poll();
        t.request_base(lat, lon);
        let mut leaves = vec![];
        t.select(lat, lon, alt.max(2.0), zmax, &mut leaves);
        let cam_e = self.frame.to_ecef(cam);
        leaves.sort_by(|a, b| {
            let da = (ecef(a.centre().0, a.centre().1, 0.0) - cam_e).length();
            let db = (ecef(b.centre().0, b.centre().1, 0.0) - cam_e).length();
            da.partial_cmp(&db).unwrap()
        });
        for k in leaves.iter().take(160) { t.request(*k, false); }
        t.request(Key::at(plat, plon, crate::terrain::DEM_MAX_Z), true);
        leaves
    }

    // ---------------- user interface ----------------
    fn menu_ui(&mut self, root: &mut egui::Ui) {
        let mut start: Option<StartKind> = None;
        let mut changed_airport = false;
        let mut changed_plane = false;
        egui::Panel::left("menu").exact_size(430.0).frame(egui::Frame::NONE.fill(Color32::from_rgba_unmultiplied(8, 13, 22, 225)).inner_margin(egui::Margin::same(22))).show(root, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.label(RichText::new("FLYING SIMULATOR").size(30.0).strong().color(Color32::from_rgb(235, 245, 255)));
                ui.label(RichText::new(format!("{} · version {}", if crate::steam::ENABLED { "Steam" } else if cfg!(feature = "itch") { "itch.io" } else if cfg!(feature = "deb") { "Linux package" } else if cfg!(windows) { "Native for Windows" } else { "Native" }, update::VERSION)).size(12.0).color(Color32::from_rgb(130, 160, 190)));
                ui.add_space(8.0);
                if self.pad.is_some() || self.steam.on_deck { self.pad_card(ui); }
                ui.label(RichText::new("AIRCRAFT").size(12.0).strong().color(Color32::from_rgb(110, 170, 230)));
                for i in 0..self.defs.len() {
                    let d = &self.defs[i];
                    let sel = i == self.sel_plane;
                    let r = ui.add_sized([ui.available_width(), 54.0], egui::Button::new(RichText::new(format!("{}\n{}", d.name, d.kind)).size(14.0)).selected(sel).fill(if sel { Color32::from_rgb(28, 70, 120) } else { Color32::from_rgba_unmultiplied(255, 255, 255, 10) }));
                    if r.clicked() { self.sel_plane = i; changed_plane = true; }
                    if sel { ui.label(RichText::new(d.desc).size(12.0).color(Color32::from_rgb(170, 190, 210))); }
                }
                ui.add_space(6.0);
                ui.label(RichText::new("AIRPORT").size(12.0).strong().color(Color32::from_rgb(110, 170, 230)));
                let ap = self.airport();
                ui.label(RichText::new(format!("{}  {}", ap.ident, ap.name)).size(15.0).strong());
                ui.label(RichText::new(format!("{} · {}", ap.city, ap.cc)).size(12.0).color(Color32::from_rgb(150, 170, 190)));
                let r = ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search: Zurich, JFK, Heathrow…").desired_width(f32::INFINITY));
                let _ = r;
                if !self.search.trim().is_empty() {
                    let hits: Vec<usize> = self.airports.search(&self.search, 7).iter().map(|a| self.airports.list.iter().position(|x| std::ptr::eq(x, *a)).unwrap()).collect();
                    for i in hits {
                        let a = &self.airports.list[i];
                        if ui.add(egui::Button::new(format!("{}  {} — {}", a.ident, a.name, a.city)).frame(false)).clicked() { self.sel_airport = i; self.search.clear(); changed_airport = true; break; }
                    }
                }
                let rws: Vec<String> = { let a = self.airport(); a.runways.iter().map(|r| format!("{}/{}  {:.0} m", r.id1, r.id2, r.len)).collect() };
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("rw").selected_text(rws.get(self.sel_rw).cloned().unwrap_or_default()).show_ui(ui, |ui| {
                        for (i, n) in rws.iter().enumerate() { if ui.selectable_value(&mut self.sel_rw, i, n).changed() { changed_airport = true; } }
                    });
                    let (id1, id2) = { let a = self.airport(); let r = &a.runways[self.sel_rw.min(a.runways.len() - 1)]; (r.id1.clone(), r.id2.clone()) };
                    if ui.selectable_value(&mut self.sel_end, 0, format!("Runway {id1}")).changed() { changed_airport = true; }
                    if ui.selectable_value(&mut self.sel_end, 1, format!("Runway {id2}")).changed() { changed_airport = true; }
                });
                ui.add_space(6.0);
                ui.label(RichText::new("WORLD").size(12.0).strong().color(Color32::from_rgb(110, 170, 230)));
                ui.add(egui::Slider::new(&mut self.settings.hour, 0.0..=24.0).text("Time of day (h)"));
                ui.add(egui::Slider::new(&mut self.settings.wind_kt, 0.0..=40.0).text("Wind (kt)"));
                ui.add(egui::Slider::new(&mut self.settings.wind_dir, 0.0..=359.0).text("Wind from (°)"));
                ui.add(egui::Slider::new(&mut self.settings.turbulence, 0.0..=1.0).text("Turbulence"));
                ui.add(egui::Slider::new(&mut self.settings.visibility_km, 4.0..=120.0).text("Visibility (km)"));
                ui.add_space(6.0);
                ui.label(RichText::new("GRAPHICS").size(12.0).strong().color(Color32::from_rgb(110, 170, 230)));
                ui.horizontal(|ui| { for (i, n) in ["Low", "Medium", "High", "Ultra"].iter().enumerate() { ui.selectable_value(&mut self.settings.quality, i as u8, *n); } });
                ui.add(egui::Slider::new(&mut self.settings.ui_scale, 0.8..=1.6).text("Interface size"));
                ui.add(egui::Slider::new(&mut self.settings.volume, 0.0..=1.0).text("Sound volume"));
                if self.audio_on && self.time > 4.0 && !self.audio.is_working() { ui.label(RichText::new("No sound output was found, so the game is silent.").size(11.0).color(Color32::from_rgb(230, 150, 120))); }
                ui.checkbox(&mut self.settings.fullscreen, "Full screen (F11)");
                ui.label(RichText::new(format!("Graphics card: {}", self.gpu)).size(11.0).color(Color32::from_rgb(130, 150, 170)));
                ui.add_space(10.0);
                ui.label(RichText::new("START").size(12.0).strong().color(Color32::from_rgb(110, 170, 230)));
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.mode, Mode::Free, "Free flight");
                    ui.selectable_value(&mut self.mode, Mode::Landing, "Landing challenge");
                });
                let big = |t: &str| egui::Button::new(RichText::new(t).size(16.0).strong()).fill(Color32::from_rgb(30, 120, 220)).min_size(vec2(ui.available_width(), 42.0));
                if ui.add(big(if self.mode == Mode::Landing { "FLY THE APPROACH" } else { "FLY — ON THE RUNWAY" })).clicked() { start = Some(if self.mode == Mode::Landing { StartKind::Final } else { StartKind::Runway }); }
                if self.mode == Mode::Free {
                    ui.horizontal(|ui| {
                        if ui.button("In the air").clicked() { start = Some(StartKind::Air); }
                        if ui.button("On final approach").clicked() { start = Some(StartKind::Final); }
                    });
                }
                ui.add_space(10.0);
                egui::CollapsingHeader::new(RichText::new(format!("ACHIEVEMENTS  {}/{}", self.ach.done.len(), crate::achievements::ALL.len())).size(12.0).strong().color(Color32::from_rgb(110, 170, 230))).show(ui, |ui| {
                    for d in crate::achievements::ALL.iter() {
                        let got = self.ach.has(d.id);
                        ui.label(RichText::new(format!("{} {} — {}", if got { "[x]" } else { "[ ]" }, d.title, d.text)).size(12.0).color(if got { Color32::from_rgb(255, 215, 110) } else { Color32::from_rgb(130, 150, 170) }));
                    }
                });
                ui.add_space(6.0);
                self.update_ui(ui);
                ui.add_space(6.0);
                ui.label(RichText::new("Keys: W/S pitch · A/D roll · Q/E rudder · F1–F4 or +/- throttle · G gear · [ ] flaps · B brake · Z autopilot · C view · Esc pause. A game controller works too (R2 throttle up, L2 down).").size(11.0).color(Color32::from_rgb(140, 160, 180)));
                ui.label(RichText::new("Photos: Sentinel-2 cloudless (s2maps.eu) by EOX IT Services GmbH, contains modified Copernicus Sentinel data. Heights: AWS Terrain Tiles. Airports: OurAirports.").size(10.0).color(Color32::from_rgb(110, 130, 150)));
            });
        });
        if changed_airport || changed_plane { self.longest_runway_if(changed_airport && self.search.is_empty() && false); let k = self.start; self.place(if k == StartKind::Final && self.mode == Mode::Free { StartKind::Runway } else { StartKind::Runway }); }
        if let Some(k) = start { self.begin(k); }
    }

    /// leave the menu and fly
    fn begin(&mut self, k: StartKind) {
        self.settings.airport = self.airport().ident.clone(); self.settings.plane = self.sel_plane;
        self.settings.save();
        self.place(k); self.screen = Screen::Fly;
        let text = format!("Flying the {} from {}", self.defs[self.sel_plane].name, self.airport().name);
        self.steam.presence(&text);
        if self.plane.on_ground { self.toast("Release the parking brake (Shift+B), push the throttle up (F4) and roll", 6.0); }
    }

    /// the menu with only a controller: up/down choose a row, left/right change it, A (or Start) flies
    fn menu_nav(&mut self, nav: &[Nav]) -> Option<StartKind> {
        const ROWS: usize = 8;
        let mut go = None;
        let mut replace = false;
        for n in nav {
            match n {
                Nav::Up => self.menu_row = (self.menu_row + ROWS - 1) % ROWS,
                Nav::Down => self.menu_row = (self.menu_row + 1) % ROWS,
                Nav::Left | Nav::Right => {
                    let d: i32 = if *n == Nav::Right { 1 } else { -1 };
                    match self.menu_row {
                        0 => { self.sel_plane = (self.sel_plane as i32 + d).rem_euclid(self.defs.len() as i32) as usize; replace = true; }
                        1 => {
                            let at = self.big_airports.iter().position(|i| *i == self.sel_airport);
                            let n = self.big_airports.len() as i32;
                            if n > 0 {
                                let next = match at { Some(p) => (p as i32 + d).rem_euclid(n) as usize, None => if d > 0 { 0 } else { n as usize - 1 } };
                                self.sel_airport = self.big_airports[next];
                                self.longest_runway(); self.sel_end = 0; replace = true;
                            }
                        }
                        2 => {
                            let rws = self.airport().runways.len() as i32;
                            let cur = self.sel_rw.min(rws as usize - 1) as i32 * 2 + self.sel_end as i32;
                            let next = (cur + d).rem_euclid(rws * 2);
                            self.sel_rw = (next / 2) as usize; self.sel_end = (next % 2) as usize; replace = true;
                        }
                        3 => self.settings.hour = (self.settings.hour + 0.5 * d as f64).rem_euclid(24.0),
                        4 => self.settings.wind_kt = (self.settings.wind_kt + 2.0 * d as f64).clamp(0.0, 40.0),
                        5 => self.settings.quality = (self.settings.quality as i32 + d).clamp(0, 3) as u8,
                        6 => self.mode = if self.mode == Mode::Free { Mode::Landing } else { Mode::Free },
                        _ => {}
                    }
                }
                Nav::Accept | Nav::Start => go = Some(if self.mode == Mode::Landing { StartKind::Final } else { StartKind::Runway }),
                Nav::Y => go = Some(StartKind::Air),
                Nav::X => go = Some(StartKind::Final),
                Nav::Back => {}
            }
        }
        if replace { self.place(StartKind::Runway); }
        go
    }

    /// the controller's list at the top of the menu (shown when a controller or a Steam Deck is there)
    fn pad_card(&self, ui: &mut egui::Ui) {
        let ap = self.airport();
        let rw = &ap.runways[self.sel_rw.min(ap.runways.len() - 1)];
        let end = if self.sel_end == 0 { &rw.id1 } else { &rw.id2 };
        let rows = [
            ("Aircraft", self.defs[self.sel_plane].name.to_string()),
            ("Airport", format!("{}  {}", ap.ident, ap.city)),
            ("Runway", format!("{end}  ({:.0} m)", rw.len)),
            ("Time of day", format!("{:02}:{:02}", self.settings.hour as u32 % 24, ((self.settings.hour.fract()) * 60.0).round() as u32 % 60)),
            ("Wind", format!("{:.0} kt", self.settings.wind_kt)),
            ("Graphics", ["Low", "Medium", "High", "Ultra"][self.settings.quality as usize].to_string()),
            ("Mode", if self.mode == Mode::Free { "Free flight" } else { "Landing challenge" }.to_string()),
            ("", if self.mode == Mode::Landing { "FLY THE APPROACH" } else { "FLY" }.to_string()),
        ];
        egui::Frame::NONE.fill(Color32::from_rgba_unmultiplied(20, 40, 70, 200)).corner_radius(8.0).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
            for (i, (k, v)) in rows.iter().enumerate() {
                let on = i == self.menu_row;
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), egui::Sense::hover());
                if on { ui.painter().rect_filled(rect, 6.0, Color32::from_rgb(30, 110, 210)); }
                let col = if on { Color32::WHITE } else { Color32::from_rgb(190, 205, 220) };
                if k.is_empty() { ui.painter().text(rect.center(), Align2::CENTER_CENTER, v, egui::FontId::proportional(17.0), col); continue; }
                ui.painter().text(rect.left_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, *k, egui::FontId::proportional(13.0), if on { Color32::from_rgb(220, 235, 255) } else { Color32::from_rgb(120, 150, 180) });
                let txt = if on && i < 7 { format!("<   {v}   >") } else { v.clone() };
                ui.painter().text(rect.right_center() - vec2(10.0, 0.0), Align2::RIGHT_CENTER, txt, egui::FontId::proportional(16.0), col);
            }
            ui.add_space(4.0);
            ui.label(RichText::new("D-pad up/down: choose   left/right: change   A: fly   Y: in the air   X: on final").size(12.0).color(Color32::from_rgb(150, 175, 200)));
        });
        ui.add_space(8.0);
    }
    fn longest_runway_if(&mut self, _b: bool) {}

    fn update_ui(&mut self, ui: &mut egui::Ui) {
        if crate::steam::ENABLED {
            let t = if self.steam.active() { "Steam keeps the game up to date" } else { "Steam is not running: no achievements on Steam this time" };
            ui.label(RichText::new(t).size(12.0).color(Color32::from_rgb(150, 170, 190)));
            return;
        }
        if cfg!(feature = "itch") {
            ui.label(RichText::new("The itch.io app keeps the game up to date (or download the new version from the game's page)").size(12.0).color(Color32::from_rgb(150, 170, 190)));
            return;
        }
        if cfg!(feature = "deb") {
            ui.label(RichText::new("Updates come as a newer .deb package from the game's page").size(12.0).color(Color32::from_rgb(150, 170, 190)));
            return;
        }
        let st = self.updater.get();
        let (txt, col) = match &st {
            UpState::Off => ("Automatic updates are off".to_string(), Color32::GRAY),
            UpState::Idle | UpState::Checking => ("Looking for updates…".to_string(), Color32::from_rgb(150, 170, 190)),
            UpState::UpToDate => ("Up to date".to_string(), Color32::from_rgb(120, 220, 150)),
            UpState::Downloading(a, b) => (format!("Downloading an update… {:.0}%", if *b > 0 { *a as f64 / *b as f64 * 100.0 } else { 0.0 }), Color32::from_rgb(120, 190, 255)),
            UpState::Ready(_, v) => (format!("Version {v} is ready"), Color32::from_rgb(255, 210, 90)),
            UpState::Failed(e) => (format!("Update check: {e}"), Color32::from_rgb(230, 150, 120)),
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(txt).size(12.0).color(col));
            if let UpState::Ready(..) = st { if ui.button("Restart and update").clicked() { if self.updater.install(true) { self.settings.save(); self.quit = true; } } }
            if matches!(st, UpState::UpToDate | UpState::Failed(_) | UpState::Idle) && ui.small_button("Check now").clicked() { *self.updater.state.lock().unwrap() = UpState::Idle; self.updater.check(); }
        });
        ui.checkbox(&mut self.settings.auto_update, "Check for updates by itself");
    }

    fn pause_ui(&mut self, ctx: &egui::Context) {
        egui::Window::new("Paused").anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).collapsible(false).resizable(false).title_bar(false).show(ctx, |ui| {
            ui.set_min_width(300.0);
            ui.label(RichText::new("PAUSED").size(24.0).strong());
            let b = |t: &str| egui::Button::new(RichText::new(t).size(15.0)).min_size(vec2(280.0, 36.0));
            if ui.add(b("Resume")).clicked() { self.screen = Screen::Fly; }
            if self.pad.is_some() || self.steam.on_deck { ui.label(RichText::new("Controller:  A resume · Y restart · X menu").size(12.0).color(Color32::from_rgb(150, 175, 200))); }
            if ui.add(b("Restart the flight")).clicked() { let k = self.start; self.place(k); self.screen = Screen::Fly; }
            if ui.add(b("Back to the menu")).clicked() { self.screen = Screen::Menu; let k = StartKind::Runway; self.place(k); }
            ui.separator();
            ui.horizontal(|ui| { for (i, n) in ["Low", "Medium", "High", "Ultra"].iter().enumerate() { ui.selectable_value(&mut self.settings.quality, i as u8, *n); } });
            ui.add(egui::Slider::new(&mut self.settings.fov, 45.0..=100.0).text("Field of view"));
            ui.add(egui::Slider::new(&mut self.settings.volume, 0.0..=1.0).text("Sound volume"));
            if ui.checkbox(&mut self.settings.invert_pitch, "Invert pitch").changed() { self.input.invert_pitch = self.settings.invert_pitch; }
            if ui.checkbox(&mut self.settings.trigger_layout, "Triggers = throttle, bumpers = rudder").changed() { self.input.trigger_layout = self.settings.trigger_layout; }
            self.update_ui(ui);
            if ui.add(b("Quit")).clicked() { self.settings.save(); self.quit = true; }
        });
    }

    fn down_ui(&mut self, ctx: &egui::Context) {
        egui::Window::new("Down").anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).collapsible(false).resizable(false).title_bar(false).show(ctx, |ui| {
            ui.set_min_width(360.0);
            ui.label(RichText::new("CRASHED").size(26.0).strong().color(Color32::from_rgb(255, 110, 100)));
            ui.label(RichText::new(&self.down_text).size(15.0));
            ui.add_space(8.0);
            if self.pad.is_some() || self.steam.on_deck { ui.label(RichText::new("Controller:  A or Y try again · X menu").size(12.0).color(Color32::from_rgb(150, 175, 200))); }
            let b = |t: &str| egui::Button::new(RichText::new(t).size(15.0)).min_size(vec2(340.0, 36.0));
            if ui.add(b("Try again")).clicked() { let k = self.start; self.place(k); self.screen = Screen::Fly; }
            if ui.add(b("Back to the menu")).clicked() { self.screen = Screen::Menu; self.place(StartKind::Runway); }
        });
    }
}

trait RadY { fn rad_y(&self) -> f64; }
impl RadY for PlaneDef { fn rad_y(&self) -> f64 { self.model.rad * 0.4 } }
impl Autopilot { pub fn int_thr_hint(&mut self, _t: f64) {} }

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let dt = ctx.input(|i| i.stable_dt as f64).clamp(0.001, 0.05);
        self.time += dt; self.frames += 1;
        self.fps += (1.0 / dt - self.fps) * 0.05;
        if std::env::var_os("FLYSIM_DEBUG").is_some() && self.frames % 5 == 0 { eprintln!("frame {} dt {:.3} leaves {} pending {} | ias {:.0} vs {:.0} pitch {:.1} aoa {:.1} thr {:.2} n1 {:.0} flap {:.0} gear {:.2} trim {:.2} agl {:.0} spoil {:.2} ctl {:?}", self.frames, dt, self.last_leaves.len(), self.terrain.lock().unwrap().pending(), self.plane.d.ias * KT, self.plane.d.vs * FPM, self.plane.d.pitch, self.plane.d.aoa, self.plane.thr, self.plane.n1, self.plane.flap, self.plane.gear, self.plane.trim, self.plane.d.agl, self.plane.spoiler, self.plane.ctl); }
        if self.args.selftest { if self.frames > 5 { self.quit = true; } }
        if self.screen == Screen::Fly || self.screen == Screen::Pause || self.screen == Screen::Down { self.step_game(if self.screen == Screen::Fly { dt } else { 0.0 }, &ctx); } else {
            let inp = self.input.poll(&ctx, dt, true);
            self.pad = inp.pad.clone();
            let mut nav = inp.nav.clone();
            // a test that presses the controller's buttons: plane, airport, runway, wind, then A
            if self.args.script.as_deref() == Some("menunav") {
                use Nav::*;
                if self.frames == 5 { nav.extend([Up, Up, Up, Up, Up, Up, Up, Right, Down, Right, Right, Right, Down, Right, Down, Down, Right, Right]); }
                if self.frames == 20 { nav.push(Accept); }
            }
            if self.screen == Screen::Menu { if let Some(k) = self.menu_nav(&nav) { self.begin(k); } }
            if std::env::var_os("FLYSIM_DEBUG").is_some() && self.frames == 19 { eprintln!("menu: row {} plane {} airport {} rw {} end {} wind {}", self.menu_row, self.defs[self.sel_plane].name, self.airport().ident, self.sel_rw, self.sel_end, self.settings.wind_kt); }
        }
        self.steam.pump(dt);
        self.window_options(&ctx);

        // the camera: in the menu the plane waits on the runway while the camera circles it
        if self.screen == Screen::Menu { self.view = 2; self.orbit += dt * 0.05; }
        let (cpos, cfwd, cup, fov) = self.camera(dt, &ctx);
        self.update_audio(cpos, dt);
        let (scale, msaa, zmax) = self.settings.gfx();
        let leaves = self.update_terrain(cpos, zmax);
        self.last_leaves = leaves.clone();
        let sun = self.sun();
        let rect = ui.max_rect();
        let ppp = ctx.pixels_per_point();
        let size = [(rect.width() * ppp).max(2.0) as u32, (rect.height() * ppp).max(2.0) as u32];
        let p = &self.plane;
        let rpm = if p.def.engine == planes::Engine::Prop { p.rpm } else { 0.0 };
        self.prop_angle = (self.prop_angle + rpm / 60.0 * std::f64::consts::TAU * dt) % std::f64::consts::TAU;
        let blur = smooth(500.0, 1500.0, rpm) as f32;
        let mut planes_v = vec![];
        if self.view != 1 || self.screen == Screen::Menu {
            planes_v.push(PlaneInst { plane: self.sel_plane, pos: p.pos, quat: p.quat, gear: if p.gear > 0.5 { 1.0 } else { 0.0 }, prop_angle: self.prop_angle as f32, blur, tint: [1.0; 3] });
        }
        let agl = p.d.agl.max(0.0);
        let shadow = if agl < 900.0 {
            let ground = p.pos - DVec3::new(0.0, agl, 0.0);
            let off = if sun.y > 0.1 { DVec3::new(-sun.x, 0.0, -sun.z) / sun.y * agl } else { DVec3::ZERO };
            let off = if off.length() > agl * 2.5 { off.normalize() * agl * 2.5 } else { off };
            let k = (0.55 * smooth(0.0, 14.0, sun.y.asin() * RAD) * (1.0 - smooth(100.0, 900.0, agl))) as f32;
            Some((ground + off + DVec3::new(0.0, 0.0, 0.0), (p.d.hdg) * DEG, p.def.b * 0.55, k))
        } else { None };
        let input = SceneInput {
            frame: self.frame, cam_pos: cpos, cam_fwd: cfwd, cam_up: cup, fov_y: fov, cam_geo: self.frame.to_geo(cpos), size, scale, msaa,
            sun_local: sun, visibility: self.settings.visibility_km * 1000.0, time: self.time as f32, tiles: leaves, planes: planes_v, shadow,
        };
        let cb = egui_wgpu::Callback::new_paint_callback(rect, SceneCallback { input: Mutex::new(Some(input)) });
        ui.painter().add(cb);

        // ---- the HUD and menus
        match self.screen {
            Screen::Menu => self.menu_ui(ui),
            _ => {
                let near = self.nearest_runway();
                let ap = self.airports.list.iter().min_by(|a, b| { let d = |x: &Airport| dist(self.plane.d.lat, self.plane.d.lon, x.lat, x.lon); d(a).partial_cmp(&d(b)).unwrap() });
                let nearest = ap.map(|a| (format!("{} {}", a.ident, a.name), dist(self.plane.d.lat, self.plane.d.lon, a.lat, a.lon), bearing(self.plane.d.lat, self.plane.d.lon, a.lat, a.lon)));
                let info = HudInfo { p: &self.plane, ap_on: self.ap.on, ap_hdg: self.ap.hdg, ap_alt: self.ap.alt, ap_spd: self.ap.speed, cockpit: self.view == 1, cam: (cfwd, cup, fov), time: self.time, nearest, rwy: near };
                if self.view == 1 {
                    // a simple dashboard along the bottom so the cockpit feels closed in
                    let p = ui.painter_at(rect);
                    p.rect_filled(egui::Rect::from_min_max(pos2(rect.left(), rect.bottom() - rect.height() * 0.045), rect.max), 0.0, Color32::from_rgba_unmultiplied(12, 14, 18, 235));
                    p.line_segment([pos2(rect.left(), rect.bottom() - rect.height() * 0.045), pos2(rect.right(), rect.bottom() - rect.height() * 0.045)], Stroke::new(3.0, Color32::from_rgb(40, 44, 52)));
                }
                hud::draw(ui, rect, &info);
                if let Some((t, until)) = &self.toast {
                    if self.time < *until {
                        let a = ((until - self.time) * 2.0).clamp(0.0, 1.0) as f32;
                        let c = pos2(rect.center().x, rect.bottom() - 110.0);
                        let g = ui.painter().layout(t.clone(), FontId::proportional(16.0), Color32::from_white_alpha((255.0 * a) as u8), rect.width() * 0.7);
                        let r = egui::Rect::from_center_size(c, g.size() + vec2(28.0, 16.0));
                        ui.painter().rect_filled(r, 10.0, Color32::from_black_alpha((170.0 * a) as u8));
                        ui.painter().galley(r.center() - g.size() / 2.0, g, Color32::WHITE);
                    }
                }
                let (nsat, npend) = { let t = self.terrain.lock().unwrap(); (t.sat.len(), t.pending()) };
                text_small(ui, rect, &format!("{:.0} fps   {}   tiles {}/{}   loading {}", self.fps, self.gpu, self.last_leaves.len(), nsat, npend));
                if self.screen == Screen::Pause { self.pause_ui(&ctx); }
                if self.screen == Screen::Down { self.down_ui(&ctx); }
            }
        }
        ctx.request_repaint();

        // ---- test screenshots
        if let Some(path) = self.args.shot.clone() {
            let ready = { let t = self.terrain.lock().unwrap(); t.pending() == 0 || !self.args.wait_tiles };
            let after = self.args.after.max(3);
            if !self.shot_done && self.frames >= after && (ready || self.frames > after + 2400) && self.frames % 10 == 0 {
                let done = self.shot_flag.clone();
                eprintln!("frame {}: asking for the screenshot", self.frames);
                ctx.request_screenshot(move |img| { eprintln!("screenshot received {:?}", img.size()); save_png(&path, &img); done.store(true, std::sync::atomic::Ordering::SeqCst); });
                self.shot_done = true;
            }
            if self.shot_flag.load(std::sync::atomic::Ordering::SeqCst) { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
        }
        // a new version is looked for every few hours while the game is open, and put in when it is closed
        if self.settings.auto_update && self.time > self.next_check { self.next_check = self.time + 3.0 * 3600.0; self.updater.check(); }
        if ctx.input(|i| i.viewport().close_requested()) {
            self.settings.save();
            if self.settings.auto_update { self.updater.install(false); }
        }
        if self.quit { self.settings.save(); ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
    }
}

impl App {
    /// the runway nearest the plane, within a few km: name, distance, bearing
    fn nearest_runway(&self) -> Option<(String, f64, f64)> {
        let (la, lo) = (self.plane.d.lat, self.plane.d.lon);
        let mut best: Option<(String, f64, f64)> = None;
        for rw in self.airports.runways_near(la, lo, 12_000.0) {
            for (id, lat, lon) in [(&rw.id1, rw.lat1, rw.lon1), (&rw.id2, rw.lat2, rw.lon2)] {
                let d = dist(la, lo, lat, lon);
                if best.as_ref().map(|b| d < b.1).unwrap_or(true) { best = Some((format!("RWY {id}"), d, bearing(la, lo, lat, lon))); }
            }
        }
        best
    }
}

fn text_small(ui: &egui::Ui, rect: egui::Rect, s: &str) {
    ui.painter().text(pos2(rect.right() - 10.0, rect.top() + 8.0), Align2::RIGHT_TOP, s, FontId::monospace(10.0), Color32::from_white_alpha(120));
}

fn save_png(path: &str, img: &egui::ColorImage) {
    let (w, h) = (img.size()[0] as u32, img.size()[1] as u32);
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    for c in img.pixels() { data.extend_from_slice(&c.to_array()); }
    if let Ok(f) = std::fs::File::create(path) {
        let mut e = png::Encoder::new(std::io::BufWriter::new(f), w, h);
        e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight);
        if let Ok(mut wr) = e.write_header() { let _ = wr.write_image_data(&data); }
    }
}
