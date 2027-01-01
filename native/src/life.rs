//! What lives in the world: hot-air balloons, flocks of birds, other aeroplanes and the planes parked on the aprons.
use crate::airports::{Airports, Runway};
use crate::fx;
use crate::geo::*;
use crate::model::{Points, Pose};
use crate::planes::PlaneDef;
use crate::render::{PlaneInst, Sprite, ThingDraw};
use crate::scenery::{Parked, BALLOON, BIRD};
use glam::{DMat3, DQuat, DVec3};

pub struct Balloon { p: DVec3, k: u64, turn: f64, fire: f64, wait: f64, sway: f64 } // p: in the life's own frame
struct Flock { c: DVec3, r: f64, n: usize, speed: f64, a: f64, seed: i32 }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Route { Circuit, Landing, High }
pub struct Traffic { pub route: Route, pub plane: usize, livery: usize, t: f64, rw: usize, field: usize, end: f64, from: f64, side: f64, pub pos: DVec3, pub quat: DQuat, pub vel: DVec3, flap: f64, pub geo: (f64, f64, f64), pub hdg: f64, pub gone: bool, trail: Vec<DVec3>, trail_t: f64, pub landing: bool }

pub struct Life { f: Frame, pub balloons: Vec<Balloon>, flocks: Vec<Flock>, pub traffic: Vec<Traffic>, next: f64, seed: i32, field: usize, pub nearest_balloon: f64 }

/// how the plane on a route is at a moment: lat, lon, height, heading, pitch, bank
type At = (f64, f64, f64, f64, f64, f64);

impl Life {
    /// `calm`: weather and wind a balloon may fly in
    pub fn new(ap: &Airports, field: usize, rw: &Runway, calm: bool, few: bool, mute: bool, seed: i32) -> Life {
        let f = Frame::new(rw.clat, rw.clon); let r = |i: i32| hash2(seed.wrapping_add(i * 131), 17 + i); let mut balloons = vec![]; let mut flocks = vec![];
        if calm { for i in 0..if few { 4 } else { 8 } { let s = if r(i) < 0.5 { -1.0 } else { 1.0 }; let al = (if r(i + 50) < 0.5 { -1.0 } else { 1.0 }) * (rw.len / 2.0 + lerp(-300.0, 3600.0, r(i + 10))); let (la, lo) = rw.point_at(al, s * lerp(450.0, 1900.0, r(i + 20))); balloons.push(Balloon { p: f.from_geo(la, lo, rw.elev + lerp(130.0, 620.0, r(i + 30))), k: (i as u64) % 5, turn: r(i + 40) * 6.28, fire: 0.0, wait: 1.0 + 8.0 * r(i + 60), sway: r(i + 70) * 6.28 }); } }
        if !few { for i in 0..3 { let (la, lo) = dest(rw.clat, rw.clon, r(i + 80) * 360.0, lerp(300.0, 2500.0, r(i + 90))); flocks.push(Flock { c: f.from_geo(la, lo, rw.elev + lerp(45.0, 160.0, r(i + 100))), r: lerp(150.0, 420.0, r(i + 110)), n: 9 + 4 * i as usize, speed: lerp(9.0, 13.0, r(i + 120)), a: r(i + 130) * 6.28, seed: i * 1000 }); } }
        let mut l = Life { f, balloons, flocks, traffic: vec![], next: 2.0, seed, field, nearest_balloon: 1e9 };
        if !mute { l.spawn(ap, Route::Circuit, 20.0); l.spawn(ap, Route::High, 60.0); } else { l.next = f64::INFINITY; }
        l
    }
    fn r(&mut self) -> f64 { self.seed = self.seed.wrapping_add(7); hash2(self.seed, 4242) }
    fn spawn(&mut self, ap: &Airports, route: Route, t: f64) {
        let a = &ap.list[self.field]; let Some(big) = a.runways.iter().enumerate().max_by(|x, y| x.1.len.total_cmp(&y.1.len)).map(|e| e.0) else { return };
        let rw = if route == Route::Landing { let n = a.runways.len(); ((self.r() * n as f64) as usize).min(n - 1) } else { big };
        let len = a.runways[rw].len; if route == Route::Landing && len < 700.0 { return; }
        let q = self.r(); let plane = match route { Route::Circuit => if q < 0.6 { 0 } else { 1 }, Route::Landing => if len > 2000.0 { if q < 0.6 { 3 } else { 2 } } else if len > 1400.0 { 2 } else { 0 }, Route::High => 3 };
        let (lv, end, side, from) = (self.r(), self.r(), self.r(), self.r() * 360.0);
        self.traffic.push(Traffic { route, plane, livery: (lv * 4.0) as usize, t, rw, field: self.field, end: if end < 0.5 { 1.0 } else { -1.0 }, from, side: if side < 0.5 { 1.0 } else { -1.0 }, pos: DVec3::ZERO, quat: DQuat::IDENTITY, vel: DVec3::ZERO, flap: 0.0, geo: (0.0, 0.0, 0.0), hdg: 0.0, gone: false, trail: vec![], trail_t: 0.0, landing: false });
    }
    fn place(t: &Traffic, rw: &Runway, d: &PlaneDef) -> Option<At> {
        match t.route {
            Route::Circuit => { // a long oval beside the airport
                let (a, r) = (2600.0, 900.0); let v = d.vcruise * 0.8 / KT; let per = 4.0 * a + std::f64::consts::TAU * r; let s = (t.t * v) % per; let c = std::f64::consts::PI * r; let y0 = t.side * 3200.0;
                let (x, y, h, bank) = if s < 2.0 * a { (-a + s, -r, 0.0, 0.0) } else if s < 2.0 * a + c { let g = (s - 2.0 * a) / r; (a + g.sin() * r, -g.cos() * r, g * RAD, 1.0) } else if s < 4.0 * a + c { (a - (s - 2.0 * a - c), r, 180.0, 0.0) } else { let g = (s - 4.0 * a - c) / r; (-a - g.sin() * r, g.cos() * r, 180.0 + g * RAD, 1.0) };
                let (la, lo) = rw.point_at(x, y0 + y); Some((la, lo, rw.elev + 420.0, rw.hdg1 + h, 1.5, bank * 17.0)) // cross is positive to the right, so the turns are to the right
            }
            Route::Landing => {
                let v = d.vapp / KT; let far = 11_000.0; let air = far / v; let hdg = if t.end > 0.0 { rw.hdg1 } else { rw.hdg1 + 180.0 }; let thr = -t.end * rw.len / 2.0;
                let wheels = -d.main[1] - d.compress * 0.9;
                if t.t < air { let left = far - t.t * v; let (la, lo) = rw.point_at(thr + t.end * (300.0 - left), 0.0); let h = left * (3.0 * DEG).tan(); let fl = smooth(260.0, 0.0, left); Some((la, lo, rw.elev_at(thr) + h.max(0.02) + wheels, hdg, 2.5 + 2.5 * fl, 0.0)) }
                else { let b = 1.9; let s = t.t - air; let stop = v / b; if s > stop + 12.0 { return None; } let x = if s < stop { v * s - b * s * s / 2.0 } else { v * v / (2.0 * b) }; let al = thr + t.end * (300.0 + x); let (la, lo) = rw.point_at(al, 0.0); Some((la, lo, rw.elev_at(al) + wheels, hdg, 4.0 * smooth(4.0, 0.0, s), 0.0)) }
            }
            Route::High => { let v = 235.0; let s = t.t * v - 45_000.0; if s > 60_000.0 { return None; } let (la, lo) = dest(rw.clat, rw.clon, t.from + 90.0, 6000.0 * t.side); let (la, lo) = dest(la, lo, t.from + if s < 0.0 { 180.0 } else { 0.0 }, s.abs()); Some((la, lo, 10_600.0, t.from, 2.0, 0.0)) }
        }
    }
    pub fn update(&mut self, dt: f64, ap: &Airports, defs: &[PlaneDef], fr: &Frame, me: DVec3, on_runway: bool, wind: DVec3) {
        let here = self.f.to_local(fr.to_ecef(me)); self.nearest_balloon = 1e9; let seed = self.seed;
        for (i, b) in self.balloons.iter_mut().enumerate() {
            b.sway += dt; b.p.x += wind.x * 0.6 * dt; b.p.z += wind.z * 0.6 * dt; b.p.y += (b.sway * 0.11).sin() * 0.5 * dt + if b.fire > 0.0 { 0.35 * dt } else { -0.06 * dt };
            if b.fire > 0.0 { b.fire -= dt; } else { b.wait -= dt; if b.wait < 0.0 { b.fire = 1.6; b.wait = 4.0 + 7.0 * hash2(seed.wrapping_add((b.sway * 100.0) as i32), i as i32); } }
            self.nearest_balloon = self.nearest_balloon.min((b.p - here).length());
        }
        for f in &mut self.flocks { f.a += f.speed / f.r * dt; }
        self.next -= dt;
        if self.next < 0.0 { self.next = 35.0; let has = |r: Route| self.traffic.iter().any(|t| t.route == r); let (c, l, h) = (has(Route::Circuit), has(Route::Landing), has(Route::High)); if !c { self.spawn(ap, Route::Circuit, 0.0); } else if !l && !on_runway { self.spawn(ap, Route::Landing, 0.0); } else if !h { self.spawn(ap, Route::High, 0.0); } }
        for t in &mut self.traffic {
            t.t += dt; let rw = &ap.list[t.field].runways[t.rw]; let d = &defs[t.plane];
            let Some(a) = Self::place(t, rw, d) else { t.gone = true; continue };
            let p = fr.from_geo(a.0, a.1, a.2); let was = t.geo; if dt > 0.0 && was.2 != 0.0 { t.vel = (p - fr.from_geo(was.0, was.1, was.2)) / dt; }
            t.pos = p; t.geo = (a.0, a.1, a.2); t.hdg = wrap360(a.3); t.quat = orient(wrap360(a.3), a.4, a.5); t.landing = t.route == Route::Landing; t.flap = if t.landing { d.flaps[d.approach_flaps] } else { 0.0 };
            if t.route == Route::High { t.trail_t -= dt; if t.trail_t < 0.0 { t.trail_t = 1.0; t.trail.push(ecef(a.0, a.1, a.2)); if t.trail.len() > 42 { t.trail.remove(0); } } }
        }
        self.traffic.retain(|t| !t.gone);
    }
    /// is another plane on the same bit of air (for a warning), and how far away
    pub fn closest_plane(&self, me: DVec3) -> f64 { self.traffic.iter().map(|t| (t.pos - me).length()).fold(1e9, f64::min) }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, fr: &Frame, cam: DVec3, t: f64, dark: f32, px: f64, light: [f32; 3], pts: &[Points], things: &mut Vec<ThingDraw>, planes: &mut Vec<PlaneInst>, sprites: &mut Vec<Sprite>) {
        let rot = fr.basis() * self.f.basis().transpose();
        for b in &self.balloons {
            let p = fr.to_local(self.f.to_ecef(b.p)); if (p - cam).length() > 25_000.0 { continue; }
            let q = DMat3::from_quat(DQuat::from_rotation_y(b.turn + b.sway * 0.02) * DQuat::from_rotation_z((b.sway * 0.4).sin() * 0.02)); let lit = (b.fire.clamp(0.0, 0.25) * 4.0) as f32 * (0.75 + 0.25 * (t * 23.0).sin() as f32);
            let g = 1.0 + lit * dark * 2.5; things.push(ThingDraw { tint: [g, g * 0.92, g * 0.75, 1.0], ..ThingDraw::one(BALLOON + b.k, rot * q, p, 20.0) });
            if lit > 0.0 { fx::lamp(sprites, p + DVec3::new(0.0, -2.0, 0.0) - cam, [1.0, 0.6, 0.2], lit * 1.5, 2.6, px * 0.5); if dark > 0.1 { fx::lamp(sprites, p + DVec3::new(0.0, 7.0, 0.0) - cam, [1.0, 0.5, 0.2], lit * dark * 0.5, 30.0, 0.0); } }
        }
        for f in &self.flocks { for i in 0..f.n {
            let (row, s) = ((i + 1) / 2, if i % 2 == 0 { 1.0 } else { -1.0 }); let h = |k: i32| hash2(f.seed + i as i32, k); let a = f.a - row as f64 * 2.4 / f.r; let r = f.r + s * row as f64 * 1.9 + (t * 0.7 + h(1) * 6.0).sin() * 0.8; let c = fr.to_local(self.f.to_ecef(f.c + DVec3::new(a.cos() * r, (t * 0.5 + h(2) * 6.0).sin() * 1.5, a.sin() * r)));
            if (c - cam).length() > 1800.0 { continue; } let beat = ((t * 1.1 + h(3) * 0.35) % 1.0 * 4.0) as u64 % 4; let yaw = -a - std::f64::consts::PI; let q = DMat3::from_rotation_y(yaw);
            things.push(ThingDraw { cast: false, ..ThingDraw::one(BIRD + beat, rot * q, c, 2.0) });
        } }
        for tr in &self.traffic {
            if tr.geo.2 == 0.0 { continue; }
            let d = (tr.pos - cam).length(); let gear = if tr.route == Route::High { 0.0 } else { 1.0 };
            if d < 14_000.0 { planes.push(PlaneInst { plane: tr.plane, livery: tr.livery, pos: tr.pos, quat: tr.quat, pose: Pose { flap: tr.flap as f32, gear, prop: (t * 100.0) as f32, fan: (t * 30.0) as f32, ..Pose::default() }, blur: 1.0, own: false, inside: false, tint: [1.0; 3], glow: 1.0 }); }
            fx::plane_lights(&pts[tr.plane], tr.pos, tr.quat, cam, t + tr.from, dark, px, tr.landing, sprites);
            // the white trail of the airliner high above
            for (i, w) in tr.trail.windows(2).enumerate() { let (a, b) = (fr.to_local(w[0]) - cam, fr.to_local(w[1]) - cam); let m = (a + b) / 2.0; if m.length() > 60_000.0 { continue; } let age = 1.0 - i as f32 / tr.trail.len() as f32; sprites.push(Sprite { pos: m.as_vec3().to_array(), size: 22.0 + 60.0 * age, axis: (b - a).normalize_or(DVec3::X).as_vec3().to_array(), len: (b - a).length() as f32 * 1.9, col: [light[0], light[1], light[2], 0.55 * (1.0 - age)], misc: [crate::texgen::GLOW as f32, 0.0, 0.0, 0.0] }); }
        }
    }
}

/// parked planes, the nearest first
pub fn parked(list: &[&Parked], most: usize, fr: &Frame, defs: &[PlaneDef], planes: &mut Vec<PlaneInst>) {
    for p in list.iter().take(most) {
        let plane = if p.big { if p.seed < 0.75 { 3 } else { 2 } } else if p.seed < 0.55 { 0 } else if p.seed < 0.75 { 1 } else { 2 }; let d = &defs[plane]; let n = crate::skins::LIVERIES[plane].len();
        planes.push(PlaneInst { plane, livery: (p.seed * 97.0) as usize % n, pos: fr.from_geo(p.lat, p.lon, p.h - d.main[1] - d.compress * 0.9), quat: orient(wrap360(p.hdg), 0.0, 0.0), pose: Pose { gear: 1.0, prop: (p.seed * 6.0) as f32, ..Pose::default() }, blur: 0.0, own: false, inside: false, tint: [1.0; 3], glow: 0.0 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn traffic_flies_smoothly() {
        let ap = Airports::load(); let i = ap.list.iter().position(|a| a.ident == "LSZH").unwrap(); let rw = ap.list[i].runways[0].clone(); let defs = crate::planes::all(); let fr = Frame::new(rw.clat, rw.clon);
        let mut l = Life::new(&ap, i, &rw, true, false, false, 5); assert_eq!(l.balloons.len(), 8); l.spawn(&ap, Route::Landing, 0.0);
        let mut seen = [false; 3];
        for n in 0..9000 { l.update(0.05, &ap, &defs, &fr, DVec3::new(0.0, 500.0, 0.0), true, DVec3::X);
            for t in &l.traffic { seen[t.route as usize] = true; if n > 3 && t.t > 1.0 { let v = t.vel.length(); assert!(v < 260.0, "{:?} {v}", t.route); if v > 30.0 { let f = t.quat * DVec3::new(0.0, 0.0, -1.0); assert!(f.dot(t.vel / v) > 0.94, "{:?} flies sideways at {}: {}", t.route, t.t, f.dot(t.vel / v)); } } } }
        assert!(seen.iter().all(|s| *s)); assert!(l.nearest_balloon < 8000.0);
    }
}
