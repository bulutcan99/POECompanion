//! Duzenlenebilir veri: donusum tarifleri ve mekanik tier kurallari.
//! Varsayilanlar exe'ye gomulur. Kullanici config klasorune ayni adla dosya koyarsa o kullanilir.

use crate::prices::PriceDb;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::path::Path;

const DEFAULT_RECIPES: &str = include_str!("../../../data/recipes.json");
const DEFAULT_MECHANICS: &str = include_str!("../../../data/mechanics.json");
const DEFAULT_FAMILIES: &str = include_str!("../../../data/recipe_families.json");

fn one() -> f64 {
    1.0
}

fn three() -> f64 {
    3.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Qty {
    pub item: String,
    pub qty: f64,
    #[serde(default = "one")]
    pub chance: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recipe {
    pub id: String,
    pub name: String,
    pub inputs: Vec<Qty>,
    pub outputs: Vec<Qty>,
    #[serde(default)]
    pub how: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub verified: bool,
    #[serde(default)]
    pub source: String,
}

/// Bir kalip tarif ailesi: canli fiyat listesindeki isimlere uygulanip somut tariflere acilir.
/// - upgrade: `qty` x `from` -> 1 x `to` (`{x}` ayni isim parcasi)
/// - ladder:  `steps` sirasinda her basamak icin `qty` x onceki -> 1 x sonraki
/// - random:  `qty` x `from` -> `pool`'dan esit olasilikla 1 item
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Family {
    pub id: String,
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub input: Option<String>,
    #[serde(default)]
    pub to: Option<String>,
    #[serde(default)]
    pub pool: Option<String>,
    #[serde(default)]
    pub steps: Vec<String>,
    #[serde(default)]
    pub exclude: Vec<String>,
    #[serde(default = "three")]
    pub qty: f64,
    #[serde(default)]
    pub how: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub verified: bool,
    #[serde(default)]
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    #[serde(rename = "match")]
    pub pattern: String,
    #[serde(default)]
    pub tier: Option<String>,
    #[serde(default)]
    pub rank: Option<i32>,
    #[serde(default)]
    pub note: Option<String>,
    /// Bos ise mekanigin `verified` degeri gecerlidir.
    #[serde(default)]
    pub verified: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mechanic {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub ninja_types: Vec<String>,
    #[serde(default)]
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub verified: bool,
    #[serde(default)]
    pub source: String,
}

fn load<T: DeserializeOwned>(default: &str, override_file: Option<&Path>) -> (T, Option<String>) {
    if let Some(p) = override_file.filter(|p| p.exists()) {
        match std::fs::read_to_string(p).map_err(|e| e.to_string()).and_then(|s| serde_json::from_str(&s).map_err(|e| e.to_string())) {
            Ok(v) => return (v, None),
            Err(e) => {
                let msg = format!("{} okunamadi, varsayilan kullaniliyor: {e}", p.display());
                return (serde_json::from_str(default).expect("gomulu veri gecersiz"), Some(msg));
            }
        }
    }
    (serde_json::from_str(default).expect("gomulu veri gecersiz"), None)
}

pub fn load_recipes(override_dir: Option<&Path>) -> (Vec<Recipe>, Option<String>) {
    load(DEFAULT_RECIPES, override_dir.map(|d| d.join("recipes.json")).as_deref())
}

pub fn load_mechanics(override_dir: Option<&Path>) -> (Vec<Mechanic>, Option<String>) {
    load(DEFAULT_MECHANICS, override_dir.map(|d| d.join("mechanics.json")).as_deref())
}

pub fn load_families(override_dir: Option<&Path>) -> (Vec<Family>, Option<String>) {
    load(DEFAULT_FAMILIES, override_dir.map(|d| d.join("recipe_families.json")).as_deref())
}

/// `Lesser Essence of {x}` kalibina uyan isimden `{x}` parcasini cikarir.
fn capture(pattern: &str, name: &str) -> Option<String> {
    let (pre, post) = pattern.split_once("{x}")?;
    let l = name.to_lowercase();
    let (p, s) = (pre.to_lowercase(), post.to_lowercase());
    if l.len() != name.len() || l.len() <= p.len() + s.len() || !l.starts_with(&p) || !l.ends_with(&s) {
        return None;
    }
    Some(name[pre.len()..name.len() - post.len()].to_string())
}

fn family_recipe(f: &Family, id: String, name: String, inputs: Vec<Qty>, outputs: Vec<Qty>) -> Recipe {
    Recipe { id, name, inputs, outputs, how: f.how.clone(), note: f.note.clone(), verified: f.verified, source: f.source.clone() }
}

/// Kalip aileleri, fiyat listesindeki gercek isimlerle somut tariflere acar.
pub fn expand_families(families: &[Family], db: &PriceDb) -> Vec<Recipe> {
    let mut names: Vec<&str> = db.entries.values().map(|e| e.name.as_str()).collect();
    names.sort_unstable();
    let mut out = Vec::new();
    for f in families {
        let excluded = |n: &str| f.exclude.iter().any(|p| glob_match(p, n));
        let from = f.from.as_deref().or(f.input.as_deref());
        match f.kind.as_str() {
            "upgrade" => {
                let (Some(from), Some(to)) = (from, f.to.as_deref()) else { continue };
                for n in names.iter().filter(|n| !excluded(n)) {
                    let Some(x) = capture(from, n) else { continue };
                    let Some(target) = db.get(&to.replace("{x}", &x)) else { continue };
                    out.push(family_recipe(
                        f,
                        format!("{}:{}", f.id, x),
                        format!("{}× {} → {}", f.qty, n, target.name),
                        vec![Qty { item: n.to_string(), qty: f.qty, chance: 1.0 }],
                        vec![Qty { item: target.name.clone(), qty: 1.0, chance: 1.0 }],
                    ));
                }
            }
            "ladder" => {
                for w in f.steps.windows(2) {
                    out.push(family_recipe(
                        f,
                        format!("{}:{}", f.id, w[0]),
                        format!("{}× {} → {}", f.qty, w[0], w[1]),
                        vec![Qty { item: w[0].clone(), qty: f.qty, chance: 1.0 }],
                        vec![Qty { item: w[1].clone(), qty: 1.0, chance: 1.0 }],
                    ));
                }
            }
            "random" => {
                let (Some(from), Some(pool)) = (from, f.pool.as_deref()) else { continue };
                let pool_items: Vec<&str> = names.iter().copied().filter(|n| glob_match(pool, n) && !excluded(n)).collect();
                if pool_items.is_empty() {
                    continue;
                }
                let chance = 1.0 / pool_items.len() as f64;
                let outputs: Vec<Qty> = pool_items.iter().map(|n| Qty { item: n.to_string(), qty: 1.0, chance }).collect();
                for n in names.iter().filter(|n| !excluded(n)) {
                    let Some(x) = capture(from, n) else { continue };
                    out.push(family_recipe(
                        f,
                        format!("{}:{}", f.id, x),
                        format!("{}× {} → rastgele ({} olasılık)", f.qty, n, pool_items.len()),
                        vec![Qty { item: n.to_string(), qty: f.qty, chance: 1.0 }],
                        outputs.clone(),
                    ));
                }
            }
            _ => {}
        }
    }
    out
}

/// Elle yazilmis tarifler + fiyat listesinden acilmis aile tarifleri.
pub fn all_recipes(recipes: &[Recipe], families: &[Family], db: &PriceDb) -> Vec<Recipe> {
    let mut v = recipes.to_vec();
    v.extend(expand_families(families, db));
    v
}

/// Buyuk/kucuk harf duyarsiz, `*` joker destekli eslesme.
pub fn glob_match(pattern: &str, name: &str) -> bool {
    let p = pattern.to_lowercase();
    let s = name.to_lowercase();
    let parts: Vec<&str> = p.split('*').collect();
    if parts.len() == 1 {
        return p == s;
    }
    let mut pos = 0usize;
    let last = parts.len() - 1;
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() {
            continue;
        }
        if i == 0 {
            if !s.starts_with(part) {
                return false;
            }
            pos = part.len();
        } else if i == last {
            return s.len() >= pos + part.len() && s.ends_with(part);
        } else {
            match s[pos..].find(part) {
                Some(k) => pos += k + part.len(),
                None => return false,
            }
        }
    }
    true
}

/// Canli fiyata gore deger kademesi (Exalted cinsinden).
pub fn value_tier(ex: Option<f64>) -> &'static str {
    match ex {
        Some(v) if v >= 500.0 => "S",
        Some(v) if v >= 100.0 => "A",
        Some(v) if v >= 20.0 => "B",
        Some(v) if v >= 3.0 => "C",
        Some(_) => "D",
        None => "?",
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Classification {
    pub tier: Option<String>,
    pub rank: Option<i32>,
    pub notes: Vec<String>,
    /// Eslesen tum kurallar dogrulanmis mi.
    pub verified: bool,
}

pub fn classify(m: &Mechanic, name: &str) -> Classification {
    let mut c = Classification { tier: None, rank: None, notes: Vec::new(), verified: true };
    for r in m.rules.iter().filter(|r| glob_match(&r.pattern, name)) {
        // Tier tasiyan kural yalnizca ilk eslesen ise uygulanir; sonrakiler yedek kuraldir ve notlari da atlanir.
        if r.tier.is_some() {
            if c.tier.is_some() {
                continue;
            }
            c.tier = r.tier.clone();
            c.rank = r.rank;
        }
        if let Some(n) = &r.note {
            c.notes.push(n.clone());
        }
        if !r.verified.unwrap_or(m.verified) {
            c.verified = false;
        }
    }
    c
}

pub fn mechanic_for_category<'a>(ms: &'a [Mechanic], category: &str) -> Option<&'a Mechanic> {
    ms.iter().find(|m| m.ninja_types.iter().any(|t| t == category))
}

#[derive(Debug, Clone, Serialize)]
pub struct MechanicItem {
    pub name: String,
    pub ex: f64,
    pub value_tier: &'static str,
    pub tier: Option<String>,
    pub rank: Option<i32>,
    pub notes: Vec<String>,
    pub verified: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MechanicView {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub verified: bool,
    pub source: String,
    pub items: Vec<MechanicItem>,
}

pub fn build_views(ms: &[Mechanic], db: &PriceDb) -> Vec<MechanicView> {
    ms.iter()
        .map(|m| {
            let mut items: Vec<MechanicItem> = m
                .ninja_types
                .iter()
                .flat_map(|t| db.by_category(t))
                .map(|e| {
                    let c = classify(m, &e.name);
                    MechanicItem {
                        name: e.name.clone(),
                        ex: e.ex,
                        value_tier: value_tier(Some(e.ex)),
                        tier: c.tier,
                        rank: c.rank,
                        notes: c.notes,
                        verified: c.verified,
                    }
                })
                .collect();
            items.sort_by(|a, b| b.ex.partial_cmp(&a.ex).unwrap_or(std::cmp::Ordering::Equal));
            MechanicView {
                id: m.id.clone(),
                name: m.name.clone(),
                summary: m.summary.clone(),
                verified: m.verified,
                source: m.source.clone(),
                items,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glob() {
        assert!(glob_match("Gnawed *", "Gnawed Jawbone"));
        assert!(glob_match("* Jawbone", "Ancient jawbone"));
        assert!(glob_match("*'s Gaze", "Amanamu's Gaze"));
        assert!(glob_match("Omen of *", "Omen of Light"));
        assert!(glob_match("Liquid Envy", "liquid envy"));
        assert!(!glob_match("Liquid Envy", "Ancient Liquid Envy"));
        assert!(!glob_match("Gnawed *", "Preserved Rib"));
        assert!(glob_match("Thaumaturgic Flux*", "Thaumaturgic Flux (Level 20)"));
    }

    #[test]
    fn default_data_parses_and_classifies() {
        let (ms, err) = load_mechanics(None);
        assert!(err.is_none());
        let (rs, _) = load_recipes(None);
        assert!(!rs.is_empty());
        let abyss = ms.iter().find(|m| m.id == "abyss").unwrap();
        let c = classify(abyss, "Ancient Jawbone");
        assert_eq!(c.tier.as_deref(), Some("Yüksek (Ancient)"));
        assert_eq!(c.notes.len(), 2);
        let delirium = ms.iter().find(|m| m.id == "delirium").unwrap();
        assert_eq!(classify(delirium, "Ancient Liquid Envy").tier.as_deref(), Some("Ancient (Time-Lost)"));
        assert_eq!(classify(delirium, "Liquid Envy").rank, Some(5));
        assert!(classify(delirium, "Liquid Envy").verified);
        let ritual = ms.iter().find(|m| m.id == "ritual").unwrap();
        assert!(!classify(ritual, "Omen of Nonexistent").verified);
        assert!(classify(ritual, "Omen of Light").verified);
        let (fs, err) = load_families(None);
        assert!(err.is_none());
        assert!(!fs.is_empty());
    }

    #[test]
    fn families_expand_against_prices() {
        let mut db = PriceDb::default();
        for (n, ex) in [
            ("Lesser Essence of Ice", 1.0),
            ("Essence of Ice", 5.0),
            ("Greater Essence of Ice", 30.0),
            ("Greater Essence of Flames", 10.0),
            ("Lesser Glacial Rune", 1.0),
            ("Glacial Rune", 4.0),
            ("Xoph's Catalyst", 2.0),
            ("Tul's Catalyst", 6.0),
            ("Refined Xoph's Catalyst", 50.0),
        ] {
            db.insert(n, "x", ex);
        }
        let (fs, _) = load_families(None);
        let rs = expand_families(&fs, &db);
        let has = |input: &str, out: &str| rs.iter().any(|r| r.inputs[0].item == input && r.outputs.iter().any(|o| o.item == out));
        // 3 of the same essence -> 1 random essence of that tier (maxroll), not the next tier
        assert!(has("Lesser Essence of Ice", "Lesser Essence of Ice"));
        assert!(!has("Lesser Essence of Ice", "Essence of Ice"));
        assert!(has("Essence of Ice", "Essence of Ice"));
        assert!(!has("Essence of Ice", "Greater Essence of Ice"));
        assert!(has("Lesser Glacial Rune", "Glacial Rune"));
        assert!(has("Diluted Liquid Ire", "Diluted Liquid Guilt"));
        // Normal catalyst havuzu Refined'i icermez.
        let cat = rs.iter().find(|r| r.inputs[0].item == "Xoph's Catalyst").unwrap();
        assert_eq!(cat.outputs.len(), 2);
        assert!((cat.outputs[0].chance - 0.5).abs() < 1e-9);
        // Greater -> rastgele Greater
        assert!(rs.iter().any(|r| r.inputs[0].item == "Greater Essence of Ice" && r.outputs.len() == 2));
        // "Essence of" kalibi "Lesser Essence of" ile karismamali.
        assert!(!rs.iter().any(|r| r.inputs[0].item == "Lesser Essence of Ice" && r.outputs[0].item.starts_with("Greater")));
    }
}

#[cfg(test)]
mod live {
    use super::*;

    /// cargo test live_families -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_families() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let db = rt.block_on(crate::prices::fetch_all(None)).unwrap();
        let (fs, _) = load_families(None);
        let (rs, _) = load_recipes(None);
        let all = all_recipes(&rs, &fs, &db);
        let top = crate::advisor::opportunities(&all, &db);
        println!("tarif: {}", top.len());
        for r in top.iter().take(12) {
            println!("{:>8.1} ex  {}", r.profit_ex.unwrap_or(f64::NAN), r.name);
        }
    }
}
