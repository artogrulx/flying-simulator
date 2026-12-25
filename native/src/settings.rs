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
    pub airport: String,
    pub plane: usize,
    pub hour: f64,
    pub wind_kt: f64,
    pub wind_dir: f64,
    pub turbulence: f64,
    pub visibility_km: f64,
    pub auto_update: bool,
    pub fullscreen: bool,
    pub volume: f32,
    pub ui_scale: f32,
    /// achievements the player has earned, the planes flown and the airports landed at (also sent to Steam)
    pub unlocked: Vec<String>,
    pub flown: Vec<usize>,
    pub landed_at: Vec<String>,
}
impl Default for Settings {
    fn default() -> Self {
        Settings { quality: 2, fov: 68.0, invert_pitch: false, trigger_layout: true, airport: "LSZH".into(), plane: 0, hour: 10.5, wind_kt: 6.0, wind_dir: 270.0, turbulence: 0.15, visibility_km: 45.0, auto_update: true, fullscreen: false, volume: 0.7, ui_scale: 1.0, unlocked: vec![], flown: vec![], landed_at: vec![] }
    }
}
impl Settings {
    fn path() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
            .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(std::env::temp_dir);
        base.join("FlyingSimulator").join("settings.json")
    }
    pub fn load() -> Settings { std::fs::read(Self::path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    pub fn save(&self) {
        let p = Self::path();
        if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
        if let Ok(b) = serde_json::to_vec_pretty(self) { let _ = std::fs::write(p, b); }
    }
    /// (resolution scale, MSAA samples, finest tile zoom)
    pub fn gfx(&self) -> (f32, u32, u8) {
        match self.quality { 0 => (0.67, 1, 13), 1 => (0.85, 2, 14), 2 => (1.0, 4, 15), _ => (1.35, 4, 15) }
    }
}
