//! One flight: where it starts, every frame of it, the buttons, the cameras, the landing, and what happens afterwards.
use crate::airports::Airport;
use crate::app::{App, Cam, Photo, Screen, StartKind};
use crate::audio::Cue;
use crate::autopilot::{cruise, Autopilot, Word};
use crate::career::{Grade, Kind, Mission, News, Sample};
use crate::crew::{best_runway, Around};
use crate::geo::*;
use crate::input::{Action, Input};
use crate::life::Life;
use crate::modes::{self, Game, Mode, Msg, Sound, Tone};
use crate::physics::{Aircraft, Controls, Env, Event, Surface};
use crate::planes::Engine;
use crate::terrain::Key;
use crate::weather::{self, LiveState, Weather, WINDS};
use eframe::egui;
use glam::{DQuat, DVec3};

/// everything that makes up a flight before it begins
#[derive(Clone)]
pub struct Plan {
    pub mode: Mode, pub plane: usize, pub field: usize, pub rw: usize, pub end: usize, pub at: StartKind, pub hour: f64, pub day: f64,
    pub weather: usize, pub live: bool, pub wind: (f64, f64, f64), // m/s, from, gusts
    pub mission: Option<Mission>, pub dest: Option<usize>, pub seed: i32,
}
pub const VIEWS: [&str; 6] = ["Chase", "Cockpit", "Orbit", "Fly-by", "Wing", "Tail"];
fn hash(s: &str) -> i32 { s.bytes().fold(7i32, |h, b| h.wrapping_mul(31).wrapping_add(b as i32)) & 0xffff }
pub fn is_night(sun_el: f64) -> bool { sun_el < -4.0 }

impl App {
    pub fn airport(&self) -> &Airport { &self.airports.list[self.field] }
    /// the chosen wind: speed, from where, gusts
    pub fn wind_now(&self) -> (f64, f64, f64) { if self.settings.weather == "live" && let LiveState::Ok(n) = self.live.get() { return (n.wind_ms, n.wind_dir, n.gust); } let w = WINDS[weather::wind_index(&self.settings.wind)]; (w.2, self.settings.wind_dir, w.3) }
    pub fn runway_choice(&self) -> (usize, usize) { let a = self.airport(); for (i, r) in a.runways.iter().enumerate() { if r.id1 == self.settings.runway { return (i, 0); } if r.id2 == self.settings.runway { return (i, 1); } } let w = self.wind_now(); best_runway(a, (w.1, w.0)).1 }
    /// the flight that the menu describes
    pub fn free_plan(&self) -> Plan {
        let s = &self.settings; let mode = Mode::ALL.iter().map(|m| m.0).find(|m| m.id() == s.mode).unwrap_or(Mode::Free); let (rw, end) = self.runway_choice(); let live = s.weather == "live";
        let kind = match (live, self.live.get()) { (true, LiveState::Ok(n)) => n.kind, (true, _) => 1, _ => weather::index(&s.weather) };
        Plan { mode, plane: self.sel_plane, field: self.field, rw, end, at: if mode == Mode::Landing { StartKind::Final } else { match s.start.as_str() { "air" => StartKind::Air, "final" => StartKind::Final, _ => StartKind::Runway } }, hour: s.hour, day: self.today, weather: kind, live, wind: self.wind_now(), mission: None, dest: if mode == Mode::Free { self.dest } else { None }, seed: (crate::career::now_secs() % 60_000) as i32 }
    }
    pub fn mission_plan(&self, m: &Mission) -> Plan {
        let field = self.airports.list.iter().position(|a| a.ident == m.airport).unwrap_or(self.field); let a = &self.airports.list[field];
        let long = a.runways.iter().enumerate().max_by(|x, y| x.1.len.total_cmp(&y.1.len)).map(|r| r.0).unwrap_or(0); let (rw, end) = a.runways.iter().enumerate().find_map(|(i, r)| if m.runway.is_empty() { None } else if r.id1 == m.runway { Some((i, 0)) } else if r.id2 == m.runway { Some((i, 1)) } else { None }).unwrap_or((long, 0));
        let seed = hash(&format!("{}{}", m.id, m.day_key.as_deref().unwrap_or(""))); let w = WINDS[weather::wind_index(&m.wind)]; let hdg = a.runways[rw].hdg1 + end as f64 * 180.0;
        Plan { mode: match m.kind { Kind::Rings => Mode::Rings, Kind::Race => Mode::Race, Kind::Land => Mode::Landing, _ => Mode::Free }, plane: self.defs.iter().position(|d| d.id == m.plane).unwrap_or(0), field, rw, end, at: match m.kind { Kind::Land => StartKind::Final, Kind::Glide => StartKind::Glide, _ => StartKind::Runway },
            hour: m.hour, day: if a.lat >= 0.0 { 115.0 } else { 298.0 }, weather: weather::index(&m.weather), live: false, wind: (w.2, wrap360(hdg + lerp(-35.0, 35.0, hash2(seed, 3))), w.3), dest: self.airports.list.iter().position(|a| !m.dest.is_empty() && a.ident == m.dest), mission: Some(m.clone()), seed }
    }

    /// the plane waits on the runway behind the menu
    pub fn preview(&mut self) {
        if self.settings.weather == "live" { let (la, lo) = { let a = self.airport(); (a.lat, a.lon) }; self.live.ask(la, lo, self.time); }
        self.plan = self.free_plan(); self.plan.mode = Mode::Free; self.plan.at = StartKind::Runway; self.game = Game::new(Mode::Free, None, self.plan.field, (0.0, 0.0, 0.0), 0, false, 1); self.place(); self.world_life(); self.view = 2;
    }
    /// the real height of the ground came in: the waiting plane stands on it
    pub fn settle(&mut self) { let p = &mut self.plane; if !p.on_ground { return; } let g = self.frame.to_geo(p.pos); let gh = self.world.ground(g.0, g.1).h; let y = gh - p.def.main[1] - p.def.compress * 0.9; if (p.pos.y - y).abs() > 0.02 { self.cam_pos.y += y - p.pos.y; p.pos.y = y; p.sense(&self.frame, &self.world); } }
    /// leave the menu and fly. The ground is loaded first, then `ready` puts everything in place.
    pub fn begin(&mut self, plan: Plan) {
        let mode = self.plan.mode.id(); self.career.close_flight(mode); self.career.save_if_needed(); self.settings.airport = self.airport().ident.clone(); self.settings.plane = self.sel_plane; self.settings.save();
        self.plan = plan; self.game = Game::new(self.plan.mode, self.plan.mission.clone(), self.plan.field, (0.0, 0.0, 0.0), 0, false, 1); self.place(); if self.view == 2 || self.screen == Screen::Menu { self.view = self.args.view.unwrap_or(self.flight_view); }
        self.card = None; self.toasts.clear(); self.screen = Screen::Fly; self.loading = Some(self.time); self.warp = 1;
        let text = format!("Flying the {} from {}", self.defs[self.plan.plane].name, self.airports.list[self.plan.field].name); self.steam.presence(&text);
    }
    pub fn restart(&mut self) { let p = self.plan.clone(); self.begin(p); }
    pub fn to_menu(&mut self) { let mode = self.plan.mode.id(); self.career.close_flight(mode); self.career.save_if_needed(); if self.replay.on() { self.close_replay(); } self.card = None; self.toasts.clear(); self.loading = None; self.warp = 1; self.screen = Screen::Menu; self.preview(); }

    /// the heights the flight needs are here (or it took too long)
    pub fn ground_ready(&mut self) -> bool {
        let since = self.time - self.loading.unwrap_or(self.time); let mut need = vec![]; let (la, lo, _) = self.frame.to_geo(self.plane.pos); let z = 12u8;
        let mut add = |la: f64, lo: f64, r: f64| { let n = (r / 4000.0).ceil() as i32; for i in -n..=n { for j in -n..=n { let d = (i as f64).hypot(j as f64) * 4000.0; if d > r + 3000.0 { continue; } let q = dest(la, lo, (j as f64).atan2(i as f64) * RAD, d); let k = Key::at(q.0, q.1, z); if !need.contains(&k) { need.push(k); } } } };
        add(la, lo, if matches!(self.plan.mode, Mode::Rings | Mode::Race) { if modes::is_jet(&self.plane.def) { 34_000.0 } else { 15_000.0 } } else { 4000.0 }); if let Some(m) = &self.plan.mission { for p in &m.points { add(p.lat, p.lon, 0.0); } }
        let mut t = self.terrain.lock().unwrap(); let mut left = 0; for k in &need { if !t.has_dem(*k) { left += 1; } } self.load_part = 1.0 - left as f32 / need.len().max(1) as f32; (left == 0 && since > 0.25) || since > 14.0
    }
    pub fn ready(&mut self) {
        self.loading = None; let pl = self.plan.clone(); let s = &self.settings; let free = pl.mode == Mode::Free && pl.mission.is_none(); let (failures, burn) = (if free { s.failures } else { 0 }, if pl.mission.is_some() { true } else { s.fuel });
        let a = &self.airports.list[pl.field]; let (la, lo, el, ident, city) = (a.lat, a.lon, a.elev, a.ident.clone(), a.city.clone()); let r = &a.runways[pl.rw.min(a.runways.len() - 1)]; let name = if pl.end == 0 { r.id1.clone() } else { r.id2.clone() };
        self.game = Game::new(pl.mode, pl.mission.clone(), pl.field, (la, lo, el), failures, burn, pl.seed); let w = self.world.clone(); self.game.set_goals(&mut |a, b| w.ground(a, b).h);
        self.place(); self.world_life(); self.fx.clear(); self.replay.clear(); self.radio.on = self.settings.radio; self.nav = None; self.flown = false; self.done_t = 0.0; self.gloc = 0.0;
        if pl.mission.as_ref().is_some_and(|m| m.kind == Kind::Glide) { self.plane.engine_on = false; self.plane.fail.engine = true; self.plane.thr = 0.0; self.plane.rpm = 0.0; }
        let id = self.plane.def.id; self.career.new_flight(id, &ident, pl.mode.id());
        let ap = self.airports.clone(); self.radio.begin(&self.plane, &city, &name, &Around { ap: &ap, mode: pl.mode, glide: pl.at == StartKind::Glide, from_runway: pl.at == StartKind::Runway, wind: (pl.wind.1, pl.wind.0), traffic: vec![] });
        match &pl.mission { Some(m) => { let t = if m.text.is_empty() { m.title.clone() } else { m.text.clone() }; self.toast(t, Tone::Info, 9.0); } None if self.plane.on_ground => { let pad = self.input.used; self.toast(if pad { "Hold R2 for full power, steer with L1 and R1, then pull back on the left stick" } else { "Press F4 for full power, steer with Q and E, then pull back (S or the down arrow)" }, Tone::Info, 8.0); } None => {} }
    }
    /// balloons, birds, other planes, clouds and weather of the place
    fn world_life(&mut self) {
        let pl = &self.plan; let a = &self.airports.list[pl.field]; let rw = a.runways[pl.rw.min(a.runways.len() - 1)].clone(); let busy = matches!(pl.mode, Mode::Rings | Mode::Race);
        self.life = Life::new(&self.airports, pl.field, &rw, pl.wind.0 < 7.0 && weather::KINDS[pl.weather].rain == 0.0 && weather::KINDS[pl.weather].snow == 0.0, self.settings.quality == 0, busy || !self.settings.traffic, pl.seed); self.weather = Weather::new(pl.weather); self.weather.ground = a.elev;
    }
    /// today's real weather has arrived: the flight takes it over
    pub fn live_weather(&mut self) {
        if !self.plan.live || self.plan.mission.is_some() { return; } let LiveState::Ok(n) = self.live.get() else { return }; if self.plan.weather == n.kind && self.plan.wind.0 == n.wind_ms && self.plan.wind.1 == n.wind_dir { return; }
        self.plan.weather = n.kind; self.plan.wind = (n.wind_ms, n.wind_dir, n.gust); self.weather.kind = n.kind; self.plane.env = self.env(); let t = format!("The real weather here: {}, {:.0} °C, wind {:03.0}° at {:.0} kt", weather::KINDS[n.kind].name.to_lowercase(), n.temp, n.wind_dir, n.wind_ms * KT); if self.screen == Screen::Menu { let v = self.view; self.plan.at = StartKind::Runway; if self.settings.runway.is_empty() { (self.plan.rw, self.plan.end) = self.runway_choice(); } self.place(); self.view = v; } self.toast(t, Tone::Good, 6.0);
    }
    /// another weather in the middle of a flight, chosen in the pause window
    pub fn set_weather(&mut self, k: usize) { self.plan.live = false; self.plan.weather = k; self.weather.kind = k; self.plane.env = self.env(); }
    fn env(&self) -> Env { let (ms, dir, gust) = self.plan.wind; Env { wind_speed: ms, wind_dir: dir, gust, turb: weather::KINDS[self.plan.weather].turb } }

    /// a fresh plane at the start of the plan
    pub fn place(&mut self) {
        let pl = self.plan.clone(); let def = self.defs[pl.plane].clone(); let jet = modes::is_jet(&def); let rw = { let a = &self.airports.list[pl.field]; a.runways[pl.rw.min(a.runways.len() - 1)].clone() }; let elev = self.airports.list[pl.field].elev;
        let sign = if pl.end == 0 { 1.0 } else { -1.0 }; let thr = -sign * rw.len / 2.0; let hdg = wrap360(rw.hdg1 + if pl.end == 0 { 0.0 } else { 180.0 }); let busy = matches!(pl.mode, Mode::Rings | Mode::Race);
        let mut p = Aircraft::new(def.clone()); p.env = self.env(); let fast = |k: f64, alt: f64| (def.vcruise.min(def.vno) * k / KT * if jet && alt < 3500.0 { 0.62 } else { 1.0 }).max(1.3 * def.vs1 / KT); self.seed += 1;
        let (at, h, v, gamma);
        if busy {
            at = rw.point_at(sign * (rw.len / 2.0 + 1200.0), 0.0); let w = self.world.clone(); let g0 = w.ground(at.0, at.1).h; let mut c = modes::course(&mut |a, b| w.ground(a, b).h, at.0, at.1, hdg, &def, pl.mode == Mode::Race, pl.seed); h = c.start_alt(g0, jet); v = fast(if pl.mode == Mode::Race { 0.9 } else { 0.8 }, h); gamma = 0.0; c.lay(ecef(at.0, at.1, h)); self.game.course = Some(c);
        } else { (at, h, v, gamma) = match pl.at {
            StartKind::Runway => { let q = rw.point_at(thr + sign * (25.0 + def.len * 0.5), 0.0); (q, 0.0, 0.0, 0.0) }
            StartKind::Final => { let d = if jet { 6500.0 } else { 2800.0 }; (rw.point_at(thr - sign * d, 0.0), rw.elev_at(thr) + 15.0 + d * (3.0 * DEG).tan(), def.vapp / KT, -3.0) }
            StartKind::Air => { let q = rw.point_at(sign * (rw.len / 2.0 + 3000.0), 0.0); let mut g: f64 = 0.0; for k in [0.0, 3000.0, 6000.0, 10_000.0] { let r = dest(q.0, q.1, hdg, k); g = g.max(self.world.ground(r.0, r.1).h); } let h = (elev + if jet { 900.0 } else { 600.0 }).max(g + if jet { 700.0 } else { 450.0 }); (q, h, fast(if jet { 0.75 } else { 0.85 }, h), 0.0) }
            StartKind::Glide => { let h = elev + pl.mission.as_ref().map(|m| m.goal).unwrap_or(3000.0) / FT; let v = (1.35 * def.vs1).max(def.vy) / KT * (1.225 / crate::physics::atmosphere(h).rho).sqrt(); (rw.point_at(0.0, if jet { 5200.0 } else { 1100.0 } * sign), h, v, 0.0) }
        }; }
        self.frame = Frame::new(at.0, at.1);
        if !busy && pl.at == StartKind::Runway {
            let gh = self.world.ground(at.0, at.1).h; p.pos = DVec3::new(0.0, gh - def.main[1] - def.compress * 0.9, 0.0); p.set_heading(hdg, 0.0, 0.0); p.thr = 0.0; p.park = true; p.flap_idx = def.takeoff_flaps; p.flap = def.flaps[def.takeoff_flaps]; p.on_ground = true; p.d.alt = gh; p.trim = p.trim_for(def.vr * 1.25 / KT, 0.0, gh).2; p.settle_engine();
        } else {
            let fin = pl.at == StartKind::Final && !busy; if def.gear_retract { p.gear = if fin { 1.0 } else { 0.0 }; p.gear_cmd = p.gear; } if fin { p.flap_idx = def.approach_flaps; p.flap = def.flaps[def.approach_flaps]; }
            p.d.alt = h; let (alpha, t, trim) = p.trim_for(v, gamma, h); p.pos = DVec3::new(0.0, h, 0.0); p.set_heading(hdg, alpha * RAD + gamma, 0.0); let (hr, g) = (hdg * DEG, gamma * DEG); let agl = h - self.world.ground(at.0, at.1).h;
            p.vel = DVec3::new(hr.sin() * g.cos(), g.sin(), -hr.cos() * g.cos()) * v + p.env.wind_at(h, agl.max(30.0), 0.0); p.thr = t; p.trim = trim; p.on_ground = false; p.air_time = 10.0; p.settle_engine();
        }
        self.plane = p; self.plane.sense(&self.frame, &self.world); self.plane.simulate(0.0, Controls::default(), &self.frame, &self.world); self.plane.events.clear();
        self.ap = Autopilot::default(); self.tower = None; self.look = (0.0, 0.0); self.cam_hdg = hdg; self.cam_pitch = 0.0; self.cam_pos = self.plane.pos; self.started_at = self.time; self.last_flap_idx = self.plane.flap_idx; self.was_ap = false;
    }

    // ---- the place of the world's middle moves with the plane
    fn move_frame(&mut self, nf: Frame) {
        let old = self.frame; let mv = |p: DVec3| nf.to_local(old.to_ecef(p)); self.cam_pos = mv(self.cam_pos); if let Some(t) = self.tower { self.tower = Some(mv(t)); }
        self.fx.rebase(&old, &nf); self.game.rebase(&old, &nf); self.weather.rebased(old.to_local(nf.to_ecef(DVec3::ZERO)), DVec3::ZERO); self.last_cam = None; self.frame = nf;
    }
    pub fn replay_frame(&mut self, nf: Frame) { self.move_frame(nf); }
    fn rebase(&mut self) { let old = self.frame; if let Some(nf) = self.plane.rebase(&old, 6000.0) { self.move_frame(nf); } }

    pub fn toast(&mut self, s: impl Into<String>, tone: Tone, secs: f64) { let s = s.into(); self.toasts.retain(|t| t.0 != s); self.toasts.push((s, tone, self.time + secs, self.time)); if self.toasts.len() > 4 { self.toasts.remove(0); } }
    pub fn cue(&self, s: Sound) { self.audio.cue(match s { Sound::Chime => Cue::Chime, Sound::Win => Cue::Win, Sound::Warn => Cue::Warn, Sound::Click => Cue::Click, Sound::Beep => Cue::Beep, Sound::Go => Cue::Go }); }

    pub fn act(&mut self, a: Action) {
        let flying = self.screen == Screen::Fly && self.loading.is_none(); let p = &mut self.plane; let d = p.def.clone();
        if !flying && !matches!(a, Action::Pause | Action::View(_) | Action::Hud | Action::Picture | Action::Replay | Action::Photo | Action::Map | Action::Restart) { return; }
        match a {
            Action::Gear if !d.gear_retract => {} // fixed wheels
            Action::Gear => if p.fail.gear { self.toast("The gear is jammed.", Tone::Warn, 2.0) } else if p.on_ground { self.toast("The gear stays down on the ground", Tone::Info, 2.0) } else { p.gear_cmd = if p.gear_cmd > 0.5 { 0.0 } else { 1.0 } },
            Action::FlapsUp | Action::FlapsDown | Action::FlapsSet(_) => if p.fail.flaps { self.toast("The flaps are jammed.", Tone::Warn, 2.0) } else { p.flap_idx = match a { Action::FlapsUp => p.flap_idx.saturating_sub(1), Action::FlapsDown => (p.flap_idx + 1).min(d.flaps.len() - 1), Action::FlapsSet(i) => i.min(d.flaps.len() - 1), _ => p.flap_idx } },
            Action::Spoilers => if d.has_spoilers { if p.armed && !p.on_ground { p.spoiler_cmd = if p.spoiler_cmd > 0.5 { 0.0 } else { 1.0 }; } else { p.armed = !p.armed; p.spoiler_cmd = 0.0; } },
            Action::Park => p.park = !p.park, Action::Lights => p.lights = !p.lights, Action::Smoke => { p.smoke = !p.smoke; let on = p.smoke; self.toast(if on { "Smoke on" } else { "Smoke off" }, Tone::Info, 1.5); }
            Action::Reverse => if d.has_reverse { p.reverse = !p.reverse; },
            Action::Engine => if p.fail.engine { self.toast("The engine will not start again.", Tone::Warn, 2.5) } else if p.fuel <= 0.0 && !p.engine_on { self.toast("There is no fuel left.", Tone::Warn, 2.5) } else { p.engine_on = !p.engine_on; let on = p.engine_on; self.toast(if on { "Engine on" } else { "Engine off" }, Tone::Info, 1.5); },
            Action::Ap => if self.ap.on { self.ap.on = false; self.nav = None; self.toast("Autopilot off", Tone::Info, 1.5) } else if p.fail.ap { self.toast("The autopilot has failed.", Tone::Warn, 2.0) } else if !p.on_ground { self.ap.engage(p); self.toast("Autopilot on: it holds heading, height and speed", Tone::Good, 2.5) } else { self.toast("The autopilot works in the air", Tone::Info, 2.0) },
            Action::NavMode => self.toggle_nav(),
            Action::Drop => { let g = &mut self.game; g.drop_crate(&self.plane, &mut self.career); self.fetch_messages(); }
            Action::Checklist => self.settings.checklist = !self.settings.checklist, Action::Hud => { self.settings.hud = (self.settings.hud + 1) % 3; }
            Action::View(v) => { self.view = if v >= 100 { (v - 100) as usize } else { (self.view as i32 + v).rem_euclid(VIEWS.len() as i32) as usize }; if self.screen == Screen::Fly { self.flight_view = self.view; let t = format!("{} view", VIEWS[self.view]); self.toast(t, Tone::Info, 1.2); } self.tower = None; self.look = (0.0, 0.0); }
            Action::Warp(d) => { self.warp = if d > 0 { (self.warp * 2).min(8) } else { (self.warp / 2).max(1) }; let t = format!("Time ×{}", self.warp); self.toast(t, Tone::Info, 1.5); }
            Action::Pause => match self.screen { Screen::Fly if self.loading.is_none() => { self.screen = Screen::Pause; self.want_focus = true; } Screen::Pause => self.screen = Screen::Fly, _ => {} },
            Action::Map => match self.screen { Screen::Fly if self.loading.is_none() => { self.screen = Screen::Map; self.map.view = None; } Screen::Map => self.screen = Screen::Fly, _ => {} },
            Action::Dest => self.cycle_dest(),
            Action::Photo => match self.screen { Screen::Fly | Screen::Pause | Screen::Replay if self.loading.is_none() => self.open_photo(), Screen::Photo => self.close_photo(), _ => {} },
            Action::Picture => self.shoot = 2,
            Action::Replay => match self.screen { Screen::Fly | Screen::Pause | Screen::Down | Screen::Card if self.loading.is_none() => self.open_replay(), Screen::Replay => self.close_replay(), _ => {} },
            Action::Restart => if matches!(self.screen, Screen::Fly | Screen::Pause | Screen::Down | Screen::Card) { self.restart(); },
        }
    }

    // ---- flying to a place by autopilot
    /// where the route goes: a name, the place, and for an airport its runway for this wind
    pub fn target(&self) -> Option<(String, f64, f64, f64, Option<usize>)> {
        if let Some(g) = self.game.goals.iter().find(|g| !g.done) { return Some((g.name.clone(), g.lat, g.lon, g.alt, None)); }
        let home = self.game.kind().filter(|k| matches!(k, Kind::Circuit | Kind::Glide | Kind::Land)).map(|_| self.plan.field); let i = self.plan.dest.or(home)?; let a = &self.airports.list[i]; Some((format!("{} {}", a.ident, a.city), a.lat, a.lon, a.elev, Some(i)))
    }
    fn toggle_nav(&mut self) {
        if self.nav.is_some() { self.nav = None; return self.toast("The autopilot holds the heading", Tone::Info, 2.0); } if self.plane.fail.ap { return self.toast("The autopilot has failed.", Tone::Warn, 2.0); } if self.plane.on_ground { return self.toast("Take off first, then press N", Tone::Info, 2.0); }
        let Some((name, la, lo, h, _)) = self.target() else { return self.toast("Choose where to go on the map first (M)", Tone::Info, 3.0) }; if !self.ap.on { self.ap.engage(&self.plane); }
        let d = dist(self.plane.d.lat, self.plane.d.lon, la, lo); let high = Autopilot::height(&self.plane.def, d, h.max(self.plane.d.ground_h)); self.ap.alt = self.ap.alt.max(high); self.nav = Some(false); self.toast(format!("The autopilot flies to {name}"), Tone::Good, 3.0);
    }
    fn steer(&mut self) {
        let Some(mut fin) = self.nav else { return }; let Some((name, la, lo, h, field)) = self.target() else { self.nav = None; return }; let d = self.plane.d;
        let Some(i) = field else { self.ap.hdg = bearing(d.lat, d.lon, la, lo); self.ap.alt = self.ap.alt.max(h); self.ap.speed = cruise(&self.plane.def, d.alt); return };
        let ap = self.airports.clone(); let w = self.ap.approach(&self.plane, &ap.list[i], (self.plan.wind.0, self.plan.wind.1), &mut fin); self.nav = Some(fin);
        match w { Some(Word::LinedUp) => { let w = if self.plane.def.gear_retract { "Lined up for the runway. Put the flaps (]) and the wheels (G) down." } else { "Lined up for the runway. Put the flaps down (])." }; self.toast(w, Tone::Info, 6.0); } Some(Word::YourPlane) => { self.ap.on = false; self.nav = None; self.toast(format!("Your plane! Land it at {name}."), Tone::Warn, 5.0); } None => {} }
    }
    /// the next big airport around as the place to go (without opening the map)
    fn cycle_dest(&mut self) {
        if self.plan.mode != Mode::Free || self.plan.mission.is_some() { return; } let (la, lo) = (self.plane.d.lat, self.plane.d.lon); let mut l: Vec<usize> = self.airports.near(la, lo, 400_000.0).into_iter().filter(|i| self.airports.list[*i].large && *i != self.plan.field).take(8).collect(); if l.is_empty() { l = self.airports.near(la, lo, 400_000.0).into_iter().take(8).collect(); } if l.is_empty() { return; }
        let n = self.plan.dest.and_then(|d| l.iter().position(|i| *i == d)).map(|p| (p + 1) % l.len()).unwrap_or(0); self.set_dest(Some(l[n]));
    }
    pub fn set_dest(&mut self, d: Option<usize>) { self.plan.dest = d; if self.nav.is_some() { self.nav = Some(false); } match d { Some(i) => { let a = &self.airports.list[i]; let t = format!("To {} {}: {}. Press N and the autopilot flies there.", a.ident, a.name, modes::far(dist(self.plane.d.lat, self.plane.d.lon, a.lat, a.lon))); self.toast(t, Tone::Good, 5.0); } None => self.nav = None } }

    // ---- every frame
    pub fn fly(&mut self, dt: f64, inp: &Input, first: bool) {
        let p = &mut self.plane; if let Some(t) = inp.throttle_set { p.thr = t; } let (mut e, mut a) = (inp.e, inp.a); let hold = self.game.course.as_ref().is_some_and(|c| c.count > 0.0);
        if hold { self.game.update(dt, &mut self.plane, &self.frame, &self.world, &self.airports, &mut self.career, &mut self.ap.on); self.fetch_messages(); return; } // the countdown: everything waits
        if self.ap.on {
            self.ap.hdg = wrap360(self.ap.hdg + a * 14.0 * dt); self.ap.alt += -e * 27.0 * dt; self.ap.speed = (self.ap.speed + inp.throttle_step * 14.0 * dt).clamp(p.def.vs1 / KT * 1.1, p.def.vcruise / KT); if self.nav.is_some() && (e.abs() > 0.3 || a.abs() > 0.3) { self.nav = None; self.toast("You steer the autopilot now", Tone::Info, 2.0); } self.steer(); if self.ap.on { (e, a) = self.ap.step(&mut self.plane, dt); }
        } else { p.thr = (p.thr + inp.throttle_step * dt).clamp(0.0, 1.0); if first && p.park && p.thr > 0.35 && p.on_ground { p.park = false; self.toast("Parking brake released", Tone::Info, 1.5); } }
        let p = &mut self.plane; p.trim = (p.trim + inp.trim * dt).clamp(-1.0, 1.0); p.brake = if inp.brake { 1.0 } else { 0.0 }; let mut stick = p.stick(e, a); stick.r = inp.r;
        p.simulate(dt, stick, &self.frame, &self.world); if p.on_ground { self.ap.on = false; self.nav = None; } else { self.flown = true; }
        for ev in std::mem::take(&mut self.plane.events) { self.event(ev); }
        self.game.update(dt, &mut self.plane, &self.frame, &self.world, &self.airports, &mut self.career, &mut self.ap.on);
        let (p, d) = (&self.plane, &self.plane.d); let s = Sample { on_ground: p.on_ground, agl: d.agl, gs: d.gs, alt: d.alt, mach: d.mach, ias_kt: d.ias * KT, bank: d.bank, pitch_rate: p.omega.x * RAD, roll_rate: -p.omega.z * RAD, balloon: self.life.nearest_balloon };
        if let Some(g) = self.career.tick(&s, dt) { self.arrived(g); }
        self.fetch_messages(); if !self.replay.on() { self.replay.record(&self.plane, &self.frame, dt); }
        let (w, sn) = self.weather.falling(self.plane.d.alt); self.fx.plane(&self.plane, &self.points[self.plan.plane], dt, w, sn.max(if self.weather.k().snow > 0.0 { 1.0 } else { 0.0 })); self.surroundings(dt); self.rebase();
        let g = self.plane.d.g; let t = if g > 5.2 { (g - 5.2) * 0.45 } else if g < -2.6 { -(-2.6 - g) * 0.5 } else { 0.0 }; self.gloc += (t.clamp(-1.0, 1.0) - self.gloc) * (1.0 - (-dt * if t.abs() > self.gloc.abs() { 0.9 } else { 2.2 }).exp());
    }
    /// what goes on without the pilot: wind, smoke, other planes, the radio
    pub fn surroundings(&mut self, dt: f64) {
        let p = &self.plane; let wind = p.env.wind_at(p.d.alt, p.d.agl.max(20.0), self.time); self.weather.update(dt, wind); if self.weather.thunder { self.audio.cue(Cue::Thunder); } self.fx.update(dt, wind);
        let on = p.d.runway && p.d.agl < 30.0; self.life.update(dt, &self.airports, &self.defs, &self.frame, p.pos, on, wind);
        if self.screen != Screen::Fly { return; } let (ap, names) = (self.airports.clone(), &self.defs); let t = self.life.traffic.iter().map(|t| (t.pos, names[t.plane].name)).collect(); self.radio.on = self.settings.radio; self.radio.update(dt, p, &Around { ap: &ap, mode: self.plan.mode, glide: self.plan.at == StartKind::Glide, from_runway: self.plan.at == StartKind::Runway, wind: (self.plan.wind.1, self.plan.wind.0), traffic: t }); if self.radio.fresh { self.audio.cue(Cue::Squelch); }
    }
    fn event(&mut self, ev: Event) {
        match ev {
            Event::Touchdown { vs, bank, speed, .. } => {
                let fpm = -vs * FPM; let (la, lo, _) = self.frame.to_geo(self.plane.pos); let hdg = self.plane.d.hdg; let water = self.plane.d.water; self.audio.cue(Cue::Touchdown(fpm as f32)); self.fx.touchdown(speed, fpm, water);
                let g = match self.airports.runway_at(la, lo) { Some(rw) => { let (al, cr) = rw.local(la, lo); let s = if wrap180(hdg - rw.hdg1).abs() < 90.0 { 1.0 } else { -1.0 }; let at = self.airports.near(la, lo, 9000.0).into_iter().map(|i| &self.airports.list[i]).find(|a| a.runways.iter().any(|r| std::ptr::eq(r, rw))); Grade::on_runway(fpm, cr * s, al * s + rw.len / 2.0, bank, rw.width, at.map(|a| (a.ident.clone(), a.cc.clone())).unwrap_or_default()) } None => Grade::off(fpm, bank) };
                let t = if g.airport.is_some() { format!("{} {fpm:.0} ft/min, {:.0} m from the centre line", if fpm < 60.0 { "Butter!" } else if fpm < 150.0 { "Smooth!" } else if fpm < 300.0 { "Good." } else if fpm < 500.0 { "Firm." } else { "Hard!" }, g.cross.abs()) } else { format!("Down off the runway: {fpm:.0} ft/min") }; if self.flown && self.career.f.airborne { self.toast(t, if fpm < 300.0 { Tone::Good } else { Tone::Info }, 4.0); }
                let night = is_night(self.sun().y.asin() * RAD); self.career.touchdown(g, self.game.t, night);
            }
            Event::Crash(why) => { self.audio.cue(Cue::Crash); let water = self.plane.d.water; self.fx.crash(self.plane.pos, water); let m = self.plan.mode.id(); self.career.crashed(m); self.down_text = why; self.screen = Screen::Down; self.down_since = self.time; self.want_focus = true; self.ap.on = false; self.nav = None; self.warp = 1; }
            Event::Scrape(at) => { if self.time - self.scraped > 0.5 { self.audio.cue(Cue::Scrape); self.scraped = self.time; } self.fx.sparks(&self.plane, at); }
        }
    }
    fn arrived(&mut self, g: Grade) {
        let ap = self.airports.clone(); let at = g.airport.as_ref().and_then(|a| ap.by_ident(&a.0)); let key = format!("land:{}:{}", g.airport.as_ref().map(|a| a.0.as_str()).unwrap_or(""), self.plane.def.id); let best = self.career.s.best_times.get(&key).map(|v| *v as u32); let (w, dead, m) = (self.weather.k().id, !self.plane.engine_on, self.plan.mode.id()); self.game.arrived(&mut self.career, &g, at, &mut self.plane, best);
        self.career.arrived(&g, w, dead, m); if g.airport.is_some() && best.is_none_or(|b| g.total > b) { self.career.s.best_times.insert(key, g.total as f64); } self.career.dirty = true; if at.is_some_and(|a| Some(a.ident.as_str()) == self.plan.dest.map(|d| ap.list[d].ident.as_str())) { self.plan.dest = None; }
    }
    /// what the game and the career have to say
    pub fn fetch_messages(&mut self) {
        for m in std::mem::take(&mut self.game.msgs) { match m { Msg::Toast(s, t, secs) => if s != "GO!" { self.toast(s, t, secs) }, Msg::Sound(s) => self.cue(s), Msg::Fireworks => { let f = self.plane.quat * DVec3::NEG_Z; let at = self.plane.pos + DVec3::new(f.x, 0.0, f.z).normalize_or(DVec3::NEG_Z) * 380.0; self.fx.fireworks(at); for i in 0..5 { self.booms.push(self.time + 0.45 + i as f64 * 0.55); } } Msg::Card(c) => { self.card = Some(c); self.screen = Screen::Card; self.want_focus = true; self.warp = 1; self.career.save_if_needed(); } } }
        let now = self.time; if self.booms.iter().any(|t| *t < now) { self.booms.retain(|t| *t >= now); self.audio.cue(Cue::Boom); }
        for n in std::mem::take(&mut self.career.news) { match n { News::Award(id, title, how) => { self.toast(format!("Achievement: {title}. {how}"), Tone::Good, 6.0); self.audio.cue(Cue::Chime); self.steam.unlock(id); } News::Rank(r) => { self.toast(format!("New rank: {r}!"), Tone::Good, 7.0); self.audio.cue(Cue::Win); } News::Xp(_) => {} } }
        if self.career.dirty && self.time - self.saved_at > 8.0 { self.saved_at = self.time; self.career.save_if_needed(); }
    }

    // ---- replay and photo mode
    pub fn open_replay(&mut self) { if self.screen == Screen::Down && self.time - self.down_since < 0.6 { return; } self.fx.clear(); if !self.replay.open(&mut self.plane, self.view, &self.frame) { return self.toast("Fly a little first, then watch it again", Tone::Info, 2.5); } self.back = self.screen; self.screen = Screen::Replay; self.view = 3; self.tower = None; self.career.unlock("ENCORE"); self.fetch_messages(); self.screen = Screen::Replay; }
    pub fn close_replay(&mut self) { if let Some((v, f)) = self.replay.close(&mut self.plane) { self.move_frame(f); self.view = v; self.tower = None; self.cam_hdg = self.plane.d.hdg; self.fx.clear(); } self.screen = self.back; self.want_focus = true; }
    pub fn open_photo(&mut self) { self.photo = Photo { dist: self.plane.def.len * 2.1 + 6.0, yaw: self.plane.d.hdg + 215.0, pitch: 8.0, fov: 45.0, roll: 0.0, look: self.photo.look, hour: self.plan.hour, back: self.screen }; self.screen = Screen::Photo; self.want_focus = true; }
    pub fn close_photo(&mut self) { self.plan.hour = self.photo.hour; self.screen = self.photo.back; self.want_focus = true; }

    // ---- the sun and the moon
    fn sky_dir(&self, dec: f64, ha: f64) -> DVec3 { let la = self.frame.to_geo(self.plane.pos).0 * DEG; let el = (la.sin() * dec.sin() + la.cos() * dec.cos() * ha.cos()).clamp(-1.0, 1.0).asin(); let az = (-dec.cos() * ha.sin()).atan2(dec.sin() * la.cos() - dec.cos() * la.sin() * ha.cos()); DVec3::new(el.cos() * az.sin(), el.sin(), -el.cos() * az.cos()) }
    fn dec(day: f64) -> f64 { 23.44 * DEG * ((360.0 / 365.0 * (day - 81.0)) * DEG).sin() }
    pub fn sun(&self) -> DVec3 { self.sky_dir(Self::dec(self.plan.day), (self.plan.hour - 12.0) * 15.0 * DEG) }
    /// the moon, behind the sun by its age
    pub fn moon(&self) -> DVec3 { let days = crate::career::now_secs() as f64 / 86_400.0 - 10_962.76; let age = if self.plan.mission.is_some() { 0.42 } else { (days / 29.53).rem_euclid(1.0) }; self.sky_dir(Self::dec(self.plan.day + age * 365.0), (self.plan.hour - 12.0) * 15.0 * DEG - age * std::f64::consts::TAU) }

    // ---- cameras
    pub fn camera(&mut self, dt: f64, ctx: &egui::Context, inp: &Input) -> Cam {
        let fov = self.settings.fov * DEG; let free = !ctx.egui_wants_pointer_input() && !self.settings.mouse; let (drag, held) = ctx.input(|i| (if i.pointer.primary_down() && free { i.pointer.delta() } else { egui::Vec2::ZERO }, i.pointer.primary_down()));
        if self.screen == Screen::Photo { return self.photo_camera(dt, ctx, inp, drag); }
        self.look.0 += drag.x as f64 * 0.006 + inp.look.0 as f64 * dt * 2.4; self.look.1 = (self.look.1 + drag.y as f64 * 0.005 - inp.look.1 as f64 * dt * 1.8).clamp(-1.2, 1.2); if !held && inp.look == (0.0, 0.0) && self.view != 2 { let k = (-dt * 1.6).exp(); self.look.0 *= k; self.look.1 *= k; }
        let p = &self.plane; let (q, def) = (p.quat, &p.def); let jet = def.engine == Engine::Jet; let shake = if p.on_ground { (p.d.gs / 60.0).min(1.0) * 0.006 } else { p.buffet * 0.02 + p.env.turb * 0.002 }; let n = |k: f64| (vnoise(self.time * 13.0, k) - 0.5) * 2.0 * shake;
        match self.view {
            1 => { let s = (p.d.g - 1.0).clamp(-2.0, 4.0); let eye = p.pos + q * (DVec3::from(def.eye) + DVec3::new(-p.d.turn * 0.0006, -0.006 * s, 0.004 * s) + DVec3::new(n(1.3), n(7.7), 0.0)); let lq = q * DQuat::from_rotation_y(-self.look.0) * DQuat::from_rotation_x(-self.look.1 - 0.035); Cam { pos: eye, fwd: lq * DVec3::NEG_Z, up: lq * DVec3::Y, fov: fov * 1.02, near: 0.08 } }
            4 | 5 => { let (at, to) = if self.view == 4 { (DVec3::new(-def.b * 0.52 - 0.6, def.len * 0.10 + 0.5, def.len * 0.30), DVec3::new(def.b * 0.12, 0.0, -def.len * 1.3)) } else { (DVec3::new(0.0, def.model.rad * 1.4 + def.model.fin * 1.1 + 0.5, def.len * 0.62), DVec3::new(0.0, 0.0, -def.len * 1.5)) }; let lq = DQuat::from_axis_angle(q * DVec3::Y, -self.look.0) * DQuat::from_axis_angle(q * DVec3::X, -self.look.1); let f = lq * (q * (to - at)).normalize(); Cam { pos: p.pos + q * (at + DVec3::new(n(1.3), n(7.7), 0.0)), fwd: f, up: q * DVec3::Y, fov, near: 0.25 } }
            3 => {
                let need = match self.tower { None => true, Some(t) => (t - p.pos).length() > 1100.0 };
                if need { let t = p.d.track * DEG; let f = DVec3::new(t.sin(), 0.0, -t.cos()); let side = DVec3::new(-f.z, 0.0, f.x); let low = p.d.agl < 250.0; let mut pos = p.pos + f * (p.d.gs.max(25.0) * 7.0).min(700.0) + side * if low { 60.0 } else { 40.0 + def.len * 1.6 }; let g = self.frame.to_geo(pos); let gh = self.world.ground(g.0, g.1).h; pos.y += if low { gh + 4.0 - g.2 } else { -12.0 }; self.tower = Some(pos); }
                let t = self.tower.unwrap(); let v = self.plane.pos - t; let far = v.length(); Cam { pos: t, fwd: v.normalize(), up: DVec3::Y, fov: (2.0 * (def.len * 2.2 / far).atan()).clamp(4.0 * DEG, fov * 0.75), near: 0.4 }
            }
            v => {
                let dist = def.len * 1.25 + 5.0 + if jet { 2.0 } else { 0.0 }; let (yaw, pitch); let menu = self.screen == Screen::Menu;
                if v == 0 { let k = 1.0 - (-dt * 3.2).exp(); self.cam_hdg += wrap180(p.d.hdg - self.cam_hdg) * k; self.cam_pitch += (p.d.pitch * 0.5 - self.cam_pitch) * k; yaw = self.cam_hdg * DEG + self.look.0; pitch = self.cam_pitch * DEG - self.look.1 - 0.12; }
                else { self.orbit += dt * if menu { 0.06 } else { 0.12 }; yaw = self.orbit + self.look.0 + p.d.hdg * DEG + 2.4; pitch = -0.16 - self.look.1; }
                let back = DQuat::from_euler(glam::EulerRot::YXZ, -yaw, pitch.clamp(-1.35, 1.2), 0.0) * DVec3::new(0.0, 0.0, dist * if menu { 0.92 } else { 1.0 }); let mut pos = p.pos + back; pos.y += def.len * 0.05; let to = p.pos + DVec3::new(0.0, def.model.rad * if v == 0 { 0.9 } else { 0.4 }, 0.0) + if v == 0 { q * DVec3::NEG_Z * def.len * 0.4 } else { DVec3::ZERO };
                let g = self.frame.to_geo(pos); let gh = self.world.ground(g.0, g.1).h; if g.2 - gh < 2.0 { pos.y += 2.0 - (g.2 - gh); } self.cam_pos = pos; let mut f = (to - pos).normalize(); if menu { f = DQuat::from_rotation_y(self.menu_turn) * f; } Cam { pos: pos + DVec3::new(n(1.3), n(7.7), 0.0), fwd: f, up: DVec3::Y, fov, near: 0.4 }
            }
        }
    }
    fn photo_camera(&mut self, dt: f64, ctx: &egui::Context, inp: &Input, drag: egui::Vec2) -> Cam {
        let free = !ctx.egui_wants_pointer_input(); let wheel = if free { ctx.input(|i| i.smooth_scroll_delta().y) as f64 } else { 0.0 }; let h = &mut self.photo; let len = self.plane.def.len; h.yaw += drag.x as f64 * 0.3 + (inp.look.0 as f64) * dt * 90.0; h.pitch = (h.pitch + drag.y as f64 * 0.22 + inp.look.1 as f64 * dt * 60.0).clamp(-60.0, 86.0); h.dist = (h.dist * (-wheel * 0.0016 - inp.zoom as f64 * dt).exp()).clamp(len * 0.35, len * 40.0);
        let (y, p) = (h.yaw * DEG, h.pitch * DEG); let at = self.plane.pos + DVec3::new(y.sin() * p.cos(), p.sin(), -y.cos() * p.cos()) * h.dist; let g = self.frame.to_geo(at); let gh = self.world.ground(g.0, g.1).h; let mut pos = at; if g.2 - gh < 1.0 { pos.y += 1.0 - (g.2 - gh); } let f = (self.plane.pos - pos).normalize(); let r = f.cross(DVec3::Y).normalize_or(DVec3::X); let u = r.cross(f); let a = h.roll * DEG; Cam { pos, fwd: f, up: u * a.cos() + r * a.sin(), fov: h.fov * DEG, near: 0.2 }
    }

    /// a pilot made of code, to test the whole game without anyone at the keys: takes off and climbs away
    pub fn scripted(&mut self, inp: &mut Input) {
        let p = &self.plane; if self.game.t < 0.3 && p.on_ground { inp.throttle_set = Some(1.0); } let (ias, agl) = (p.d.ias * KT, p.d.agl); let s = self.args.script.as_deref().unwrap_or("");
        if s == "nav" && agl > 120.0 && self.nav.is_none() && !self.ap.on && !self.was_nav { inp.actions.push(Action::NavMode); self.was_nav = true; }
        if self.ap.on { if self.nav == Some(true) { if p.def.gear_retract && p.gear_cmd < 0.5 { inp.actions.push(Action::Gear); } if p.flap_idx < p.def.approach_flaps && ias < p.def.vfe { inp.actions.push(Action::FlapsDown); } } else { if p.def.gear_retract && p.gear_cmd > 0.5 && agl > 25.0 { inp.actions.push(Action::Gear); } if p.flap_idx > 0 && ias > p.def.vs1 * 1.2 { inp.actions.push(Action::FlapsUp); } } return; }
        if self.was_nav && agl < 130.0 { // the last bit: hold the slope, round out, stop
            let vs = if agl > 12.0 { -p.def.vapp / KT * 0.052 } else { -0.5 - agl * 0.12 }; inp.e = clamp((vs - p.d.vs) * 0.09, -0.3, 0.5); inp.a = clamp(-p.d.bank * 0.03, -0.3, 0.3); if agl < 9.0 || p.on_ground { inp.throttle_set = Some(0.0); } if p.on_ground { inp.brake = true; inp.e = 0.0; } return;
        }
        if ias > p.def.vr * 0.98 || !p.on_ground { inp.e = clamp((9.0 - p.d.pitch) * 0.05, -0.3, 0.5); inp.a = clamp(-p.d.bank * 0.03, -0.3, 0.3); } if agl > 25.0 && p.def.gear_retract && p.gear_cmd > 0.5 { inp.actions.push(Action::Gear); } if agl > 120.0 && p.flap_idx > 0 { inp.actions.push(Action::FlapsUp); }
    }
}
