//! The voices and papers of the cockpit: the tower's radio, checklists that tick themselves, and the recorder for replays.
use crate::airports::Airports;
use crate::geo::*;
use crate::modes::{far, Mode};
use crate::physics::Aircraft;
use glam::DVec3;
use std::collections::HashSet;

fn wind(dir: f64, ms: f64) -> String { if ms < 1.0 { "wind calm".into() } else { format!("wind {:03.0}° at {:.0} knots", wrap360(dir), ms * KT) } }

#[derive(Default)]
pub struct Radio { pub line: Option<(String, String, f64)>, said: HashSet<String>, air: f64, was_ground: bool, later: Option<(f64, String, String)>, traffic: f64, now: f64, pub on: bool, pub fresh: bool }
pub struct Around<'a> { pub ap: &'a Airports, pub mode: Mode, pub glide: bool, pub from_runway: bool, pub wind: (f64, f64), pub traffic: Vec<(DVec3, &'a str)> }
impl Radio {
    fn say(&mut self, who: &str, text: String) { if !self.on { return; } self.line = Some((who.into(), text.clone(), self.now + 3.5 + text.len() as f64 * 0.055)); self.fresh = true; }
    fn once(&mut self, k: &str) -> bool { self.said.insert(k.into()) }
    fn call(p: &Aircraft) -> String { format!("{} One", p.def.name.split(' ').next().unwrap_or("Sparrow")) }
    pub fn begin(&mut self, p: &Aircraft, city: &str, runway: &str, a: &Around) {
        let on = self.on; *self = Radio { on, now: self.now, was_ground: p.on_ground, ..Default::default() }; let (c, w) = (Self::call(p), wind(a.wind.0, a.wind.1)); let tower = format!("{city} Tower");
        let t = if a.glide { format!("{c}, we see you. All runways are yours, {w}. Good luck.") } else if a.mode == Mode::Landing { format!("{c}, runway {runway}, {w}, cleared to land.") } else if p.on_ground { format!("{c}, runway {runway}, {w}, cleared for take-off.") } else { return };
        self.later = Some((self.now + 1.5, tower, t));
    }
    pub fn update(&mut self, dt: f64, p: &Aircraft, a: &Around) {
        self.now += dt; self.fresh = false; if self.line.as_ref().is_some_and(|l| self.now > l.2) { self.line = None; }
        if self.later.as_ref().is_some_and(|l| self.now > l.0) { let (_, w, t) = self.later.take().unwrap(); self.say(&w, t); }
        if p.crashed.is_some() || matches!(a.mode, Mode::Race | Mode::Rings) { return; } let (c, d) = (Self::call(p), &p.d);
        if p.on_ground { if !self.was_ground && d.gs < 1.5 { self.was_ground = true; if d.runway && self.air > 40.0 && let Some(i) = a.ap.near(d.lat, d.lon, 9000.0).first() { let f = &a.ap.list[*i]; self.say(&format!("{} Ground", f.city), format!("Welcome to {}. Taxi to the stand when you are ready.", f.name)); } self.air = 0.0; } return; }
        self.air += dt; self.was_ground = false;
        if self.air > 14.0 && a.from_runway && self.once("dep") { self.say("Departure", format!("{c}, radar contact. Climb as you like and enjoy the flight.")); }
        if p.fail.engine && self.once("mayday") { self.say("Emergency", format!("{c}, understood, your engine has stopped. All other traffic is staying clear.")); }
        if self.air > 100.0 && a.mode == Mode::Free && d.agl < 1500.0 && d.vs < 0.5 && let Some(i) = a.ap.near(d.lat, d.lon, 14_000.0).first() {
            let f = &a.ap.list[*i]; if self.once(&f.ident) { let (rw, _) = best_runway(f, a.wind); self.say(&format!("{} Tower", f.city), format!("{c}, {} is {} away. Runway {rw} in use, {}, cleared to land.", f.ident, far(dist(d.lat, d.lon, f.lat, f.lon)), wind(a.wind.0, a.wind.1))); }
        }
        self.traffic -= dt; if self.traffic < 0.0 { self.traffic = 2.0; for (q, name) in &a.traffic { let v = *q - p.pos; let l = v.length(); if (150.0..4000.0).contains(&l) { let clock = match (wrap360(v.x.atan2(-v.z) * RAD - d.hdg) / 30.0).round() as i32 { 0 => 12, k => k }; self.traffic = 75.0; self.say("Departure", format!("{c}, traffic at your {clock} o'clock, {}, a {name}, {}.", far(l), if v.y > 60.0 { "above you" } else if v.y < -60.0 { "below you" } else { "same height" })); break; } } }
    }
}
/// the runway end to land on in this wind: its name, and (runway, end)
pub fn best_runway(f: &crate::airports::Airport, w: (f64, f64)) -> (String, (usize, usize)) {
    let mut best = (f64::MIN, String::new(), (0, 0)); for (i, r) in f.runways.iter().enumerate() { for (e, id, h) in [(0, &r.id1, r.hdg1), (1, &r.id2, r.hdg1 + 180.0)] { let k = if w.1 > 1.0 { ((h - w.0) * DEG).cos() } else { 0.0 } + r.len / 4000.0; if k > best.0 { best = (k, id.clone(), (i, e)); } } } (best.1, best.2)
}

/// the list for this part of the flight, each line with its tick
pub fn checklist(p: &Aircraft, mode: Mode, near: bool, flown: bool, ap_on: bool) -> (&'static str, Vec<(bool, String)>) {
    let (d, r) = (&p.def, &p.d); let ias = r.ias * KT; let l = |b: bool, s: &str| (b, s.to_string());
    if p.on_ground && !flown { return ("Before take-off", vec![l(!p.park, "Parking brake off (Shift+B)"), (p.flap_idx > 0, format!("Flaps {}", d.flap_names[d.takeoff_flaps])), l(p.spoiler_cmd == 0.0, "Spoilers in"), l(p.engine_on, "Engine running"), l(p.thr > 0.9, "Full power"), (ias > d.vr, format!("Pull at {:.0} kt", d.vr))]); }
    if p.on_ground { return ("After landing", vec![l(p.thr < 0.05, "Power idle"), l(p.brake > 0.0 || p.park || r.gs < 1.5, "Brakes (B)"), l(r.gs < 1.5, "Stopped"), l(p.flap_idx == 0, "Flaps up")]); }
    if mode == Mode::Landing || (near && r.agl < 900.0 && r.vs < 0.3 && p.air_time > 40.0) { let mut v = vec![(ias < d.vfe, format!("Below {:.0} kt", d.vfe))]; if d.gear_retract { v.push(l(p.gear > 0.98, "Gear down (G)")); } v.extend([(p.flap_idx >= d.approach_flaps, format!("Flaps {}", d.flap_names[d.approach_flaps])), ((ias - d.vapp).abs() < 10.0, format!("Speed {:.0} kt", d.vapp)), l(r.vs > -6.0 && r.vs < -0.5, "Sinking gently")]); return ("Before landing", v); }
    if r.agl < 1000.0 && p.air_time < 150.0 { let mut v = vec![l(r.vs > 0.5, "Climbing")]; if d.gear_retract { v.push(l(p.gear_cmd == 0.0, "Gear up (G)")); } v.extend([l(p.flap_idx == 0, "Flaps up"), (ias > d.vy * 0.92, format!("Speed {:.0} kt or more", d.vy))]); return ("After take-off", v); }
    ("Cruise", vec![l(p.gear_cmd == 0.0 || !d.gear_retract, "Gear up"), l(p.flap_idx == 0, "Flaps up"), l(p.thr < 0.92, "Power back a little"), l(r.vs.abs() < 1.5, "Level flight"), l(ap_on, "Autopilot (Z), if you like")])
}

// ---- the recorder: the last five minutes ----
#[derive(Clone, Copy)]
struct Shot { lat: f64, lon: f64, h: f64, hdg: f64, pitch: f64, bank: f64, flap: f64, gear: f64, spoiler: f64, e: f64, a: f64, r: f64, rpm: f64, n1: f64, ground: bool, smoke: bool, thr: f64, d: crate::physics::Readouts, t: f64 }
#[derive(Default)]
pub struct Replay { buf: Vec<Shot>, acc: f64, clock: f64, pub at: f64, pub rate: f64, pub playing: bool, pub keep: Option<Box<(Aircraft, usize, Frame)>> }
impl Replay {
    pub fn on(&self) -> bool { self.keep.is_some() }
    pub fn clear(&mut self) { self.buf.clear(); self.acc = 0.0; self.clock = 0.0; self.keep = None; }
    pub fn record(&mut self, p: &Aircraft, fr: &Frame, dt: f64) {
        self.acc += dt; self.clock += dt; if self.acc < 0.05 || p.crashed.is_some() { return; } self.acc = 0.0; let (lat, lon, h) = fr.to_geo(p.pos); let d = p.d;
        self.buf.push(Shot { lat, lon, h, hdg: d.hdg, pitch: d.pitch, bank: d.bank, flap: p.flap, gear: p.gear, spoiler: p.spoiler, e: p.ctl.e, a: p.ctl.a, r: p.ctl.r, rpm: p.rpm, n1: p.n1, ground: p.on_ground, smoke: p.smoke, thr: p.thr, d, t: self.clock }); if self.buf.len() > 6000 { self.buf.drain(..600); }
    }
    pub fn long(&self) -> f64 { match (self.buf.first(), self.buf.last()) { (Some(a), Some(b)) => b.t - a.t, _ => 0.0 } }
    /// start watching; false when there is nothing to see yet
    pub fn open(&mut self, p: &mut Aircraft, view: usize, fr: &Frame) -> bool { if self.buf.len() < 40 { return false; } self.keep = Some(Box::new((p.clone(), view, *fr))); p.crashed = None; self.at = (self.long() - 60.0).max(0.0); self.rate = 1.0; self.playing = true; true }
    /// put the plane back where it was; gives the view to go back to and the frame
    pub fn close(&mut self, p: &mut Aircraft) -> Option<(usize, Frame)> { let k = self.keep.take()?; *p = k.0; Some((k.1, k.2)) }
    pub fn update(&mut self, dt: f64, p: &mut Aircraft, fr: &Frame) {
        let end = self.long(); if self.playing { self.at += dt * self.rate; if self.at >= end { self.at = end; self.playing = false; } } self.at = self.at.clamp(0.0, end);
        let t = self.at + self.buf[0].t; let i = self.buf.partition_point(|s| s.t <= t).clamp(1, self.buf.len() - 1); let (a, b) = (self.buf[i - 1], self.buf[i]); let step = (b.t - a.t).max(0.001); let f = ((t - a.t) / step).clamp(0.0, 1.0);
        let l = |x: f64, y: f64| lerp(x, y, f); let an = |x: f64, y: f64| x + wrap180(y - x) * f; let (pa, pb) = (fr.from_geo(a.lat, a.lon, a.h), fr.from_geo(b.lat, b.lon, b.h));
        p.pos = pa.lerp(pb, f); p.vel = (pb - pa) / step; p.set_heading(wrap360(an(a.hdg, b.hdg)), l(a.pitch, b.pitch), an(a.bank, b.bank));
        p.flap = l(a.flap, b.flap); p.gear = l(a.gear, b.gear); p.spoiler = l(a.spoiler, b.spoiler); p.ctl.e = l(a.e, b.e); p.ctl.a = l(a.a, b.a); p.ctl.r = l(a.r, b.r); p.rpm = l(a.rpm, b.rpm); p.n1 = l(a.n1, b.n1); p.thr = l(a.thr, b.thr); p.on_ground = a.ground; p.smoke = a.smoke; p.stall_warn = false; p.buffet = 0.0; p.d = a.d;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replay_shows_the_same_flight_and_gives_it_back() {
        let d = crate::planes::all().remove(0); let fr = Frame::new(47.0, 8.0); let mut p = Aircraft::new(d); let mut r = Replay::default(); assert!(!r.open(&mut p, 0, &fr));
        for i in 0..1200 { p.pos = DVec3::new(i as f64, 500.0, 0.0); p.d.hdg = 90.0; p.flap = i as f64 / 100.0; r.record(&p, &fr, 1.0 / 60.0); }
        let now = p.pos; assert!(r.open(&mut p, 3, &fr)); r.playing = false; r.at = 5.0; r.update(0.0, &mut p, &fr); assert!((p.pos.x - 305.0).abs() < 8.0, "{}", p.pos.x); assert!((p.vel.x - 60.0).abs() < 1.0); r.playing = true; r.rate = 2.0; for _ in 0..600 { r.update(1.0 / 60.0, &mut p, &fr); } assert!(!r.playing); assert_eq!(r.close(&mut p).unwrap().0, 3); assert_eq!(p.pos, now); assert!(!r.on());
    }
    #[test]
    fn tower_clears_and_welcomes() {
        let ap = Airports::load(); let z = ap.by_ident("LSZH").unwrap(); let mut p = Aircraft::new(crate::planes::all().remove(0)); let a = Around { ap: &ap, mode: Mode::Free, glide: false, from_runway: true, wind: (270.0, 5.0), traffic: vec![] }; let mut r = Radio { on: true, ..Default::default() };
        r.begin(&p, &z.city, "28", &a); for _ in 0..20 { r.update(0.1, &p, &a); } assert!(r.line.as_ref().unwrap().1.contains("runway 28, wind 270° at 10 knots, cleared for take-off"), "{:?}", r.line); p.on_ground = false; p.d.agl = 300.0; for _ in 0..500 { r.update(0.1, &p, &a); } p.on_ground = true; p.d.gs = 0.0; p.d.runway = true; p.d.lat = z.lat; p.d.lon = z.lon; r.update(0.1, &p, &a); assert!(r.line.as_ref().unwrap().1.starts_with("Welcome to"));
        let (id, _) = best_runway(z, (280.0, 9.0)); assert!(["28", "32", "34", "10L", "28R", "29"].contains(&id.as_str()) || id.starts_with("2") || id.starts_with("3"), "{id}");
    }
    #[test]
    fn checklists_follow_the_flight() { let mut p = Aircraft::new(crate::planes::all().remove(3)); p.flap_idx = 0; assert_eq!(checklist(&p, Mode::Free, true, false, false).0, "Before take-off"); p.on_ground = false; p.d.agl = 200.0; p.air_time = 20.0; assert_eq!(checklist(&p, Mode::Free, true, true, false).0, "After take-off"); p.air_time = 400.0; p.d.agl = 3000.0; assert_eq!(checklist(&p, Mode::Free, true, true, false).0, "Cruise"); p.d.agl = 500.0; p.d.vs = -3.0; assert_eq!(checklist(&p, Mode::Free, true, true, false).0, "Before landing"); }
}
