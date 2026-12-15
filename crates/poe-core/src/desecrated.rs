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

/// Chance that at least one of the 3 options the Well of Souls shows is among `hit` of `n` equally likely mods (the
/// options are different mods).
pub fn any_of_three(hit: usize, n: usize) -> f64 {
    if n == 0 || hit == 0 {
        return 0.0;
    }
    let k = n.min(3);
    let mut miss = 1.0;
    for i in 0..k {
        if n - i == 0 || n - hit < i + 1 {
            return 1.0;
        }
        miss *= (n - hit - i) as f64 / (n - i) as f64;
    }
    1.0 - miss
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
}
