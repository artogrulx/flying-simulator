//! Career: missions, ranks, achievements, the logbook and the daily challenge. The data is in src/career.txt, which the web
//! version reads too, and the rules are the same as there. Nothing in here knows about the screen or the 3D world, so all of
//! it is tested below.
use crate::geo::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

const DATA: &str = include_str!("../../src/career.txt");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Climb, Circuit, Land, Route, Rings, Race, Glide, Tour, Drop }
impl Kind {
    fn parse(s: &str) -> Option<Kind> {
        Some(match s { "climb" => Kind::Climb, "circuit" => Kind::Circuit, "land" => Kind::Land, "route" => Kind::Route, "rings" => Kind::Rings, "race" => Kind::Race, "glide" => Kind::Glide, "tour" => Kind::Tour, "drop" => Kind::Drop, _ => return None })
    }
    pub fn name(self) -> &'static str {
        match self { Kind::Climb => "Take-off", Kind::Circuit => "Circuit", Kind::Land => "Landing", Kind::Route => "Flight", Kind::Rings => "Rings", Kind::Race => "Race", Kind::Glide => "Engine out", Kind::Tour => "Sightseeing", Kind::Drop => "Supply drop" }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Point { pub name: String, pub lat: f64, pub lon: f64, pub ft: f64 }
#[derive(Clone, Debug, PartialEq)]
pub struct Mission {
    pub id: String, pub chapter: u32, pub title: String, pub kind: Kind, pub plane: String, pub airport: String, pub runway: String, pub dest: String,
    pub hour: f64, pub weather: String, pub wind: String, pub goal: f64, pub xp: f64, pub points: Vec<Point>, pub text: String,
    pub day_key: Option<String>, // a daily challenge: its date
}
pub struct Rank { pub xp: u32, pub name: &'static str }
pub struct Chapter { pub n: u32, pub name: &'static str, pub text: &'static str }
pub struct Award { pub id: &'static str, pub title: &'static str, pub text: &'static str }
pub struct Book { pub ranks: Vec<Rank>, pub chapters: Vec<Chapter>, pub missions: Vec<Mission>, pub awards: Vec<Award>, daily_any: Vec<&'static str>, daily_long: Vec<&'static str> }

/// everything in career.txt, read once
pub fn book() -> &'static Book {
    static B: std::sync::OnceLock<Book> = std::sync::OnceLock::new();
    B.get_or_init(|| {
        let mut b = Book { ranks: vec![], chapters: vec![], missions: vec![], awards: vec![], daily_any: vec![], daily_long: vec![] };
        for line in DATA.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') { continue; }
            let f: Vec<&'static str> = line.split(';').collect();
            let num = |i: usize| f.get(i).and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
            match (f[0], f.len()) {
                ("rank", 3..) => b.ranks.push(Rank { xp: num(1) as u32, name: f[2] }),
                ("chapter", 4..) => b.chapters.push(Chapter { n: num(1) as u32, name: f[2], text: f[3] }),
                ("award", 4..) => b.awards.push(Award { id: f[1], title: f[2], text: f[3] }),
                ("daily", 3..) => { let l = f[2].split(',').collect(); if f[1] == "long" { b.daily_long = l } else { b.daily_any = l } }
                ("mission", 16..) => if let Some(kind) = Kind::parse(f[4]) {
                    let points = f[14].split('|').filter(|s| !s.is_empty()).map(|p| {
                        let q: Vec<&str> = p.split(',').collect();
                        let n = |i: usize| q.get(i).and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
                        Point { name: q[0].to_string(), lat: n(1), lon: n(2), ft: n(3) }
                    }).collect();
                    b.missions.push(Mission { id: f[1].into(), chapter: num(2) as u32, title: f[3].into(), kind, plane: f[5].into(), airport: f[6].into(), runway: f[7].into(), dest: f[8].into(),
                        hour: num(9), weather: f[10].into(), wind: f[11].into(), goal: num(12), xp: num(13), points, text: f[15].into(), day_key: None });
                },
                _ => {}
            }
        }
        b
    })
}

/// how a landing was, out of 100
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Grade { pub fpm: f64, pub cross: f64, pub from_thr: f64, pub bank: f64, pub total: u32, pub parts: [f64; 4], pub airport: Option<(String, String)> } // airport: ident, country
impl Grade {
    /// `width` is the runway's; without a runway the landing counts, but scores nothing
    pub fn on_runway(fpm: f64, cross: f64, from_thr: f64, bank: f64, width: f64, airport: (String, String)) -> Grade {
        let parts = [40.0 * clamp(1.0 - (fpm - 100.0) / 600.0, 0.0, 1.0), 25.0 * clamp(1.0 - cross.abs() / (width * 0.4), 0.0, 1.0),
            if from_thr < 0.0 { 0.0 } else { 25.0 * clamp(1.0 - (from_thr - 320.0).abs() / 500.0, 0.0, 1.0) }, 10.0 * clamp(1.0 - bank.abs() / 10.0, 0.0, 1.0)];
        Grade { fpm, cross, from_thr, bank, total: parts.iter().sum::<f64>().round() as u32, parts, airport: Some(airport) }
    }
    pub fn off(fpm: f64, bank: f64) -> Grade { Grade { fpm, bank, ..Default::default() } }
    pub fn letter(&self) -> &'static str { match self.total { 90.. => "A+", 80.. => "A", 70.. => "B", 55.. => "C", 40.. => "D", _ => "E" } }
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Stats { pub flights: u32, pub landings: u32, pub seconds: f64, pub metres: f64, pub best: u32, pub soft: u32, pub crashes: u32, pub drops: u32, pub wins: u32 }
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Entry { pub date: String, pub plane: String, pub from: String, pub to: String, pub seconds: f64, pub metres: f64, pub fpm: f64, pub score: u32, pub mode: String, pub crashed: bool }
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct State {
    pub xp: u32, pub stars: BTreeMap<String, u8>, pub awards: BTreeMap<String, String>, pub log: Vec<Entry>, pub daily: BTreeMap<String, u8>,
    pub flown: Vec<String>, pub airports: Vec<String>, pub countries: Vec<String>, pub stats: Stats, pub best_times: BTreeMap<String, f64>,
}
impl State {
    fn path() -> PathBuf { crate::settings::dir().join("career.json") }
    pub fn load() -> State { std::fs::read(Self::path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    pub fn save(&self) {
        let p = Self::path();
        if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
        // written next to the old file first, so a crash half way never loses the career
        let tmp = p.with_extension("part");
        if let Ok(b) = serde_json::to_vec(self) { if std::fs::write(&tmp, b).is_ok() { let _ = std::fs::rename(&tmp, &p); } }
    }
}

/// news for the screen (and Steam)
#[derive(Clone, Debug, PartialEq)]
pub enum News { Award(&'static str, &'static str, &'static str), Rank(&'static str), Xp(u32) } // Award: id, title, how

/// what the plane is doing, once a frame
#[derive(Clone, Copy, Debug, Default)]
pub struct Sample { pub on_ground: bool, pub agl: f64, pub gs: f64, pub alt: f64, pub mach: f64, pub ias_kt: f64, pub bank: f64, pub pitch_rate: f64, pub roll_rate: f64, pub balloon: f64 }

#[derive(Default)]
pub struct Flight {
    pub on: bool, plane: String, from: String, pub air: f64, pub dist: f64, pub airborne: bool, pub grade: Option<Grade>, grade_t: f64, stop_t: f64,
    rolled: bool, roll: f64, looped: f64, loop_inv: bool, inv: f64, low: f64, crashed: bool,
}

pub struct RankNow { pub i: usize, pub name: &'static str, pub next: Option<(&'static str, u32)>, pub frac: f32 }

#[derive(Default)]
pub struct Career { pub s: State, pub f: Flight, pub news: Vec<News>, pub dirty: bool, planes: Vec<String> }

/// the date in UTC, as 2026-12-31
pub fn date_key(unix_secs: u64) -> String { let (y, m, d) = civil((unix_secs / 86400) as i64); format!("{y:04}-{m:02}-{d:02}") }
pub fn now_secs() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = ((doy - (153 * mp + 2) / 5 + 1) as u32, if mp < 10 { mp + 3 } else { mp - 9 } as u32);
    (yoe + era * 400 + (m <= 2) as i64, m, d)
}

/// the daily challenge: the same for everybody on that day, on the web and here
pub fn daily(key: &str) -> Mission {
    let seed: i32 = key.replace('-', "").parse().unwrap_or(20_260_101);
    let r = |n: i32| hash2(seed, n);
    fn pick(l: &[&'static str], r: f64) -> &'static str { l[((r * l.len() as f64) as usize).min(l.len() - 1)] }
    let b = book();
    let kind = Kind::parse(pick(&["land", "rings", "race", "circuit"], r(1))).unwrap();
    let course = kind == Kind::Rings || kind == Kind::Race;
    let plane = pick(if course { &["trainer", "aero", "aero", "bizjet"] } else { &["trainer", "aero", "bizjet", "liner"] }, r(2));
    let big = plane == "bizjet" || plane == "liner";
    let airport = pick(if big { &b.daily_long } else { &b.daily_any }, r(3));
    let weather = pick(&["clear", "few", "scattered", "overcast", "rain", "snow", "fog", "storm", "dust"], r(4));
    let wind = pick(&["calm", "light", "moderate", "strong", "gusty"], r(5));
    let hour = (5.0 + (r(6) * 34.0).floor() / 2.0) % 24.0;
    let goal = match kind { Kind::Land => 50.0, Kind::Circuit => 45.0, Kind::Race => 3.0, _ => if plane == "trainer" { 230.0 } else { 185.0 } };
    Mission { id: format!("daily:{key}"), chapter: 0, title: "Daily challenge".into(), kind, plane: plane.into(), airport: airport.into(), runway: String::new(), dest: String::new(), hour,
        weather: weather.into(), wind: wind.into(), goal, xp: 150.0, points: vec![], text: String::new(), day_key: Some(key.to_string()) }
}

/// stars for a landing score when `goal` is the least that passes
pub fn stars_by_score(total: u32, goal: f64) -> u8 { let t = total as f64; if t >= (goal + 40.0).min(92.0) { 3 } else if t >= goal + 20.0 { 2 } else { 1 } }

impl Career {
    pub fn new(s: State, planes: Vec<String>) -> Career { Career { s, planes, ..Default::default() } }
    /// the achievements of versions before the career existed
    pub fn import(&mut self, unlocked: &[String]) {
        for id in unlocked { if book().awards.iter().any(|a| a.id == id) && !self.s.awards.contains_key(id) { self.s.awards.insert(id.clone(), date_key(now_secs())); self.s.xp += 25; self.dirty = true; } }
    }
    pub fn save_if_needed(&mut self) { if self.dirty { self.s.save(); self.dirty = false; } }
    pub fn rank_of(xp: u32) -> usize { book().ranks.iter().rposition(|r| xp >= r.xp).unwrap_or(0) }
    pub fn rank(&self) -> RankNow {
        let r = &book().ranks; let i = Self::rank_of(self.s.xp); let n = r.get(i + 1);
        RankNow { i, name: r[i].name, next: n.map(|n| (n.name, n.xp)), frac: n.map(|n| (self.s.xp - r[i].xp) as f32 / (n.xp - r[i].xp) as f32).unwrap_or(1.0) }
    }
    pub fn add_xp(&mut self, n: f64) -> u32 {
        let n = n.round().max(0.0) as u32;
        if n == 0 { return 0; }
        let before = Self::rank_of(self.s.xp);
        self.s.xp += n; self.dirty = true; self.news.push(News::Xp(n));
        let after = Self::rank_of(self.s.xp);
        if after > before { self.news.push(News::Rank(book().ranks[after].name)); if after >= 5 { self.unlock("CAPTAIN"); } }
        n
    }
    pub fn has(&self, id: &str) -> bool { self.s.awards.contains_key(id) }
    pub fn unlock(&mut self, id: &str) {
        if self.has(id) { return; }
        let Some(a) = book().awards.iter().find(|a| a.id == id) else { return };
        self.s.awards.insert(id.to_string(), date_key(now_secs())); self.dirty = true;
        self.news.push(News::Award(a.id, a.title, a.text));
        self.add_xp(25.0);
    }

    // ---- one flight ----
    pub fn new_flight(&mut self, plane: &str, from: &str, mode: &str) {
        self.close_flight(mode);
        self.f = Flight { on: true, plane: plane.into(), from: from.into(), ..Default::default() };
    }
    fn write_log(&mut self, to: &str, g: Option<&Grade>, mode: &str, crashed: bool) {
        let f = &self.f;
        self.s.log.insert(0, Entry { date: date_key(now_secs()), plane: f.plane.clone(), from: f.from.clone(), to: to.into(), seconds: f.air.round(), metres: f.dist.round(), fpm: g.map(|g| g.fpm.round()).unwrap_or(0.0), score: g.map(|g| g.total).unwrap_or(0), mode: mode.into(), crashed });
        self.s.log.truncate(200);
        self.s.stats.flights += 1; self.s.stats.seconds += f.air; self.s.stats.metres += f.dist; self.dirty = true;
    }
    /// every frame of the flight; gives the landing when the plane has come to a stop after one
    pub fn tick(&mut self, d: &Sample, dt: f64) -> Option<Grade> {
        if !self.f.on || self.f.crashed { return None; }
        let up = !d.on_ground; if d.on_ground { self.f.rolled = true; }
        if up && d.agl > 15.0 && d.gs > 25.0 && !self.f.airborne {
            self.f.airborne = true; self.f.grade = None; if self.f.rolled { self.unlock("FIRST_FLIGHT"); } // a start in the air is no take-off
            if self.f.rolled && !self.s.flown.contains(&self.f.plane) { self.s.flown.push(self.f.plane.clone()); self.dirty = true; }
            if !self.planes.is_empty() && self.planes.iter().all(|p| self.s.flown.contains(p)) { self.unlock("ALL_AIRCRAFT"); }
        }
        if self.f.airborne {
            self.f.air += dt; self.f.dist += d.gs * dt;
            if self.f.dist > 100e3 { self.unlock("LONG_HAUL"); }
            if d.alt * FT > 30_000.0 { self.unlock("HIGH_FLYER"); }
            if d.mach >= 0.8 { self.unlock("NEARLY_MACH"); }
        }
        // aerobatics: how far round it has pitched or rolled without stopping
        if up && d.agl > 5.0 {
            let (pr, rr, f) = (d.pitch_rate, d.roll_rate, &mut self.f);
            let mut got: Vec<&str> = vec![];
            if pr.abs() < 6.0 || pr * f.looped < 0.0 { f.looped = pr; f.loop_inv = false; } else {
                f.looped += pr * dt; if d.bank.abs() > 120.0 { f.loop_inv = true; }
                if f.looped.abs() > 345.0 && f.loop_inv { got.push("LOOPER"); f.looped = 0.0; }
            }
            if rr.abs() < 15.0 || rr * f.roll < 0.0 { f.roll = rr * 0.01; } else { f.roll += rr * dt; if f.roll.abs() > 1080.0 { got.push("BARREL"); f.roll = 0.0; } }
            f.inv = if d.bank.abs() > 150.0 { f.inv + dt } else { 0.0 }; if f.inv > 10.0 { got.push("UPSIDE_DOWN"); }
            f.low = if d.agl < 30.5 && d.ias_kt > 100.0 { f.low + dt } else { 0.0 }; if f.low > 20.0 { got.push("TREETOPS"); }
            if d.balloon < 120.0 { got.push("BALLOONIST"); }
            for id in got { self.unlock(id); }
        } else { self.f.looped = 0.0; self.f.roll = 0.0; self.f.inv = 0.0; self.f.low = 0.0; }
        if self.f.airborne && d.on_ground && self.f.grade.is_some() {
            self.f.stop_t = if d.gs < 1.5 { self.f.stop_t + dt } else { 0.0 };
            if self.f.stop_t > 1.2 { return self.f.grade.clone(); }
        }
        None
    }
    /// at the moment of touchdown (`t` is the flight's clock)
    pub fn touchdown(&mut self, g: Grade, t: f64, night: bool) {
        if !self.f.on || !self.f.airborne { return; }
        if self.f.grade.is_some() && t - self.f.grade_t < 6.0 { return; } // a bounce: the first touch counts
        if g.fpm < 150.0 { self.unlock("SMOOTH_LANDING"); }
        if g.fpm < 60.0 { self.unlock("GREASER"); }
        if night { self.unlock("NIGHT_LANDING"); }
        if g.airport.is_some() && g.cross.abs() < 3.0 && g.from_thr > 0.0 { self.unlock("ON_THE_LINE"); }
        self.f.grade = Some(g); self.f.grade_t = t; self.f.stop_t = 0.0;
    }
    /// stopped after a landing: the logbook, the stamps and the experience
    pub fn arrived(&mut self, g: &Grade, weather: &str, engine_dead: bool, mode: &str) {
        self.f.airborne = false; self.s.stats.landings += 1; self.dirty = true;
        if let Some((ident, cc)) = &g.airport {
            if !self.s.airports.contains(ident) { self.s.airports.push(ident.clone()); }
            if !self.s.countries.contains(cc) { self.s.countries.push(cc.clone()); }
            if self.s.airports.len() >= 5 { self.unlock("AIRPORT_HOPPER"); }
            if self.s.countries.len() >= 5 { self.unlock("PASSPORT"); }
            if g.total >= 95 { self.unlock("FULL_MARKS"); }
            if weather == "storm" { self.unlock("STORM_PILOT"); }
            if weather == "snow" { self.unlock("SNOW_BOOTS"); }
            if engine_dead { self.unlock("DEAD_STICK"); }
            let st = &mut self.s.stats; let f = (g.fpm.round() as u32).max(1);
            st.best = st.best.max(g.total); st.soft = if st.soft > 0 { st.soft.min(f) } else { f };
        }
        let to = g.airport.as_ref().map(|a| a.0.clone()).unwrap_or_default();
        self.write_log(&to, Some(g), mode, false);
        if g.airport.is_some() && (self.f.air > 25.0 || mode == "landing") { let x = 5.0 + g.total as f64 * 0.25 + (self.f.dist / 2000.0).min(150.0); self.add_xp(x); }
        self.f.air = 0.0; self.f.dist = 0.0; self.f.grade = None;
        if !to.is_empty() { self.f.from = to; }
    }
    pub fn crashed(&mut self, mode: &str) {
        if !self.f.on || self.f.crashed { return; }
        self.f.crashed = true; self.s.stats.crashes += 1; self.dirty = true;
        if self.f.airborne { self.write_log("", None, mode, true); }
        self.f.airborne = false;
    }
    /// left in the air: it still counts as flying time
    pub fn close_flight(&mut self, mode: &str) { if self.f.on && self.f.airborne && self.f.air > 20.0 { self.write_log("", None, mode, false); } self.f.on = false; }

    // ---- missions ----
    pub fn stars(&self, m: &Mission) -> u8 { match &m.day_key { Some(k) => self.s.daily.get(k), None => self.s.stars.get(&m.id) }.copied().unwrap_or(0) }
    pub fn total_stars(&self) -> u32 { book().missions.iter().map(|m| self.stars(m) as u32).sum() }
    pub fn finish_mission(&mut self, m: &Mission, stars: u8) -> u32 {
        let old = self.stars(m);
        let part = |n: u8| if n > 0 { m.xp * (0.6 + 0.2 * (n as f64 - 1.0)) } else { 0.0 };
        let gain = if stars > old { part(stars) - part(old) } else { m.xp * 0.1 };
        match &m.day_key {
            Some(k) => { self.s.daily.insert(k.clone(), old.max(stars)); if self.s.daily.len() >= 3 { self.unlock("DAILY_PILOT"); } }
            None => {
                self.s.stars.insert(m.id.clone(), old.max(stars));
                if book().missions.iter().filter(|x| x.chapter == 1).all(|x| self.stars(x) > 0) { self.unlock("GRADUATE"); }
                if book().missions.iter().all(|x| self.stars(x) > 0) { self.unlock("FULL_LOGBOOK"); }
            }
        }
        self.dirty = true;
        self.add_xp(gain)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn c() -> Career { Career::new(State::default(), ["trainer", "aero", "bizjet", "liner"].map(String::from).to_vec()) }
    fn air() -> Sample { Sample { agl: 500.0, gs: 60.0, alt: 1000.0, ias_kt: 110.0, balloon: 1e9, ..Default::default() } }
    fn stop() -> Sample { Sample { on_ground: true, balloon: 1e9, ..Default::default() } }
    fn at(ident: &str, cc: &str, fpm: f64) -> Grade { Grade::on_runway(fpm, 1.0, 320.0, 0.0, 45.0, (ident.into(), cc.into())) }
    fn land(c: &mut Career, plane: &str, g: Grade) {
        c.new_flight(plane, "LSZH", "free"); c.tick(&stop(), 0.1); c.tick(&air(), 30.0); c.touchdown(g, 100.0, false);
        let mut n = 0; let g = loop { if let Some(g) = c.tick(&stop(), 0.5) { break g; } n += 1; assert!(n < 10); };
        c.arrived(&g, "clear", false, "free");
    }

    #[test]
    fn the_book_is_complete() {
        let b = book();
        assert_eq!((b.ranks.len(), b.chapters.len(), b.missions.len(), b.awards.len()), (9, 4, 26, 30));
        for m in &b.missions {
            assert!(!m.text.is_empty() && !m.title.is_empty() && m.xp > 0.0, "{}", m.id);
            assert!(crate::planes::all().iter().any(|p| p.id == m.plane), "{}", m.plane);
            assert_eq!(matches!(m.kind, Kind::Tour | Kind::Drop), !m.points.is_empty(), "{}", m.id);
            assert_eq!(m.kind == Kind::Route, !m.dest.is_empty(), "{}", m.id);
        }
        for (i, a) in b.awards.iter().enumerate() { assert!(b.awards.iter().skip(i + 1).all(|e| e.id != a.id)); assert!(a.id.chars().all(|c| c.is_ascii_uppercase() || c == '_')); }
    }
    #[test]
    fn every_mission_airport_exists() {
        let a = crate::airports::Airports::load();
        for m in &book().missions {
            let ap = a.by_ident(&m.airport).unwrap_or_else(|| panic!("{}", m.airport));
            if !m.dest.is_empty() { assert!(a.by_ident(&m.dest).is_some(), "{}", m.dest); }
            if !m.runway.is_empty() { assert!(ap.runways.iter().any(|r| r.id1 == m.runway || r.id2 == m.runway), "{} {}", m.airport, m.runway); }
        }
        for d in 0..400 { let m = daily(&date_key(1_790_000_000 + d * 86400)); assert!(a.by_ident(&m.airport).is_some(), "{}", m.airport); }
    }
    #[test]
    fn dates() { assert_eq!(date_key(0), "1970-01-01"); assert_eq!(date_key(951_782_400), "2000-02-29"); assert_eq!(date_key(1_798_675_200), "2026-12-31"); }
    #[test]
    fn grades_match_the_web() {
        assert_eq!(at("X", "Y", 100.0).total, 99); // 40 + 24.4... + 25 + 10
        let g = Grade::on_runway(400.0, 9.0, 70.0, 5.0, 45.0, ("A".into(), "B".into()));
        assert_eq!((g.total, g.letter()), (50, "D"));
        assert_eq!(Grade::on_runway(100.0, 0.0, -5.0, 0.0, 45.0, ("A".into(), "B".into())).total, 75);
    }
    #[test]
    fn first_flight_needs_to_leave_the_ground() {
        let mut a = c(); a.new_flight("trainer", "LSZH", "free");
        a.tick(&Sample { on_ground: true, gs: 60.0, balloon: 1e9, ..Default::default() }, 0.1);
        a.tick(&Sample { agl: 5.0, gs: 60.0, balloon: 1e9, ..Default::default() }, 0.1);
        assert!(a.news.is_empty());
        a.tick(&air(), 0.1);
        assert!(a.has("FIRST_FLIGHT") && a.s.xp == 25);
        a.news.clear(); a.tick(&air(), 0.1); assert!(a.news.is_empty(), "only once");
    }
    #[test]
    fn a_landing_goes_into_the_logbook_and_gives_xp() {
        let mut a = c(); land(&mut a, "trainer", at("LSGG", "CH", 40.0));
        for id in ["SMOOTH_LANDING", "GREASER", "ON_THE_LINE", "FULL_MARKS"] { assert!(a.has(id), "{id}"); }
        assert_eq!((a.s.log.len(), a.s.stats.landings, a.s.log[0].to.as_str()), (1, 1, "LSGG"));
        assert!(a.s.xp > 25 * 5, "{}", a.s.xp);
        assert!(!a.has("NIGHT_LANDING") && !a.has("STORM_PILOT"));
    }
    #[test]
    fn hops_countries_and_planes_add_up() {
        let mut a = c();
        for (i, (p, ident, cc)) in [("trainer", "A", "US"), ("aero", "B", "CH"), ("bizjet", "C", "FR"), ("liner", "D", "GB"), ("liner", "E", "JP")].iter().enumerate() {
            land(&mut a, p, at(ident, cc, 300.0));
            assert_eq!(a.has("ALL_AIRCRAFT"), i >= 3); assert_eq!(a.has("PASSPORT") && a.has("AIRPORT_HOPPER"), i >= 4);
        }
    }
    #[test]
    fn a_bounce_counts_once() {
        let mut a = c(); a.new_flight("trainer", "LSZH", "free"); a.tick(&air(), 30.0);
        a.touchdown(at("A", "B", 500.0), 100.0, false); a.touchdown(at("A", "B", 50.0), 102.0, false);
        assert!(!a.has("GREASER") && a.f.grade.as_ref().unwrap().fpm == 500.0);
    }
    #[test]
    fn aerobatics() {
        let mut a = c(); a.new_flight("aero", "LSZH", "free");
        for i in 0..80 { a.tick(&Sample { pitch_rate: 50.0, bank: if (30..60).contains(&i) { 179.0 } else { 0.0 }, ..air() }, 0.1); }
        assert!(a.has("LOOPER") && !a.has("BARREL") && !a.has("UPSIDE_DOWN"));
        for _ in 0..40 { a.tick(&Sample { roll_rate: -300.0, ..air() }, 0.1); }
        assert!(a.has("BARREL"));
        for _ in 0..101 { a.tick(&Sample { bank: 175.0, ..air() }, 0.1); }
        assert!(a.has("UPSIDE_DOWN") && !a.has("TREETOPS"));
        for _ in 0..201 { a.tick(&Sample { agl: 20.0, ..air() }, 0.1); }
        assert!(a.has("TREETOPS") && !a.has("BALLOONIST"));
        a.tick(&Sample { balloon: 80.0, ..air() }, 0.1); assert!(a.has("BALLOONIST"));
    }
    #[test]
    fn long_high_and_fast() {
        let mut a = c(); a.new_flight("bizjet", "LSZH", "free");
        a.tick(&Sample { gs: 240.0, alt: 9200.0, mach: 0.81, agl: 9000.0, balloon: 1e9, ..Default::default() }, 420.0);
        assert!(a.has("LONG_HAUL") && a.has("HIGH_FLYER") && a.has("NEARLY_MACH"));
    }
    #[test]
    fn mission_stars_and_xp() {
        let mut a = c(); let m = &book().missions[0]; // 60 XP
        assert_eq!(a.finish_mission(m, 1), 36); assert_eq!(a.finish_mission(m, 3), 24); assert_eq!(a.finish_mission(m, 3), 6);
        assert_eq!(a.stars(m), 3);
        for m in book().missions.iter().filter(|m| m.chapter == 1) { a.finish_mission(m, 1); }
        assert!(a.has("GRADUATE") && !a.has("FULL_LOGBOOK"));
        for m in &book().missions { a.finish_mission(m, 3); }
        assert!(a.has("FULL_LOGBOOK") && a.has("CAPTAIN"), "xp {}", a.s.xp);
        assert_eq!(a.total_stars(), 78);
        assert_eq!((stars_by_score(92, 65.0), stars_by_score(85, 65.0), stars_by_score(70, 65.0)), (3, 2, 1));
    }
    #[test]
    fn three_dailies() {
        let mut a = c();
        for k in ["2026-12-29", "2026-12-30", "2026-12-31"] { let m = daily(k); assert!(!a.has("DAILY_PILOT")); a.finish_mission(&m, 2); assert_eq!(a.stars(&m), 2); }
        assert!(a.has("DAILY_PILOT"));
    }
    #[test]
    fn the_daily_challenge_is_the_same_as_on_the_web() { // values printed by the web version's own code
        for (key, kind, plane, airport, weather, wind, hour) in [
            ("2026-12-31", Kind::Rings, "bizjet", "SCEL", "fog", "gusty", 14.0), ("2027-01-01", Kind::Land, "bizjet", "KSFO", "snow", "gusty", 19.0),
            ("2027-02-14", Kind::Rings, "bizjet", "WSSS", "scattered", "light", 17.5), ("2027-07-04", Kind::Rings, "bizjet", "VHHH", "clear", "calm", 20.0),
        ] {
            let m = daily(key);
            assert_eq!((m.kind, m.plane.as_str(), m.airport.as_str(), m.weather.as_str(), m.wind.as_str(), m.hour), (kind, plane, airport, weather, wind, hour), "{key}");
        }
    }
    #[test]
    fn ranks() { assert_eq!((Career::rank_of(0), Career::rank_of(299), Career::rank_of(300), Career::rank_of(5000), Career::rank_of(99_999)), (0, 0, 1, 5, 8)); }
    #[test]
    fn a_saved_career_reads_back() {
        let mut a = c(); land(&mut a, "trainer", at("LSGG", "CH", 40.0));
        let b: State = serde_json::from_slice(&serde_json::to_vec(&a.s).unwrap()).unwrap();
        assert_eq!((b.xp, b.log.len(), b.awards.len()), (a.s.xp, 1, a.s.awards.len()));
        assert!(serde_json::from_str::<State>("{\"xp\":5,\"new_field\":1}").unwrap().xp == 5);
    }
    #[test]
    fn old_achievements_come_along() { let mut a = c(); a.import(&["GREASER".into(), "NOPE".into()]); a.import(&["GREASER".into()]); assert!(a.has("GREASER") && a.s.xp == 25 && a.news.is_empty()); }
}
