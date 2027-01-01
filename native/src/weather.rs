//! The weather: nine kinds (the same as the web version), five winds, clouds that drift with the wind, lightning, and today's
//! real weather from MET Norway if the player asks for it.
use crate::geo::*;
use crate::render::Sprite;
use glam::{DVec3, Vec3};
use std::sync::{Arc, Mutex};

pub struct Kind {
    pub id: &'static str, pub name: &'static str, pub cover: f64, pub vis: f64, pub layer: bool, pub base: f64, pub thick: f64,
    pub rain: f64, pub snow: f64, pub turb: f64, pub gray: f64, pub tint: Option<[f32; 3]>, pub fog_top: f64,
}
const NONE: Kind = Kind { id: "", name: "", cover: 0.0, vis: 90e3, layer: false, base: 1800.0, thick: 400.0, rain: 0.0, snow: 0.0, turb: 0.05, gray: 0.0, tint: None, fog_top: 0.0 };
pub const KINDS: [Kind; 9] = [
    Kind { id: "clear", name: "Clear", ..NONE },
    Kind { id: "few", name: "A few clouds", cover: 0.22, vis: 75e3, base: 1500.0, thick: 500.0, turb: 0.15, ..NONE },
    Kind { id: "scattered", name: "Scattered clouds", cover: 0.55, vis: 55e3, base: 1200.0, thick: 900.0, turb: 0.3, gray: 0.1, ..NONE },
    Kind { id: "overcast", name: "Overcast", cover: 0.35, vis: 30e3, layer: true, base: 900.0, thick: 600.0, turb: 0.25, gray: 0.55, ..NONE },
    Kind { id: "rain", name: "Rain", cover: 0.4, vis: 9e3, layer: true, base: 700.0, thick: 900.0, rain: 1.0, turb: 0.45, gray: 0.7, ..NONE },
    Kind { id: "storm", name: "Thunderstorm", cover: 0.7, vis: 5e3, layer: true, base: 600.0, thick: 2500.0, rain: 2.0, turb: 1.1, gray: 0.85, ..NONE },
    Kind { id: "snow", name: "Snow", cover: 0.4, vis: 4.5e3, layer: true, base: 750.0, thick: 900.0, snow: 1.0, turb: 0.25, gray: 0.72, ..NONE },
    Kind { id: "dust", name: "Dust", vis: 2.3e3, turb: 0.6, gray: 0.35, tint: Some([1.30, 0.93, 0.55]), ..NONE },
    Kind { id: "fog", name: "Fog", vis: 1.4e3, base: 1500.0, thick: 300.0, turb: 0.02, gray: 0.45, fog_top: 350.0, ..NONE },
];
pub fn index(id: &str) -> usize { KINDS.iter().position(|k| k.id == id).unwrap_or(1) }

/// id, name, speed (m/s), gustiness
pub const WINDS: [(&str, &str, f64, f64); 5] = [("calm", "Calm", 0.0, 0.0), ("light", "Light", 4.0, 0.1), ("moderate", "Moderate", 9.0, 0.25), ("strong", "Strong", 15.0, 0.45), ("gusty", "Gusty", 14.0, 1.0)];
pub fn wind_index(id: &str) -> usize { WINDS.iter().position(|k| k.0 == id).unwrap_or(1) }

#[derive(Clone, Debug, PartialEq)]
pub struct Now { pub kind: usize, pub wind_ms: f64, pub wind_dir: f64, pub gust: f64, pub temp: f64 }

pub struct Weather {
    pub kind: usize, pub ground: f64, // height of the ground the clouds are measured from
    drift: (f64, f64), origin: (f64, f64), next_flash: f64, pub flash: f64, pub thunder: bool, seed: i32,
}

impl Weather {
    pub fn new(kind: usize) -> Weather { Weather { kind, ground: 0.0, drift: (0.0, 0.0), origin: (0.0, 0.0), next_flash: 4.0, flash: 0.0, thunder: false, seed: 7 } }
    pub fn k(&self) -> &'static Kind { &KINDS[self.kind.min(KINDS.len() - 1)] }
    /// the local frame was moved: what was at `old` is now at `new`
    pub fn rebased(&mut self, old: DVec3, new: DVec3) { self.origin.0 += old.x - new.x; self.origin.1 += old.z - new.z; }

    pub fn update(&mut self, dt: f64, wind: DVec3) {
        self.drift.0 += wind.x * dt; self.drift.1 += wind.z * dt;
        self.thunder = false;
        self.flash = (self.flash - dt * 4.0).max(0.0);
        if self.k().rain > 1.5 {
            self.next_flash -= dt;
            if self.next_flash < 0.0 {
                self.seed = self.seed.wrapping_add(1);
                self.next_flash = 3.0 + hash2(self.seed, 5) * 11.0; self.flash = 1.0; self.thunder = true;
            }
        }
    }
    /// how deep a height is inside the cloud layer or the fog, 0..1
    pub fn inside_layer(&self, alt: f64) -> f64 {
        let k = self.k();
        if !k.layer { return 0.0; }
        let (b, t) = (self.ground + k.base, self.ground + k.base + k.thick);
        smooth(b - 20.0, b + 60.0, alt) * (1.0 - smooth(t - 60.0, t + 20.0, alt))
    }
    /// is the sun hidden by the layer above
    pub fn shade(&self, alt: f64) -> f64 { let k = self.k(); if k.layer { 1.0 - smooth(k.base + k.thick * 0.5, k.base + k.thick, alt - self.ground) } else if k.fog_top > 0.0 { 1.0 - smooth(k.fog_top * 0.5, k.fog_top * 1.2, alt - self.ground) } else if k.tint.is_some() { 1.0 - smooth(1200.0, 2600.0, alt - self.ground) } else { 0.0 } }
    /// how far you can see from this height (metres)
    pub fn visibility(&self, alt: f64) -> f64 {
        let k = self.k();
        let mut v = k.vis;
        if k.tint.is_some() { v = lerp(v, 40e3, smooth(1200.0, 2600.0, alt - self.ground)); }
        if k.fog_top > 0.0 { v = 45e3; } // the fog itself is a layer on the ground, see ground_fog
        if k.layer { v = lerp(v, 60e3, smooth(k.base + k.thick * 0.7, k.base + k.thick * 1.1, alt - self.ground)); }
        lerp(v, 130.0, self.inside_layer(alt))
    }
    /// fog lies on the ground with a top: how deep this height is under it (metres), and how thick it is
    pub fn ground_fog(&self, alt: f64) -> (f32, f32) { let k = self.k(); if k.fog_top > 0.0 { ((self.ground + k.fog_top - alt) as f32, (1.6 / k.vis) as f32) } else { (0.0, 0.0) } }
    /// rain and snow fall below the layer only
    pub fn falling(&self, alt: f64) -> (f64, f64) { let k = self.k(); let f = if k.layer { 1.0 - smooth(k.base + k.thick * 0.3, k.base + k.thick * 0.8, alt - self.ground) } else { 1.0 }; (k.rain * f, k.snow * f) }

    /// the cumulus clouds around the camera as soft sprites (positions relative to the camera), plus how white it is right here
    pub fn clouds(&self, cam: DVec3, cam_alt: f64, sun: DVec3, light: [f32; 3], shade: [f32; 3], detail: f64, out: &mut Vec<Sprite>) -> f64 {
        let k = self.k();
        if k.cover <= 0.0 { return 0.0; }
        const CELL: f64 = 2300.0;
        let reach = 24_000.0 * detail.clamp(0.5, 1.0);
        // where the camera is in the clouds' own drifting grid
        let (gx, gz) = (cam.x + self.origin.0 - self.drift.0, cam.z + self.origin.1 - self.drift.1);
        let n = (reach / CELL).ceil() as i32;
        let (cx, cz) = ((gx / CELL).floor() as i32, (gz / CELL).floor() as i32);
        let mut white: f64 = 0.0;
        let s3 = sun.as_vec3();
        for j in -n..=n { for i in -n..=n {
            let (x, z) = (cx + i, cz + j);
            let h = |s: i32| hash2(x.wrapping_mul(31).wrapping_add(s * 101), z.wrapping_mul(17).wrapping_sub(s * 57));
            if h(1) > k.cover { continue; }
            let (px, pz) = ((x as f64 + 0.15 + 0.7 * h(2)) * CELL - gx, (z as f64 + 0.15 + 0.7 * h(3)) * CELL - gz);
            let dist = px.hypot(pz);
            if dist > reach { continue; }
            let size = 0.6 + 0.9 * h(4);
            let base = self.ground + k.base * (0.9 + 0.25 * h(5)) - if k.layer { 60.0 } else { 0.0 };
            let y0 = base - cam_alt - dist * dist / (2.0 * R_EARTH);
            let far = 1.0 - smooth(reach * 0.72, reach, dist);
            let tower = k.thick * (0.55 + 0.8 * h(6)) * size.min(1.2);
            let puffs = ((9.0 + 12.0 * h(7)) * if dist > 12_000.0 { 0.55 } else { 1.0 } * detail) as i32 + 4;
            let spread = 520.0 * size;
            for q in 0..puffs {
                let g = |s: i32| hash2(x.wrapping_mul(97).wrapping_add(q * 13 + s), z.wrapping_mul(61).wrapping_add(q * 7 - s * 3));
                let a = g(1) * std::f64::consts::TAU;
                let r = g(2).sqrt() * spread;
                let up = (1.0 - r / spread).max(0.0).powf(0.6) * g(3); // taller in the middle, flat underneath
                let sz = (230.0 + 260.0 * g(4)) * size.sqrt() * (1.0 - 0.35 * up);
                let p = DVec3::new(px + a.cos() * r, y0 + up * tower + sz * 0.22, pz + a.sin() * r * 0.8);
                let d = p.length();
                let near = smooth(sz * 0.12, sz * 0.75, d);
                white = white.max(1.0 - smooth(sz * 0.15, sz * 0.5, d));
                // lit from the sun's side and from above, darker underneath
                let side = (Vec3::new((a.cos() * r / spread) as f32, up as f32 * 0.8 - 0.1, (a.sin() * r / spread) as f32).dot(s3) as f64 * 0.5 + 0.5).clamp(0.0, 1.0);
                let l = (0.30 + 0.45 * up + 0.35 * side - 0.55 * k.gray * (1.0 - up)).clamp(0.12, 1.0) as f32;
                let c = [lerpf(shade[0], light[0], l), lerpf(shade[1], light[1], l), lerpf(shade[2], light[2], l)];
                let alpha = (0.86 * far * near) as f32;
                if alpha < 0.01 { continue; }
                out.push(Sprite { pos: p.as_vec3().to_array(), size: sz as f32 * 1.15, axis: [0.0; 3], len: 0.0, col: [c[0], c[1], c[2], alpha], misc: [crate::texgen::CLOUD as f32, 0.0, (g(5) * std::f64::consts::TAU) as f32, 1.0] });
            }
        } }
        white * 0.9
    }
}
fn lerpf(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }

// ---- today's weather ----
#[derive(Clone, Debug, PartialEq)]
pub enum LiveState { Off, Loading, Ok(Now), Failed }
pub struct Live { state: Arc<Mutex<LiveState>>, key: String, asked: f64 }
impl Default for Live { fn default() -> Self { Live { state: Arc::new(Mutex::new(LiveState::Off)), key: String::new(), asked: -1e9 } } }

impl Live {
    pub fn get(&self) -> LiveState { self.state.lock().unwrap().clone() }
    /// ask for the weather at a place (rounded to about a kilometre, as the service wants), at most every half hour
    pub fn ask(&mut self, lat: f64, lon: f64, now: f64) {
        let key = format!("{lat:.2},{lon:.2}");
        if key == self.key && now - self.asked < 1800.0 && self.get() != LiveState::Failed { return; }
        if key == self.key && now - self.asked < 20.0 { return; }
        self.key = key; self.asked = now;
        let st = Arc::new(Mutex::new(LiveState::Loading));
        self.state = st.clone();
        let base = std::env::var("FLYSIM_WEATHER").unwrap_or_else(|_| "https://api.met.no".into());
        let url = format!("{base}/weatherapi/locationforecast/2.0/compact?lat={lat:.2}&lon={lon:.2}");
        let _ = std::thread::Builder::new().name("weather".into()).spawn(move || {
            let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(12)).user_agent("FlyingSimulator/1.0 (+https://flying-simulator.onrender.com)").build();
            let r = agent.get(&url).call().ok().and_then(|r| r.into_json::<serde_json::Value>().ok()).and_then(|j| parse(&j));
            *st.lock().unwrap() = r.map(LiveState::Ok).unwrap_or(LiveState::Failed);
        });
    }
}
/// MET Norway's answer to the game's kinds of weather
pub fn parse(j: &serde_json::Value) -> Option<Now> {
    let t = j.get("properties")?.get("timeseries")?.get(0)?.get("data")?;
    let d = t.get("instant")?.get("details")?;
    let n = |k: &str| d.get(k).and_then(|v| v.as_f64());
    let sym = ["next_1_hours", "next_6_hours"].iter().find_map(|k| t.get(*k)?.get("summary")?.get("symbol_code")?.as_str()).unwrap_or("");
    let cover = n("cloud_area_fraction").unwrap_or(20.0);
    let id = if sym.contains("thunder") { "storm" } else if sym.contains("snow") || sym.contains("sleet") { "snow" } else if sym.contains("rain") { "rain" } else if sym.starts_with("fog") { "fog" }
        else if cover > 80.0 { "overcast" } else if cover > 40.0 { "scattered" } else if cover > 10.0 { "few" } else { "clear" };
    let wind = n("wind_speed").unwrap_or(2.0).clamp(0.0, 30.0);
    Some(Now { kind: index(id), wind_ms: wind, wind_dir: n("wind_from_direction").unwrap_or(270.0), gust: if id == "storm" { 0.9 } else { (wind / 40.0).min(0.45) }, temp: n("air_temperature").unwrap_or(15.0) })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kinds_match_the_missions() {
        for m in &crate::career::book().missions { assert!(KINDS.iter().any(|k| k.id == m.weather), "{}", m.weather); assert!(WINDS.iter().any(|w| w.0 == m.wind), "{}", m.wind); }
    }
    #[test]
    fn you_see_less_in_cloud_and_more_above_it() {
        let mut w = Weather::new(index("overcast")); w.ground = 400.0;
        assert!(w.visibility(500.0) > 20e3); assert!(w.visibility(1600.0) < 200.0); assert!(w.visibility(2600.0) > 50e3);
        let f = Weather::new(index("fog")); assert!(f.ground_fog(50.0).0 > 200.0 && f.ground_fog(900.0).0 < 0.0 && f.visibility(900.0) > 30e3);
    }
    #[test]
    fn clouds_stay_put_when_the_frame_moves() {
        let mut w = Weather::new(index("scattered"));
        let mut a = vec![]; w.clouds(DVec3::new(9000.0, 500.0, 100.0), 500.0, DVec3::Y, [1.0; 3], [0.5; 3], 1.0, &mut a);
        w.rebased(DVec3::new(9000.0, 500.0, 100.0), DVec3::new(0.0, 500.0, 0.0));
        let mut b = vec![]; w.clouds(DVec3::new(0.0, 500.0, 0.0), 500.0, DVec3::Y, [1.0; 3], [0.5; 3], 1.0, &mut b);
        assert!(a.len() > 200 && a.len() < 6000 && a.len() == b.len(), "{} {}", a.len(), b.len());
        for (p, q) in a.iter().zip(&b) { for k in 0..3 { assert!((p.pos[k] - q.pos[k]).abs() < 0.1); } }
    }
    #[test]
    fn storms_have_lightning() { let mut w = Weather::new(index("storm")); let mut n = 0; for _ in 0..6000 { w.update(0.01, DVec3::ZERO); n += w.thunder as u32; } assert!((3..25).contains(&n), "{n}"); }
    #[test]
    fn reads_the_forecast() {
        let j = |sym: &str, cover: f64| serde_json::json!({"properties": {"timeseries": [{"data": {"instant": {"details": {"air_temperature": 3.5, "cloud_area_fraction": cover, "wind_from_direction": 210.0, "wind_speed": 7.0}}, "next_1_hours": {"summary": {"symbol_code": sym}}}}]}});
        let id = |v: &serde_json::Value| KINDS[parse(v).unwrap().kind].id;
        assert_eq!([id(&j("lightrainshowers_day", 60.0)), id(&j("heavysnow", 100.0)), id(&j("rainandthunder", 100.0)), id(&j("fog", 90.0)), id(&j("cloudy", 95.0)), id(&j("clearsky_day", 2.0))], ["rain", "snow", "storm", "fog", "overcast", "clear"]);
        assert_eq!(parse(&j("cloudy", 95.0)).unwrap().wind_dir, 210.0);
        assert!(parse(&serde_json::json!({})).is_none());
    }
}
