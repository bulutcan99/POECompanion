//! Catalysts and the ring/amulet mod families their quality favours (Omen of Catalysing Exaltation).
//!
//! From the game files (`data/catalysts.json`, built by `tools/catalysts/gen.mjs` from RePoE): a family counts for a
//! catalyst when one of its jewellery mods carries the catalyst's tag. How much the chance goes up is in neither the
//! game files nor Craft of Exile, so callers must not turn this into odds.

use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

const DATA: &str = include_str!("../../../data/catalysts.json");

#[derive(Deserialize, Default)]
struct File {
    catalysts: Vec<(String, String)>,
    families: HashMap<String, Vec<String>>,
}

fn data() -> &'static File {
    static F: OnceLock<File> = OnceLock::new();
    F.get_or_init(|| serde_json::from_str(DATA).unwrap_or_default())
}

/// Every catalyst with the mod tag its quality favours.
pub fn all() -> &'static [(String, String)] {
    &data().catalysts
}

/// Whether this catalyst's quality favours the jewellery family.
pub fn favours(catalyst_tag: &str, family: &str) -> bool {
    data().families.get(family).is_some_and(|t| t.iter().any(|x| x == catalyst_tag))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_come_from_the_game_files() {
        assert_eq!(all().len(), 13);
        assert!(favours("life", "IncreasedLife"));
        assert!(favours("fire", "FireResistance"));
        assert!(favours("attribute", "Strength"));
        assert!(!favours("life", "FireResistance"));
    }
}
