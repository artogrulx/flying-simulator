//! Updates itself like a browser: looks for a newer version in the background, downloads it, checks its checksum, and
//! installs it quietly the next time the player says so (or when the game is closed).
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const BASE: &str = "https://flying-simulator.onrender.com/downloads/native";

#[derive(Clone, Debug, PartialEq)]
pub enum State { Idle, Checking, UpToDate, Downloading(u64, u64), Ready(PathBuf, String), Failed(String), Off }

#[derive(Deserialize)]
struct Latest { version: String, file: String, sha256: String, #[serde(default)] size: u64, #[serde(default)] notes: String }

pub struct Updater { pub state: Arc<Mutex<State>> }

/// "1.2.10" is newer than "1.2.9"
pub fn newer(a: &str, b: &str) -> bool {
    let p = |s: &str| s.split('.').map(|x| x.trim().parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    let (x, y) = (p(a), p(b));
    for i in 0..x.len().max(y.len()) { let (u, v) = (*x.get(i).unwrap_or(&0), *y.get(i).unwrap_or(&0)); if u != v { return u > v; } }
    false
}

fn work(state: Arc<Mutex<State>>) -> Result<(), String> {
    let set = |s: State| *state.lock().unwrap() = s;
    set(State::Checking);
    let agent = ureq::AgentBuilder::new().timeout_connect(std::time::Duration::from_secs(10)).timeout(std::time::Duration::from_secs(600)).user_agent("FlyingSimulator-updater").build();
    let base = std::env::var("FLYSIM_UPDATE_BASE").unwrap_or_else(|_| BASE.to_string());
    let latest: Latest = agent.get(&format!("{base}/latest.json")).call().map_err(|e| format!("could not look for updates ({e})"))?
        .into_json().map_err(|e| format!("bad update list ({e})"))?;
    if !newer(&latest.version, VERSION) { set(State::UpToDate); return Ok(()); }
    if latest.file.contains('/') || latest.file.contains('\\') || !latest.file.ends_with(".exe") { return Err("the update list names a strange file".into()); }
    let dir = std::env::temp_dir().join("FlyingSimulatorUpdate");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join(&latest.file);
    // already downloaded?
    let sum = |p: &PathBuf| -> Option<String> { let mut f = std::fs::File::open(p).ok()?; let mut h = Sha256::new(); let mut b = vec![0u8; 1 << 20]; loop { let n = f.read(&mut b).ok()?; if n == 0 { break; } h.update(&b[..n]); } Some(hex(&h.finalize())) };
    if sum(&path).as_deref() == Some(latest.sha256.as_str()) { set(State::Ready(path, latest.version)); return Ok(()); }
    let r = agent.get(&format!("{base}/{}", latest.file)).call().map_err(|e| format!("download failed ({e})"))?;
    let total = r.header("content-length").and_then(|v| v.parse().ok()).unwrap_or(latest.size);
    let part = path.with_extension("part");
    let mut out = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut rd = r.into_reader();
    let (mut h, mut got, mut buf) = (Sha256::new(), 0u64, vec![0u8; 256 << 10]);
    loop {
        let n = rd.read(&mut buf).map_err(|e| format!("download failed ({e})"))?;
        if n == 0 { break; }
        std::io::Write::write_all(&mut out, &buf[..n]).map_err(|e| e.to_string())?;
        h.update(&buf[..n]); got += n as u64;
        set(State::Downloading(got, total));
    }
    drop(out);
    if hex(&h.finalize()) != latest.sha256 { let _ = std::fs::remove_file(&part); return Err("the download did not match its checksum, so it was thrown away".into()); }
    std::fs::rename(&part, &path).map_err(|e| e.to_string())?;
    let _ = latest.notes;
    set(State::Ready(path, latest.version));
    Ok(())
}

/// the Steam, itch.io and .deb versions are updated by their store or package, so the game does not update itself
pub const STORE_BUILD: bool = cfg!(feature = "steam") || cfg!(feature = "itch") || cfg!(feature = "deb");

pub fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }

impl Updater {
    pub fn new(on: bool) -> Updater {
        let on = on && !STORE_BUILD; // the store brings the updates in the Steam and itch.io versions
        let u = Updater { state: Arc::new(Mutex::new(if on { State::Idle } else { State::Off })) };
        if on { u.check(); }
        u
    }
    pub fn check(&self) {
        if STORE_BUILD { return; }
        { let mut s = self.state.lock().unwrap(); if matches!(*s, State::Checking | State::Downloading(..) | State::Ready(..)) { return; } *s = State::Checking; }
        let st = self.state.clone();
        let _ = std::thread::Builder::new().name("updater".into()).spawn(move || {
            if let Err(e) = work(st.clone()) { *st.lock().unwrap() = State::Failed(e); }
        });
    }
    pub fn get(&self) -> State { self.state.lock().unwrap().clone() }
    /// run the downloaded installer quietly; the caller then quits so the files can be replaced
    pub fn install(&self, relaunch: bool) -> bool {
        if let State::Ready(p, _) = self.get() {
            #[cfg(windows)]
            { use std::os::windows::process::CommandExt; return std::process::Command::new(&p).args(if relaunch { vec!["/S", "/UPDATE"] } else { vec!["/S"] }).creation_flags(0x0000_0008 | 0x0000_0200).spawn().is_ok(); }
            #[cfg(not(windows))]
            { let _ = (p, relaunch); return false; }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions() {
        assert!(newer("1.0.1", "1.0.0") && newer("1.10.0", "1.9.9") && newer("2.0", "1.9.9"));
        assert!(!newer("1.0.0", "1.0.0") && !newer("0.9.9", "1.0.0"));
    }
}
