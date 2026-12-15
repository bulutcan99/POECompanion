//! The app's own log: `%APPDATA%\dev.poecompanion.app\logs\poe-companion.log` (about 1 MB, then rotated to `.old`).
//! Errors, warnings and a few milestones; never item text or anything personal. Nothing is sent anywhere:
//! the user can attach it to a bug report themselves (Settings → About → Copy diagnostics).

use std::io::Write as _;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

const MAX_BYTES: u64 = 1_000_000;
static PATH: OnceLock<Option<PathBuf>> = OnceLock::new();
static LOCK: Mutex<()> = Mutex::new(());

pub fn init(dir: Option<PathBuf>) {
    let p = dir.and_then(|d| {
        std::fs::create_dir_all(&d).ok()?;
        let p = d.join("poe-companion.log");
        if std::fs::metadata(&p).map(|m| m.len() > MAX_BYTES).unwrap_or(false) {
            let _ = std::fs::rename(&p, d.join("poe-companion.log.old"));
        }
        Some(p)
    });
    let _ = PATH.set(p);
    // a panic is written to the log before the app goes down
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        write("PANIC", &info.to_string());
        prev(info);
    }));
}

pub fn path() -> Option<PathBuf> {
    PATH.get().cloned().flatten()
}

fn write(level: &str, msg: &str) {
    let Some(p) = path() else { return };
    let _g = LOCK.lock();
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(f, "{ts} {level} {msg}");
    }
}

pub fn info(msg: &str) {
    write("INFO", msg);
}
pub fn warn(msg: &str) {
    write("WARN", msg);
}
pub fn error(msg: &str) {
    write("ERROR", msg);
}

/// The last `n` lines, for diagnostics.
pub fn tail(n: usize) -> Vec<String> {
    let Some(text) = path().and_then(|p| std::fs::read_to_string(p).ok()) else { return vec!["(no log)".into()] };
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(n)..].iter().map(|s| s.to_string()).collect()
}
