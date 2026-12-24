//! A simple autopilot: holds a heading, an altitude and a speed.
use crate::geo::*;
use crate::physics::Aircraft;

#[derive(Default)]
pub struct Autopilot { pub on: bool, pub hdg: f64, pub alt: f64, pub speed: f64, int_thr: f64, int_e: f64, pub thr_out: f64 }

impl Autopilot {
    pub fn engage(&mut self, p: &Aircraft) {
        self.on = true; self.hdg = p.d.hdg; self.alt = p.d.alt; self.speed = p.d.tas.max(p.def.vs1 / KT * 1.3);
        self.int_thr = p.thr; self.int_e = 0.0; self.thr_out = p.thr;
    }
    /// returns the pilot-stick values (elevator, aileron) and sets the throttle
    pub fn step(&mut self, p: &mut Aircraft, dt: f64) -> (f64, f64) {
        let d = &p.d;
        let vs_max = if p.def.id == "liner" { 6.0 } else if p.def.id == "bizjet" { 9.0 } else { 4.5 };
        let vs_cmd = clamp((self.alt - d.alt) * 0.12, -vs_max, vs_max);
        // the pitch that flies that climb at this speed
        let gamma_cmd = (vs_cmd / d.tas.max(25.0)).clamp(-0.2, 0.2).asin();
        let gamma = (d.vs / d.tas.max(25.0)).clamp(-0.5, 0.5).asin();
        let pitch_cmd = clamp(d.pitch + (gamma_cmd - gamma) * RAD * 1.4, -12.0, 14.0);
        let q = p.omega.x * RAD;
        self.int_e = clamp(self.int_e + (pitch_cmd - d.pitch) * dt * 0.004, -0.15, 0.15);
        let e = clamp((pitch_cmd - d.pitch) * 0.05 - q * 0.05 + self.int_e, -0.6, 0.6);
        // heading to bank
        let herr = wrap180(self.hdg - d.hdg);
        let bank_cmd = clamp(herr * 1.1, -22.0, 22.0);
        let roll = -p.omega.z * RAD;
        let a = clamp((bank_cmd - d.bank) * 0.04 - roll * 0.03, -0.7, 0.7);
        // speed to throttle
        let err = self.speed - d.tas;
        self.int_thr = clamp(self.int_thr + err * 0.006 * dt, 0.0, 1.0);
        let thr = clamp(self.int_thr + err * 0.025, 0.0, 1.0);
        p.thr = thr; self.thr_out = thr;
        (e, a)
    }
}
