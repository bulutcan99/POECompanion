//! The copied item against the one the player wears in that slot, stat by stat.
//!
//! It reads only the two item texts: no build, no DPS simulation. The verdict is a rough one: each stat's relative
//! change counts, and the stats every build wants (life, resistances, speed, weapon DPS...) count three times.

use crate::parser::{self, ParsedItem};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize)]
pub struct StatDiff {
    /// The stat with "#" for its number, e.g. "+#% to Fire Resistance".
    pub stat: String,
    pub worn: f64,
    pub new: f64,
    pub better: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Comparison {
    pub worn_name: String,
    /// "wear" | "mixed" | "keep" | "same" (the same item)
    pub verdict: &'static str,
    pub diffs: Vec<StatDiff>,
}

/// Item classes a character wears one (or two) of.
pub fn is_wearable(it: &ParsedItem) -> bool {
    const NOT_WORN: &[&str] = &["Waystones", "Jewels", "Tablet", "Tablets", "Relics", "Inscribed Ultimatum", "Trial Coins"];
    it.is_gear() && !it.unidentified && !it.item_class.is_empty() && !NOT_WORN.contains(&it.item_class.as_str())
}

/// How many of the class are worn at once.
pub fn slots(class: &str) -> usize {
    if class == "Rings" {
        2
    } else {
        1
    }
}

/// "+40(35-50)% to X" -> ("+#% to X", 40): the numbers become "#", several of them ("Adds 5 to 9") their mean.
fn split_line(line: &str) -> Option<(String, f64)> {
    let mut key = String::new();
    let mut nums: Vec<f64> = Vec::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_ascii_digit() {
            let mut n = c.to_string();
            while let Some(&d) = chars.peek() {
                if d.is_ascii_digit() || d == '.' || d == ',' {
                    n.push(d);
                    chars.next();
                } else {
                    break;
                }
            }
            let v: f64 = n.replace(',', "").trim_end_matches('.').parse().ok()?;
            // an advanced copy writes the roll's range right after it
            if chars.peek() == Some(&'(') {
                for d in chars.by_ref() {
                    if d == ')' {
                        break;
                    }
                }
            }
            let neg = key.ends_with('-');
            if neg {
                key.pop();
                key.push('+');
            }
            nums.push(if neg { -v } else { v });
            key.push('#');
        } else {
            key.push(c);
        }
    }
    (!nums.is_empty()).then(|| (key.trim().to_string(), nums.iter().sum::<f64>() / nums.len() as f64))
}

/// A resistance line counts for each resistance it gives.
fn resistances(key: &str) -> Option<Vec<&'static str>> {
    let of = key.strip_prefix("+#% to ")?;
    if of == "all Elemental Resistances" {
        return Some(vec!["Fire", "Cold", "Lightning"]);
    }
    if of.eq_ignore_ascii_case("all Resistances") {
        return Some(vec!["Fire", "Cold", "Lightning", "Chaos"]);
    }
    let of = of.strip_suffix(" Resistances").or_else(|| of.strip_suffix(" Resistance"))?;
    of.split(" and ").map(|p| ["Fire", "Cold", "Lightning", "Chaos"].into_iter().find(|r| *r == p)).collect()
}

/// The numbers of a "Physical Damage: 50-90 (augmented)" property: the mean of each range, summed.
fn damage(v: &str) -> f64 {
    v.split(',')
        .filter_map(|r| {
            let r = r.split('(').next()?.trim();
            let (a, b) = r.split_once('-')?;
            Some((a.trim().parse::<f64>().ok()? + b.trim().parse::<f64>().ok()?) / 2.0)
        })
        .sum()
}

/// A weapon's own damage per second, from the numbers on the item; no passives, gems or gear.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WeaponDps {
    pub total: f64,
    pub physical: f64,
    pub elemental: f64,
    pub chaos: f64,
    /// The total at 20% quality, for a weapon below that whose physical damage would grow.
    pub at_quality_20: Option<f64>,
}

pub fn weapon_dps(raw: &str) -> Option<WeaponDps> {
    let (mut phys, mut elem, mut chaos, mut aps, mut quality) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for l in raw.lines().map(str::trim).take_while(|l| !l.starts_with("Item Level:")) {
        let Some((k, v)) = l.split_once(':') else { continue };
        let num = || v.split('(').next().and_then(|n| n.trim().trim_matches(['+', '%']).parse::<f64>().ok()).unwrap_or(0.0);
        match k {
            "Physical Damage" => phys += damage(v),
            "Chaos Damage" => chaos += damage(v),
            "Attacks per Second" => aps = num(),
            "Quality" => quality = num(),
            _ if k.ends_with(" Damage") => elem += damage(v),
            _ => {}
        }
    }
    let total = (phys + elem + chaos) * aps;
    // quality multiplies the physical damage on its own, after the "increased Physical Damage" modifiers
    let at_20 = (phys * 1.2 / (1.0 + quality / 100.0) + elem + chaos) * aps;
    (total > 0.0).then(|| WeaponDps {
        total,
        physical: phys * aps,
        elemental: elem * aps,
        chaos: chaos * aps,
        at_quality_20: (quality < 20.0 && phys > 0.0).then_some(at_20),
    })
}

const WEAPON_DPS: &str = "Weapon DPS";
const DEFENCES: &[&str] = &["Armour", "Evasion Rating", "Energy Shield"];

fn stats(raw: &str, it: &ParsedItem) -> BTreeMap<String, f64> {
    let mut out: BTreeMap<String, f64> = BTreeMap::new();
    for l in raw.lines().map(str::trim).take_while(|l| !l.starts_with("Item Level:")) {
        let Some((k, v)) = l.split_once(':') else { continue };
        let num = || v.split('(').next().and_then(|n| n.trim().replace(',', "").parse::<f64>().ok());
        if DEFENCES.contains(&k) {
            if let Some(n) = num() {
                out.insert(k.to_string(), n);
            }
        }
    }
    let dps = weapon_dps(raw);
    let weapon = dps.is_some();
    if let Some(d) = dps {
        out.insert(WEAPON_DPS.into(), d.total);
    }
    let armour = DEFENCES.iter().any(|d| out.contains_key(*d));
    for line in it.mods.iter().flat_map(|m| m.text.lines()) {
        let Some((key, v)) = split_line(line) else { continue };
        // these are already in the item's own numbers above
        let local_weapon = weapon
            && ((key.starts_with("Adds #") && !key.contains("Attacks"))
                || matches!(key.as_str(), "#% increased Physical Damage" | "#% increased Attack Speed"));
        let local_armour = armour
            && (key.starts_with("#% increased ") && DEFENCES.iter().any(|d| key.contains(d))
                || matches!(key.as_str(), "+# to maximum Energy Shield" | "+# to Armour" | "+# to Evasion Rating"));
        if local_weapon || local_armour {
            continue;
        }
        match resistances(&key) {
            Some(rs) => rs.iter().for_each(|r| *out.entry(format!("+#% to {r} Resistance")).or_default() += v),
            None => *out.entry(key).or_default() += v,
        }
    }
    out
}

/// The stats of a copied item; empty when the text isn't one.
pub fn item_stats(raw: &str) -> BTreeMap<String, f64> {
    parser::parse(raw).map(|it| stats(raw, &it)).unwrap_or_default()
}

/// More of the stat is worse for the wearer.
fn is_drawback(stat: &str) -> bool {
    stat.contains("increased Attribute Requirements")
        || (stat.contains("% reduced ") && !["Requirements", "on you", "taken"].iter().any(|g| stat.contains(g)))
        || stat.contains("% less ")
}

fn weight(stat: &str) -> f64 {
    let core = stat == WEAPON_DPS
        || DEFENCES.contains(&stat)
        || ["Resistance", "maximum Life", "maximum Energy Shield", "Movement Speed", "to Spirit", "to Level of"]
            .iter()
            .any(|c| stat.contains(c));
    if core {
        3.0
    } else {
        1.0
    }
}

pub fn compare(new_raw: &str, worn_raw: &str) -> Option<Comparison> {
    let (new, worn) = (parser::parse(new_raw).ok()?, parser::parse(worn_raw).ok()?);
    let worn_name = worn.name.clone();
    let same = |a: &str, b: &str| a.lines().map(str::trim).eq(b.lines().map(str::trim));
    if same(new_raw.trim(), worn_raw.trim()) {
        return Some(Comparison { worn_name, verdict: "same", diffs: Vec::new() });
    }
    let (a, b) = (stats(new_raw, &new), stats(worn_raw, &worn));
    let mut score = 0.0;
    let mut total = 0.0;
    let mut diffs: Vec<(f64, StatDiff)> = Vec::new();
    let keys: std::collections::BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    for k in keys {
        let (n, w) = (a.get(k).copied().unwrap_or(0.0), b.get(k).copied().unwrap_or(0.0));
        let max = n.abs().max(w.abs());
        let wt = weight(k);
        total += wt;
        if max == 0.0 || (n - w).abs() < 0.05 {
            continue;
        }
        let sign = if is_drawback(k) { -1.0 } else { 1.0 };
        let change = ((n - w) / max).clamp(-1.0, 1.0) * sign * wt;
        score += change;
        diffs.push((change, StatDiff { stat: k.clone(), worn: w, new: n, better: change > 0.0 }));
    }
    // gains first, each group from its biggest change
    diffs.sort_by(|x, y| (y.0 > 0.0).cmp(&(x.0 > 0.0)).then(y.0.abs().total_cmp(&x.0.abs())));
    let rel = if total > 0.0 { score / total } else { 0.0 };
    let verdict = if rel >= 0.15 {
        "wear"
    } else if rel <= -0.15 {
        "keep"
    } else {
        "mixed"
    };
    Some(Comparison { worn_name, verdict, diffs: diffs.into_iter().map(|d| d.1).collect() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boots(name: &str, mods: &str) -> String {
        format!("Item Class: Boots\nRarity: Rare\n{name}\nDragonscale Boots\n--------\nItem Level: 80\n--------\n{mods}\n")
    }

    #[test]
    fn weapon_dps_splits_the_damage_and_knows_quality() {
        let bow = |q: &str| {
            format!("Item Class: Bows\nRarity: Rare\nA\nShortbow\n--------\n{q}Physical Damage: 100-140 (augmented)\nElemental Damage: 10-20 (fire), 5-15 (cold)\nAttacks per Second: 1.50 (augmented)\n--------\nItem Level: 80\n")
        };
        let d = weapon_dps(&bow("")).unwrap();
        assert_eq!((d.total, d.physical, d.elemental, d.chaos), (217.5, 180.0, 37.5, 0.0));
        assert!((d.at_quality_20.unwrap() - 253.5).abs() < 0.01);
        assert_eq!(weapon_dps(&bow("Quality: +20% (augmented)\n")).unwrap().at_quality_20, None);
        assert_eq!(weapon_dps(&boots("X", "+5 to maximum Life")), None);
    }

    #[test]
    fn better_boots_are_worn_and_worse_ones_kept() {
        let worn = boots("Old Track", "10% increased Movement Speed\n+20% to Fire Resistance");
        let new = boots("Gale Track", "30% increased Movement Speed\n+40% to Fire Resistance\n+60 to maximum Life");
        let c = compare(&new, &worn).unwrap();
        assert_eq!((c.verdict, c.worn_name.as_str()), ("wear", "Old Track"));
        assert_eq!(c.diffs.len(), 3);
        assert!(c.diffs.iter().all(|d| d.better));
        assert_eq!(compare(&worn, &new).unwrap().verdict, "keep");
        assert_eq!(compare(&new, &new).unwrap().verdict, "same");
    }

    #[test]
    fn a_gain_against_a_loss_is_mixed_and_the_gain_comes_first() {
        let worn = boots("Old", "+40% to Cold Resistance");
        let new = boots("New", "+40% to Fire Resistance");
        let c = compare(&new, &worn).unwrap();
        assert_eq!(c.verdict, "mixed");
        assert_eq!(c.diffs[0].stat, "+#% to Fire Resistance");
        assert!(c.diffs[0].better && !c.diffs[1].better);
    }

    #[test]
    fn shared_resistances_and_advanced_ranges_are_read() {
        let worn = boots("Old", "+10% to all Elemental Resistances");
        let new = boots(
            "New",
            "{ Suffix Modifier \"of X\" (Tier: 2) }\n+25(20-30)% to Fire and Cold Resistances\n-10(5-10)% to Lightning Resistance",
        );
        let d = compare(&new, &worn).unwrap().diffs;
        let get = |s: &str| d.iter().find(|x| x.stat == format!("+#% to {s} Resistance")).map(|x| (x.worn, x.new));
        assert_eq!(get("Fire"), Some((10.0, 25.0)));
        assert_eq!(get("Cold"), Some((10.0, 25.0)));
        assert_eq!(get("Lightning"), Some((10.0, -10.0)));
    }

    #[test]
    fn a_weapon_is_compared_by_its_dps_not_its_local_mods() {
        let bow = |d: &str, aps: &str| {
            format!("Item Class: Bows\nRarity: Rare\nB\nWarmonger Bow\n--------\nPhysical Damage: {d} (augmented)\nFire Damage: 10-20 (augmented)\nCritical Hit Chance: 5.00%\nAttacks per Second: {aps}\n--------\nItem Level: 80\n--------\n50% increased Physical Damage\nAdds 10 to 20 Fire Damage\n")
        };
        let c = compare(&bow("100-200", "1.20"), &bow("50-100", "1.20")).unwrap();
        assert_eq!(c.verdict, "wear");
        assert_eq!(c.diffs.len(), 1);
        assert_eq!(c.diffs[0].stat, WEAPON_DPS);
        assert!((c.diffs[0].new - 165.0 * 1.2).abs() < 1e-6);
    }

    #[test]
    fn only_gear_is_wearable() {
        assert!(is_wearable(&parser::parse(&boots("A", "+1 to maximum Life")).unwrap()));
        let way = "Item Class: Waystones\nRarity: Rare\nX\nWaystone (Tier 15)\n--------\nItem Level: 81\n--------\n-9% maximum Player Resistances\n";
        assert!(!is_wearable(&parser::parse(way).unwrap()));
    }
}
