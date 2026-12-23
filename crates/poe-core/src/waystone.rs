//! Waystone check: a copied Waystone's modifiers, each with how dangerous it is, a run/avoid verdict, and a
//! stash search string that highlights the Waystones without the deadly ones.
//!
//! Modifier families and their texts come from poe2db's 1.0 Waystone and Desecrated Waystone modifier lists
//! (`data/waystone_mods.json`); the danger levels follow the endgame guide's "map mods to avoid".

use crate::craft::{Lang, L};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;

const DATA: &str = include_str!("../../../data/waystone_mods.json");

#[derive(Deserialize)]
struct File {
    families: Vec<Family>,
}

#[derive(Deserialize)]
struct Family {
    id: String,
    contains: Vec<String>,
    /// A short, lowercase piece of the modifier text that no other Waystone modifier has (for stash search).
    search: String,
    danger: String,
    why: L,
}

fn families() -> &'static [Family] {
    static F: OnceLock<Vec<Family>> = OnceLock::new();
    F.get_or_init(|| serde_json::from_str::<File>(DATA).expect("waystone_mods.json").families)
}

#[derive(Debug, Clone, Serialize)]
pub struct WaystoneMod {
    /// The modifier family, to mark it; none for an unknown line.
    pub id: Option<String>,
    pub text: String,
    /// "deadly" | "hard" | "annoying" | "ok" | "unknown"
    pub danger: String,
    pub why: String,
    /// Deadly only because of the player's build (the profile).
    pub raised: bool,
    /// The player marked it themself.
    pub marked: bool,
}

/// The player's own marks: modifier family -> "deadly" or "ok". They win over the app's danger levels.
pub type Marks = BTreeMap<String, String>;

pub fn is_mark(id: &str, mark: &str) -> bool {
    matches!(mark, "deadly" | "ok") && families().iter().any(|f| f.id == id)
}

/// What the player said about their build; it makes some hard modifiers deadly.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Profile {
    /// Energy Shield build: poison, bleeding and extra chaos damage go around or through it.
    pub es: bool,
    /// Elemental resistances not capped at 75%: extra elemental damage and penetration hit much harder.
    pub uncapped: bool,
}

impl Profile {
    fn raises(&self, id: &str) -> bool {
        (self.es && matches!(id, "poison" | "bleed" | "extra_chaos"))
            || (self.uncapped && matches!(id, "extra_fire" | "extra_cold" | "extra_lightning" | "penetration" | "curse_ele_weakness"))
    }

    fn danger(&self, f: &Family, marks: &Marks) -> (String, bool) {
        if let Some(m) = marks.get(&f.id) {
            (m.clone(), false)
        } else if f.danger != "deadly" && self.raises(&f.id) {
            ("deadly".into(), true)
        } else {
            (f.danger.clone(), false)
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct WaystoneCheck {
    pub tier: Option<u32>,
    /// The Waystone's own property lines: revives, drop chance, pack size, rarity...
    pub props: Vec<String>,
    pub mods: Vec<WaystoneMod>,
    /// "avoid" | "careful" | "run" | "identify" (unidentified: its modifiers are hidden)
    pub verdict: &'static str,
    pub reason: String,
    /// For the stash or vendor search box: highlights Waystones without any deadly modifier.
    pub search: String,
}

/// Lines of a modifier that only state its reward (every Waystone modifier carries some).
fn is_reward_line(l: &str) -> bool {
    const R: &[&str] = &[
        "Waystones found in Area",
        "Rarity of Items found in this Area",
        "Pack size",
        "Magic and Rare Monsters",
        "more chance of Monster Modifiers",
        "more Effectiveness",
        "increased Rare Monsters",
        "number of Rare Monsters",
        "Experience gain",
    ];
    R.iter().any(|r| l.contains(r))
}

fn family_of(l: &str) -> Option<&'static Family> {
    families().iter().find(|f| f.contains.iter().any(|c| l.contains(c.as_str())))
}

/// Drops "(augmented)", "(enchant)" and similar tags at the end of a line.
fn clean(l: &str) -> &str {
    let l = l.trim();
    match l.rfind(" (") {
        Some(i) if l.ends_with(')') && l[i + 2..l.len() - 1].chars().all(|c| c.is_ascii_alphabetic()) => &l[..i],
        _ => l,
    }
}

/// The game's search boxes take this many characters.
const SEARCH_MAX: usize = 250;

/// The stash search string that highlights Waystones with none of the deadly modifiers.
pub fn safe_search(p: Profile, marks: &Marks) -> String {
    let mut out = String::new();
    for f in families().iter().filter(|f| p.danger(f, marks).0 == "deadly" && !f.search.is_empty()) {
        if out.len() + f.search.len() + 4 > SEARCH_MAX {
            break;
        }
        if !out.is_empty() {
            out.push('|');
        }
        out.push_str(&f.search);
    }
    if out.is_empty() {
        out
    } else {
        format!("\"!{out}\"")
    }
}

/// One modifier the search builder offers.
#[derive(Debug, Clone, Serialize)]
pub struct SearchOption {
    pub id: String,
    pub label: String,
    pub search: String,
    pub danger: String,
}

pub fn search_options(p: Profile, marks: &Marks) -> Vec<SearchOption> {
    families()
        .iter()
        .filter(|f| !f.search.is_empty())
        .map(|f| SearchOption { id: f.id.clone(), label: f.contains[0].clone(), search: f.search.clone(), danger: p.danger(f, marks).0 })
        .collect()
}

pub fn check(raw: &str, lang: Lang, profile: Profile, marks: &Marks) -> Option<WaystoneCheck> {
    let tr = lang == Lang::Tr;
    let text = raw.replace('\r', "");
    let first = text.lines().next()?.trim();
    if !(first.starts_with("Item Class:") && first.contains("Waystone")) {
        return None;
    }
    let blocks: Vec<Vec<&str>> = text.split("--------").map(|b| b.lines().map(str::trim).filter(|l| !l.is_empty()).collect()).collect();
    let mut tier = None;
    let mut props = Vec::new();
    let mut mods: Vec<WaystoneMod> = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    let mut past_ilvl = false;
    for (bi, b) in blocks.iter().enumerate() {
        if bi == 0 {
            if let Some(t) = b.iter().find_map(|l| l.strip_prefix("Waystone (Tier ").and_then(|r| r.trim_end_matches(')').parse().ok())) {
                tier = Some(t);
            }
            continue;
        }
        if b.iter().any(|l| l.starts_with("Item Level:")) {
            past_ilvl = true;
            continue;
        }
        if b.iter().any(|l| l.starts_with("Waystone Tier:")) {
            for l in b {
                match l.strip_prefix("Waystone Tier:") {
                    Some(t) => tier = tier.or_else(|| t.trim().parse().ok()),
                    None => props.push(clean(l).to_string()),
                }
            }
            continue;
        }
        if !past_ilvl {
            continue;
        }
        for l in b {
            if l.starts_with('{')
                || l.starts_with("Can be used in")
                || l.starts_with("Waystones can only")
                || matches!(*l, "Corrupted" | "Unidentified" | "Mirrored")
            {
                continue;
            }
            let l = clean(l);
            match family_of(l) {
                Some(f) => {
                    if !seen.contains(&f.id.as_str()) {
                        seen.push(&f.id);
                        let (danger, raised) = profile.danger(f, marks);
                        let marked = marks.contains_key(&f.id);
                        mods.push(WaystoneMod {
                            id: Some(f.id.clone()),
                            text: l.to_string(),
                            danger,
                            why: f.why.get(lang),
                            raised,
                            marked,
                        });
                    }
                }
                None if is_reward_line(l) => {}
                None => mods.push(WaystoneMod {
                    id: None,
                    text: l.to_string(),
                    danger: "unknown".into(),
                    why: String::new(),
                    raised: false,
                    marked: false,
                }),
            }
        }
    }
    let count = |d: &str| mods.iter().filter(|m| m.danger == d).count();
    let (deadly, hard) = (count("deadly"), count("hard"));
    let unidentified = text.lines().any(|l| crate::parser::is_unidentified(l.trim()));
    let (verdict, reason) = if deadly > 0 {
        (
            "avoid",
            if tr {
                format!("{deadly} ölümcül mod var: build'in bunu kaldırdığından emin değilsen açma, başka Waystone kullan.")
            } else {
                format!("{deadly} deadly modifier(s): unless you know your build handles it, use another Waystone.")
            },
        )
    } else if unidentified {
        (
            "identify",
            if tr {
                "Tanımlanmamış: modları gizli, önce tanımla (Scroll of Wisdom) ve tekrar kontrol et.".into()
            } else {
                "Unidentified: its modifiers are hidden. Identify it (Scroll of Wisdom) and check again.".into()
            },
        )
    } else if hard >= 2 {
        (
            "careful",
            if tr {
                format!("{hard} zor mod var: resist'lerin capli ve savunman sağlamsa aç, değilse dikkatli ol.")
            } else {
                format!("{hard} hard modifiers: run it if your resistances are capped and your defences are solid.")
            },
        )
    } else {
        ("run", if tr { "Tehlikeli mod yok: rahatça açabilirsin.".into() } else { "No dangerous modifiers: safe to run.".into() })
    };
    Some(WaystoneCheck { tier, props, mods, verdict, reason, search: safe_search(profile, marks) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    struct Fixture {
        mods: Vec<Vec<String>>,
    }

    fn fixture() -> Vec<Vec<String>> {
        serde_json::from_str::<Fixture>(include_str!("../tests/data/waystone_mods_poe2db.json")).unwrap().mods
    }

    #[test]
    fn every_poe2db_modifier_has_exactly_one_family() {
        for m in fixture() {
            let ids: Vec<&str> = families()
                .iter()
                .filter(|f| m.iter().any(|l| f.contains.iter().any(|c| l.contains(c.as_str()))))
                .map(|f| f.id.as_str())
                .collect();
            assert_eq!(ids.len(), 1, "{:?} -> {ids:?}", m[0]);
        }
    }

    #[test]
    fn search_pieces_match_only_their_own_family() {
        let lines: Vec<String> = fixture().into_iter().flatten().collect();
        for f in families().iter().filter(|f| !f.search.is_empty()) {
            let hits: Vec<&String> = lines.iter().filter(|l| l.to_lowercase().contains(&f.search)).collect();
            assert!(!hits.is_empty(), "{} matches nothing", f.id);
            for h in hits {
                assert!(f.contains.iter().any(|c| h.contains(c.as_str())), "{}: '{}' also matches {h}", f.id, f.search);
            }
        }
        assert!(safe_search(Profile { es: true, uncapped: true }, &Marks::new()).len() <= 250);
    }

    #[test]
    fn the_players_marks_win() {
        let raw = "Item Class: Waystones\nRarity: Rare\nX\nWaystone (Tier 15)\n--------\nItem Level: 81\n--------\n-9% maximum Player Resistances\nArea has patches of Chilled Ground\n";
        let marks = |m: &[(&str, &str)]| -> Marks { m.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect() };
        let fine = marks(&[("max_res", "ok")]);
        let c = check(raw, Lang::En, Profile::default(), &fine).unwrap();
        assert_eq!(c.verdict, "run");
        assert!(c.mods[0].marked && !c.mods[1].marked);
        assert!(!c.search.contains("um pl"));
        let id = c.mods[1].id.clone().unwrap();
        let c = check(raw, Lang::En, Profile::default(), &marks(&[("max_res", "ok"), (&id, "deadly")])).unwrap();
        assert_eq!((c.verdict, c.mods[1].danger.as_str()), ("avoid", "deadly"));
        assert!(is_mark(&id, "deadly") && !is_mark(&id, "huge") && !is_mark("nope", "ok"));
        // everything marked deadly still fits the search box
        let all: Marks = families().iter().map(|f| (f.id.clone(), "deadly".to_string())).collect();
        assert!(safe_search(Profile::default(), &all).len() <= SEARCH_MAX);
    }

    #[test]
    fn checks_a_copied_waystone() {
        let raw = "Item Class: Waystones\nRarity: Rare\nGraven Intent\nWaystone (Tier 15)\n--------\nWaystone Tier: 15\nRevives Available: 2 (augmented)\nWaystone Drop Chance: +85% (augmented)\nMonster Pack Size: +19% (augmented)\n--------\nItem Level: 81\n--------\n{ Prefix Modifier \"Searing\" (Tier: 1) }\nMonsters deal 22% of Damage as Extra Fire\nMonsters have 16% more Effectiveness\n15% more Waystones found in Area\n{ Suffix Modifier \"of Exposure\" (Tier: 1) }\n-9% maximum Player Resistances\n10% more Pack size\n25% more Waystones found in Area\n{ Suffix Modifier \"of Frost\" }\nArea has patches of Chilled Ground\nMonsters have 34% chance to Poison on Hit\n--------\nCan be used in a Map Device, allowing you to enter a Map. Waystones can only be used once.\n";
        let c = check(raw, Lang::En, Profile::default(), &Marks::new()).unwrap();
        assert_eq!(c.tier, Some(15));
        assert_eq!(c.props, ["Revives Available: 2", "Waystone Drop Chance: +85%", "Monster Pack Size: +19%"]);
        let d: Vec<&str> = c.mods.iter().map(|m| m.danger.as_str()).collect();
        assert_eq!(d, ["hard", "deadly", "annoying", "hard"]);
        assert_eq!(c.verdict, "avoid");
        assert!(c.search.starts_with("\"!") && c.search.contains("um pl") && !c.search.contains("poi"));
        // an ES build: the poison mod becomes deadly, and the search leaves poison Waystones out too
        let c = check(raw, Lang::En, Profile { es: true, uncapped: false }, &Marks::new()).unwrap();
        let p = c.mods.iter().find(|m| m.text.contains("Poison")).unwrap();
        assert!(p.danger == "deadly" && p.raised);
        assert!(c.search.contains("poi"));
        // resists not capped: the Extra Fire mod becomes deadly
        let c = check(raw, Lang::En, Profile { es: false, uncapped: true }, &Marks::new()).unwrap();
        assert_eq!(c.mods[0].danger, "deadly");
        // a plain copy (no braces) and an unknown line
        let plain = "Item Class: Waystones\nRarity: Magic\nWaystone (Tier 3)\n--------\nWaystone Tier: 3\n--------\nItem Level: 70\n--------\nMonsters are Evasive\nSome new 1.1 modifier\n--------\nCan be used in a Map Device.";
        let c = check(plain, Lang::Tr, Profile::default(), &Marks::new()).unwrap();
        assert_eq!(c.verdict, "run");
        assert_eq!(c.mods.len(), 2);
        assert_eq!(c.mods[1].danger, "unknown");
        assert!(check("Item Class: Rings\nRarity: Rare\nX\nRuby Ring", Lang::En, Profile::default(), &Marks::new()).is_none());
    }
}

#[cfg(test)]
mod parse_tests {
    #[test]
    fn parser_accepts_a_waystone() {
        let raw = "Item Class: Waystones\nRarity: Rare\nGraven Intent\nWaystone (Tier 15)\n--------\nWaystone Tier: 15\nRevives Available: 2 (augmented)\n--------\nItem Level: 81\n--------\n-9% maximum Player Resistances\n--------\nCan be used in a Map Device, allowing you to enter a Map. Waystones can only be used once.\n";
        let it = crate::parser::parse(raw).unwrap();
        assert_eq!(it.item_class, "Waystones");
        assert!(super::check(raw, crate::craft::Lang::En, super::Profile::default(), &super::Marks::new()).is_some());
    }

    #[test]
    fn an_unidentified_waystone_is_not_called_safe() {
        let raw = "Item Class: Waystones\nRarity: Rare\nWaystone (Tier 15)\n--------\nWaystone Tier: 15\n--------\nItem Level: 81\n--------\nUnidentified\n--------\nCan be used in a Map Device, allowing you to enter a Map. Waystones can only be used once.\n";
        let c = super::check(raw, crate::craft::Lang::En, super::Profile::default(), &super::Marks::new()).unwrap();
        assert!(c.mods.is_empty());
        assert_eq!(c.verdict, "identify");
    }
}
