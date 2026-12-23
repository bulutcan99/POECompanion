//! Kullanici ayarlari: uygulama yapilandirma klasorunde `settings.json`.

use poe_core::craft::Lang;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use tauri_plugin_global_shortcut::Shortcut;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub lang: Lang,
    /// Bos: poe.ninja'daki ilk softcore lig.
    pub league: String,
    /// Conquerors of Wraeclast lig mekanikleri (Reforging, Bloodvial) onerilere dahil edilsin mi.
    pub league_mechanics: bool,
    pub hotkey_item: String,
    pub hotkey_mechanics: String,
    /// Opens the AI assistant with the item copied in game.
    pub hotkey_assistant: String,
    pub always_on_top: bool,
    /// Waystone check: an Energy Shield build (poison, bleed, extra chaos count as deadly).
    pub waystone_es: bool,
    /// Waystone check: resistances not capped (extra elemental damage counts as deadly).
    pub waystone_uncapped: bool,
    /// Waystone modifiers the player marked themself: family -> "deadly" | "ok".
    pub waystone_marks: poe_core::waystone::Marks,
    /// Follow the act from the game's log file (read only, off until the player turns it on).
    pub game_log: bool,
    /// The player's build in their words, sent with each assistant question.
    pub assistant_build: String,
    pub onboarded: bool,
    /// The version whose "What's new" card was shown; empty on a fresh install.
    pub last_seen_version: String,
}

/// Turkish when Windows is set to Turkish, English otherwise.
pub fn system_lang() -> Lang {
    match sys_locale::get_locale() {
        Some(l) if l.to_lowercase().starts_with("tr") => Lang::Tr,
        _ => Lang::En,
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            lang: system_lang(),
            league: String::new(),
            league_mechanics: true,
            hotkey_item: "Ctrl+Shift+D".into(),
            hotkey_mechanics: "Ctrl+Shift+A".into(),
            hotkey_assistant: "Ctrl+Shift+X".into(),
            always_on_top: true,
            waystone_es: false,
            waystone_uncapped: false,
            waystone_marks: Default::default(),
            game_log: false,
            assistant_build: String::new(),
            onboarded: false,
            last_seen_version: String::new(),
        }
    }
}

pub fn path(dir: &Path) -> PathBuf {
    dir.join("settings.json")
}

pub fn load(dir: Option<&Path>) -> Settings {
    dir.map(path).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save(dir: &Path, s: &Settings) -> Result<(), String> {
    let json = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    std::fs::write(path(dir), json).map_err(|e| format!("Ayarlar kaydedilemedi: {e}"))
}

/// "Ctrl+Shift+D" gibi bir metni kisayola cevirir.
pub fn parse_hotkey(s: &str) -> Result<Shortcut, String> {
    let norm = s
        .split('+')
        .map(|p| match p.trim().to_lowercase().as_str() {
            "ctrl" | "control" => "Control".to_string(),
            "alt" => "Alt".to_string(),
            "shift" => "Shift".to_string(),
            "win" | "super" | "meta" => "Super".to_string(),
            k if k.len() == 1 && k.chars().all(|c| c.is_ascii_alphabetic()) => format!("Key{}", k.to_uppercase()),
            k if k.len() == 1 && k.chars().all(|c| c.is_ascii_digit()) => format!("Digit{k}"),
            k => {
                let mut c = k.chars();
                c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
            }
        })
        .collect::<Vec<_>>()
        .join("+");
    Shortcut::from_str(&norm).map_err(|e| format!("Geçersiz kısayol \"{s}\": {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hotkeys() {
        assert!(parse_hotkey("Ctrl+Shift+D").is_ok());
        assert!(parse_hotkey("alt+q").is_ok());
        assert!(parse_hotkey("Ctrl+F5").is_ok());
        assert!(parse_hotkey("Ctrl+Shift+").is_err());
    }

    #[test]
    fn default_roundtrip() {
        let s = Settings::default();
        let j = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&j).unwrap();
        assert_eq!(back.hotkey_item, "Ctrl+Shift+D");
        let partial: Settings = serde_json::from_str("{\"lang\":\"en\"}").unwrap();
        assert_eq!(partial.lang, Lang::En);
        assert!(partial.league_mechanics);
    }
}
