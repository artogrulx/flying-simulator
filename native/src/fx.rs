//! Smoke, contrails, tyre smoke, dust, spray, sparks, vapour, fireworks, and the lamps of every plane. All of it ends up as
//! soft sprites; the numbers are the web version's.
use crate::geo::*;
use crate::model::Points;
use crate::physics::Aircraft;
use crate::planes::Engine;
use crate::render::Sprite;
use crate::texgen::{GLOW, SMOKE};
use glam::{DQuat, DVec3, Vec3};

#[derive(Clone, Copy)]
pub struct Kind { pub life: f32, pub s0: f32, pub s1: f32, pub a: f32, pub drag: f32, pub fin: f32, pub carry: f64, pub jit: f64, pub sp: f64, pub rise: f64, pub tau: f32, pub col: [f32; 3], pub add: bool, pub grav: f64, pub streak: f32 }
const BASE: Kind = Kind { life: 5.0, s0: 1.0, s1: 5.0, a: 0.5, drag: 1.0, fin: 0.05, carry: 0.0, jit: 0.0, sp: 1.0, rise: 0.0, tau: 2.0, col: [1.0; 3], add: false, grav: 0.0, streak: 0.0 };
const CONTRAIL: Kind = Kind { life: 30.0, s0: 3.0, s1: 40.0, a: 0.34, drag: 2.0, fin: 0.3, jit: 0.25, sp: 9.0, tau: 14.0, ..BASE };
const SHOW: Kind = Kind { life: 26.0, s0: 1.4, s1: 11.0, a: 0.55, drag: 1.5, fin: 0.04, carry: 0.12, jit: 0.8, sp: 1.3, rise: 0.15, tau: 3.0, ..BASE };
const TYRE: Kind = Kind { life: 4.0, s0: 1.0, s1: 7.0, a: 0.5, drag: 1.6, fin: 0.03, carry: 0.25, jit: 1.1, sp: 0.5, rise: 1.1, tau: 0.8, col: [0.85; 3], ..BASE };
const VAPOUR: Kind = Kind { life: 4.0, s0: 0.5, s1: 3.2, a: 0.30, drag: 1.2, fin: 0.1, carry: 0.02, jit: 0.15, sp: 0.8, tau: 1.2, ..BASE };
const DUST: Kind = Kind { life: 3.2, s0: 0.9, s1: 6.0, a: 0.34, drag: 1.4, carry: 0.2, jit: 1.4, sp: 0.6, rise: 0.9, tau: 0.9, col: [0.62, 0.52, 0.4], ..BASE };
const SPRAY: Kind = Kind { life: 2.0, s0: 0.7, s1: 4.6, a: 0.42, drag: 1.3, fin: 0.03, carry: 0.15, jit: 1.8, sp: 0.5, rise: 2.4, tau: 0.6, col: [0.95, 0.98, 1.0], ..BASE };
const SPARK: Kind = Kind { life: 0.85, s0: 0.07, s1: 0.02, a: 3.0, drag: 0.6, fin: 0.0, tau: 0.3, col: [1.0, 0.55, 0.15], add: true, grav: 9.8, streak: 0.05, ..BASE };
const FIRE: Kind = Kind { life: 3.0, s0: 2.0, s1: 26.0, a: 1.6, drag: 1.0, fin: 0.0, tau: 0.8, rise: 5.0, col: [1.0, 0.45, 0.1], add: true, ..BASE };
const SOOT: Kind = Kind { life: 16.0, s0: 5.0, s1: 60.0, a: 0.75, drag: 0.8, fin: 0.1, tau: 6.0, rise: 7.0, jit: 4.0, col: [0.07; 3], ..BASE };
const STAR: Kind = Kind { life: 2.7, s0: 1.5, s1: 0.5, a: 3.0, drag: 0.5, fin: 0.0, tau: 1.0, add: true, grav: 7.0, streak: 0.10, ..BASE };

struct Puff { p: DVec3, v: DVec3, age: f32, spin: f32, k: Kind }
#[derive(Default)]
struct Trail { at: Option<DVec3>, carry: f64 }

#[derive(Default)]
pub struct Fx { puffs: Vec<Puff>, trails: [Trail; 10], seed: i32, touch: f64, touch_k: f64, rockets: Vec<(f64, DVec3, [f32; 3])>, pub most: usize, burning: Option<(DVec3, f64, f64)> }

/// both colours a puff can have: lit by the sun, or its own
impl Fx {
    fn r(&mut self, s: f64) -> f64 { self.seed = self.seed.wrapping_add(1); (hash2(self.seed, 77) * 2.0 - 1.0) * s }
    fn emit(&mut self, p: DVec3, v: DVec3, k: Kind, age: f32) { if self.puffs.len() >= self.most.max(500) { self.puffs.swap_remove(0); } let spin = self.r(3.14) as f32; self.puffs.push(Puff { p, v, age, spin, k }); }
    pub fn clear(&mut self) { self.puffs.clear(); self.trails = Default::default(); self.rockets.clear(); self.touch = 0.0; self.burning = None; }
    pub fn rebase(&mut self, old: &Frame, new: &Frame) { let m = |p: DVec3| new.to_local(old.to_ecef(p)); for p in &mut self.puffs { p.p = m(p.p); } for t in &mut self.trails { if let Some(a) = t.at { t.at = Some(m(a)); } } for r in &mut self.rockets { r.1 = m(r.1); } if let Some(b) = &mut self.burning { b.0 = m(b.0); } }
    /// puffs every `sp` metres along the way one point of the plane has flown
    fn trail(&mut self, n: usize, at: DVec3, vel: DVec3, k: f64, kind: Kind, dt: f64) {
        if k <= 0.01 || dt <= 0.0 { self.trails[n].at = None; self.trails[n].carry = 0.0; return; }
        let Some(from) = self.trails[n].at else { self.trails[n] = Trail { at: Some(at), carry: 0.0 }; return };
        let d = at - from; let len = d.length(); if len > 2000.0 { self.trails[n] = Trail { at: Some(at), carry: 0.0 }; return; }
        let mut s = kind.sp - self.trails[n].carry; let mut c = 0;
        while s <= len && c < 400 { let f = s / len; let j = DVec3::new(self.r(kind.jit), self.r(kind.jit) + kind.rise, self.r(kind.jit)); self.emit(from + d * f, vel * kind.carry + j, Kind { a: kind.a * k as f32, ..kind }, (dt * (1.0 - f)) as f32); s += kind.sp; c += 1; }
        self.trails[n].carry = (self.trails[n].carry + len) % kind.sp; self.trails[n].at = Some(at);
    }
    pub fn sparks(&mut self, p: &Aircraft, r: DVec3) { let at = p.quat * r + p.pos; let n = ((p.vel.length() * 0.12).ceil() as i32).min(14); for _ in 0..n { let (v, o) = (DVec3::new(self.r(4.0), 2.5 + self.r(1.8), self.r(4.0)), DVec3::new(self.r(0.3), self.r(0.05), self.r(0.3))); self.emit(at + o, DVec3::new(p.vel.x * 0.5, 0.0, p.vel.z * 0.5) + v, SPARK, 0.0); } }
    pub fn touchdown(&mut self, gs: f64, fpm: f64, water: bool) { let k = smooth(14.0, 45.0, gs) * (0.55 + 0.45 * smooth(80.0, 490.0, fpm)); if !water && k > 0.02 { self.touch = 0.6; self.touch_k = k; } }
    /// a fire and a column of smoke where the plane came down
    pub fn crash(&mut self, at: DVec3, water: bool) {
        if water { for _ in 0..70 { let v = DVec3::new(self.r(9.0), 9.0 + self.r(8.0), self.r(9.0)); self.emit(at, v, Kind { life: 3.0, s1: 11.0, grav: 7.0, ..SPRAY }, 0.0); } return; }
        for i in 0..44 { let v = DVec3::new(self.r(13.0), 9.0 + self.r(9.0), self.r(13.0)); self.emit(at, v, if i % 3 == 0 { SOOT } else { Kind { a: 0.62, ..FIRE } }, 0.0); } for _ in 0..60 { let v = DVec3::new(self.r(26.0), 18.0 + self.r(14.0), self.r(26.0)); self.emit(at, v, Kind { life: 2.2, s0: 0.14, ..SPARK }, 0.0); }
        self.burning = Some((at, 0.0, 0.0));
    }
    /// six bursts above a place, for a won mission
    pub fn fireworks(&mut self, at: DVec3) { const C: [[f32; 3]; 6] = [[1.0, 0.25, 0.2], [0.3, 0.8, 1.0], [1.0, 0.8, 0.25], [0.5, 1.0, 0.4], [0.9, 0.4, 1.0], [1.0, 1.0, 0.95]]; for i in 0..6 { let p = at + DVec3::new(self.r(90.0), 75.0 + self.r(25.0), self.r(90.0)); self.rockets.push((0.3 + i as f64 * 0.55, p, C[i])); } }

    /// everything one plane leaves behind it
    pub fn plane(&mut self, p: &Aircraft, at: &Points, dt: f64, wet: f64, snow: f64) {
        let w = |v: Vec3| p.quat * v.as_dvec3() + p.pos; let d = &p.d;
        for (i, e) in at.exhausts.iter().enumerate().take(3) { let k = if p.engine_on { smooth(7600.0, 8800.0, d.alt) * smooth(35.0, 70.0, p.n1) } else { 0.0 }; self.trail(i, w(*e), p.vel, if p.def.engine == Engine::Jet { k } else { 0.0 }, Kind { s0: 2.0 + p.def.model.rad as f32, ..CONTRAIL }, dt); }
        self.trail(3, w(at.smoke), p.vel, if p.smoke && p.crashed.is_none() { 1.0 } else { 0.0 }, SHOW, dt);
        let v = smooth(2.6, 4.5, d.g) * smooth(40.0, 70.0, d.ias) * if p.on_ground { 0.0 } else { 1.0 }; self.trail(4, w(at.left), p.vel, v, VAPOUR, dt); self.trail(5, w(at.right), p.vel, v, VAPOUR, dt);
        // tyres: smoke at touchdown, dust on grass, spray on a wet or snowy runway
        self.touch -= dt; let roll = p.on_ground && p.crashed.is_none(); let gs = d.gs;
        for (i, wh) in p.wheels.iter().filter(|w| w.main).enumerate().take(2) {
            let at = p.quat * (wh.c.r + DVec3::new(0.0, 0.1, 0.0)) + p.pos;
            let (k, kind) = if !roll { (0.0, DUST) } else if self.touch > 0.0 { (self.touch_k * (self.touch / 0.6), TYRE) } else if snow > 0.3 { (smooth(8.0, 30.0, gs) * 0.9, Kind { col: [0.97, 0.98, 1.0], ..DUST }) } else if !wh.c.on_runway { (smooth(6.0, 25.0, gs), if wet > 0.3 { SPRAY } else { DUST }) } else if wet > 0.2 { (smooth(15.0, 40.0, gs) * wet.min(1.0), SPRAY) } else { (0.0, DUST) };
            self.trail(6 + i, at, p.vel, k, kind, dt);
        }
    }
    pub fn update(&mut self, dt: f64, wind: DVec3) {
        if let Some((at, t, last)) = self.burning { let t = t + dt; let mut l = last; while t - l > 0.07 && t < 60.0 { l += 0.07; let v = DVec3::new(self.r(3.0) + wind.x * 0.3, 7.0 + self.r(2.0), self.r(3.0) + wind.z * 0.3); let o = DVec3::new(self.r(2.0), 1.0, self.r(2.0)); self.emit(at + o, v, SOOT, 0.0); if t < 30.0 { self.emit(at + o * 0.6, v * 0.7, Kind { life: 1.1, s0: 4.0, s1: 7.0, a: 1.0, ..FIRE }, 0.0); } } self.burning = Some((at, t, l)); }
        let mut i = 0; while i < self.rockets.len() { self.rockets[i].0 -= dt; if self.rockets[i].0 <= 0.0 { let (_, p, c) = self.rockets.swap_remove(i); for _ in 0..110 { let d = DVec3::new(self.r(1.0), self.r(1.0), self.r(1.0)).normalize_or(DVec3::Y); let s = 26.0 + self.r(4.0); self.emit(p, d * s, Kind { col: c, ..STAR }, 0.0); } self.emit(p, DVec3::ZERO, Kind { life: 0.5, s0: 30.0, s1: 70.0, a: 0.8, col: c, add: true, ..BASE }, 0.0); } else { i += 1; } }
        for p in &mut self.puffs { p.age += dt as f32; let k = (-(p.k.drag as f64) * dt).exp(); let air = if p.k.grav > 0.0 { DVec3::ZERO } else { wind * 0.6 }; p.v = air + (p.v - air) * k; p.v.y -= p.k.grav * dt; p.p += p.v * dt; }
        self.puffs.retain(|p| p.age < p.k.life);
    }
    pub fn sprites(&self, cam: DVec3, light: [f32; 3], out: &mut Vec<Sprite>) {
        let at = out.len();
        for p in &self.puffs {
            let t = p.age / p.k.life; let size = p.k.s0 + (p.k.s1 - p.k.s0) * if p.k.streak > 0.0 { t } else { 1.0 - (-p.age / p.k.tau).exp() };
            let fade = (p.age / p.k.fin.max(1e-3)).min(1.0) * (1.0 - t).powf(1.2) * if p.k.streak > 0.0 { 1.0 } else { (p.k.s0 / size).sqrt().max(0.35) }; let v = p.p - cam; let d = v.length();
            let a = p.k.a * fade * smooth(size as f64 * 0.15, size as f64 * 0.7, d) as f32; if a < 0.004 { continue; }
            let c = if p.k.add { p.k.col } else { [p.k.col[0] * light[0], p.k.col[1] * light[1], p.k.col[2] * light[2]] };
            let (ax, len) = if p.k.streak > 0.0 { (p.v.normalize_or(DVec3::Y).as_vec3().to_array(), (p.v.length() as f32 * p.k.streak).max(size)) } else { ([0.0; 3], 0.0) };
            let sz = if p.k.streak > 0.0 { size.max(d as f32 * 0.0016) } else { size };
            out.push(Sprite { pos: v.as_vec3().to_array(), size: sz, axis: ax, len, col: [c[0], c[1], c[2], a], misc: [if p.k.add { GLOW } else { SMOKE } as f32, if p.k.add { 1.0 } else { 0.0 }, p.spin + p.age * 0.1, 0.0] });
        }
        // the far ones first
        out[at..].sort_by(|a, b| Vec3::from(b.pos).length_squared().total_cmp(&Vec3::from(a.pos).length_squared()));
    }
    pub fn len(&self) -> usize { self.puffs.len() }
}

/// a lamp: at least `px` pixels wide on the screen however far away it is
pub fn lamp(out: &mut Vec<Sprite>, v: DVec3, c: [f32; 3], a: f32, size: f64, px: f64) { if a < 0.01 { return; } let d = v.length(); out.push(Sprite { pos: (v * (1.0 - 0.3 / d.max(1.0))).as_vec3().to_array(), size: size.max(d * px * 6.0) as f32, axis: [0.0; 3], len: 0.0, col: [c[0], c[1], c[2], a], misc: [GLOW as f32, 1.0, 0.0, 0.0] }); }
/// red, green and white position lamps, the flashing strobes and beacon, and the landing lamp
#[allow(clippy::too_many_arguments)]
pub fn plane_lights(at: &Points, pos: DVec3, quat: DQuat, cam: DVec3, t: f64, dark: f32, px: f64, landing: bool, out: &mut Vec<Sprite>) {
    let w = |v: Vec3| quat * v.as_dvec3() + pos - cam; let d = (pos - cam).length(); if d > 30_000.0 { return; }
    let k = 0.35 + 0.65 * dark; let s = 0.35 + 0.5 * dark as f64;
    lamp(out, w(at.left), [1.0, 0.08, 0.05], k, s, px * 0.7); lamp(out, w(at.right), [0.1, 1.0, 0.25], k, s, px * 0.7); lamp(out, w(at.tail), [1.0, 1.0, 1.0], k * 0.7, s, px * 0.6);
    let f = t % 1.2; if f < 0.05 || (0.12..0.17).contains(&f) { for p in [at.left, at.right, at.tail] { lamp(out, w(p), [1.0, 1.0, 1.0], 1.4, 1.2 + 2.5 * dark as f64, px * 1.3); } }
    if t % 1.0 < 0.12 { lamp(out, w(at.beacon), [1.0, 0.1, 0.06], 1.2, 0.9 + 1.6 * dark as f64, px); }
    if landing { let fwd = quat * DVec3::new(0.0, 0.0, -1.0); let facing = (-(pos - cam).normalize_or(DVec3::Z)).dot(fwd); let g = smooth(0.0, 1.0, facing) as f32; lamp(out, w(at.nose), [1.0, 0.97, 0.88], (0.25 + 2.0 * g) * (0.35 + 0.65 * dark), 0.7 + 3.0 * g as f64 * (0.4 + 0.6 * dark as f64), px * (1.0 + 1.5 * g as f64)); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn smoke_follows_the_plane_and_fades() {
        let mut fx = Fx { most: 5000, ..Default::default() }; let d = crate::planes::all().remove(1); let at = crate::model::build(&d, crate::skins::livery(1, 0)).at; let mut p = Aircraft::new(d); p.smoke = true; p.on_ground = false; p.vel = DVec3::new(0.0, 0.0, -80.0); p.d.g = 1.0;
        for _ in 0..120 { p.pos += p.vel / 60.0; fx.plane(&p, &at, 1.0 / 60.0, 0.0, 0.0); fx.update(1.0 / 60.0, DVec3::ZERO); }
        assert!((100..140).contains(&fx.len()), "{}", fx.len()); // 158 m, a puff every 1.3 m
        let mut out = vec![]; fx.sprites(p.pos + DVec3::new(0.0, 10.0, 60.0), [1.0; 3], &mut out); assert!(out.len() > 80);
        p.smoke = false; for _ in 0..1700 { fx.plane(&p, &at, 1.0 / 60.0, 0.0, 0.0); fx.update(1.0 / 60.0, DVec3::ZERO); } assert_eq!(fx.len(), 0);
    }
    #[test]
    fn fireworks_burst_and_end() { let mut fx = Fx { most: 5000, ..Default::default() }; fx.fireworks(DVec3::ZERO); let mut top = 0; for _ in 0..600 { fx.update(1.0 / 60.0, DVec3::ZERO); top = top.max(fx.len()); } assert!(top > 300 && fx.len() == 0, "{top} {}", fx.len()); }
}
