//! When something goes wrong on a player's computer there is no console to read, so errors are written to a log file and
//! shown in a message box that says what happened.
use std::io::Write;
use std::path::PathBuf;

fn log_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("FlyingSimulator").join("log.txt")
}

pub fn log(msg: &str) {
    let p = log_path();
    if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
    // keep the file small: start again when it gets big
    if std::fs::metadata(&p).map(|m| m.len() > 256 * 1024).unwrap_or(false) { let _ = std::fs::remove_file(&p); }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(f, "[{t}] {msg}");
    }
}

#[cfg(windows)]
pub fn message_box(title: &str, text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (t, c) = (w(text), w(title));
    unsafe { MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), MB_OK | MB_ICONERROR); }
}
#[cfg(not(windows))]
pub fn message_box(title: &str, text: &str) { eprintln!("{title}: {text}"); }

pub fn fatal(what: &str) {
    log(&format!("FATAL: {what}"));
    message_box("Flying Simulator", &format!("{what}\n\nMore detail is in {}", log_path().display()));
}

pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let loc = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let msg = if let Some(s) = info.payload().downcast_ref::<&str>() { s.to_string() } else if let Some(s) = info.payload().downcast_ref::<String>() { s.clone() } else { "unknown error".into() };
        let short: String = msg.chars().take(900).collect();
        fatal(&format!("The program stopped because of an error.\n\n{short}\n({loc})\n\nIf this keeps happening, try the Low graphics setting, update your graphics driver, and send the log file to whoever gave you the game."));
    }));
}
