//! The items the player said they wear (`worn.json` in the settings folder): the copied text, by item class.

use poe_core::{compare, gear, parser};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub type Worn = BTreeMap<String, Vec<String>>;

#[derive(Serialize)]
pub struct WornItem {
    class: String,
    index: usize,
    name: String,
}

fn path(dir: &Path) -> PathBuf {
    dir.join("worn.json")
}

pub fn load(dir: Option<&Path>) -> Worn {
    dir.and_then(|d| std::fs::read_to_string(path(d)).ok()).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save(dir: Option<&Path>, w: &Worn) -> Result<(), String> {
    let Some(dir) = dir else { return Ok(()) };
    let json = serde_json::to_string_pretty(w).map_err(|e| e.to_string())?;
    std::fs::write(path(dir), json).map_err(|e| format!("worn.json: {e}"))
}

/// Which worn item of the class the new one would replace: with two (rings), the one it improves most.
fn best(w: &Worn, class: &str, text: &str) -> Option<(usize, compare::Comparison)> {
    let rank = |c: &compare::Comparison| match c.verdict {
        "same" => 3,
        "wear" => 2,
        "mixed" => 1,
        _ => 0,
    };
    let all = w.get(class)?.iter().enumerate().filter_map(|(i, t)| Some((i, compare::compare(text, t)?)));
    all.max_by_key(|(i, c)| (rank(c), std::cmp::Reverse(*i)))
}

pub fn against(w: &Worn, class: &str, text: &str) -> Option<compare::Comparison> {
    best(w, class, text).map(|b| b.1)
}

pub fn totals(w: &Worn) -> gear::Totals {
    gear::totals(w.iter().flat_map(|(c, l)| l.iter().map(move |t| (c.as_str(), t.as_str()))))
}

/// The resistances of everything worn, now and with this item in the place of the one it is compared with.
/// None while most slots are empty (the sums would say little) and when nothing changes.
pub fn swap(w: &Worn, class: &str, text: &str) -> Option<gear::Swap> {
    let (index, _) = best(w, class, text)?;
    let now = totals(w);
    if now.missing.len() > 2 {
        return None;
    }
    let mut next = w.clone();
    next.get_mut(class)?[index] = text.to_string();
    let after = totals(&next).resistances;
    (after != now.resistances).then_some(gear::Swap { before: now.resistances, after })
}

/// Saves the item as worn: in a free slot, else in place of the one it was compared with.
pub fn wear(w: &mut Worn, text: &str) -> Result<(), String> {
    let it = parser::parse(text)?;
    if !compare::is_wearable(&it) {
        return Err("Bu item giyilemez / this item can't be worn.".into());
    }
    let replace = best(w, &it.item_class, text).map_or(0, |b| b.0);
    let list = w.entry(it.item_class.clone()).or_default();
    if list.iter().any(|t| t == text) {
        return Ok(());
    }
    if list.len() < compare::slots(&it.item_class) {
        list.push(text.to_string());
    } else {
        list[replace] = text.to_string();
    }
    Ok(())
}

pub fn remove(w: &mut Worn, class: &str, index: usize) {
    if let Some(l) = w.get_mut(class) {
        if index < l.len() {
            l.remove(index);
        }
        if l.is_empty() {
            w.remove(class);
        }
    }
}

pub fn list(w: &Worn) -> Vec<WornItem> {
    w.iter()
        .flat_map(|(class, l)| {
            l.iter().enumerate().map(move |(index, t)| WornItem {
                class: class.clone(),
                index,
                name: parser::parse(t).map(|i| i.name).unwrap_or_default(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(class: &str, name: &str, life: u32) -> String {
        format!("Item Class: {class}\nRarity: Rare\n{name}\nBase\n--------\nItem Level: 80\n--------\n+{life} to maximum Life\n")
    }

    #[test]
    fn a_swap_shows_the_resistances_of_the_whole_gear() {
        let res = |class: &str, fire: i32| {
            format!("Item Class: {class}\nRarity: Rare\nX\nBase\n--------\nItem Level: 80\n--------\n+{fire}% to Fire Resistance\n")
        };
        let mut w = Worn::new();
        for c in ["Helmets", "Body Armours", "Gloves", "Boots"] {
            wear(&mut w, &res(c, 20)).unwrap();
        }
        assert_eq!(swap(&w, "Boots", &res("Boots", 45)), None); // 3 slots still empty
        wear(&mut w, &res("Belts", 20)).unwrap();
        let s = swap(&w, "Boots", &res("Boots", 45)).unwrap();
        assert_eq!((s.before[0], s.after[0]), (100.0, 125.0));
        assert_eq!(swap(&w, "Boots", &res("Boots", 20)), None);
    }

    #[test]
    fn two_rings_fit_and_the_weaker_one_is_replaced() {
        let mut w = Worn::new();
        for (n, l) in [("A", 50), ("B", 10), ("C", 40)] {
            wear(&mut w, &item("Rings", n, l)).unwrap();
        }
        assert_eq!(list(&w).iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), ["A", "C"]);
        wear(&mut w, &item("Boots", "D", 10)).unwrap();
        wear(&mut w, &item("Boots", "E", 5)).unwrap();
        assert_eq!(w["Boots"].len(), 1);
        assert_eq!(against(&w, "Boots", &item("Boots", "F", 60)).unwrap().verdict, "wear");
        assert!(against(&w, "Gloves", &item("Gloves", "G", 60)).is_none());
        remove(&mut w, "Boots", 0);
        assert!(!w.contains_key("Boots"));
        assert!(wear(&mut w, "Rarity: Currency\nExalted Orb").is_err());
    }
}
