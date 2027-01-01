//! The autopilot: holds a heading, a height and a speed, trims the plane by itself, and can fly to an airport and line the
//! plane up with the best runway.
use crate::airports::Airport;
use crate::geo::*;
use crate::physics::{atmosphere, Aircraft};
use crate::planes::{Engine, PlaneDef};

#[derive(Default)]
pub struct Autopilot { pub on: bool, pub hdg: f64, pub alt: f64, pub speed: f64, int_thr: f64, pub thr_out: f64, brakes: bool, sink: f64 } // sink: the slope the height follows, m/s

/// what the route wants to say
#[derive(Debug, PartialEq)]
pub enum Word { LinedUp, YourPlane }

/// how much faster than its indicated speed the plane really flies at this height
fn thin(alt: f64) -> f64 { (1.225 / atmosphere(alt).rho).sqrt() }
/// the speed on the way, m/s true
pub fn cruise(d: &PlaneDef, alt: f64) -> f64 { (d.vcruise * 0.85 / KT).min(d.vno * 0.88 / KT * thin(alt)) }

impl Autopilot {
    pub fn engage(&mut self, p: &Aircraft) { self.on = true; self.hdg = p.d.hdg; self.alt = p.d.alt; self.speed = p.d.tas.max(p.def.vs1 / KT * 1.3); self.int_thr = p.thr; self.thr_out = p.thr; }

    /// returns the pilot-stick values (elevator, aileron) and sets the throttle and the trim
    pub fn step(&mut self, p: &mut Aircraft, dt: f64) -> (f64, f64) {
        let d = p.d; let def = &p.def; let ias = d.ias * KT; let jet = def.engine == Engine::Jet;
        let most = match def.id { "liner" => 11.0, "bizjet" => 14.0, "aero" => 7.5, _ => 4.5 };
        let mut vs = clamp((self.alt - d.alt) * 0.12 + self.sink, -most * 1.1, most); self.sink = 0.0;
        // climbing costs speed: never slower than the best climb speed. Sinking gives speed: never faster than the limit.
        let slow = if jet { def.vy * 0.95 } else { def.vy * 0.93 }.min(self.speed * KT / thin(d.alt) * 0.97); if vs > 0.0 && ias < slow { vs = (vs - (slow - ias) * 0.35).max(-1.0); }
        let fast = def.vno * 0.97; if ias > fast { vs += (ias - fast) * 0.25; }
        // the pitch that flies that climb at this speed
        let gamma_cmd = (vs / d.tas.max(25.0)).clamp(-0.25, 0.25).asin(); let gamma = (d.vs / d.tas.max(25.0)).clamp(-0.5, 0.5).asin();
        let pitch = clamp(d.pitch + (gamma_cmd - gamma) * RAD * 1.4, -12.0, 15.0); let q = p.omega.x * RAD; let e = clamp((pitch - d.pitch) * 0.05 - q * 0.05, -0.6, 0.6);
        // what the stick has to hold all the time goes into the trim
        let way = (def.cmde / def.cmtrim).signum(); p.trim = clamp(p.trim + e * way * 0.14 * dt, -1.0, 1.0);
        // heading to bank
        let bank = clamp(wrap180(self.hdg - d.hdg) * 1.1, -24.0, 24.0); let roll = -p.omega.z * RAD; let a = clamp((bank - d.bank) * 0.04 - roll * 0.03, -0.7, 0.7);
        // speed to throttle
        let err = self.speed - d.tas; self.int_thr = clamp(self.int_thr + err * 0.006 * dt, 0.0, 1.0); let thr = clamp(self.int_thr + err * 0.025, 0.0, 1.0); p.thr = thr; self.thr_out = thr;
        // jets hardly slow down by themselves: the speed brakes help
        if jet { if !self.brakes && thr <= 0.0 && err < -11.0 { self.brakes = true; p.spoiler_cmd = 1.0; } else if self.brakes && err > -4.0 { self.brakes = false; p.spoiler_cmd = 0.0; } }
        (e, a)
    }

    /// how high to fly for a trip this long
    pub fn height(d: &PlaneDef, metres: f64, ground: f64) -> f64 { clamp(metres * 0.06, if d.engine == Engine::Jet { 1500.0 } else { 750.0 }, d.cruise_alt) + ground }

    /// one step of the way to an airport: first to a point on the extended centre line, then down the slope to the runway
    pub fn approach(&mut self, p: &Aircraft, a: &Airport, wind: (f64, f64), on_final: &mut bool) -> Option<Word> {
        let (d, def) = (&p.d, &p.def); let jet = def.engine == Engine::Jet; let h = a.elev; let (_, (k, end)) = crate::crew::best_runway(a, (wind.1, wind.0)); let r = &a.runways[k]; let sign = if end == 0 { 1.0 } else { -1.0 }; let hdg = wrap360(r.hdg1 + end as f64 * 180.0);
        let far = if jet { 14_000.0 } else { 6000.0 }; let flaps = (p.flap_idx as f64 / def.approach_flaps.max(1) as f64).min(1.0); let slow = lerp((1.38 * def.vs1).max(def.vapp * 1.12), def.vapp * 1.04, flaps) / KT * thin(d.alt); let slope = (3.0 * DEG).tan();
        let (al, cr) = r.local(d.lat, d.lon); let out = -(al * sign + r.len / 2.0); let side = cr * sign; // out: metres before the threshold, side: right of the line
        if !*on_final {
            // coming from the airport's side the way leads beside the line first, so that there is room for the turn
            let round = d.tas * d.tas / (G * 0.445); let beside = if out < far { 2.1 * round * if side < 0.0 { -1.0 } else { 1.0 } } else { 0.0 }; let fix = r.point_at(-sign * (r.len / 2.0 + far), beside * sign); let to = dist(d.lat, d.lon, fix.0, fix.1);
            let (room, calm) = if jet { (9000.0, 32_000.0) } else { (1500.0, 7000.0) }; self.hdg = bearing(d.lat, d.lon, fix.0, fix.1); self.alt = self.alt.min(h + 15.0 + far * slope + (to - room).max(0.0) * if jet { 0.05 } else { 0.075 }); self.speed = lerp(slow * 1.08, cruise(def, d.alt), clamp((to - room) / calm, 0.0, 1.0)).min(cruise(def, d.alt));
            let off = wrap180(hdg - d.hdg).abs(); let turn = if beside != 0.0 { round * 0.5 } else { round * (off.min(90.0) * 0.5 * DEG).tan() }; if to < 600.0 + turn || (side.abs() < 500.0 && out > far * 0.5 && out < far && off < 40.0) { *on_final = true; return Some(Word::LinedUp); } return None;
        }
        // across the line: a cut that gets smaller near it; the drift of the wind is taken out
        let drift = wrap180(d.track - d.hdg); let cut = clamp(side * 0.05, -35.0, 35.0); self.hdg = wrap360(hdg - cut - clamp(drift, -25.0, 25.0)); self.speed = slow; self.alt = (h + 15.0 + out.max(0.0) * slope).min(self.alt.max(h + 15.0));
        if out > 0.0 && self.alt < h + 16.0 + out * slope { self.sink = -d.gs * slope; }
        if d.alt - h < 75.0 || out < 900.0 || d.agl < 40.0 { return Some(Word::YourPlane); } None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::airports::Airports;
    use crate::physics::{Ground, Surface};
    use glam::DVec3;
    struct Level(f64); impl Surface for Level { fn ground(&self, _: f64, _: f64) -> Ground { Ground { h: self.0, water: false, runway: false } } }

    /// every plane flies from above one airport to another, lines up by itself and gives the plane back in a good place to land
    #[test]
    fn flies_to_another_airport_and_lines_up() {
        let ap = Airports::load(); let mut jobs = vec![];
        for (plane, from, to, wind) in [(0, "LSGG", "LFLP", (4.0, 270.0)), (1, "LSGG", "LFLB", (9.0, 180.0)), (2, "LSGG", "LFLB", (9.0, 20.0)), (3, "LSZH", "LFSB", (4.0, 300.0)), (0, "LSZH", "LSGG", (0.0, 0.0)), (3, "LFPG", "EGLL", (9.0, 250.0))] {
            let (from, to) = (ap.by_ident(from).unwrap().clone(), ap.by_ident(to).unwrap().clone());
            jobs.push(std::thread::spawn(move || {
                let def = crate::planes::all().remove(plane); let mut p = Aircraft::new(def.clone()); let ground = Level(to.elev); let mut fr = Frame::new(from.lat, from.lon); let r = &from.runways[0]; p.env.wind_speed = wind.0; p.env.wind_dir = wind.1;
                let h = to.elev + 260.0; let v = def.vy / KT * thin(h); let (al, thr, trim) = p.trim_for(v, 0.0, h); p.pos = DVec3::new(0.0, h, 0.0); p.set_heading(r.hdg1, al * RAD, 0.0); let a = r.hdg1 * DEG; p.vel = DVec3::new(a.sin(), 0.0, -a.cos()) * v; p.thr = thr; p.trim = trim; p.on_ground = false; p.air_time = 9.0; if def.gear_retract { p.gear = 0.0; p.gear_cmd = 0.0; } p.settle_engine(); p.sense(&fr, &ground);
                let mut ap = Autopilot::default(); ap.engage(&p); let way = dist(from.lat, from.lon, to.lat, to.lon); ap.alt = Autopilot::height(&def, way, to.elev); let high = ap.alt; let (mut fin, mut t, mut top, mut least, mut most) = (false, 0.0, 0.0f64, 999.0f64, 0.0f64); let dt = 1.0 / 30.0; let who = format!("{} to {}", def.id, to.ident);
                loop {
                    let w = ap.approach(&p, &to, wind, &mut fin); if w == Some(Word::YourPlane) { break; } if w == Some(Word::LinedUp) { p.gear_cmd = 1.0; } if fin && p.flap_idx < def.approach_flaps && p.d.ias * KT < def.vfe - 3.0 { p.flap_idx += 1; }
                    let (e, a) = ap.step(&mut p, dt); let s = p.stick(e, a); p.simulate(dt, s, &fr, &ground); if let Some(n) = p.rebase(&fr, 6000.0) { fr = n; } t += dt; top = top.max(p.d.alt); least = least.min(p.d.ias * KT); most = most.max(p.d.ias * KT);
                    if std::env::var_os("SHOW").is_some() && (t / dt) as i32 % 900 == 0 { eprintln!("{who} t {t:.0} ias {:.0} vs {:.0} alt {:.0} want {:.0} hdg {:.0} want {:.0} bank {:.0} thr {:.2} trim {:.2} final {fin}", p.d.ias * KT, p.d.vs * FPM, p.d.alt, ap.alt, p.d.hdg, ap.hdg, p.d.bank, p.thr, p.trim); }
                    assert!(p.crashed.is_none(), "{who}: {:?}", p.crashed); assert!(t < 5400.0, "{who} never arrives: {} m away", dist(p.d.lat, p.d.lon, to.lat, to.lon));
                }
                let (_, (k, end)) = crate::crew::best_runway(&to, (wind.1, wind.0)); let r = &to.runways[k]; let sign = if end == 0 { 1.0 } else { -1.0 }; let (al, cr) = r.local(p.d.lat, p.d.lon); let out = -(al * sign + r.len / 2.0); let off = wrap180(p.d.track - r.hdg1 - end as f64 * 180.0);
                eprintln!("{who}: {:.0} min, {out:.0} m out, {cr:.0} m beside, {off:.1}° off, {:.0} m up, {:.0} kt (approach {:.0}), {:.0} ft/min, cruise {top:.0} of {high:.0} m, ias {least:.0} to {most:.0}", t / 60.0, p.d.agl, p.d.ias * KT, def.vapp, p.d.vs * FPM);
                assert!(cr.abs() < 45.0 && off.abs() < 6.0, "{who}: {cr:.0} m beside the line, {off:.1}° off"); assert!((p.d.ias * KT - def.vapp).abs() < def.vapp * 0.16, "{who}: {:.0} kt", p.d.ias * KT); let slope = 15.0 + out * 0.0524; assert!((p.d.agl - slope).abs() < 28.0, "{who}: {:.0} m up, not {slope:.0}", p.d.agl);
                assert!(top < high + 130.0, "{who} climbed to {top:.0}, not {high:.0}"); assert!(least > def.vs0 * 1.1 && most < def.vne, "{who}: {least:.0} to {most:.0} kt");
            }));
        }
        let bad = jobs.into_iter().filter_map(|j| j.join().err()).count(); assert_eq!(bad, 0);
    }
}
