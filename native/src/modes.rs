//! The rules of every kind of flight: free flying, the landing challenge, rings, races and the missions, with crates to
//! drop, fuel that runs out and things that break. It only looks at the plane and tells the app what to show.
use crate::airports::{Airport, Airports};
use crate::career::{stars_by_score, Career, Grade, Kind, Mission};
use crate::geo::*;
use crate::physics::{Aircraft, Surface};
use crate::planes::{Engine, PlaneDef};
use glam::{DQuat, DVec3};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode { Free, Landing, Rings, Race }
impl Mode { pub const ALL: [(Mode, &'static str, &'static str); 4] = [(Mode::Free, "Free flight", "Go anywhere. The whole world is open."), (Mode::Landing, "Landing challenge", "Start on the approach and land. Scored out of 100."), (Mode::Rings, "Rings", "Twelve rings in the sky against the clock."), (Mode::Race, "Air race", "Ten gates against three computer pilots.")]; pub fn id(self) -> &'static str { match self { Mode::Free => "free", Mode::Landing => "landing", Mode::Rings => "rings", Mode::Race => "race" } } }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tone { Info, Good, Warn }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sound { Chime, Win, Warn, Click, Beep, Go }
/// the card at the end of a flight
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card { pub title: String, pub good: bool, pub stars: u8, pub of: u8, pub grade: Option<(String, u32)>, pub lines: Vec<(String, String)>, pub text: String, pub xp: u32, pub next: Option<String> }
#[derive(Clone, Debug, PartialEq)]
pub enum Msg { Toast(String, Tone, f64), Card(Card), Sound(Sound), Fireworks }

pub struct Ring { pub lat: f64, pub lon: f64, pub alt: f64, pub hdg: f64, pub radius: f64, pub at: DVec3, pub n: DVec3, pub passed: bool } // at, n: earth-centred
pub struct Racer { pub name: &'static str, pub col: [f32; 3], pub livery: usize, pub speed: f64, pub s: f64, side: f64, pub done: Option<f64>, pub pos: DVec3, pub quat: DQuat } // pos: earth-centred
pub struct Course { pub rings: Vec<Ring>, pub next: usize, pub time: f64, pub count: f64, pub race: bool, pub racers: Vec<Racer>, pub missed: u32, path: Vec<(f64, DVec3)>, pub done: bool, last: Option<DVec3> }
pub struct Crate { pub p: DVec3, pub v: DVec3, pub t: f64, pub down: bool, pub turn: f64 } // p: in the game's frame (moved with it)
pub struct Goal { pub name: String, pub lat: f64, pub lon: f64, pub alt: f64, pub done: bool }

pub struct Game {
    pub mode: Mode, pub mission: Option<Mission>, pub t: f64, pub over: bool, pub msgs: Vec<Msg>,
    pub course: Option<Course>, pub goals: Vec<Goal>, pub crates: Vec<Crate>, pub left: u32, dists: Vec<f64>, away: bool,
    pub field: usize, pub from: (f64, f64, f64), late: Option<(f64, Msg)>, pub failures: u8, next_fail: f64, low_fuel: bool, seed: i32, pub burn: bool,
}

/// seconds as 1:02.3
pub fn clock(t: f64) -> String { let d = (t * 10.0).round() as i64; format!("{}:{:02}.{}", d / 600, d / 10 % 60, d % 10) }
pub fn far(m: f64) -> String { if m < 950.0 { format!("{:.0} m", (m / 10.0).round() * 10.0) } else if m < 20_000.0 { format!("{:.1} km", m / 1000.0) } else { format!("{:.0} km", m / 1000.0) } }
pub fn nth(n: usize) -> &'static str { ["1st", "2nd", "3rd", "4th"][n.clamp(1, 4) - 1] }
pub fn is_jet(d: &PlaneDef) -> bool { d.engine == Engine::Jet }
/// hours of flight on full tanks
fn hours(id: &str) -> f64 { match id { "trainer" => 4.0, "aero" => 2.0, "bizjet" => 3.5, _ => 5.0 } }

/// gates over the real ground: `ground` gives its height
#[allow(clippy::too_many_arguments)]
pub fn course(ground: &mut dyn FnMut(f64, f64) -> f64, lat: f64, lon: f64, hdg: f64, def: &PlaneDef, race: bool, seed: i32) -> Course {
    let (jet, aero) = (is_jet(def), def.id == "aero"); let n = if race { 10 } else { 12 };
    let gap = match (race, jet, aero) { (true, true, _) => 3200.0, (true, _, true) => 1600.0, (true, ..) => 1300.0, (false, true, _) => 2400.0, (false, _, true) => 1000.0, _ => 800.0 };
    let radius = match (race, jet, aero) { (true, true, _) => 130.0, (true, ..) => 65.0, (false, true, _) => 90.0, (false, _, true) => 28.0, _ => 36.0 };
    let (lo, hi, grad) = if jet { (250.0, 600.0, 0.07) } else { (130.0, 380.0, 0.12) }; let r = |k: i32| hash2(seed, k);
    let (mut la, mut lo_, mut h, mut turn) = (lat, lon, hdg, 0.0); let mut pts = vec![]; let mut gs = vec![]; let g0 = ground(lat, lon);
    for i in 0..n { turn = if i == 0 { 0.0 } else { turn * 0.5 + lerp(-38.0, 38.0, r(i)) * 0.6 }; h = wrap360(h + turn); let q = dest(la, lo_, h, if i == 0 { gap * 1.4 } else { gap }); let mut g = ground(q.0, q.1); for k in [0.25, 0.5, 0.75] { g = g.max(ground(lerp(la, q.0, k), lerp(lo_, q.1, k))); } pts.push((q.0, q.1, la, lo_)); gs.push(g); la = q.0; lo_ = q.1; }
    let n = n as usize; let mut al: Vec<f64> = gs.iter().enumerate().map(|(i, g)| g + lerp(lo, hi, r(100 + i as i32))).collect(); al[0] = al[0].max(g0 + lo);
    for i in 1..n { al[i] = clamp(al[i], al[i - 1] - gap * grad, al[i - 1] + gap * grad); } for i in 0..n { al[i] = al[i].max(gs[i] + lo); } for i in (0..n - 1).rev() { al[i] = al[i].max(al[i + 1] - gap * grad); }
    let rings: Vec<Ring> = (0..n).map(|i| { let p = pts[i]; let inb = bearing(p.2, p.3, p.0, p.1); let out = if i < n - 1 { bearing(p.0, p.1, pts[i + 1].0, pts[i + 1].1) } else { inb }; let hd = wrap360(inb + wrap180(out - inb) / 2.0); let at = ecef(p.0, p.1, al[i]); let f = Frame::new(p.0, p.1); let n = f.to_ecef(DVec3::new((hd * DEG).sin(), 0.0, -(hd * DEG).cos())) - f.origin; Ring { lat: p.0, lon: p.1, alt: al[i], hdg: hd, radius, at, n, passed: false } }).collect();
    let racers = if race { let v = def.vcruise.min(def.vno) / KT; [("Red", [1.0, 0.25, 0.2], 0.86, 1usize, -1.0), ("Teal", [0.2, 0.9, 0.85], 0.92, 2, 1.0), ("Purple", [0.75, 0.4, 1.0], 0.97, 3, 2.0)].map(|(name, col, k, livery, side)| Racer { name, col, livery, speed: v * k, s: 0.0, side, done: None, pos: DVec3::ZERO, quat: DQuat::IDENTITY }).into() } else { vec![] };
    Course { rings, next: 0, time: 0.0, count: 3.6, race, racers, missed: 0, path: vec![], done: false, last: None }
}
impl Course {
    /// where the flight begins: behind and level with the first ring, at least this high
    pub fn start_alt(&self, ground: f64, jet: bool) -> f64 { self.rings[0].alt.max(ground + if jet { 300.0 } else { 150.0 }) }
    /// the racers' line: a smooth curve through the middle of every gate
    pub fn lay(&mut self, from: DVec3) {
        let mut p = vec![from]; p.extend(self.rings.iter().map(|r| r.at)); let l = self.rings.last().unwrap(); p.push(l.at + l.n * 4000.0);
        let mut out = vec![(0.0, from)]; let mut s = 0.0;
        for i in 0..p.len() - 1 { let (a, b, c, d) = (if i > 0 { p[i - 1] } else { p[0] * 2.0 - p[1] }, p[i], p[i + 1], if i + 2 < p.len() { p[i + 2] } else { p[i + 1] * 2.0 - p[i] });
            for k in 1..=16 { let t = k as f64 / 16.0; let q = ((b * 2.0) + (c - a) * t + (a * 2.0 - b * 5.0 + c * 4.0 - d) * t * t + (b * 3.0 - a - c * 3.0 + d) * t * t * t) * 0.5; s += (q - out.last().unwrap().1).length(); out.push((s, q)); } }
        self.path = out;
    }
    fn on_path(&self, s: f64) -> DVec3 { let i = self.path.partition_point(|p| p.0 < s).clamp(1, self.path.len() - 1); let (a, b) = (self.path[i - 1], self.path[i]); a.1.lerp(b.1, ((s - a.0) / (b.0 - a.0).max(1e-6)).clamp(0.0, 1.0)) }
    fn finish_s(&self) -> f64 { self.path.get(self.rings.len() * 16).map(|p| p.0).unwrap_or(1e9) }
    /// the racers' places in the frame of the view
    pub fn show(&self, r: &Racer, fr: &Frame) -> (DVec3, DQuat) {
        let (p, q, w) = (fr.to_local(self.on_path(r.s)), fr.to_local(self.on_path(r.s + 30.0)), fr.to_local(self.on_path(r.s + 130.0))); let d = (q - p).normalize_or(DVec3::NEG_Z); let hd = d.x.atan2(-d.z) * RAD; let e = (w - q).normalize_or(d); let turn = wrap180(e.x.atan2(-e.z) * RAD - hd);
        let side = DVec3::new(-d.z, 0.0, d.x); (p + side * r.side * 14.0 + DVec3::Y * r.side * 4.0, orient(wrap360(hd), d.y.asin() * RAD, clamp(turn * 3.2, -62.0, 62.0)))
    }
    /// your place now: racers that are further along are ahead
    pub fn place(&self, me: DVec3) -> usize { if self.racers.is_empty() { return 1; } let mine = self.progress(me); 1 + self.racers.iter().filter(|r| r.done.is_some() || r.s > mine).count() }
    fn progress(&self, me: DVec3) -> f64 { let i = self.next.min(self.rings.len()); let at = self.path.get(i * 16 + 16).or(self.path.last()).map(|p| p.0).unwrap_or(0.0); if i < self.rings.len() { at - (self.rings[i].at - me).length() } else { self.finish_s() } }
}

impl Game {
    pub fn new(mode: Mode, mission: Option<Mission>, field: usize, from: (f64, f64, f64), failures: u8, burn: bool, seed: i32) -> Game {
        let mut g = Game { mode, mission, t: 0.0, over: false, msgs: vec![], course: None, goals: vec![], crates: vec![], left: 6, dists: vec![], away: false, field, from, late: None, failures, next_fail: 0.0, low_fuel: false, seed, burn };
        g.plan(); g
    }
    pub fn kind(&self) -> Option<Kind> { self.mission.as_ref().map(|m| m.kind) }
    fn r(&mut self) -> f64 { self.seed = self.seed.wrapping_add(13); hash2(self.seed, 991) }
    fn plan(&mut self) { let r = self.r(); self.next_fail = match self.failures { 0 => f64::INFINITY, k => -(1.0 - r).max(1e-6).ln() * if k == 2 { 150.0 } else { 700.0 } + 45.0 }; }
    pub fn toast(&mut self, s: impl Into<String>, t: Tone, secs: f64) { self.msgs.push(Msg::Toast(s.into(), t, secs)); }
    pub fn sound(&mut self, s: Sound) { self.msgs.push(Msg::Sound(s)); }
    /// put the mission's sights or markers on the ground
    pub fn set_goals(&mut self, ground: &mut dyn FnMut(f64, f64) -> f64) { if let Some(m) = &self.mission { self.goals = m.points.iter().map(|p| Goal { name: p.name.clone(), lat: p.lat, lon: p.lon, alt: ground(p.lat, p.lon).max(0.0) + p.ft / FT, done: false }).collect(); } }

    fn win(&mut self, c: &mut Career, stars: u8, detail: String) {
        let Some(m) = self.mission.clone() else { return }; if self.over { return; } self.over = true; let xp = c.finish_mission(&m, stars); self.sound(Sound::Win); self.msgs.push(Msg::Fireworks);
        let l = &crate::career::book().missions; let next = l.iter().position(|x| x.id == m.id).and_then(|i| l.get(i + 1)).map(|x| x.id.clone());
        self.late = Some((if matches!(m.kind, Kind::Climb | Kind::Tour | Kind::Drop) { 2.2 } else { 1.0 }, Msg::Card(Card { title: "Mission complete!".into(), good: true, stars, of: 3, lines: vec![], text: format!("{}\n{detail}", m.title), xp, next, grade: None })));
    }
    fn lose(&mut self, why: impl Into<String>) { if self.over { return; } self.over = true; self.sound(Sound::Warn); self.late = Some((0.5, Msg::Card(Card { title: "Mission not finished".into(), text: why.into(), ..Default::default() }))); }

    #[allow(clippy::too_many_arguments)]
    pub fn update(&mut self, dt: f64, p: &mut Aircraft, fr: &Frame, ground: &dyn Surface, ap: &Airports, c: &mut Career, ap_on: &mut bool) {
        self.t += dt;
        if let Some((t, m)) = self.late.take() { if t - dt <= 0.0 { self.msgs.push(m); } else { self.late = Some((t - dt, m)); } }
        self.fall(dt, p, fr, ground, c); self.fuel(dt, p); self.break_things(dt, p, ap_on);
        if p.crashed.is_some() { return; }
        self.fly_course(dt, p, fr, c);
        let Some(m) = self.mission.clone() else { return }; if self.over { return; }
        let f = &ap.list[self.field]; let away = dist(p.d.lat, p.d.lon, f.lat, f.lon);
        match m.kind {
            Kind::Climb => if (p.d.alt - f.elev) * FT >= m.goal { let rate = if p.def.id == "liner" { 2200.0 } else if is_jet(&p.def) { 3500.0 } else { 650.0 }; let par = 45.0 + m.goal / rate * 60.0; let t = self.t; self.win(c, if t < par * 1.15 { 3 } else if t < par * 1.5 { 2 } else { 1 }, format!("Time {}", clock(t))); },
            Kind::Circuit => if !self.away && !p.on_ground && away > 1800.0 { self.away = true; self.toast("Good. Now turn back, line up and land.", Tone::Good, 5.0); },
            Kind::Tour => {
                let me = p.pos; for i in 0..self.goals.len() { if self.goals[i].done { continue; } let g = &self.goals[i]; let q = fr.from_geo(g.lat, g.lon, g.alt); if (q.x - me.x).hypot(q.z - me.z) < 420.0 && (q.y - me.y).abs() < 420.0 { self.goals[i].done = true; let n = format!("{}: seen!", self.goals[i].name); self.sound(Sound::Chime); self.toast(n, Tone::Good, 3.0); } }
                if self.goals.iter().all(|g| g.done) { let (mut l, mut a) = (0.0, (f.lat, f.lon)); for g in &self.goals { l += dist(a.0, a.1, g.lat, g.lon); a = (g.lat, g.lon); } let par = 70.0 + l / (p.def.vcruise * 0.75 / KT); c.unlock("TOUR_GUIDE"); let t = self.t; self.win(c, if t < par * 1.2 { 3 } else if t < par * 1.7 { 2 } else { 1 }, format!("Time {}", clock(t))); }
            }
            Kind::Drop => {
                if self.goals.iter().all(|g| g.done) { let avg = self.dists.iter().sum::<f64>() / self.dists.len().max(1) as f64; self.win(c, if avg < m.goal * 0.25 { 3 } else if avg < m.goal * 0.55 { 2 } else { 1 }, format!("Average distance {avg:.0} m")); }
                else if self.left == 0 && self.crates.iter().all(|c| c.down) { self.lose("You ran out of crates."); }
            }
            Kind::Glide => if p.on_ground && p.d.gs < 1.0 && c.f.grade.is_none() && self.t > 10.0 { self.lose("You came down outside the airport."); },
            _ => {}
        }
        if m.kind == Kind::Land && p.on_ground && p.d.gs < 1.0 && c.f.grade.is_none() && self.t > 10.0 { self.lose("You need to touch down and stop on the runway."); }
    }

    fn fly_course(&mut self, dt: f64, p: &Aircraft, fr: &Frame, c: &mut Career) {
        let me = fr.to_ecef(p.pos); let Some(co) = self.course.as_mut() else { return }; if co.done { for r in &mut co.racers { r.s += r.speed * dt; } return; }
        let mut out = vec![];
        if co.count > 0.0 { let was = co.count.ceil(); co.count -= dt; if co.count <= 0.0 { out.push(Msg::Toast("GO!".into(), Tone::Good, 1.2)); out.push(Msg::Sound(Sound::Go)); } else if co.count.ceil() < was && co.count < 3.0 { out.push(Msg::Sound(Sound::Beep)); } self.msgs.extend(out); co.last = Some(me); return; }
        co.time += dt; let end = co.finish_s(); let t = co.time;
        for (i, r) in co.racers.iter_mut().enumerate() { r.s += r.speed * (0.97 + 0.06 * (t * 0.21 + i as f64 * 2.0).sin()) * dt; if r.s >= end && r.done.is_none() { r.done = Some(t); } }
        let last = co.last.replace(me).unwrap_or(me); let i = co.next; let r = &co.rings[i]; let (a, b) = ((last - r.at).dot(r.n), (me - r.at).dot(r.n));
        if a < 0.0 && b >= 0.0 { // through the plane of the ring: inside it?
            let hit = last.lerp(me, a / (a - b)); let d = (hit - r.at).length();
            if d < r.radius * 1.03 { let race = co.race; co.rings[i].passed = true; co.next += 1; out.push(Msg::Sound(Sound::Chime));
                if co.next == co.rings.len() { co.done = true; let place = 1 + co.racers.iter().filter(|r| r.done.is_some()).count(); let missed = co.missed; self.msgs.extend(out); self.finish(c, t, place, race, missed, p); return; } }
            else if d < r.radius * 6.0 { co.missed += 1; out.push(Msg::Toast("Missed it! Turn round and fly through.".into(), Tone::Warn, 3.0)); out.push(Msg::Sound(Sound::Warn)); }
        }
        self.msgs.extend(out);
    }
    fn finish(&mut self, c: &mut Career, time: f64, place: usize, race: bool, missed: u32, p: &Aircraft) {
        if race { c.add_xp([90.0, 60.0, 40.0, 20.0][place.min(4) - 1]); if place == 1 { c.unlock("RACE_WINNER"); c.s.stats.wins += 1; } } else { c.add_xp(45.0); c.unlock("RING_MASTER"); }
        let key = format!("{}:{}:{}", if race { "race" } else { "rings" }, self.field_name(), p.def.id); let old = c.s.best_times.get(&key).copied(); if old.is_none_or(|o| time < o) { c.s.best_times.insert(key, time); } c.dirty = true;
        if let Some(m) = self.mission.clone() {
            if race { if place as f64 <= m.goal { self.win(c, (4 - place.min(3)) as u8, format!("{} place · {}", nth(place), clock(time))); } else { self.lose(format!("You came {}. This mission needs {} place{}.", nth(place), nth(m.goal as usize), if m.goal > 1.0 { " or better" } else { "" })); } }
            else { self.win(c, if time <= m.goal { 3 } else if time <= m.goal * 1.3 { 2 } else { 1 }, format!("Time {}", clock(time))); }
            return;
        }
        self.over = true; self.sound(Sound::Win); self.msgs.push(Msg::Fireworks);
        let best = match old { Some(o) if time < o => format!("New best! Old best {}", clock(o)), Some(o) => format!("Best: {}", clock(o)), None => "Your first time here.".into() }; let mut lines = vec![("Time".to_string(), clock(time))]; if missed > 0 { lines.push(("Missed".into(), missed.to_string())); }
        self.late = Some((1.2, Msg::Card(Card { title: if race { if place == 1 { "You won the race!".into() } else { format!("{} place", nth(place)) } } else { "All rings done!".into() }, good: !race || place < 4, stars: if race { 4 - place.min(4) as u8 } else { 0 }, of: if race { 3 } else { 0 }, lines, text: best, ..Default::default() })));
    }
    fn field_name(&self) -> String { format!("{:.2},{:.2}", self.from.0, self.from.1) }

    /// stopped after a landing. `at` is the airport under the wheels
    pub fn arrived(&mut self, c: &mut Career, g: &Grade, at: Option<&Airport>, p: &mut Aircraft, best: Option<u32>) {
        if g.airport.is_some() && p.fuel < 0.98 && !p.fail.engine { p.fuel = 1.0; self.low_fuel = false; self.toast("The tanks are full again.", Tone::Info, 3.0); }
        if let Some(m) = self.mission.clone() { if self.over { return; } let ident = at.map(|a| a.ident.as_str()).unwrap_or("");
            match m.kind {
                Kind::Land => if g.airport.is_none() { self.lose("You need to touch down and stop on the runway."); } else if (g.total as f64) < m.goal { self.lose(format!("The landing scored {}. This mission needs {:.0}.", g.total, m.goal)); } else { self.win(c, stars_by_score(g.total, m.goal), format!("Landing {} / 100", g.total)); },
                Kind::Circuit if self.away && ident == m.airport => if g.total as f64 >= m.goal { self.win(c, stars_by_score(g.total, m.goal), format!("Landing {} / 100", g.total)); } else { self.lose(format!("The landing scored {}. This mission needs {:.0}.", g.total, m.goal)); },
                Kind::Glide => if g.airport.is_some() { self.win(c, stars_by_score(g.total, 30.0), format!("Landing {} / 100", g.total)); } else { self.lose("You came down off the runway."); },
                Kind::Route => if ident == m.dest { let t = clock(self.t); self.win(c, if g.total >= 80 { 3 } else if g.total >= 55 { 2 } else { 1 }, format!("Landing {} / 100 · {t}", g.total)); } else { self.toast(format!("This is not {} yet.", m.dest), Tone::Warn, 4.0); },
                _ => {}
            }
            return;
        }
        let card = Self::landing_card(g, best);
        if self.mode == Mode::Landing { self.over = true; self.sound(Sound::Win); self.msgs.push(Msg::Card(card)); }
        else if g.airport.is_some() { self.sound(Sound::Chime); self.toast(format!("Landed at {}: {} / 100 ({})", at.map(|a| a.name.as_str()).unwrap_or(ident_of(g)), g.total, g.letter()), Tone::Good, 7.0); }
    }
    pub fn landing_card(g: &Grade, best: Option<u32>) -> Card {
        if g.airport.is_none() { return Card { title: "Off the runway".into(), text: "You are down and in one piece, but not on a runway.".into(), ..Default::default() }; }
        let side = if g.cross > 0.0 { "right" } else { "left" };
        Card { title: "Landed!".into(), good: true, stars: ((g.total as f64 / 20.0).round() as u8).min(5), of: 5, grade: Some((g.letter().into(), g.total)), xp: 0, next: None,
            lines: vec![(format!("Softness ({:.0} ft/min)", g.fpm), format!("{:.0} / 40", g.parts[0])), (format!("Centre line ({:.1} m {side})", g.cross.abs()), format!("{:.0} / 25", g.parts[1])), (format!("Touchdown point ({:.0} m past the threshold)", g.from_thr), format!("{:.0} / 25", g.parts[2])), (format!("Wings level ({:.1}°)", g.bank.abs()), format!("{:.0} / 10", g.parts[3]))],
            text: match best { Some(b) if g.total > b => format!("New best! Old best {b}"), Some(b) => format!("Best here: {b}"), None => "Your first landing here.".into() } }
    }

    // ---- crates
    pub fn drop_crate(&mut self, p: &Aircraft, c: &mut Career) {
        if p.on_ground || p.crashed.is_some() { return self.toast("You can drop crates when you are in the air.", Tone::Info, 2.0); }
        if self.kind() == Some(Kind::Drop) { if self.left == 0 { return self.toast("No crates left.", Tone::Warn, 2.0); } self.left -= 1; } else if self.crates.len() > 8 { self.crates.remove(0); }
        self.crates.push(Crate { p: p.pos + p.quat * DVec3::new(0.0, -1.6, 0.0), v: p.vel, t: 0.0, down: false, turn: p.d.hdg }); c.s.stats.drops += 1; self.sound(Sound::Click);
    }
    pub fn chute_open(t: f64) -> f64 { smooth(1.0, 2.2, t) }
    fn fall(&mut self, dt: f64, pl: &Aircraft, fr: &Frame, ground: &dyn Surface, c: &mut Career) {
        let wind = pl.env.wind_at(100.0, 100.0, self.t); let mut landed = vec![];
        for q in self.crates.iter_mut().filter(|q| !q.down) { q.t += dt; let open = Self::chute_open(q.t); q.v.y -= G * dt; let k = 0.02 + open * 1.3; let h = (k * dt * 1.4).min(1.0); q.v.x += (wind.x - q.v.x) * h; q.v.z += (wind.z - q.v.z) * h; q.v.y += (-6.0 - q.v.y) * ((0.05 + open * 2.5) * dt).min(1.0); q.p += q.v * dt; q.turn += dt * 23.0;
            let g = fr.to_geo(q.p); let gh = ground.ground(g.0, g.1).h; if g.2 <= gh + 0.6 { q.p.y += gh + 0.6 - g.2; q.down = true; landed.push((g.0, g.1)); } }
        for (la, lo) in landed {
            let Some(m) = self.mission.clone() else { continue }; if m.kind != Kind::Drop || self.over { continue; }
            let Some((d, i)) = self.goals.iter().enumerate().filter(|g| !g.1.done).map(|(i, g)| (dist(la, lo, g.lat, g.lon), i)).min_by(|a, b| a.0.total_cmp(&b.0)) else { continue };
            if d <= m.goal { self.goals[i].done = true; self.dists.push(d); let n = self.goals[i].name.clone(); self.sound(Sound::Chime); self.toast(format!("{n}: {d:.0} m from the marker!"), Tone::Good, 5.0); if d < 40.0 { c.unlock("SPECIAL_DELIVERY"); } } else { self.toast(format!("Missed by {}. Try again.", far(d)), Tone::Warn, 5.0); }
        }
    }
    pub fn rebase(&mut self, old: &Frame, new: &Frame) { for c in &mut self.crates { c.p = new.to_local(old.to_ecef(c.p)); } }

    // ---- fuel and failures
    fn fuel(&mut self, dt: f64, p: &mut Aircraft) {
        if !self.burn || !p.engine_on { return; }
        p.fuel = (p.fuel - dt / (hours(p.def.id) * 3600.0) * (0.18 + 0.82 * p.thr)).max(0.0);
        if p.fuel < 0.12 && !self.low_fuel { self.low_fuel = true; self.sound(Sound::Warn); self.toast("The fuel is nearly gone. Land soon!", Tone::Warn, 6.0); }
        if p.fuel <= 0.0 { p.engine_on = false; self.toast("No fuel left. Glide down and land.", Tone::Warn, 8.0); self.sound(Sound::Warn); }
    }
    fn break_things(&mut self, dt: f64, p: &mut Aircraft, ap_on: &mut bool) {
        if self.failures == 0 || self.mode != Mode::Free || self.mission.is_some() || p.on_ground { return; }
        self.next_fail -= dt; if self.next_fail > 0.0 { return; } self.plan();
        let f = p.fail; let mut all = vec![]; if !f.engine { all.push(0); } if !f.flaps { all.push(1); } if !f.ap { all.push(2); } if !f.gear && p.def.gear_retract { all.push(3); } if all.is_empty() { return; }
        let k = all[((self.r() * all.len() as f64) as usize).min(all.len() - 1)]; self.sound(Sound::Warn);
        let t = match k { 0 => { p.fail.engine = true; p.engine_on = false; "ENGINE FAILURE! Lower the nose, keep your speed and find a place to land." } 1 => { p.fail.flaps = true; "The flaps are jammed where they are." } 2 => { p.fail.ap = true; *ap_on = false; "The autopilot has failed. Fly by hand." } _ => { p.fail.gear = true; "The landing gear is jammed. Land gently!" } };
        self.toast(t, Tone::Warn, 9.0);
    }

    /// one line that says what to do now, for the top of the screen
    pub fn task(&self, ap: &Airports, units_ft: bool) -> Option<String> {
        let _ = units_ft; let m = self.mission.as_ref()?; if self.over { return None; }
        let f = &ap.list[self.field]; Some(match m.kind {
            Kind::Climb => format!("Climb to {:.0} ft", f.elev * FT + m.goal), Kind::Circuit => if self.away { format!("Land back at {} (score {:.0} or more)", f.ident, m.goal) } else { "Take off and fly away from the airfield".into() },
            Kind::Land => format!("Land and stop on the runway (score {:.0} or more)", m.goal), Kind::Route => format!("Fly to {} and land", m.dest), Kind::Rings | Kind::Race => return None, Kind::Glide => "No engine: glide down and stop on a runway".into(),
            Kind::Tour => format!("Fly to {}", self.goals.iter().find(|g| !g.done).map(|g| g.name.as_str()).unwrap_or("")), Kind::Drop => format!("Drop a crate (X) at {} · {} left", self.goals.iter().find(|g| !g.done).map(|g| g.name.as_str()).unwrap_or(""), self.left),
        })
    }
}
fn ident_of(g: &Grade) -> &str { g.airport.as_ref().map(|a| a.0.as_str()).unwrap_or("") }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::career::{book, State};
    use crate::physics::Ground;
    struct Flat; impl Surface for Flat { fn ground(&self, _: f64, _: f64) -> Ground { Ground { h: 400.0, water: false, runway: false } } }
    fn career() -> Career { let mut c = Career::new(State::default(), ["trainer", "aero", "bizjet", "liner"].map(String::from).to_vec()); c.new_flight("trainer", "LSMP", "free"); c }
    fn mission(id: &str) -> Mission { book().missions.iter().find(|m| m.id == id).unwrap().clone() }
    fn plane(i: usize) -> Aircraft { let mut p = Aircraft::new(crate::planes::all().remove(i)); p.on_ground = false; p.d.agl = 500.0; p.d.gs = 50.0; p.d.g = 1.0; p }
    fn cards(g: &mut Game) -> Vec<Card> { g.msgs.drain(..).filter_map(|m| if let Msg::Card(c) = m { Some(c) } else { None }).collect() }
    fn field(ap: &Airports, id: &str) -> usize { ap.list.iter().position(|a| a.ident == id).unwrap() }

    #[test]
    fn climbing_wins_the_first_mission() {
        let ap = Airports::load(); let i = field(&ap, "LSMP"); let (mut c, mut p) = (career(), plane(0)); let mut g = Game::new(Mode::Free, Some(mission("first-climb")), i, (0.0, 0.0, 0.0), 0, true, 1); let fr = Frame::new(ap.list[i].lat, ap.list[i].lon); let mut on = false;
        p.d.alt = ap.list[i].elev + 1400.0 / FT; g.update(60.0, &mut p, &fr, &Flat, &ap, &mut c, &mut on); assert!(!g.over); p.d.alt = ap.list[i].elev + 1501.0 / FT; g.update(1.0, &mut p, &fr, &Flat, &ap, &mut c, &mut on); g.update(5.0, &mut p, &fr, &Flat, &ap, &mut c, &mut on);
        let k = cards(&mut g); assert_eq!((k.len(), k[0].stars, k[0].next.as_deref()), (1, 3, Some("first-landing"))); assert!(c.s.xp >= 60); assert!(p.fuel < 1.0);
    }
    #[test]
    fn rings_count_only_when_flown_through() {
        let d = crate::planes::all().remove(1); let mut c = course(&mut |_, _| 500.0, 47.0, 8.0, 90.0, &d, false, 3); assert_eq!(c.rings.len(), 12); for w in c.rings.windows(2) { assert!((w[1].alt - w[0].alt).abs() < 400.0 && dist(w[0].lat, w[0].lon, w[1].lat, w[1].lon) > 900.0); }
        c.count = 0.0; c.lay(ecef(47.0, 8.0, 800.0)); let ap = Airports::load(); let (mut ca, mut p) = (career(), plane(1)); let mut g = Game::new(Mode::Rings, None, 0, (47.0, 8.0, 0.0), 0, false, 1); let fr = Frame::new(47.0, 8.0); let mut on = false;
        let way: Vec<(DVec3, DVec3)> = c.rings.iter().map(|r| (r.at, r.n)).collect(); g.course = Some(c);
        // past the first ring, outside it: not counted
        for s in [-50.0, 50.0] { p.pos = fr.to_local(way[0].0 + way[0].1 * s) + DVec3::new(0.0, 60.0, 0.0); g.update(0.1, &mut p, &fr, &Flat, &ap, &mut ca, &mut on); } assert_eq!((g.course.as_ref().unwrap().next, g.course.as_ref().unwrap().missed), (0, 1));
        for (a, n) in &way { for s in [-50.0, 50.0] { p.pos = fr.to_local(*a + *n * s); g.update(0.1, &mut p, &fr, &Flat, &ap, &mut ca, &mut on); } } assert!(g.course.as_ref().unwrap().done && g.over); g.update(3.0, &mut p, &fr, &Flat, &ap, &mut ca, &mut on); assert_eq!(cards(&mut g)[0].title, "All rings done!"); assert!(ca.has("RING_MASTER"));
    }
    #[test]
    fn racers_fly_the_gates() {
        let d = crate::planes::all().remove(1); let mut c = course(&mut |_, _| 500.0, 47.0, 8.0, 90.0, &d, true, 9); let from = ecef(47.0, 8.0, c.start_alt(500.0, false)); c.lay(from); c.count = 0.0;
        // the line goes through the middle of every gate
        for (i, r) in c.rings.iter().enumerate() { assert!((c.path[(i + 1) * 16].1 - r.at).length() < 1.0); }
        let (ap, mut ca, mut p, fr, mut on) = (Airports::load(), career(), plane(1), Frame::new(47.0, 8.0), false); p.pos = fr.to_local(from); let mut g = Game::new(Mode::Race, None, 0, (47.0, 8.0, 0.0), 0, false, 1); g.course = Some(c);
        for _ in 0..6000 { g.update(0.05, &mut p, &fr, &Flat, &ap, &mut ca, &mut on); } let c = g.course.as_ref().unwrap(); assert!(c.racers.iter().all(|r| r.done.is_some()), "{:?}", c.racers.iter().map(|r| r.s).collect::<Vec<_>>()); assert_eq!(c.place(from), 4); let t = c.racers[2].done.unwrap(); assert!(t > 100.0 && t < 250.0, "{t}");
    }
    #[test]
    fn crates_float_down_and_are_measured() {
        let ap = Airports::load(); let i = field(&ap, "NZQN"); let m = mission("lake-drop"); let (mut c, mut p, mut on) = (career(), plane(0), false); let mut g = Game::new(Mode::Free, Some(m.clone()), i, (0.0, 0.0, 0.0), 0, false, 1); g.set_goals(&mut |_, _| 400.0);
        for q in &m.points { let fr = Frame::new(q.lat, q.lon); p.pos = DVec3::new(0.0, 500.0, 0.0); p.vel = DVec3::ZERO; g.drop_crate(&p, &mut c); for _ in 0..600 { g.update(0.1, &mut p, &fr, &Flat, &ap, &mut c, &mut on); } assert!(g.crates.iter().all(|c| c.down)); g.crates.clear(); }
        assert!(g.over && c.has("SPECIAL_DELIVERY")); let k = cards(&mut g); assert_eq!(k[0].stars, 3); assert_eq!(g.left, 3);
    }
    #[test]
    fn landings_are_judged() {
        let ap = Airports::load(); let i = field(&ap, "LSMP"); let (mut c, mut p, mut on) = (career(), plane(0), false); let fr = Frame::new(47.0, 7.0);
        let good = Grade::on_runway(90.0, 0.5, 320.0, 0.0, 40.0, ("LSMP".into(), "CH".into())); let poor = Grade::on_runway(650.0, 15.0, 900.0, 9.0, 40.0, ("LSMP".into(), "CH".into()));
        for (gr, stars) in [(&good, 3u8), (&poor, 0)] { let mut g = Game::new(Mode::Landing, Some(mission("first-landing")), i, (0.0, 0.0, 0.0), 0, false, 1); g.arrived(&mut c, gr, Some(&ap.list[i]), &mut p, None); for _ in 0..3 { g.update(1.0, &mut p, &fr, &Flat, &ap, &mut c, &mut on); } let k = cards(&mut g); assert_eq!((k.len(), k[0].stars), (1, stars)); }
        let mut g = Game::new(Mode::Landing, None, i, (0.0, 0.0, 0.0), 0, false, 1); g.arrived(&mut c, &good, Some(&ap.list[i]), &mut p, Some(80)); let k = cards(&mut g); assert_eq!(k[0].grade.as_ref().unwrap().0, "A+"); assert!(k[0].text.starts_with("New best"));
    }
    #[test]
    fn things_break_when_asked() { let ap = Airports::load(); let (mut c, mut p, mut on) = (career(), plane(2), true); let fr = Frame::new(47.0, 7.0); let mut g = Game::new(Mode::Free, None, 0, (0.0, 0.0, 0.0), 2, false, 4); for _ in 0..40_000 { g.update(0.1, &mut p, &fr, &Flat, &ap, &mut c, &mut on); } assert!(p.fail.engine && p.fail.flaps && p.fail.gear && p.fail.ap && !p.engine_on && !on); let mut g = Game::new(Mode::Free, None, 0, (0.0, 0.0, 0.0), 0, false, 4); let mut p = plane(2); for _ in 0..40_000 { g.update(0.1, &mut p, &fr, &Flat, &ap, &mut c, &mut on); } assert_eq!(p.fail, Default::default()); }
}
