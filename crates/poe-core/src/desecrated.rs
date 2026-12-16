//! Desecrated mods for gear (Abyss bones) and the Lich each belongs to.
//!
//! From the game files (`data/desecrated.json`, built by `tools/desecrated/gen.mjs` from RePoE). Omen of the Sovereign /
//! Liege / Blackblooded make the next weapon or jewellery desecration give a mod of Ulaman / Amanamu / Kurgal. A mod
//! spawns on an item when the first of its spawn tags that the base carries has a weight above 0. The weights
//! themselves are hidden (the game files give every mod 1), so the mods an item can roll are assumed equally likely.

use serde::Deserialize;
use std::collections::HashSet;
use std::sync::OnceLock;

const DATA: &str = include_str!("../../../data/desecrated.json");

#[derive(Debug, Clone, Deserialize)]
pub struct DesecratedMod {
    pub id: String,
    pub lich: Option<String>,
    pub affix: String,
    pub level: u32,
    pub text: String,
    pub spawn: Vec<(String, u32)>,
    #[serde(default)]
    pub groups: Vec<String>,
}

#[derive(Deserialize)]
struct File {
    mods: Vec<DesecratedMod>,
}

pub fn all() -> &'static [DesecratedMod] {
    static MODS: OnceLock<Vec<DesecratedMod>> = OnceLock::new();
    MODS.get_or_init(|| serde_json::from_str::<File>(DATA).map(|f| f.mods).unwrap_or_default())
}

/// The omen that guarantees a mod of this Lich, and the Lich's display name.
pub const LICHES: [(&str, &str, &str); 3] = [
    ("ulaman", "Ulaman", "Omen of the Sovereign"),
    ("amanamu", "Amanamu", "Omen of the Liege"),
    ("kurgal", "Kurgal", "Omen of the Blackblooded"),
];

fn spawns(m: &DesecratedMod, tags: &[String]) -> bool {
    for (t, w) in &m.spawn {
        let t = if t == "scepter" { "sceptre" } else { t.as_str() };
        if tags.iter().any(|x| x == t) {
            return *w > 0;
        }
    }
    false
}

/// The desecrated mods a base with these tags can roll on the given sides at this item level (of one Lich, or of all
/// with `None`), leaving out mod groups already on the item.
pub fn pool(tags: &[String], ilvl: u32, sides: &[&str], lich: Option<&str>, taken: &HashSet<String>) -> Vec<&'static DesecratedMod> {
    all()
        .iter()
        .filter(|m| lich.is_none_or(|l| m.lich.as_deref() == Some(l)))
        .filter(|m| sides.contains(&m.affix.as_str()) && m.level <= ilvl)
        .filter(|m| !m.groups.iter().any(|g| taken.contains(g)))
        .filter(|m| spawns(m, tags))
        .collect()
}

/// How many of the 3 options at the Well of Souls are exclusive desecrated mods (the rest are the item's normal mods,
/// by their weights): 1, 2 or 3 with these chances. Not in the game files; Craft of Exile's emulator
/// (`DESECRATION_MOD_SPAWN_RATE`), and the wiki agrees that at least one option is exclusive when the item has any.
pub const EXCLUSIVE_PICKS: [(usize, f64); 3] = [(1, 0.80), (2, 0.15), (3, 0.05)];

/// Chance that none of `k` different picks from `n` equally likely mods is among `hit` of them.
fn miss_all(hit: usize, n: usize, k: usize) -> f64 {
    let mut miss = 1.0;
    for i in 0..k.min(n) {
        if n - hit < i + 1 {
            return 0.0;
        }
        miss *= (n - hit - i) as f64 / (n - i) as f64;
    }
    miss
}

/// Chance that at least one of 3 different picks is among `hit` of `n` equally likely mods.
pub fn any_of_three(hit: usize, n: usize) -> f64 {
    if n == 0 || hit == 0 {
        return 0.0;
    }
    1.0 - miss_all(hit, n, 3)
}

/// Chance that an exclusive option at the Well of Souls is among `hit` of the item's `n` exclusive mods (equal
/// weights): 1 to 3 of the options are exclusive (`EXCLUSIVE_PICKS`).
pub fn exclusive_odds(hit: usize, n: usize) -> f64 {
    if n == 0 || hit == 0 {
        return 0.0;
    }
    EXCLUSIVE_PICKS.iter().map(|&(k, p)| p * (1.0 - miss_all(hit, n, k))).sum()
}

/// The same with a Lich omen (Sovereign / Liege / Blackblooded): one option is guaranteed from that Lich's `m` mods
/// (`hit` of them fit), any further exclusive options come from all `n` exclusive mods.
pub fn lich_odds(hit: usize, m: usize, n: usize) -> f64 {
    if m == 0 || hit == 0 {
        return 0.0;
    }
    let first_miss = (m - hit.min(m)) as f64 / m as f64;
    let rest_miss: f64 = EXCLUSIVE_PICKS.iter().map(|&(k, p)| p * miss_all(hit, n.saturating_sub(1), k - 1)).sum();
    1.0 - first_miss * rest_miss
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(s: &str) -> Vec<String> {
        s.split(',').map(String::from).collect()
    }

    #[test]
    fn ring_pools_follow_the_game_files() {
        let none = HashSet::new();
        let ring = tags("ring,default");
        let all = pool(&ring, 82, &["prefix", "suffix"], None, &none);
        assert_eq!(all.len(), 22);
        assert_eq!(pool(&ring, 82, &["prefix", "suffix"], Some("ulaman"), &none).len(), 6);
        let kurgal = pool(&ring, 82, &["suffix"], Some("kurgal"), &none);
        assert!(kurgal.iter().any(|m| m.text.contains("Cold and Chaos Resistances")));
        assert!(kurgal.iter().all(|m| m.affix == "suffix"));
    }

    #[test]
    fn three_options() {
        assert_eq!(any_of_three(0, 10), 0.0);
        assert!((any_of_three(1, 10) - 0.3).abs() < 1e-9);
        assert_eq!(any_of_three(2, 3), 1.0);
        assert_eq!(any_of_three(1, 1), 1.0);
    }

    #[test]
    fn exclusive_options_follow_craft_of_exile() {
        // one of 10: 1 exclusive option 80 %, 2 of them 15 %, 3 of them 5 %
        assert!((exclusive_odds(1, 10) - (0.8 * 0.1 + 0.15 * 0.2 + 0.05 * 0.3)).abs() < 1e-9);
        assert_eq!(exclusive_odds(0, 10), 0.0);
        assert_eq!(exclusive_odds(1, 1), 1.0);
        // a Lich omen: one of that Lich's 4 mods is shown for sure
        let p = lich_odds(1, 4, 12);
        assert!(p > 0.25 && p < 0.3, "{p}");
        assert_eq!(lich_odds(1, 1, 12), 1.0);
    }
}
