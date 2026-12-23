//! Finds the game's `logs/Client.txt` and reads its end. Only when the player turned it on; the file is never written.

use poe_core::gamelog::{last_place, steam_libraries, Place};
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

const TAIL: u64 = 512 * 1024;

fn candidates() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    for pf in ["ProgramFiles(x86)", "ProgramFiles"].iter().filter_map(|v| std::env::var(v).ok()).map(PathBuf::from) {
        roots.push(pf.join("Grinding Gear Games").join("Path of Exile 2"));
        let steam = pf.join("Steam");
        let vdf = std::fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf")).unwrap_or_default();
        for lib in steam_libraries(&vdf).into_iter().map(PathBuf::from).chain([steam]) {
            roots.push(lib.join("steamapps").join("common").join("Path of Exile 2"));
        }
    }
    for d in ["D", "E", "F", "G"] {
        for r in ["SteamLibrary", "Steam", "Games\\Steam"] {
            roots.push(PathBuf::from(format!("{d}:\\{r}\\steamapps\\common\\Path of Exile 2")));
        }
    }
    roots.into_iter().map(|r| r.join("logs").join("Client.txt")).collect()
}

/// The log that was written last, when several installs have one.
pub fn find() -> Option<PathBuf> {
    candidates().into_iter().filter_map(|p| Some((std::fs::metadata(&p).ok()?.modified().ok()?, p))).max().map(|x| x.1)
}

pub fn place() -> Option<Place> {
    let mut f = std::fs::File::open(find()?).ok()?;
    let len = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(len.saturating_sub(TAIL))).ok()?;
    let mut buf = Vec::new();
    f.take(TAIL).read_to_end(&mut buf).ok()?;
    last_place(&String::from_utf8_lossy(&buf))
}
