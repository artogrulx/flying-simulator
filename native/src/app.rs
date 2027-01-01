//! The window: the game's state, and every frame from the controller to the picture. The flight itself is in flight.rs, the
//! pages in menu.rs and the flight display in hud.rs.
use crate::airports::Airports;
use crate::audio::{Audio, Cue, Params};
use crate::autopilot::Autopilot;
use crate::career::{Career, State};
use crate::cockpit;
use crate::crew::{Radio, Replay};
use crate::flight::Plan;
use crate::fx::{self, Fx};
use crate::geo::*;
use crate::input::{InputState, Nav};
use crate::life::{self, Life};
use crate::map::Map;
use crate::model::{Points, Pose};
use crate::modes::{Card, Game, Mode, Tone};
use crate::physics::Aircraft;
use crate::planes::{self, PlaneDef};
use crate::render::{Fall, PlaneInst, Post, Renderer, SceneCallback, SceneInput, Sheet, Sky, Sprite, Stats, ThingDraw, Upload};
use crate::scenery::{self, Scenery};
use crate::settings::Settings;
use crate::terrain::{Key, Terrain, World};
use crate::ui;
use crate::update::Updater;
use crate::weather::{Live, Weather};
use eframe::egui::{self, pos2, Align2, Color32};
use eframe::egui_wgpu;
use glam::{DMat3, DVec3};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Screen { Menu, Fly, Pause, Down, Card, Map, Photo, Replay }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum StartKind { Runway, Air, Final, Glide }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page { Home, Fly, Missions, Daily, Log, Awards, Settings, Controls }
#[derive(Clone, Copy)]
pub struct Cam { pub pos: DVec3, pub fwd: DVec3, pub up: DVec3, pub fov: f64, pub near: f32 }
#[derive(Clone, Copy)]
pub struct Photo { pub yaw: f64, pub pitch: f64, pub dist: f64, pub fov: f64, pub roll: f64, pub look: usize, pub hour: f64, pub back: Screen }
/// photo looks: name, brightness, contrast, saturation, warmth, vignette, grain, one colour
pub const LOOKS: [(&str, [f32; 7]); 7] = [("Natural", [0.0, 1.0, 1.0, 0.0, 0.16, 0.0, 0.0]), ("Warm", [0.01, 1.05, 1.22, 1.3, 0.25, 0.0, 0.0]), ("Cool", [0.02, 1.02, 1.08, -1.2, 0.2, 0.0, 0.0]), ("Vivid", [0.0, 1.12, 1.55, 0.1, 0.16, 0.0, 0.0]), ("Black and white", [0.0, 1.15, 0.0, 0.0, 0.3, 0.02, 0.0]), ("Old film", [0.03, 0.95, 0.5, 0.6, 0.55, 0.09, 0.75]), ("Drama", [-0.02, 1.38, 0.8, -0.2, 0.5, 0.0, 0.0])];

#[derive(Default, Clone)]
pub struct Args {
    pub shot: Option<String>, pub after: u64, pub airport: Option<String>, pub plane: Option<usize>, pub hour: Option<f64>, pub view: Option<usize>, pub start: Option<String>, pub size: Option<(f32, f32)>, pub wait_tiles: bool, pub menu: bool, pub selftest: bool, pub quality: Option<u8>,
    pub script: Option<String>, pub fullscreen: bool, pub sound_wav: Option<String>, pub sound_test: bool, pub weather: Option<String>, pub mode: Option<String>, pub mission: Option<String>, pub page: Option<String>, pub livery: Option<usize>, pub dest: Option<String>, pub screen: Option<String>, pub hud: Option<u8>, pub warp: Option<u32>,
}

pub struct App {
    pub terrain: Arc<Mutex<Terrain>>, pub airports: Arc<Airports>, pub world: World, pub scenery: Scenery, pub stats: Arc<Mutex<Stats>>, pub last_leaves: usize,
    pub defs: Vec<PlaneDef>, pub points: Vec<Points>, pub plane: Aircraft, pub frame: Frame, pub plan: Plan, pub game: Game, pub career: Career,
    pub weather: Weather, pub live: Live, pub fx: Fx, pub life: Life, pub radio: Radio, pub replay: Replay, pub map: Map, pub ap: Autopilot, pub nav: Option<bool>, pub warp: u32,
    pub screen: Screen, pub back: Screen, pub page: Page, pub settings: Settings, pub input: InputState, pub nav_keys: Vec<Nav>, pub updater: Updater, pub input_map: (egui::Vec2, f32), pub steam: crate::steam::Steam, pub audio: Audio, pub audio_on: bool,
    pub field: usize, pub dest: Option<usize>, pub sel_plane: usize, pub search: [String; 2], pub picking: Option<bool>, pub mission: Option<String>, pub today: f64, // picking on the map: from (false) or to (true)
    pub view: usize, pub flight_view: usize, pub look: (f64, f64), pub cam_pos: DVec3, pub cam_hdg: f64, pub cam_pitch: f64, pub tower: Option<DVec3>, pub orbit: f64, pub menu_turn: f64, pub photo: Photo, pub last_cam: Option<DVec3>, pub fallen: DVec3,
    pub time: f64, pub fps: f64, pub prop_angle: f64, pub toasts: Vec<(String, Tone, f64, f64)>, pub card: Option<Card>, pub down_text: String, pub down_since: f64, pub started_at: f64, pub loading: Option<f64>, pub load_part: f32, pub booms: Vec<f64>, pub saved_at: f64, pub scraped: f64, pub gloc: f64, pub flown: bool, pub done_t: f64, pub seed: i32, pub want_focus: bool,
    pub shoot: u8, pub got: Arc<Mutex<Option<String>>>, pub args: Args, pub frames: u64, shot_done: bool, pub quit: bool, pub gpu: String, shot_flag: Arc<AtomicBool>, next_check: f64, pub was_nav: bool,
    last_dist: f32, radial: f32, gear_moving: bool, pub was_ap: bool, pub last_flap_idx: usize, applied_fullscreen: bool, uploads: Vec<Upload>, pub sky_el: f64,
}

fn today() -> f64 {
    let days = (crate::career::now_secs() / 86400) as i64; let (mut y, mut d) = (1970i64, days);
    loop { let len = if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 366 } else { 365 }; if d < len { break; } d -= len; y += 1; }
    d as f64 + 1.0
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, args: Args) -> App {
        let mut settings = Settings::load(); let test = args.selftest || args.shot.is_some();
        if let Some(q) = args.quality { settings.quality = q; } if let Some(h) = args.hour { settings.hour = h; } if let Some(w) = &args.weather { settings.weather = w.clone(); } if let Some(m) = &args.mode { settings.mode = m.clone(); } if let Some(h) = args.hud { settings.hud = h; } if let Some(s) = &args.start { settings.start = s.clone(); }
        let airports = Arc::new(Airports::load()); let terrain = Arc::new(Mutex::new(Terrain::new(8)));
        let rs = cc.wgpu_render_state.as_ref().expect("a graphics card with DirectX 12 or Vulkan is needed"); let info = rs.adapter.get_info(); let gpu = format!("{} ({:?})", info.name, info.backend);
        crate::diag::log(&format!("graphics: {gpu}, driver {} {}", info.driver, info.driver_info));
        rs.renderer.write().callback_resources.insert(Renderer::new(rs, terrain.clone(), airports.clone()));
        let defs = planes::all(); let world = World { terrain: terrain.clone(), airports: airports.clone() };
        let find = |id: &str| airports.list.iter().position(|a| a.ident.eq_ignore_ascii_case(id)); let field = find(args.airport.as_deref().unwrap_or(&settings.airport)).or_else(|| find("LSZH")).unwrap_or(0); let dest = find(args.dest.as_deref().unwrap_or(&settings.dest)).filter(|d| *d != field);
        let sel_plane = args.plane.unwrap_or(settings.plane).min(defs.len() - 1); if let Some(l) = args.livery { settings.livery[sel_plane] = l; }
        let mut input = InputState::new(); input.trigger_layout = settings.trigger_layout; input.invert_pitch = settings.invert_pitch; input.mouse = settings.mouse;
        let steam = if test && std::env::var_os("FLYSIM_STEAM_INIT").is_none() { crate::steam::Steam::start_offline() } else { crate::steam::Steam::start() }; if steam.on_deck || args.fullscreen { settings.fullscreen = true; }
        let mut career = Career::new(State::load(), defs.iter().map(|d| d.id.to_string()).collect()); career.import(&settings.unlocked);
        let audio_on = !test || std::env::var_os("FLYSIM_AUDIO").is_some(); let audio = if audio_on { Audio::start() } else { Audio::off() };
        let points = defs.iter().enumerate().map(|(i, d)| crate::model::build(d, crate::skins::livery(i, 0)).at).collect(); let uploads = defs.iter().enumerate().map(|(i, d)| { let m = cockpit::interior(d.model.canopy); Upload::Mesh(cockpit::INSIDE + i as u64, m.v, m.i) }).collect();
        let life = { let a = &airports.list[field]; Life::new(&airports, field, &a.runways[0], true, false, true, 1) }; let plan = Plan { mode: Mode::Free, plane: sel_plane, field, rw: 0, end: 0, at: StartKind::Runway, hour: settings.hour, day: today(), weather: 1, live: false, wind: (0.0, 0.0, 0.0), mission: None, dest: None, seed: 1 };
        let (auto, v) = (settings.auto_update, args.view.unwrap_or(0));
        let mut app = App {
            scenery: Scenery::new(airports.clone(), 2), stats: Default::default(), last_leaves: 0, terrain, airports, world, plane: Aircraft::new(defs[sel_plane].clone()), frame: Frame::new(47.0, 8.0), defs, points, plan, game: Game::new(Mode::Free, None, field, (0.0, 0.0, 0.0), 0, false, 1), career,
            weather: Weather::new(1), live: Live::default(), fx: Fx::default(), life, radio: Radio::default(), replay: Replay::default(), map: Map::default(), ap: Autopilot::default(), nav: None, warp: 1,
            screen: Screen::Menu, back: Screen::Fly, page: Page::Home, settings, input, nav_keys: vec![], input_map: Default::default(), updater: Updater::new(auto && !test), steam, audio, audio_on, field, dest, sel_plane, search: Default::default(), picking: None, mission: None, today: today(),
            view: v, flight_view: v, look: (0.0, 0.0), cam_pos: DVec3::ZERO, cam_hdg: 0.0, cam_pitch: 0.0, tower: None, orbit: 0.0, menu_turn: 0.0, photo: Photo { yaw: 0.0, pitch: 8.0, dist: 20.0, fov: 45.0, roll: 0.0, look: 0, hour: 12.0, back: Screen::Fly }, last_cam: None, fallen: DVec3::ZERO,
            time: 0.0, fps: 60.0, prop_angle: 0.0, toasts: vec![], card: None, down_text: String::new(), down_since: 0.0, started_at: 0.0, loading: None, load_part: 0.0, booms: vec![], saved_at: 0.0, scraped: 0.0, gloc: 0.0, flown: false, done_t: 0.0, seed: 1, want_focus: false,
            shoot: 0, got: Default::default(), frames: 0, shot_done: false, quit: false, gpu, shot_flag: Arc::new(AtomicBool::new(false)), next_check: 3.0 * 3600.0, was_nav: false, last_dist: 0.0, radial: 0.0, gear_moving: false, was_ap: false, last_flap_idx: 0, applied_fullscreen: args.fullscreen, uploads, sky_el: 30.0, args: args.clone(),
        };
        ui::setup(&cc.egui_ctx); app.preview();
        if let Some(p) = &args.page { app.page = match p.as_str() { "fly" => Page::Fly, "missions" => Page::Missions, "daily" => Page::Daily, "log" => Page::Log, "awards" => Page::Awards, "settings" => Page::Settings, "controls" => Page::Controls, _ => Page::Home }; }
        let book = crate::career::book(); if let Some(m) = args.mission.as_ref().and_then(|id| if id == "daily" { Some(crate::career::daily(&crate::career::date_key(crate::career::now_secs()))) } else { book.missions.iter().find(|m| m.id == *id).cloned() }) { let p = app.mission_plan(&m); app.begin(p); } else if args.shot.is_some() && !args.menu { let p = app.free_plan(); app.begin(p); }
        app
    }

    /// full screen, interface size (bigger on the Steam Deck's small screen), F11 / Alt+Enter
    fn window_options(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.key_pressed(egui::Key::F11) || (i.modifiers.alt && i.key_pressed(egui::Key::Enter))) { self.settings.fullscreen = !self.settings.fullscreen; }
        if self.settings.fullscreen != self.applied_fullscreen { self.applied_fullscreen = self.settings.fullscreen; ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.settings.fullscreen)); }
        let z = self.settings.ui_scale.clamp(0.7, 2.0) * if self.steam.on_deck { 1.2 } else { 1.0 }; if (ctx.zoom_factor() - z).abs() > 0.001 { ctx.set_zoom_factor(z); }
    }

    /// tell the sound maker what is going on
    fn update_audio(&mut self, cam: DVec3, dt: f64) {
        if !self.audio_on { return; } let p = &self.plane; let d = &p.d; let dist = (cam - p.pos).length() as f32; if self.last_dist > 0.0 && dt > 0.0 { self.radial += ((dist - self.last_dist) / dt as f32 - self.radial) * 0.2; } self.last_dist = dist;
        let (cylinders, blades) = crate::audio::engine_kind(p.def.id); let flap_max = p.def.flaps.iter().cloned().fold(0.01, f64::max); let want = p.def.flaps.get(p.flap_idx).copied().unwrap_or(0.0); let gear_moving = p.gear > 0.001 && p.gear < 0.999; let moving = gear_moving || (p.flap - want).abs() > 0.01;
        if self.gear_moving && !gear_moving { self.audio.cue(Cue::Thunk); } self.gear_moving = gear_moving; if p.flap_idx != self.last_flap_idx { self.audio.cue(Cue::Click); self.last_flap_idx = p.flap_idx; } if self.was_ap && !self.ap.on && self.screen == Screen::Fly { self.audio.cue(Cue::ApOff); } self.was_ap = self.ap.on;
        self.audio.set(Params { master: self.settings.volume.clamp(0.0, 1.0), active: matches!(self.screen, Screen::Fly | Screen::Down | Screen::Replay) && self.loading.is_none(), inside: self.view == 1, jet: crate::modes::is_jet(&p.def), cylinders, blades, engine_on: p.engine_on && p.crashed.is_none(), rev_hz: (p.rpm / 60.0) as f32, n1: (p.n1 / 100.0) as f32, load: p.thr as f32, reverse: p.reverse,
            ias: d.ias as f32, gs: d.gs as f32, on_ground: p.on_ground, brake: p.brake as f32, stall_warn: p.stall_warn, overspeed: d.ias * KT > p.def.vne * 0.98, buffet: p.buffet as f32, motors: moving as u8 as f32, drag_bits: ((p.gear as f32) * 0.5 + (p.flap / flap_max) as f32 * 0.5).clamp(0.0, 1.0), gust: (self.weather.k().turb as f32).min(1.0), distance: dist, radial: self.radial });
    }

    fn update_terrain(&mut self, cam: DVec3, zmax: u8) -> Vec<Key> {
        let (lat, lon, alt) = self.frame.to_geo(cam); let (plat, plon, _) = self.frame.to_geo(self.plane.pos); let mut t = self.terrain.lock().unwrap(); t.finest = zmax; t.poll(); t.request_base(lat, lon);
        let mut leaves = vec![]; t.select(lat, lon, alt.max(2.0), zmax, &mut leaves); let cam_e = self.frame.to_ecef(cam); leaves.sort_by_cached_key(|k| { let c = k.centre(); (ecef(c.0, c.1, 0.0) - cam_e).length() as i64 });
        for k in leaves.iter().take(160) { t.request(*k, false); } t.request(Key::at(plat, plon, crate::terrain::DEM_MAX_Z), true); self.last_leaves = leaves.len(); leaves
    }

    /// everything there is to see this frame
    fn scene(&mut self, cam: Cam, dt: f64, size: [u32; 2]) -> SceneInput {
        let (mut scale, msaa, zmax) = self.settings.gfx(); if self.screen == Screen::Photo && self.shoot > 0 { scale = scale.max(1.35); } let leaves = self.update_terrain(cam.pos, zmax); let geo = self.frame.to_geo(cam.pos); let sun = self.sun(); let el = sun.y.asin() * RAD; self.sky_el = el;
        let w = &self.weather; let k = w.k(); let sky: Sky = crate::render::sky_state(el).weathered(k.gray * w.shade(geo.2), k.tint); let light = std::array::from_fn(|i| sky.sun_col[i] * sky.sun_k + sky.ambient[i]); let (rain, snow) = w.falling(geo.2); let p = &self.plane; let pl = self.plan.plane; let inside = self.view == 1 && !matches!(self.screen, Screen::Photo | Screen::Menu); let px = 2.0 * (cam.fov / 2.0).tan() / size[1] as f64;
        let rpm = if p.def.engine == planes::Engine::Prop { p.rpm } else { 0.0 }; self.prop_angle = (self.prop_angle + rpm / 60.0 * std::f64::consts::TAU * dt) % std::f64::consts::TAU; let dark = (sky.night.max(1.0 - smooth(0.25, 0.8, sky.sun_k as f64) as f32)).clamp(0.0, 1.0);
        let pose = Pose { flap: p.flap as f32, aileron: p.ctl.a as f32, elevator: p.ctl.e as f32, rudder: p.ctl.r as f32, spoiler: p.spoiler as f32, gear: p.gear as f32, prop: self.prop_angle as f32, fan: (self.time * 30.0 * (p.n1 / 60.0)) as f32 };
        let livery = self.settings.livery.get(pl).copied().unwrap_or(0); let (mut planes_v, mut things, mut sprites): (Vec<PlaneInst>, Vec<ThingDraw>, Vec<Sprite>) = (vec![], vec![], vec![]); let crashed = p.crashed.is_some();
        planes_v.push(PlaneInst { plane: pl, livery, pos: p.pos, quat: p.quat, pose, blur: smooth(500.0, 1500.0, rpm) as f32, own: true, inside, tint: if crashed { [0.30, 0.28, 0.27] } else { [1.0; 3] }, glow: p.lights as u8 as f32 });
        if inside { things.push(ThingDraw { cast: false, ..ThingDraw::one(cockpit::INSIDE + pl as u64, DMat3::from_quat(p.quat), p.pos + p.quat * DVec3::from(p.def.eye), 4.0) }); }
        // clouds first, then everything that glows or drifts in front of them
        let under = if k.layer && geo.2 < w.ground + k.base + k.thick { 1.0 - 0.62 * k.gray as f32 } else { 1.0 }; w.clouds(cam.pos, geo.2, sun, light.map(|v: f32| v * under), sky.ambient.map(|v| v * 1.3 * under), [0.55, 0.8, 1.0, 1.25][self.settings.quality.min(3) as usize], &mut sprites);
        { let mut t = self.terrain.lock().unwrap(); let d = scenery::detail(self.settings.quality, zmax); self.scenery.update(&mut t, &self.airports, &self.frame, cam.pos, geo.0, geo.1, p.d.agl.max(0.0), d, (self.plan.wind.0, self.plan.wind.1), self.time, &mut things); }
        let few = [6, 12, 24, 40][self.settings.quality.min(3) as usize]; let pk = self.scenery.parked(geo.0, geo.1, 4200.0); life::parked(&pk, few, &self.frame, &self.defs, &mut planes_v);
        self.life.draw(&self.frame, cam.pos, self.time, dark, px, light, &self.points, &mut things, &mut planes_v, &mut sprites);
        // rings, racers, markers and crates
        if let Some(c) = &self.game.course {
            let big = c.race || crate::modes::is_jet(&p.def);
            for (i, r) in c.rings.iter().enumerate() { if r.passed { continue; } let at = self.frame.to_local(r.at); let n = self.frame.to_local(r.at + r.n) - at; let x = DVec3::Y.cross(n).normalize_or(DVec3::X); let m = DMat3::from_cols(x, n.cross(x).normalize(), n.normalize()) * r.radius; let (q, a) = (i as i32 - c.next as i32, 1.0 + 0.25 * (self.time * 5.0).sin() as f32); let t = if q == 0 { if c.race { [0.25 * a, 2.1 * a, 2.4 * a, 1.0] } else { [2.4 * a, 1.25 * a, 0.18 * a, 1.0] } } else if q == 1 { [0.95, 0.75, 0.40, 1.0] } else { [0.42, 0.50, 0.62, 1.0] }; things.push(ThingDraw { tint: t, cast: q < 3, ..ThingDraw::one(if big { scenery::RING_BIG } else { scenery::RING }, m, at, r.radius * 1.1) });
                if q == 0 { for k in 0..18 { let a = k as f64 / 18.0 * std::f64::consts::TAU + self.time * 0.6; fx::lamp(&mut sprites, at + m * DVec3::new(a.cos(), a.sin(), 0.0) - cam.pos, if c.race { [0.3, 0.9, 1.0] } else { [1.0, 0.7, 0.25] }, 0.55, r.radius * 0.07, px * 0.4); } } }
            for r in &c.racers { let (pos, quat) = c.show(r, &self.frame); planes_v.push(PlaneInst { plane: pl, livery: r.livery, pos, quat, pose: Pose { prop: (self.time * 100.0) as f32, fan: (self.time * 30.0) as f32, ..Pose::default() }, blur: 1.0, own: false, inside: false, tint: r.col.map(|v| 0.55 + 0.45 * v), glow: 1.0 }); fx::plane_lights(&self.points[pl], pos, quat, cam.pos, self.time + r.speed, dark, px, false, &mut sprites); fx::lamp(&mut sprites, pos - cam.pos, r.col, 0.35, 5.0, px * 0.8); }
        }
        let drop = self.game.kind() == Some(crate::career::Kind::Drop); let goal = self.game.mission.as_ref().map(|m| m.goal).unwrap_or(250.0);
        for g in self.game.goals.iter().filter(|g| !g.done) { if drop { let at = self.frame.from_geo(g.lat, g.lon, g.alt); let v = at + DVec3::Y * 300.0 - cam.pos; if v.length() < 60_000.0 { for (s, a) in [(goal * 0.16, 0.22), (goal * 0.05, 0.5)] { sprites.push(Sprite { pos: v.as_vec3().to_array(), size: s as f32, axis: [0.0, 1.0, 0.0], len: 760.0, col: [0.3, 1.0, 0.45, a], misc: [crate::texgen::GLOW as f32, 1.0, 0.0, 0.0] }); } } } else { let at = self.frame.from_geo(g.lat, g.lon, g.alt); let to = DVec3::new(cam.pos.x - at.x, 0.0, cam.pos.z - at.z).normalize_or(DVec3::Z); let x = DVec3::Y.cross(to); let a = 1.0 + 0.2 * (self.time * 4.0).sin() as f32; things.push(ThingDraw { tint: [2.2 * a, 1.7 * a, 0.15, 1.0], cast: false, ..ThingDraw::one(scenery::RING_BIG, DMat3::from_cols(x, DVec3::Y, to) * 260.0, at, 290.0) }); } }
        for c in &self.game.crates { let q = DMat3::from_rotation_y(c.turn * DEG); things.push(ThingDraw::one(scenery::CRATE, q, c.p, 1.5)); let o = Game::chute_open(c.t); if o > 0.02 && !c.down { things.push(ThingDraw::one(scenery::CHUTE, q * DMat3::from_diagonal(DVec3::new(0.25 + 0.75 * o, 0.6 + 0.4 * o, 0.25 + 0.75 * o)), c.p, 11.0)); } }
        self.fx.most = [500, 1200, 2600, 4200][self.settings.quality.min(3) as usize]; self.fx.sprites(cam.pos, light, &mut sprites);
        if p.lights && !crashed && !inside { let low = p.d.agl < 900.0 && p.gear > 0.5; fx::plane_lights(&self.points[pl], p.pos, p.quat, cam.pos, self.time, dark, px, low, &mut sprites); }
        let lamp = (sky.night * 1.25).max((k.gray * 1.1 - 0.25) as f32).max(0.30 * dark).min(1.35); scenery::runway_lights(&self.airports, &self.frame, cam.pos, geo, lamp, px, self.time, &mut sprites);
        // a closed cloud layer from below and above, rain and snow, lightning
        let drift = self.fallen; let sheets = if k.layer { let g = 1.0 - 0.45 * k.gray as f32 * if k.rain > 1.5 { 1.25 } else { 1.0 }; let c = light.map(|v: f32| v * g * 0.85 + self.weather.flash as f32 * 0.35); let d = (-drift.x, -drift.z); let base = self.weather.ground + k.base; vec![Sheet { height: base, top: false, col: c.map(|v| v * 0.72), alpha: 0.97, drift: d }, Sheet { height: base + k.thick, top: true, col: std::array::from_fn(|i| sky.sun_col[i] * sky.sun_k.max(0.25) + sky.ambient[i]), alpha: 1.0, drift: d }] } else { vec![] };
        let vel = match self.last_cam { Some(c) if dt > 0.0 && (cam.pos - c).length() < 60.0 => (cam.pos - c) / dt, _ => DVec3::ZERO }; self.last_cam = Some(cam.pos); let wind = p.env.wind_at(geo.2, 100.0, self.time); let wet = rain > 0.0; let sinking = if wet { 9.0 } else { 1.6 }; self.fallen += DVec3::new(wind.x, -sinking, wind.z) * dt; let moving = if matches!(self.screen, Screen::Photo | Screen::Pause | Screen::Map | Screen::Card) { DVec3::ZERO } else { vel };
        let fall = if rain > 0.02 || snow > 0.02 { let day = 0.35 + 0.65 * (1.0 - dark); let o = (self.fallen - cam.pos) / 46.0; let streak = (DVec3::new(wind.x, -sinking, wind.z) - moving) * if wet { 0.016 + 0.006 * rain } else { 0.006 }; let streak = if streak.length() > 3.2 { streak.normalize() * 3.2 } else { streak }; let n = [2600.0, 4200.0, 6500.0, 9000.0][self.settings.quality.min(3) as usize]; Some(Fall { offset: [o.x.rem_euclid(1.0) as f32, o.y.rem_euclid(1.0) as f32, o.z.rem_euclid(1.0) as f32], streak: streak.as_vec3().to_array(), size: if wet { 0.010 } else { 0.045 }, n: (n * if wet { 0.5 + 0.5 * rain } else { 4.5 * snow }) as u32, col: if wet { [0.78 * day, 0.85 * day, 0.93 * day] } else { [0.95 * day, 0.96 * day, day] }, alpha: if wet { (0.34 + 0.10 * rain) as f32 } else { 0.9 }, snow: !wet }) } else { None };
        let mut post = Post::default(); let t = (self.time % 1000.0) as f32; post.a[3] = t; if self.screen == Screen::Photo { let l = LOOKS[self.photo.look].1; post.look = [l[0], l[1], l[2], l[3]]; post.a[0] = l[4]; post.a[1] = l[5]; post.b[3] = l[6]; } else if self.screen != Screen::Menu { post.b = [self.gloc.max(0.0) as f32, (-self.gloc).max(0.0) as f32, if inside && wet { (rain * smooth(5.0, 40.0, p.d.ias + 6.0)) as f32 * 0.9 } else { 0.0 }, 0.0]; }
        let mut uploads = std::mem::take(&mut self.uploads); uploads.append(&mut self.scenery.uploads); let snow_k = k.snow as f32;
        SceneInput { frame: self.frame, cam_pos: cam.pos, cam_fwd: cam.fwd, cam_up: cam.up, fov_y: cam.fov, near: cam.near, cam_geo: geo, size, scale, msaa, sun_local: sun, moon_local: self.moon(), sky, visibility: self.weather.visibility(geo.2), ground_fog: self.weather.ground_fog(geo.2), time: self.time as f32, tiles: leaves, planes: planes_v, snow: snow_k, wet: k.rain.min(1.0) as f32, flash: self.weather.flash as f32, cirrus: (0.0, 0.0), sprites, sheets, fall, uploads, things,
            shadow_res: [1024, 1536, 2048, 3072][self.settings.quality.min(3) as usize], own_at: self.plane.pos, own_size: self.plane.def.b.max(self.plane.def.len), own_agl: self.plane.d.agl.max(0.0), post }
    }

    /// take the picture: photo mode, or F9 at any time
    fn take_picture(&mut self, ctx: &egui::Context) {
        if let Some(t) = self.got.lock().unwrap().take() { self.toasts.push((t, Tone::Good, self.time + 5.0, self.time)); } if self.shoot == 0 { return; } self.shoot -= 1; if self.shoot > 0 { return; }
        let dir = pictures(); let name = { let s = crate::career::now_secs(); format!("{}-{:02}{:02}{:02}.png", crate::career::date_key(s), s / 3600 % 24, s / 60 % 60, s % 60) }; let (path, got) = (dir.join(name), self.got.clone()); self.audio.cue(Cue::Shutter); if self.screen == Screen::Photo { self.career.unlock("PHOTOGRAPHER"); self.fetch_messages(); self.screen = Screen::Photo; }
        ctx.request_screenshot(move |img| { let _ = std::thread::Builder::new().name("picture".into()).spawn(move || { let _ = std::fs::create_dir_all(path.parent().unwrap()); *got.lock().unwrap() = Some(if save_png(&path, &img) { format!("Picture saved: {}", path.display()) } else { format!("The picture could not be saved in {}", path.parent().unwrap().display()) }); }); });
    }
}
pub fn pictures() -> std::path::PathBuf { let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir); home.join("Pictures").join("Flying Simulator") }

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let menu = !matches!(self.screen, Screen::Fly | Screen::Map | Screen::Replay); let typing = ctx.memory(|m| m.focused()).is_some_and(|f| f == egui::Id::unique("search0") || f == egui::Id::unique("search1")); let mut extra = vec![];
        // a test that presses the controller's buttons: through the menu and into a flight
        if self.args.script.as_deref() == Some("menunav") { use Nav::*; for (n, k) in [(6, Down), (10, Down), (14, Right), (18, Accept), (26, Down), (32, Accept)] { if self.frames == n { extra.push(k); } } }
        self.nav_keys = self.input.before(ctx, raw, menu, typing, raw.predicted_dt, extra);
    }
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = root.ctx().clone(); let dt = ctx.input(|i| i.stable_dt as f64).clamp(0.001, 0.05); self.time += dt; self.frames += 1; self.fps += (1.0 / dt - self.fps) * 0.05;
        if std::env::var_os("FLYSIM_DEBUG").is_some() && self.frames % 5 == 0 { let p = &self.plane; eprintln!("{:?} scenery {} frame {} {:?} t {:.1} leaves {} pending {} | ias {:.0} vs {:.0} pitch {:.1} bank {:.1} thr {:.2} flap {:.0} gear {:.2} agl {:.0} alt {:.0} hdg {:.0} ap {} nav {:?} fuel {:.2} fx {}", self.stats.lock().unwrap(), self.scenery.waiting, self.frames, self.screen, self.game.t, self.last_leaves, self.terrain.lock().unwrap().pending(), p.d.ias * KT, p.d.vs * FPM, p.d.pitch, p.d.bank, p.thr, p.flap, p.gear, p.d.agl, p.d.alt, p.d.hdg, self.ap.on, self.nav, p.fuel, self.fx.len()); }
        if self.args.selftest && self.frames > 5 { self.quit = true; }
        let typing = ctx.egui_wants_keyboard_input() && self.screen != Screen::Fly; let menu = self.screen == Screen::Menu; let mut inp = self.input.poll(&ctx, dt, typing || menu);
        self.input_map = (egui::vec2(inp.move_.0, -inp.move_.1), inp.zoom);
        if !menu && !matches!(self.screen, Screen::Map) { for a in std::mem::take(&mut inp.actions) { self.act(a); } } else if self.screen == Screen::Map && ctx.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::M)) { self.screen = Screen::Fly; }
        if self.loading.is_some() { if self.ground_ready() { self.ready(); } }
        else { match self.screen {
            Screen::Fly => { let n = if self.warp > 1 && (self.plane.d.agl > 90.0 || self.plane.on_ground && self.plane.d.gs < 3.0) { self.warp } else { 1 }; let n = self.args.warp.unwrap_or(n); for i in 0..n { if self.args.script.as_deref().is_some_and(|s| s != "menunav") { inp = Default::default(); self.scripted(&mut inp); for a in std::mem::take(&mut inp.actions) { self.act(a); } } if self.screen == Screen::Fly { self.fly(dt, &inp, i == 0); } } }
            Screen::Replay => { let step = inp.trim; self.replay.at += step * dt * 20.0; self.replay.update(dt, &mut self.plane, &self.frame); let (w, s) = self.weather.falling(self.plane.d.alt); if self.replay.playing { self.fx.plane(&self.plane, &self.points[self.plan.plane], dt, w, s); } self.surroundings(if self.replay.playing { dt } else { 0.0 }); if let Some(nf) = self.plane.rebase(&self.frame.clone(), 6000.0) { self.replay_frame(nf); } }
            Screen::Down | Screen::Menu => { if self.screen == Screen::Menu { self.settle(); } self.surroundings(dt); self.fetch_messages(); }
            _ => {}
        } }
        self.live_weather(); if self.plan.live && self.frames % 600 == 0 { self.live.ask(self.plane.d.lat, self.plane.d.lon, self.time); } self.steam.pump(dt); self.window_options(&ctx); self.map.tidy();
        // the camera; in the menu it circles the plane that waits on the runway, off to the side of the page
        let turn = match self.page { Page::Home | Page::Fly => 0.34, _ => 0.0 }; self.menu_turn += (turn - self.menu_turn) * (1.0 - (-dt * 5.0).exp()); if menu { self.view = 2; }
        let cam = self.camera(dt, &ctx, &inp); self.update_audio(cam.pos, dt);
        let rect = root.max_rect(); let ppp = ctx.pixels_per_point(); let size = [(rect.width() * ppp).max(2.0) as u32, (rect.height() * ppp).max(2.0) as u32]; let scene = self.scene(cam, dt, size);
        root.painter().add(egui_wgpu::Callback::new_paint_callback(rect, SceneCallback { input: Mutex::new(Some(scene)), stats: self.stats.clone() }));
        self.pages(root, rect, &cam, dt); self.take_picture(&ctx); ctx.request_repaint(); self.test_picture(&ctx);
        // a new version is looked for every few hours while the game is open, and put in when it is closed
        if self.settings.auto_update && self.time > self.next_check { self.next_check = self.time + 3.0 * 3600.0; self.updater.check(); }
        if ctx.input(|i| i.viewport().close_requested()) { self.leave(); if self.settings.auto_update { self.updater.install(false); } }
        if self.quit { self.leave(); ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
    }
}
impl App {
    fn leave(&mut self) { if !self.args.selftest && self.args.shot.is_none() { let m = self.plan.mode.id(); self.career.close_flight(m); self.career.save_if_needed(); self.settings.save(); } }
    fn test_picture(&mut self, ctx: &egui::Context) {
        let Some(path) = self.args.shot.clone() else { return }; let ready = self.loading.is_none() && ({ let t = self.terrain.lock().unwrap(); t.pending() == 0 && self.scenery.waiting == 0 } || !self.args.wait_tiles); let after = self.args.after.max(3);
        if let Some(s) = self.args.screen.clone() && self.frames + if s == "down" { 60 } else { 12 } >= after && self.loading.is_none() && self.screen == Screen::Fly { self.args.screen = None; match s.as_str() { "pause" => self.act(crate::input::Action::Pause), "map" => self.act(crate::input::Action::Map), "photo" => self.open_photo(), "replay" => self.open_replay(), "card" => { self.card = Some(Game::landing_card(&crate::career::Grade::on_runway(92.0, 1.6, 410.0, 0.8, 60.0, ("LSZH".into(), "CH".into())), Some(81))); self.screen = Screen::Card; self.want_focus = true; } "down" => self.plane.crash("You hit the ground at 210 kt"), _ => {} } }
        if !self.shot_done && self.frames >= after && (ready || self.frames > after + 2400) && self.frames % 5 == 0 { let done = self.shot_flag.clone(); eprintln!("frame {}: asking for the screenshot", self.frames); ctx.request_screenshot(move |img| { eprintln!("screenshot received {:?}", img.resolution()); save_png(std::path::Path::new(&path), &img); done.store(true, SeqCst); }); self.shot_done = true; }
        if self.shot_flag.load(SeqCst) { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
    }
    pub fn corner_note(&self, p: &egui::Painter, rect: egui::Rect) { let (nsat, npend) = { let t = self.terrain.lock().unwrap(); (t.sat.len(), t.pending()) }; p.text(pos2(rect.right() - 10.0, rect.bottom() - 6.0), Align2::RIGHT_BOTTOM, format!("{:.0} fps   {}   tiles {}/{nsat}   loading {npend}", self.fps, self.gpu, self.last_leaves), ui::reg(10.0), Color32::from_white_alpha(110)); }
}

fn save_png(path: &std::path::Path, img: &egui::ColorImage) -> bool {
    let (w, h) = (img.resolution()[0] as u32, img.resolution()[1] as u32); let mut data = Vec::with_capacity((w * h * 3) as usize); for c in img.pixels() { let c = c.to_array(); data.extend_from_slice(&c[..3]); }
    let Ok(f) = std::fs::File::create(path) else { return false }; let mut e = png::Encoder::new(std::io::BufWriter::new(f), w, h); e.set_color(png::ColorType::Rgb); e.set_depth(png::BitDepth::Eight); e.write_header().and_then(|mut w| w.write_image_data(&data)).is_ok()
}
