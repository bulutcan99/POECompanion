//! What the saved worn items add up to: the resistances, and the slots nothing is saved for.
//!
//! Only the item texts count. Passives, campaign rewards, jewels and buffs are not known here.

use crate::compare;
use serde::Serialize;

pub const RESISTANCES: [&str; 4] = ["Fire", "Cold", "Lightning", "Chaos"];

/// Slots every character fills with one of these classes (weapons differ per build).
const SLOTS: &[(&str, usize)] =
    &[("Helmets", 1), ("Body Armours", 1), ("Gloves", 1), ("Boots", 1), ("Belts", 1), ("Amulets", 1), ("Rings", 2)];

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Totals {
    /// Fire, Cold, Lightning, Chaos: the sum written on the items, before the act's penalty.
    pub resistances: [f64; 4],
    /// Classes with fewer items saved than the character wears.
    pub missing: Vec<&'static str>,
}

/// The resistance sums before and after putting an item on.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Swap {
    pub before: [f64; 4],
    pub after: [f64; 4],
}

/// `items`: (item class, copied text) of each worn item.
pub fn totals<'a>(items: impl Iterator<Item = (&'a str, &'a str)>) -> Totals {
    let mut out = Totals::default();
    let mut count: Vec<usize> = vec![0; SLOTS.len()];
    for (class, text) in items {
        if let Some(i) = SLOTS.iter().position(|s| s.0 == class) {
            count[i] += 1;
        }
        let stats = compare::item_stats(text);
        for (r, sum) in RESISTANCES.iter().zip(&mut out.resistances) {
            *sum += stats.get(&format!("+#% to {r} Resistance")).copied().unwrap_or(0.0);
        }
    }
    out.missing = SLOTS.iter().zip(count).filter(|(s, n)| *n < s.1).map(|(s, _)| s.0).collect();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resistances_add_up_and_empty_slots_are_named() {
        let ring = "Item Class: Rings\nRarity: Rare\nA\nPrismatic Ring\n--------\nItem Level: 80\n--------\n+8(7-10)% to all Elemental Resistances (implicit)\n--------\n+17% to Fire and Chaos Resistances\n";
        let boots = "Item Class: Boots\nRarity: Rare\nB\nDragonscale Boots\n--------\nItem Level: 80\n--------\n+30% to Cold Resistance\n-5% to Fire Resistance\n";
        let t = totals([("Rings", ring), ("Boots", boots)].into_iter());
        assert_eq!(t.resistances, [20.0, 38.0, 8.0, 17.0]);
        assert_eq!(t.missing, ["Helmets", "Body Armours", "Gloves", "Belts", "Amulets", "Rings"]);
    }
}
