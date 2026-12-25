//! Steam. With the `steam` feature this talks to the Steam client (achievements, overlay, Steam Deck detection); without it
//! everything here does nothing, so the same game code runs in both builds.
//!
//! The Steam version never updates itself: Steam delivers updates, so the updater is switched off (see `update.rs`).
//! If Steam is not running the game still starts, it just has no achievements on Steam (they are also kept in the settings file).

/// The App ID is in a small file next to the program, `app_id.txt`, that tools/package_steam.py writes. So the same program
/// files work for any App ID. Without the file the game uses 480, Valve's "Spacewar" test app, which any Steam account can run
/// for trying things out.
pub const TEST_APP_ID: u32 = 480;
pub const ENABLED: bool = cfg!(feature = "steam");

/// the number in app_id.txt (spaces and a trailing newline are fine); anything else is not an App ID
pub fn parse_app_id(text: &str) -> Option<u32> {
    let t = text.trim();
    if t.is_empty() || t.len() > 10 || !t.chars().all(|c| c.is_ascii_digit()) { return None; }
    t.parse().ok().filter(|n| *n > 0)
}

/// (App ID, is it the real one from app_id.txt)
pub fn app_id() -> (u32, bool) {
    let from_file = std::env::current_exe().ok()
        .and_then(|p| p.parent().map(|d| d.join("app_id.txt")))
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| parse_app_id(&t));
    match from_file { Some(id) => (id, true), None => (TEST_APP_ID, false) }
}

/// True on a Steam Deck (Steam sets SteamDeck=1 for games it starts there).
pub fn on_deck_env() -> bool { std::env::var("SteamDeck").map(|v| v == "1").unwrap_or(false) }

/// A release build that was started outside Steam asks Steam to start it, then quits (so the game always runs with
/// Steam's overlay, controller settings and updates). Returns true when the program should quit now.
pub fn relaunch_through_steam() -> bool {
    #[cfg(feature = "steam")]
    {
        let (id, real) = app_id();
        if real && std::env::var_os("FLYSIM_NO_STEAM").is_none() {
            let again = steamworks::restart_app_if_necessary(steamworks::AppId(id));
            if again { crate::diag::log("started outside Steam: asked Steam to start the game, quitting"); }
            return again;
        }
    }
    false
}

pub struct Steam {
    #[cfg(feature = "steam")]
    client: Option<steamworks::Client>,
    /// achievements still waiting for Steam to be ready for them: (id, give up at)
    pending: Vec<(String, f64)>,
    clock: f64,
    next_retry: f64,
    pub on_deck: bool,
}

impl Steam {
    /// no Steam client (screenshot and self-test runs)
    pub fn start_offline() -> Steam {
        Steam { #[cfg(feature = "steam")] client: None, pending: vec![], clock: 0.0, next_retry: 0.0, on_deck: on_deck_env() }
    }

    pub fn start() -> Steam {
        let mut s = Steam { #[cfg(feature = "steam")] client: None, pending: vec![], clock: 0.0, next_retry: 0.0, on_deck: on_deck_env() };
        #[cfg(feature = "steam")]
        {
            let (id, _) = app_id();
            match steamworks::Client::init_app(steamworks::AppId(id)) {
                Ok(c) => {
                    crate::diag::log(&format!("Steam is running, app {id}"));
                    if c.utils().is_steam_running_on_steam_deck() { s.on_deck = true; }
                    let _ = c.user_stats().request_user_stats(c.user().steam_id().raw());
                    s.client = Some(c);
                }
                Err(e) => crate::diag::log(&format!("Steam is not available ({e}); carrying on without it")),
            }
        }
        s
    }

    /// is the Steam client connected
    pub fn active(&self) -> bool {
        #[cfg(feature = "steam")]
        { return self.client.is_some(); }
        #[allow(unreachable_code)]
        false
    }

    /// once per frame: lets Steam deliver its messages (overlay, achievement results) and retries waiting achievements
    pub fn pump(&mut self, dt: f64) {
        self.clock += dt;
        #[cfg(feature = "steam")]
        if let Some(c) = &self.client {
            c.run_callbacks();
            if !self.pending.is_empty() && self.clock >= self.next_retry {
                self.next_retry = self.clock + 2.0;
                let stats = c.user_stats();
                let now = self.clock;
                let mut stored = false;
                self.pending.retain(|(id, give_up)| {
                    if stats.achievement(id).set().is_ok() { stored = true; false }
                    else if now > *give_up { crate::diag::log(&format!("Steam would not take achievement {id} (is it defined in Steamworks?)")); false }
                    else { true }
                });
                if stored { let _ = stats.store_stats(); }
            }
        }
    }

    pub fn unlock(&mut self, id: &str) {
        if self.active() && !self.pending.iter().any(|(p, _)| p == id) { self.pending.push((id.to_string(), self.clock + 30.0)); self.next_retry = 0.0; }
    }

    pub fn presence(&mut self, text: &str) {
        #[cfg(feature = "steam")]
        if let Some(c) = &self.client { c.friends().set_rich_presence("status", Some(text)); }
        let _ = text;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn app_id_file() {
        assert_eq!(parse_app_id("1234567\n"), Some(1234567));
        assert_eq!(parse_app_id("  480 \r\n"), Some(480));
        for bad in ["", "abc", "12 34", "0", "-5", "99999999999", "480; rm"] { assert_eq!(parse_app_id(bad), None, "{bad:?}"); }
        // no file next to the test program: the test app
        assert_eq!(app_id(), (TEST_APP_ID, false));
    }
    #[test]
    fn without_steam_nothing_happens() {
        let mut s = Steam { #[cfg(feature = "steam")] client: None, pending: vec![], clock: 0.0, next_retry: 0.0, on_deck: false };
        s.unlock("X"); s.pump(1.0); s.presence("hi");
        assert!(!s.active() && s.pending.is_empty());
    }
}
