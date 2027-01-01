//! Flight physics: a port of the web version's model, step for step, so the planes fly the same.
//! Body axes: x to the right wing, y up, z backward (the nose points to -z). World axes: x east, y up, z south.
use crate::geo::*;
use crate::planes::{Engine, PlaneDef};
use glam::{DQuat, DVec3};

pub struct Atmos { pub rho: f64, pub a: f64 }
pub fn atmosphere(h: f64) -> Atmos {
    let h = h.max(-500.0);
    if h < 11000.0 {
        let t = 288.15 - 0.0065 * h;
        Atmos { rho: 1.225 * (t / 288.15).powf(4.2559), a: (401.874 * t).sqrt() }
    } else {
        Atmos { rho: 0.36392 * (-(h - 11000.0) / 6341.6).exp(), a: 295.07 }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Ground { pub h: f64, pub water: bool, pub runway: bool }
pub trait Surface { fn ground(&self, lat: f64, lon: f64) -> Ground; }

#[derive(Clone, Copy, Debug)]
pub struct Env { pub wind_speed: f64, pub wind_dir: f64, pub gust: f64, pub turb: f64 }
impl Default for Env { fn default() -> Self { Env { wind_speed: 0.0, wind_dir: 0.0, gust: 0.0, turb: 0.0 } } }
impl Env {
    pub fn wind_at(&self, alt: f64, agl: f64, t: f64) -> DVec3 {
        let k = self.wind_speed * (0.55 + 0.45 * agl.max(3.0).log10() + alt / 6000.0).min(2.2);
        let from = self.wind_dir * DEG;
        let mut out = DVec3::new(-from.sin() * k, 0.0, from.cos() * k);
        let g = self.gust * self.wind_speed * ((t * 0.7).sin() * 0.5 + (t * 1.9 + 1.0).sin() * 0.3 + (t * 0.23 + 2.0).sin() * 0.4);
        let f = 1.0 + g / self.wind_speed.max(1.0) * 0.32;
        out.x *= f; out.z *= f;
        let tu = self.turb * if agl < 600.0 { 1.0 } else { 0.5 } * 1.6;
        if tu > 0.0 {
            out.x += (vnoise(t * 1.3, 3.1) - 0.5) * 2.0 * tu;
            out.y += (vnoise(t * 1.7, 9.4) - 0.5) * 2.0 * tu;
            out.z += (vnoise(t * 1.1, 17.2) - 0.5) * 2.0 * tu;
        }
        out
    }
}

#[derive(Clone, Debug)]
pub enum Event {
    Touchdown { vs: f64, bank: f64, pitch: f64, speed: f64 },
    Crash(String),
    Scrape(DVec3), // where on the plane
}
/// things that can break
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fail { pub engine: bool, pub flaps: bool, pub gear: bool, pub ap: bool }

#[derive(Clone, Copy, Debug, Default)]
pub struct Contact { pub r: DVec3, pub gy: f64, pub water: bool, pub on_runway: bool, pub pen: f64, pub vy: f64 }
#[derive(Clone, Debug)]
pub struct Wheel { pub c: Contact, pub k: f64, pub cd: f64, pub m: f64, pub nose: bool, pub main: bool, pub hit: bool }
#[derive(Clone, Debug)]
pub struct Hard { pub c: Contact, pub scraped: bool }

#[derive(Clone, Copy, Debug, Default)]
pub struct Controls { pub e: f64, pub a: f64, pub r: f64 }

#[derive(Clone, Copy, Debug, Default)]
pub struct Readouts {
    pub ias: f64, pub tas: f64, pub gs: f64, pub alt: f64, pub agl: f64, pub vs: f64, pub hdg: f64, pub pitch: f64, pub bank: f64,
    pub aoa: f64, pub slip: f64, pub turn: f64, pub g: f64, pub mach: f64, pub lat: f64, pub lon: f64, pub ground_h: f64,
    pub water: bool, pub track: f64, pub runway: bool,
}

#[derive(Clone)]
pub struct Aircraft {
    pub def: PlaneDef,
    pub pos: DVec3, pub vel: DVec3, pub quat: DQuat, pub omega: DVec3,
    pub thr: f64, pub rpm: f64, pub n1: f64, pub thrust: f64, pub engine_on: bool, pub reverse: bool,
    pub flap_idx: usize, pub flap: f64, pub gear_cmd: f64, pub gear: f64, pub spoiler_cmd: f64, pub spoiler: f64, pub auto_spoiler: bool,
    pub trim: f64, pub brake: f64, pub park: bool, pub lights: bool, pub armed: bool,
    pub ctl: Controls, pub fuel: f64, pub smoke: bool, pub fail: Fail, // fuel 0..1
    pub env: Env, pub crashes_on: bool,
    k_ind: f64, k_stick_e: f64, k_stick_a: f64,
    pub wheels: Vec<Wheel>, pub hard: Vec<Hard>,
    pub crashed: Option<String>, pub on_ground: bool, pub air_time: f64, pub ground_time: f64, pub events: Vec<Event>,
    pub t: f64, pub stall: f64, pub buffet: f64, pub stall_warn: bool,
    pub d: Readouts,
    pub qbar: f64, pub alpha: f64, pub beta: f64, a_s: f64, specific: DVec3, y0: f64, last_hdg: Option<f64>,
}

impl Aircraft {
    pub fn new(def: PlaneDef) -> Aircraft {
        let k_ind = 1.0 / (std::f64::consts::PI * (def.b * def.b / def.s) * def.e);
        // The same stick would be far too violent at speed, so full back stick tops out near the plane's g limit, and
        // full sideways stick at its roll rate. Slow, in the landing and take-off speeds, you get the whole stick.
        let k_stick_e = def.cma.abs() * (0.9 * def.g_limit - 1.0) * def.mass * G / (def.cmde * def.cla * def.s);
        let k_stick_a = def.roll_rate * DEG / (def.clda / -def.clp * 2.0 / def.b);
        let (n, m) = (def.nose, def.main);
        let (a, b, w) = (m[2].abs(), n[2].abs(), def.mass * G);
        let mk = |r: [f64; 3], load: f64, nose: bool, main: bool| {
            let k = load / def.compress;
            Wheel { c: Contact { r: DVec3::from(r), gy: -1e9, ..Default::default() }, k, cd: 2.0 * 0.75 * (k * load / G).sqrt(), m: load / G, nose, main, hit: false }
        };
        let wheels = vec![
            mk(n, w * a / (a + b), true, false),
            mk(m, w * b / (2.0 * (a + b)), false, true),
            mk([-m[0], m[1], m[2]], w * b / (2.0 * (a + b)), false, true),
        ];
        let md = &def.model;
        let (r, tip_y) = (md.rad, md.wing_y + (md.dihedral * DEG).tan() * md.span / 2.0);
        let tip_z = md.wing_z - md.cr * 0.3 + md.sweep + md.ct * 0.3;
        let mut pts = vec![
            [0.0, 0.0, -md.len / 2.0 - 0.2], [0.0, -r, -md.len * 0.3], [0.0, -r, 0.0], [0.0, -r * 0.75, md.len * 0.35],
            [0.0, r * 0.5 + md.fin, md.tail_z], [md.span / 2.0, tip_y, tip_z], [-md.span / 2.0, tip_y, tip_z], [md.hspan / 2.0, r * 0.3, md.tail_z],
        ];
        if md.engine == "wing" {
            pts.push([md.span * 0.17, md.wing_y - r * 0.55 - r * 0.48, md.wing_z - md.cr * 0.55]);
            pts.push([-md.span * 0.17, md.wing_y - r * 0.55 - r * 0.48, md.wing_z - md.cr * 0.55]);
        }
        let hard = pts.into_iter().map(|p| Hard { c: Contact { r: DVec3::from(p), gy: -1e9, ..Default::default() }, scraped: false }).collect();
        Aircraft {
            pos: DVec3::ZERO, vel: DVec3::ZERO, quat: DQuat::IDENTITY, omega: DVec3::ZERO,
            thr: 0.0, rpm: 0.0, n1: 0.0, thrust: 0.0, engine_on: true, reverse: false,
            flap_idx: 0, flap: 0.0, gear_cmd: 1.0, gear: 1.0, spoiler_cmd: 0.0, spoiler: 0.0, auto_spoiler: false,
            trim: 0.0, brake: 0.0, park: false, lights: true, armed: def.has_spoilers,
            ctl: Controls::default(), fuel: 1.0, smoke: false, fail: Fail::default(), env: Env::default(), crashes_on: true, k_ind, k_stick_e, k_stick_a, wheels, hard,
            crashed: None, on_ground: true, air_time: 0.0, ground_time: 0.0, events: vec![], t: 0.0, stall: 0.0, buffet: 0.0, stall_warn: false,
            d: Readouts { g: 1.0, ..Default::default() }, qbar: 0.0, alpha: 0.0, beta: 0.0, a_s: 0.25, specific: DVec3::ZERO, y0: 0.0, last_hdg: None,
            def,
        }
    }

    /// ground height under every point that can touch it (done once per frame)
    pub fn sense(&mut self, frame: &Frame, surf: &dyn Surface) {
        let (lat, lon, alt) = frame.to_geo(self.pos);
        self.y0 = self.pos.y;
        let g = surf.ground(lat, lon);
        let d = &mut self.d;
        d.lat = lat; d.lon = lon; d.alt = alt; d.ground_h = g.h; d.water = g.water; d.agl = alt - g.h; d.runway = g.runway;
        let near = d.agl < self.def.model.span + 60.0;
        let (q, pos) = (self.quat, self.pos);
        let contacts = self.wheels.iter_mut().map(|w| &mut w.c).chain(self.hard.iter_mut().map(|h| &mut h.c));
        for c in contacts {
            if !near { c.gy = -1e9; continue; }
            let p = q * c.r + pos;
            let (la, lo, h) = frame.to_geo(p);
            let s = surf.ground(la, lo);
            c.gy = p.y - (h - s.h); c.water = s.water; c.on_runway = s.runway;
        }
    }

    pub fn simulate(&mut self, frame_dt: f64, stick: Controls, frame: &Frame, surf: &dyn Surface) {
        if self.crashed.is_some() { return; }
        self.sense(frame, surf);
        let steps = ((frame_dt / (1.0 / 240.0)).ceil() as usize).clamp(1, 48);
        let dt = frame_dt / steps as f64;
        for _ in 0..steps {
            if self.crashed.is_some() { break; }
            self.step(dt, stick);
        }
        self.readouts(frame_dt);
    }

    fn step(&mut self, dt: f64, inp: Controls) {
        let d = self.def.clone();
        self.t += dt;
        let t = self.t;
        let approach = |v: f64, target: f64, rate: f64| v + clamp(target - v, -rate * dt, rate * dt);
        self.ctl.e = approach(self.ctl.e, clamp(inp.e, -1.0, 1.0), 5.0);
        self.ctl.a = approach(self.ctl.a, clamp(inp.a, -1.0, 1.0), 6.0);
        self.ctl.r = approach(self.ctl.r, clamp(inp.r, -1.0, 1.0), 4.0);
        self.flap = approach(self.flap, d.flaps[self.flap_idx], d.flap_rate);
        if d.gear_retract { self.gear = approach(self.gear, self.gear_cmd, 1.0 / 7.0); }
        let spl = self.spoiler_cmd.max(if self.auto_spoiler { 1.0 } else { 0.0 });
        self.spoiler = approach(self.spoiler, spl, 1.5);
        let alt = self.d.alt + (self.pos.y - self.y0);
        let atm = atmosphere(alt);
        let rho = atm.rho;
        let wind = self.env.wind_at(alt, self.d.agl, t);
        let vb = self.quat.inverse() * (self.vel - wind);
        let v = vb.length();
        let mach = v / atm.a;
        self.engine(dt, rho, v, mach);
        let mut f = DVec3::ZERO;
        let mut mo = DVec3::ZERO;
        let (mut alpha, mut beta, mut stall_blend) = (0.0, 0.0, 0.0);
        if v > 0.3 {
            alpha = (-vb.y).atan2(-vb.z);
            beta = clamp(vb.x / v, -1.0, 1.0).asin();
            let qbar = 0.5 * rho * v * v;
            let flap_f = self.flap / d.flap_max();
            let cl0 = d.cl0 + d.flap_cl * flap_f;
            let clmax = d.clmax + d.flap_cl * flap_f * 0.85;
            let a_s = (clmax - cl0) / d.cla;
            let a_n = -(clmax * 0.75 + cl0) / d.cla;
            let flat = 1.1 * (2.0 * alpha).sin();
            let mut cl;
            if alpha > a_s {
                let k = alpha - a_s;
                stall_blend = smooth(0.0, 7.0 * DEG, k);
                cl = lerp(clmax - k * 2.0, flat, stall_blend);
            } else if alpha < a_n {
                let k = a_n - alpha;
                stall_blend = smooth(0.0, 7.0 * DEG, k);
                cl = lerp(-clmax * 0.75 + k * 2.0, flat, stall_blend);
            } else {
                cl = cl0 + d.cla * alpha;
            }
            self.stall = stall_blend; self.a_s = a_s;
            cl *= 1.0 - 0.45 * self.spoiler;
            let ge = if self.d.agl < d.b { 1.0 - self.d.agl.max(0.0) / d.b } else { 0.0 };
            cl *= 1.0 + 0.07 * ge;
            let mut cd = d.cd0 + self.k_ind * (cl * cl).min(clmax * clmax) * (1.0 - 0.45 * ge) + d.flap_cd * flap_f + d.gear_cd * self.gear + d.spoiler_cd * self.spoiler
                + stall_blend * 1.2 * alpha.sin().powi(2) + 0.25 * beta.sin().powi(2);
            if mach > d.mcrit { cd += 14.0 * (mach - d.mcrit).powi(2); }
            let cy = d.cyb * beta;
            let dir = vb / v;
            let lift = DVec3::X.cross(dir).normalize();
            f += lift * (qbar * d.s * cl) + dir * (-qbar * d.s * cd) + DVec3::X * (qbar * d.s * cy);
            let vd = v.max(14.0);
            let (p, qq, r) = (-self.omega.z, self.omega.x, -self.omega.y);
            let (ph, qh, rh) = (p * d.b / (2.0 * vd), qq * d.c / (2.0 * vd), r * d.b / (2.0 * vd));
            let eff = 1.0 - 0.45 * stall_blend;
            let ac = clamp(alpha, -1.2, 1.2);
            let buffet = if self.on_ground { 0.0 } else { smooth(a_s - 3.0 * DEG, a_s + 1.0 * DEG, alpha) * smooth(8.0, 22.0, v) * (1.0 - 0.6 * stall_blend) };
            self.buffet = buffet;
            let cm = d.cm0 + d.cma * ac + d.cmde * self.ctl.e * eff + d.cmq * qh + d.cmtrim * self.trim + d.flap_cm * flap_f - 0.14 * d.cma.abs() * stall_blend
                + buffet * 0.012 * (vnoise(t * 17.0, 2.3) - 0.5) * 2.0;
            let mut cll = d.clb * beta + d.clda * self.ctl.a * eff + d.clp * ph * (1.0 - 0.6 * stall_blend) + d.clr * rh;
            let cn = d.cnb * beta + d.cndr * self.ctl.r + d.cnr * rh + d.cnda * self.ctl.a + d.cnp * ph;
            if stall_blend > 0.02 { cll += stall_blend * 0.05 * (vnoise(t * 0.9, 7.7) - 0.5) * 2.0; }
            cll += buffet * 0.008 * (vnoise(t * 13.0, 9.1) - 0.5) * 2.0;
            mo.x += qbar * d.s * d.c * cm;
            mo.y -= qbar * d.s * d.b * cn;
            mo.z -= qbar * d.s * d.b * cll;
            self.qbar = qbar;
        } else {
            self.stall = 0.0; self.qbar = 0.0; self.buffet = 0.0;
        }
        self.alpha = alpha; self.beta = beta;
        // propeller: its torque rolls the plane left and its slipstream swirls it left, most at full power and low speed
        if d.engine == Engine::Prop && self.engine_on && self.thrust > 0.0 {
            let k = clamp(self.thrust / d.static_thrust, 0.0, 1.2) * (1.0 - smooth(25.0, 65.0, v));
            let sc = (d.power / 100e3).sqrt();
            mo.y += d.inertia[1] * 0.07 * sc * k;
            mo.z += d.inertia[2] * 0.05 * sc * k;
        }
        f.z -= (if self.reverse && !self.on_ground { 0.0 } else { 1.0 }) * self.thrust;
        let g_aero = f.y / (d.mass * G);
        f = self.quat * f;
        f.y -= d.mass * G;
        self.ground(dt, &mut f, &mut mo);
        if self.crashed.is_some() { return; }
        self.specific = self.quat.inverse() * ((f + DVec3::new(0.0, d.mass * G, 0.0)) / d.mass);
        self.vel += f * (dt / d.mass);
        self.pos += self.vel * dt;
        let [ix, iy, iz] = d.inertia;
        let w = &mut self.omega;
        let gx = w.y * iz * w.z - w.z * iy * w.y;
        let gy = w.z * ix * w.x - w.x * iz * w.z;
        let gz = w.x * iy * w.y - w.y * ix * w.x;
        w.x += dt * (mo.x - gx) / ix; w.y += dt * (mo.y - gy) / iy; w.z += dt * (mo.z - gz) / iz;
        *w = w.clamp(DVec3::splat(-8.0), DVec3::splat(8.0));
        let wl = w.length();
        if wl > 1e-9 { self.quat = (self.quat * DQuat::from_axis_angle(*w / wl, wl * dt)).normalize(); }
        if g_aero.abs() > d.g_limit * 1.8 && self.crashes_on { self.crash("The wings could not take the force. Pull up more gently."); }
    }

    fn engine(&mut self, dt: f64, rho: f64, v: f64, mach: f64) {
        let d = &self.def;
        let sigma = rho / 1.225;
        let thr = self.thr;
        if d.engine == Engine::Prop {
            let target = if self.engine_on { d.rpm_idle + thr * (d.rpm_max - d.rpm_idle) + v * 2.0 } else { (v * 14.0).min(1400.0) };
            self.rpm += (target.min(d.rpm_max * 1.04) - self.rpm) * (1.0 - (-dt / 0.6).exp());
            let f = if self.engine_on { clamp((self.rpm - d.rpm_idle * 0.85) / (d.rpm_max - d.rpm_idle * 0.85), 0.0, 1.05) } else { 0.0 };
            self.thrust = (d.static_thrust * f * sigma.sqrt()).min(0.8 * d.power * f * sigma / v.max(1.0));
        } else {
            let target = if self.engine_on { 22.0 + thr * 78.0 } else { (v * 0.08).min(12.0) };
            let tau = if self.n1 < 60.0 { 2.4 } else { 1.2 };
            self.n1 += (target - self.n1) * (1.0 - (-dt / tau).exp());
            let f = clamp((self.n1 - 22.0) / 78.0, 0.0, 1.0);
            let mut t = if self.engine_on && self.n1 > 18.0 {
                d.thrust * sigma.powf(0.75) * (1.0 - 0.28 * mach.min(1.0)) * (0.045 + 0.955 * f.powf(1.5))
            } else { 0.0 };
            if self.reverse && self.on_ground { t *= -0.45; }
            self.thrust = t;
        }
    }

    fn ground(&mut self, dt: f64, f: &mut DVec3, mo: &mut DVec3) {
        let d = self.def.clone();
        let (q, qi) = (self.quat, self.quat.inverse());
        let crashes = self.crashes_on;
        let mut contact = false;
        let gear_down = self.gear > 0.98;
        let vg = self.vel.x.hypot(self.vel.z);
        let mut fwd = q * DVec3::new(0.0, 0.0, -1.0);
        fwd.y = 0.0;
        let fwd = fwd.normalize_or_zero();
        let side = DVec3::new(-fwd.z, 0.0, fwd.x); // right of the nose, level
        // one wheel or hard point pressing on the ground: spring, damper and friction
        let press = |c: &mut Contact, k: f64, cd: f64, mass: f64, mu: f64, mu_side: f64, steer: f64, brake: f64, pos: DVec3, vel: DVec3, omega: DVec3, f: &mut DVec3, mo: &mut DVec3| -> bool {
            let rw = q * c.r;
            let pen = c.gy - (pos.y + rw.y);
            if pen <= 0.0 { return false; }
            let vp = q * omega.cross(c.r) + vel;
            let n = clamp(k * pen - cd * vp.y, 0.0, mass * G * 12.0);
            let (mut fx, mut fz, mut sx, mut sz) = (fwd.x, fwd.z, side.x, side.z);
            if steer != 0.0 {
                let (cs, sn) = (steer.cos(), steer.sin());
                fx = fwd.x * cs + side.x * sn; fz = fwd.z * cs + side.z * sn;
                sx = side.x * cs - fwd.x * sn; sz = side.z * cs - fwd.z * sn;
            }
            let (vl, vs) = (vp.x * fx + vp.z * fz, vp.x * sx + vp.z * sz);
            let mul = mu + brake;
            let fl = -clamp(vl * mass * 25.0, -mul * n, mul * n);
            let fs = -clamp(vs * mass * 25.0, -mu_side * n, mu_side * n);
            let fw = DVec3::new(fx * fl + sx * fs, n, fz * fl + sz * fs);
            *f += fw;
            *mo += qi * rw.cross(fw);
            c.pen = pen; c.vy = vp.y;
            true
        };
        if gear_down {
            for i in 0..self.wheels.len() {
                let (nose, main, k, cdp, m) = { let w = &self.wheels[i]; (w.nose, w.main, w.k, w.cd, w.m) };
                let grass = !self.wheels[i].c.on_runway;
                let steer = if nose { self.ctl.r * d.steer * DEG * clamp(1.0 - vg / 30.0, 0.08, 1.0) } else { 0.0 };
                let brk = if main { if self.park { 0.9 } else { self.brake * d.brake * 1.2 } } else { 0.0 };
                let was = self.wheels[i].hit;
                let (pos, vel, omega) = (self.pos, self.vel, self.omega);
                let hit = press(&mut self.wheels[i].c, k, cdp, m, if grass { 0.06 } else { 0.018 }, if grass { 0.55 } else { 0.8 }, steer, brk, pos, vel, omega, f, mo);
                self.wheels[i].hit = hit;
                if hit {
                    contact = true;
                    if !was && self.air_time > 1.0 { self.touchdown(); }
                    if self.wheels[i].c.water && crashes { self.crash("You landed in the water."); return; }
                    if self.wheels[i].c.pen > d.compress * 3.2 && crashes && self.t > 1.0 { self.crash("The landing gear broke: the touchdown was too hard."); return; }
                }
            }
        }
        for i in 0..self.hard.len() {
            let (pos, vel, omega) = (self.pos, self.vel, self.omega);
            let hit = press(&mut self.hard[i].c, d.mass * G / 0.15, 2.0 * 0.6 * (d.mass * G / 0.15 * d.mass).sqrt(), d.mass, 0.5, 0.5, 0.0, 0.3, pos, vel, omega, f, mo);
            if !hit { continue; }
            let speed = self.vel.length();
            if crashes {
                let h = &self.hard[i];
                if h.c.water { self.crash("You flew into the water."); return; }
                if !gear_down && speed > 3.0 { self.crash("Belly landing: the landing gear was up. Press G to lower it before landing."); return; }
                if h.c.pen > 0.45 || h.c.vy < -3.0 || speed > 120.0 { self.crash("You hit the ground."); return; }
                if !h.scraped || (speed > 4.0 && (self.t * 20.0).fract() < 0.1) { let r = h.c.r; self.events.push(Event::Scrape(r)); }
            }
            self.hard[i].scraped = true;
            contact = true;
        }
        if contact { self.ground_time += dt; if self.ground_time > 0.15 { self.air_time = 0.0; } } else { self.air_time += dt; self.ground_time = 0.0; }
        self.on_ground = contact;
        // ground spoilers: up on touchdown at idle, down again when the throttle comes up
        if d.has_spoilers {
            if contact && self.thr < 0.05 && vg > 15.0 && self.armed { self.auto_spoiler = true; }
            if self.thr > 0.3 || vg < 3.0 { self.auto_spoiler = false; }
        }
    }

    fn touchdown(&mut self) {
        let vs = self.vel.y;
        self.events.push(Event::Touchdown { vs, bank: self.d.bank, pitch: self.d.pitch, speed: self.d.ias });
        if vs < -self.def.vs_limit && self.crashes_on { self.crash("The landing gear broke: the touchdown was too hard."); }
    }
    pub fn crash(&mut self, why: &str) {
        if self.crashed.is_some() { return; }
        if std::env::var_os("FLYSIM_DEBUG").is_some() { eprintln!("CRASH {why}: t {:.3} pos {:?} vel {:?} air_time {:.2} agl {:.2} wheels {:?}", self.t, self.pos, self.vel, self.air_time, self.d.agl, self.wheels.iter().map(|w| (w.c.gy, w.c.pen, w.hit)).collect::<Vec<_>>()); }
        self.crashed = Some(why.to_string());
        self.events.push(Event::Crash(why.to_string()));
    }

    fn readouts(&mut self, dt: f64) {
        let q = self.quat;
        let (f, u, r) = (q * DVec3::new(0.0, 0.0, -1.0), q * DVec3::Y, q * DVec3::X);
        let atm = atmosphere(self.d.alt);
        let wind = self.env.wind_at(self.d.alt, self.d.agl, self.t);
        let tas = (self.vel - wind).length();
        let d = &mut self.d;
        d.tas = tas; d.ias = tas * (atm.rho / 1.225).sqrt(); d.gs = self.vel.x.hypot(self.vel.z); d.mach = tas / atm.a;
        d.vs = self.vel.y; d.pitch = clamp(f.y, -1.0, 1.0).asin() * RAD;
        d.hdg = wrap360(f.x.atan2(-f.z) * RAD); d.bank = (-r.y).atan2(u.y) * RAD;
        d.track = if d.gs > 2.0 { wrap360(self.vel.x.atan2(-self.vel.z) * RAD) } else { d.hdg };
        if let Some(last) = self.last_hdg { if dt > 0.0 { d.turn = lerp(d.turn, wrap180(d.hdg - last) / dt, 1.0 - (-dt * 3.0).exp()); } }
        self.last_hdg = Some(d.hdg);
        d.aoa = self.alpha * RAD; d.g = self.specific.y / G;
        d.slip = lerp(d.slip, clamp(-self.specific.x / G * 4.0, -1.0, 1.0), 1.0 - (-dt * 6.0).exp());
        self.stall_warn = !self.on_ground && d.ias > 8.0 && self.alpha > self.a_s - 2.5 * DEG;
    }

    /// throttle and trim that hold a speed (m/s, true) on a given climb (+) or descent (-) angle
    pub fn trim_for(&self, vms: f64, gamma_deg: f64, alt: f64) -> (f64, f64, f64) {
        let d = &self.def;
        let atm = atmosphere(alt);
        let qbar = 0.5 * atm.rho * vms * vms;
        let flap_f = self.flap / d.flap_max();
        let w = d.mass * G;
        let cl = w * (gamma_deg * DEG).cos() / (qbar * d.s);
        let cl0 = d.cl0 + d.flap_cl * flap_f;
        let alpha = (cl - cl0) / d.cla;
        let cd = d.cd0 + self.k_ind * cl * cl + d.flap_cd * flap_f + d.gear_cd * self.gear;
        let t = (qbar * d.s * cd + w * (gamma_deg * DEG).sin()).max(0.0);
        let thr = if d.engine == Engine::Prop {
            let sigma = atm.rho / 1.225;
            let per = (d.static_thrust * sigma.sqrt()).min(0.8 * d.power * sigma / vms);
            let f = clamp(t / per, 0.0, 1.05);
            let rpm = d.rpm_idle * 0.85 + f * (d.rpm_max - d.rpm_idle * 0.85);
            clamp((rpm - d.rpm_idle - vms * 2.0) / (d.rpm_max - d.rpm_idle), 0.0, 1.0)
        } else {
            let m = vms / atm.a;
            let full = d.thrust * (atm.rho / 1.225).powf(0.75) * (1.0 - 0.28 * m);
            let fr = clamp((t / full - 0.045) / 0.955, 0.0, 1.0);
            clamp(fr.powf(1.0 / 1.5), 0.0, 1.0)
        };
        let trim = clamp(-(d.cm0 + d.cma * alpha + d.flap_cm * flap_f) / d.cmtrim, -1.0, 1.0);
        (alpha, thr, trim)
    }
    /// pilot stick (-1..1) to what the surfaces get
    pub fn stick(&self, e: f64, a: f64) -> Controls {
        let q = self.qbar.max(1.0);
        let v = self.d.tas.max(20.0);
        Controls { e: e * (self.k_stick_e / q).min(1.0), a: a * (self.k_stick_a / v).min(1.0), r: 0.0 }
    }
    pub fn settle_engine(&mut self) {
        let d = &self.def;
        if d.engine == Engine::Prop { self.rpm = d.rpm_idle + self.thr * (d.rpm_max - d.rpm_idle) + self.vel.length() * 2.0; } else { self.n1 = 22.0 + self.thr * 78.0; }
    }
    /// Far from the origin the numbers lose precision, so the local frame is moved to the plane now and then.
    /// Returns the new frame when it moved.
    pub fn rebase(&mut self, frame: &Frame, limit: f64) -> Option<Frame> {
        if self.pos.x.hypot(self.pos.z) < limit { return None; }
        let (lat, lon, alt) = frame.to_geo(self.pos);
        let nf = Frame::new(lat, lon);
        let r = frame.rotation_to(&nf);
        self.quat = (DQuat::from_mat3(&r) * self.quat).normalize();
        self.vel = r * self.vel;
        self.pos = DVec3::new(0.0, alt, 0.0);
        Some(nf)
    }
    pub fn set_heading(&mut self, hdg: f64, pitch: f64, bank: f64) { self.quat = orient(hdg, pitch, bank); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planes;
    struct Flat;
    impl Surface for Flat { fn ground(&self, _: f64, _: f64) -> Ground { Ground { h: 0.0, water: false, runway: false } } }

    fn flying(id: &str, kt: f64, alt: f64) -> (Aircraft, Frame) {
        let def = planes::all().into_iter().find(|p| p.id == id).unwrap();
        let mut p = Aircraft::new(def);
        let frame = Frame::new(47.0, 8.0);
        let v = kt / KT;
        if p.def.gear_retract { p.gear = 0.0; p.gear_cmd = 0.0; }
        let (alpha, thr, trim) = p.trim_for(v, 0.0, alt);
        p.pos = DVec3::new(0.0, alt, 0.0);
        p.set_heading(0.0, alpha * RAD, 0.0);
        p.vel = DVec3::new(0.0, 0.0, -v);
        p.thr = thr; p.trim = trim; p.settle_engine(); p.on_ground = false; p.air_time = 5.0;
        for _ in 0..120 { p.simulate(1.0 / 60.0, Controls::default(), &frame, &Flat); }
        (p, frame)
    }

    #[test]
    fn trimmed_cruise_holds_level() {
        for (id, kt, alt) in [("aero", 136.0, 2500.0), ("bizjet", 255.0, 2500.0), ("liner", 272.0, 2500.0)] {
            let (mut p, frame) = flying(id, kt, alt);
            let y0 = p.pos.y;
            for i in 0..60 * 30 { p.simulate(1.0 / 60.0, Controls::default(), &frame, &Flat); if i % 300 == 0 { eprintln!("  {id} t{} vs {:.0} fpm ias {:.0} pitch {:.1} aoa {:.2} thr {:.2} thrust {:.0}", i / 60, p.d.vs * FPM, p.d.ias * KT, p.d.pitch, p.d.aoa, p.thr, p.thrust); } }
            eprintln!("{id}: drift {:.1} m in 30 s, ias {:.0} kt, pitch {:.1}", p.pos.y - y0, p.d.ias * KT, p.d.pitch);
            assert!((p.pos.y - y0).abs() < 60.0, "{id} drifted {} m in 30 s", p.pos.y - y0);
            assert!(p.crashed.is_none());
        }
    }

    // the web version's measurements: full stick roll rates (deg/s) at cruise
    #[test]
    fn full_stick_roll_rates_match_the_web_version() {
        for (id, kt, want) in [("trainer", 94.0, 41.0), ("aero", 136.0, 356.0), ("bizjet", 255.0, 36.0), ("liner", 272.0, 17.0)] {
            let (mut p, frame) = flying(id, kt, 2500.0);
            let mut peak = 0.0f64;
            for _ in 0..60 * 4 {
                let s = p.stick(0.0, 1.0);
                p.simulate(1.0 / 60.0, s, &frame, &Flat);
                peak = peak.max(-p.omega.z * RAD);
                if p.d.bank > 80.0 { break; }
            }
            assert!((peak - want).abs() < want * 0.2 + 3.0, "{id}: roll {peak:.0} deg/s, web version {want}");
        }
    }

    #[test]
    fn full_back_stick_stays_near_the_g_limit() {
        for id in ["trainer", "bizjet", "liner"] {
            let kt = match id { "trainer" => 94.0, "bizjet" => 255.0, _ => 272.0 };
            let (mut p, frame) = flying(id, kt, 2500.0);
            let mut peak = 0.0f64;
            for _ in 0..60 * 5 { let s = p.stick(1.0, 0.0); p.simulate(1.0 / 60.0, s, &frame, &Flat); peak = peak.max(p.d.g); }
            assert!(peak < p.def.g_limit * 1.25, "{id}: {peak:.1} g");
            assert!(p.crashed.is_none(), "{id}: {:?}", p.crashed);
        }
    }

    // the approach set-up the game uses: gear down, landing flaps, three degrees down
    #[test]
    fn approach_trim_holds_a_three_degree_glide() {
        for id in ["trainer", "aero", "bizjet", "liner"] {
            let def = planes::all().into_iter().find(|p| p.id == id).unwrap();
            let mut p = Aircraft::new(def.clone());
            let frame = Frame::new(47.0, 8.0);
            let alt = 900.0;
            let v = def.vapp * 1.05 / KT;
            p.flap_idx = def.approach_flaps; p.flap = def.flaps[def.approach_flaps];
            let (alpha, thr, trim) = p.trim_for(v, -3.0, alt);
            p.pos = DVec3::new(0.0, alt, 0.0);
            p.set_heading(0.0, alpha * RAD - 3.0, 0.0);
            p.vel = DVec3::new(0.0, (-3.0f64 * DEG).sin(), -(3.0f64 * DEG).cos()) * v;
            p.thr = thr; p.trim = trim; p.settle_engine(); p.on_ground = false; p.air_time = 5.0;
            let mut worst: f64 = 0.0;
            for i in 0..60 * 30 {
                p.simulate(1.0 / 60.0, Controls::default(), &frame, &Flat);
                if i > 60 * 10 { worst = worst.max((p.d.vs * FPM + (p.d.gs * 0.0524 * FPM)).abs()); }
                if i == 60 * 29 { eprintln!("{id}: vs {:.0} fpm (3 deg is {:.0}), ias {:.0} kt (wanted {:.0}), pitch {:.1}, thr {:.2}", p.d.vs * FPM, p.d.gs * 0.0524 * FPM, p.d.ias * KT, v * KT, p.d.pitch, p.thr); }
            }
            assert!(p.crashed.is_none());
            let want_vs = -p.d.gs * (3.0f64 * DEG).tan() * FPM;
            assert!((p.d.vs * FPM - want_vs).abs() < 350.0, "{id}: vs {:.0} fpm, wanted {:.0}", p.d.vs * FPM, want_vs);
            assert!((p.d.ias * KT - v * KT).abs() < 12.0, "{id}: ias {:.0}", p.d.ias * KT);
            let _ = worst;
        }
    }

    // flying a long way: the frame moves along and nothing jumps
    #[test]
    fn long_flight_across_frame_moves() {
        let (mut p, mut frame) = flying("bizjet", 255.0, 3000.0);
        let (lat0, lon0, _) = frame.to_geo(p.pos);
        let mut moves = 0;
        let mut last_alt = p.d.alt;
        for i in 0..60 * 400 {
            p.simulate(1.0 / 60.0, Controls::default(), &frame, &Flat);
            if let Some(nf) = p.rebase(&frame, 6000.0) {
                let before = p.d.alt;
                frame = nf; moves += 1;
                p.simulate(1.0 / 60.0, Controls::default(), &frame, &Flat);
                assert!((p.d.alt - before).abs() < 8.0, "altitude jumped at the move: {before} to {}", p.d.alt);
            }
            if i % 600 == 0 { last_alt = p.d.alt; }
        }
        let _ = last_alt;
        let (lat1, lon1, _) = frame.to_geo(p.pos);
        let d = dist(lat0, lon0, lat1, lon1);
        assert!(moves >= 5, "{moves} moves");
        assert!(d > 40_000.0 && (p.d.hdg - 0.0).abs().min(360.0 - p.d.hdg) < 4.0, "flew {d:.0} m, heading {:.1}", p.d.hdg);
        assert!((p.d.alt - 3000.0).abs() < 200.0, "alt {:.0}", p.d.alt);
        // it flew north: the latitude grew by the distance
        assert!((lat1 - lat0) * M_PER_DEG > d * 0.97);
    }

    #[test]
    fn takes_off_from_the_ground() {
        let def = planes::all().into_iter().find(|p| p.id == "trainer").unwrap();
        let mut p = Aircraft::new(def);
        let frame = Frame::new(47.0, 8.0);
        p.pos = DVec3::new(0.0, 1.25, 0.0); p.set_heading(0.0, 0.0, 0.0);
        p.thr = 1.0; p.settle_engine(); p.flap_idx = 1;
        for i in 0..60 * 40 {
            let t = i as f64 / 60.0;
            let rot = p.d.ias * KT > 55.0;
            let e = if rot { 0.35 } else { 0.0 };
            let s = p.stick(e, 0.0);
            p.simulate(1.0 / 60.0, Controls { r: 0.0, ..s }, &frame, &Flat);
            if t > 39.0 { break; }
        }
        assert!(p.crashed.is_none(), "{:?}", p.crashed);
        assert!(p.d.agl > 30.0, "did not climb: {:.1} m", p.d.agl);
    }
}
