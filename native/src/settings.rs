//! What the player chose, kept in a small file next to the tile cache.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings {
    pub quality: u8, // 0 low, 1 medium, 2 high, 3 ultra
    pub fov: f64,
    pub invert_pitch: bool,
    pub trigger_layout: bool,
    pub mouse: bool, // fly with the mouse
    pub auto_update: bool,
    pub fullscreen: bool,
    pub volume: f32,
    pub ui_scale: f32,
    // the next flight
    pub mode: String, pub airport: String, pub runway: String, pub dest: String, pub start: String, // an empty runway: the best one for the wind
    pub plane: usize, pub livery: Vec<usize>,
    pub hour: f64, pub weather: String, pub wind: String, pub wind_dir: f64, // weather "live": what it is there now
    pub failures: u8, pub fuel: bool,
    // the flight display
    pub hud: u8, // 0 everything, 1 a little, 2 nothing
    pub minimap: bool, pub checklist: bool, pub radio: bool, pub traffic: bool,
    /// earlier versions kept the achievements here; the career takes them over
    pub unlocked: Vec<String>,
}
impl Default for Settings {
    fn default() -> Self {
        Settings { quality: 2, fov: 68.0, invert_pitch: false, trigger_layout: true, mouse: false, auto_update: true, fullscreen: false, volume: 0.7, ui_scale: 1.0,
            mode: "free".into(), airport: "LSZH".into(), runway: String::new(), dest: String::new(), start: "runway".into(), plane: 0, livery: vec![0; 4], hour: 10.5, weather: "few".into(), wind: "light".into(), wind_dir: 270.0,
            failures: 0, fuel: true, hud: 0, minimap: true, checklist: false, radio: true, traffic: true, unlocked: vec![] }
    }
}
/// the folder of the settings and the pilot's career
pub fn dir() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
            .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(std::env::temp_dir);
        base.join("FlyingSimulator")
}
impl Settings {
    fn path() -> PathBuf { dir().join("settings.json") }
    pub fn load() -> Settings { let mut s: Settings = std::fs::read(Self::path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default(); s.livery.resize(4, 0); s }
    pub fn save(&self) {
        let p = Self::path();
        if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
        if let Ok(b) = serde_json::to_vec_pretty(self) { let _ = std::fs::write(p, b); }
    }
    /// (resolution scale, MSAA samples, finest tile zoom)
    pub fn gfx(&self) -> (f32, u32, u8) {
        match self.quality { 0 => (0.67, 1, 13), 1 => (0.85, 4, 14), 2 => (1.0, 4, 15), _ => (1.35, 4, 15) }
    }
}
