//! Resmi trade sitesinde (tarayicida) filtrelenmis arama acan URL'yi kurar.
//! Uygulama trade API'sine istek ATMAZ; yalnizca kullanicinin tarayicisinda acilacak bir link uretir.

use crate::craft::{CraftReport, Relevance};
use crate::moddb::shape;
use crate::parser::{ParsedItem, Rarity};
use serde_json::{json, Value};
use std::collections::HashMap;

const TRADE_STATS: &str = include_str!("../../../data/trade_stats.json");

pub struct TradeStats {
    /// normallestirilmis metin kalibi -> (genel stat, yerel "(Local)" stat)
    by_shape: HashMap<String, (Option<String>, Option<String>)>,
}

fn norm(s: &str) -> (String, bool) {
    let (sh, _) = shape(s);
    let local = sh.ends_with("(local)");
    let sh = sh.trim_end_matches("(local)").trim().replace("+#", "#");
    (sh, local)
}

impl TradeStats {
    pub fn load() -> Result<Self, String> {
        let rows: Vec<(String, String)> = serde_json::from_str(TRADE_STATS).map_err(|e| format!("trade_stats.json: {e}"))?;
        let mut by_shape: HashMap<String, (Option<String>, Option<String>)> = HashMap::new();
        for (text, id) in rows {
            let (sh, local) = norm(&text);
            let e = by_shape.entry(sh).or_default();
            let slot = if local { &mut e.1 } else { &mut e.0 };
            if slot.is_none() {
                *slot = Some(id);
            }
        }
        Ok(Self { by_shape })
    }

    /// Bir mod satiri icin trade stat id'si ve min deger.
    fn lookup(&self, line: &str, prefer_local: bool) -> Option<(String, Option<f64>)> {
        let (sh, _) = norm(line);
        let (g, l) = self.by_shape.get(&sh)?;
        let id = if prefer_local { l.clone().or(g.clone()) } else { g.clone().or(l.clone()) }?;
        let vals = shape(line).1;
        let v = match vals.len() {
            0 => None,
            1 => Some(vals[0][0]),
            // "Adds # to #": ortalama
            _ => Some(vals.iter().map(|r| r[0]).sum::<f64>() / vals.len() as f64),
        };
        Some((format!("explicit.{id}"), v))
    }
}

/// Elemental and chaos resistance a mod line gives (all-elemental counts three times, two-element lines twice), for
/// the trade site's pseudo totals: an item with the same total spread over other resistance mods matches too.
fn resist_parts(line: &str) -> Option<(f64, f64)> {
    let v = *shape(line).1.first()?.first()?;
    let l = line.to_lowercase();
    if !l.ends_with("resistance") && !l.ends_with("resistances") || l.contains("enemies") || l.contains("maximum") {
        return None;
    }
    let elems = ["fire", "cold", "lightning"].iter().filter(|e| l.contains(*e)).count() as f64;
    if l.contains("all elemental") {
        Some((3.0 * v, 0.0))
    } else if l.contains("chaos") && elems == 0.0 {
        Some((0.0, v))
    } else if elems > 0.0 && !l.contains("chaos") {
        Some((elems * v, 0.0))
    } else {
        None
    }
}

fn local_class(class: &str) -> bool {
    !matches!(class, "Ring" | "Amulet" | "Belt" | "Jewel" | "Quiver")
}

/// Item icin trade arama URL'si. Rare'de hedefe uyan iyi modlar filtre olur (degerin %85'i min).
pub fn search_url(item: &ParsedItem, report: Option<&CraftReport>, league: &str, ts: &TradeStats) -> Option<String> {
    let mut query = json!({ "status": { "option": "online" } });
    match item.rarity {
        Rarity::Unique => {
            query["name"] = json!(item.name);
            query["type"] = json!(item.base_type);
        }
        Rarity::Rare | Rarity::Magic | Rarity::Normal => {
            let r = report?;
            let class = r.class.clone().unwrap_or_default();
            let lines: Vec<&str> = r
                .mods
                .iter()
                .filter(|m| m.relevance != Relevance::Other || m.grade == Some(crate::craft::Grade::Great))
                .map(|m| m.text.lines().next().unwrap_or(""))
                .collect();
            rare_query(&mut query, r.base.as_deref(), &class, &lines, ts);
        }
        _ => {
            query["type"] = json!(item.name);
        }
    }
    let q = json!({ "query": query, "sort": { "price": "asc" } });
    let encoded = urlencode(&q.to_string());
    Some(format!("https://www.pathofexile.com/trade2/search/poe2/{}?q={}", urlencode(league), encoded))
}

/// Trade search for a rare of this base with these mod lines (each at 85% of its value; resistances summed).
pub fn search_lines(base: &str, class: &str, lines: &[&str], league: &str, ts: &TradeStats) -> String {
    let mut query = json!({ "status": { "option": "online" } });
    rare_query(&mut query, Some(base), class, lines, ts);
    let q = json!({ "query": query, "sort": { "price": "asc" } });
    format!("https://www.pathofexile.com/trade2/search/poe2/{}?q={}", urlencode(league), urlencode(&q.to_string()))
}

/// A search for the item a craft starts from.
#[derive(Debug, Clone)]
pub struct StartSearch {
    /// Trade rarity option: "normal" | "magic" | "nonunique".
    pub rarity: &'static str,
    pub ilvl: u32,
    /// Rune sockets at least.
    pub sockets: Option<u32>,
    /// Mod lines with the lowest value to accept.
    pub stats: Vec<(String, Option<f64>)>,
    /// One of the stats is enough.
    pub any: bool,
    /// The stats must be fractured.
    pub fractured: bool,
}

/// Trade search for a starting item, never corrupted or mirrored. None when a mod line has no trade stat: the search
/// would show bases without it.
pub fn search_start(base: &str, class: &str, s: &StartSearch, league: &str, ts: &TradeStats) -> Option<String> {
    let mut query = json!({
        "status": { "option": "online" },
        "type": base,
        "filters": {
            "type_filters": { "filters": { "rarity": { "option": s.rarity }, "ilvl": { "min": s.ilvl } } },
            "misc_filters": { "filters": { "corrupted": { "option": "false" }, "mirrored": { "option": "false" } } }
        }
    });
    if let Some(n) = s.sockets {
        query["filters"]["equipment_filters"] = json!({ "filters": { "rune_sockets": { "min": n } } });
    }
    let mut filters = Vec::new();
    for (line, low) in &s.stats {
        let (id, _) = ts.lookup(line, local_class(class))?;
        let id = if s.fractured { id.replacen("explicit.", "fractured.", 1) } else { id };
        let mut f = json!({ "id": id, "disabled": false });
        if let Some(v) = low {
            f["value"] = json!({ "min": v });
        }
        filters.push(f);
    }
    if !filters.is_empty() {
        query["stats"] = if s.any {
            json!([{ "type": "count", "value": { "min": 1 }, "filters": filters }])
        } else {
            json!([{ "type": "and", "filters": filters }])
        };
    }
    let q = json!({ "query": query, "sort": { "price": "asc" } });
    Some(format!("https://www.pathofexile.com/trade2/search/poe2/{}?q={}", urlencode(league), urlencode(&q.to_string())))
}

fn rare_query(query: &mut Value, base: Option<&str>, class: &str, lines: &[&str], ts: &TradeStats) {
    if let Some(b) = base {
        query["type"] = json!(b);
    }
    let mut filters: Vec<Value> = Vec::new();
    let (mut ele, mut chaos) = (0.0, 0.0);
    for line in lines {
        if let Some((e, c)) = resist_parts(line) {
            ele += e;
            chaos += c;
            continue;
        }
        if let Some((id, v)) = ts.lookup(line, local_class(class)) {
            let mut f = json!({ "id": id, "disabled": false });
            if let Some(v) = v {
                f["value"] = json!({ "min": (v * 0.85).floor() });
            }
            filters.push(f);
        }
    }
    for (id, total) in [("pseudo.pseudo_total_elemental_resistance", ele), ("pseudo.pseudo_total_chaos_resistance", chaos)] {
        if total > 0.0 {
            filters.push(json!({ "id": id, "disabled": false, "value": { "min": (total * 0.85).floor() } }));
        }
    }
    if !filters.is_empty() {
        query["stats"] = json!([{ "type": "and", "filters": filters }]);
    }
    query["filters"] = json!({ "type_filters": { "filters": { "rarity": { "option": "nonunique" } } } });
}

fn urlencode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode(u: &str) -> String {
        let q = u.split("?q=").nth(1).unwrap();
        let mut dec = String::new();
        let b = q.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'%' {
                dec.push(u8::from_str_radix(&q[i + 1..i + 3], 16).unwrap() as char);
                i += 3;
            } else {
                dec.push(b[i] as char);
                i += 1;
            }
        }
        dec
    }

    /// The search of the two-socket glove video (white, 2 sockets, not corrupted), and a fractured start.
    #[test]
    fn start_search_filters() {
        let ts = TradeStats::load().unwrap();
        let mut s = StartSearch { rarity: "normal", ilvl: 75, sockets: Some(2), stats: vec![], any: false, fractured: false };
        let q: Value = serde_json::from_str(&decode(&search_start("Vaal Greaves", "Boots", &s, "Standard", &ts).unwrap())).unwrap();
        let f = &q["query"]["filters"];
        assert_eq!(f["type_filters"]["filters"]["rarity"]["option"], "normal");
        assert_eq!(f["type_filters"]["filters"]["ilvl"]["min"], 75);
        assert_eq!(f["equipment_filters"]["filters"]["rune_sockets"]["min"], 2);
        assert_eq!(f["misc_filters"]["filters"]["corrupted"]["option"], "false");
        s.stats = vec![("+150 to maximum Life".into(), Some(149.0))];
        s.fractured = true;
        let q: Value = serde_json::from_str(&decode(&search_start("Vaal Greaves", "Boots", &s, "Standard", &ts).unwrap())).unwrap();
        assert_eq!(q["query"]["stats"][0]["filters"][0]["id"], "fractured.stat_3299347043");
        assert_eq!(q["query"]["stats"][0]["filters"][0]["value"]["min"], 149.0);
        s.stats = vec![("no such mod".into(), None)];
        assert!(search_start("Vaal Greaves", "Boots", &s, "Standard", &ts).is_none());
    }

    #[test]
    fn maps_common_stats() {
        let ts = TradeStats::load().unwrap();
        assert_eq!(ts.lookup("+120 to maximum Life", false).unwrap().0, "explicit.stat_3299347043");
        assert_eq!(ts.lookup("+40% to Fire Resistance", false).unwrap().0, "explicit.stat_3372524247");
        let (id, v) = ts.lookup("35% increased Movement Speed", false).unwrap();
        assert_eq!(id, "explicit.stat_2250533757");
        assert_eq!(v, Some(35.0));
        assert!(ts.lookup("+3 to Level of all Spell Skills", false).is_some());
    }

    #[test]
    fn resistances_become_pseudo_totals() {
        assert_eq!(resist_parts("+40% to Fire Resistance"), Some((40.0, 0.0)));
        assert_eq!(resist_parts("+12% to all Elemental Resistances"), Some((36.0, 0.0)));
        assert_eq!(resist_parts("+15% to Fire and Cold Resistances"), Some((30.0, 0.0)));
        assert_eq!(resist_parts("+20% to Chaos Resistance"), Some((0.0, 20.0)));
        assert_eq!(resist_parts("+2% to Maximum Fire Resistance"), None);
        assert_eq!(resist_parts("+120 to maximum Life"), None);
        assert_eq!(resist_parts("Enemies in your Storms have -20% to all Elemental Resistances"), None);
    }

    #[test]
    fn recipe_search_filters_the_target_lines() {
        let ts = TradeStats::load().unwrap();
        let u = search_lines(
            "Vaal Greaves",
            "Boots",
            &["+150 to maximum Life", "35% increased Movement Speed", "+40% to Fire Resistance"],
            "Standard",
            &ts,
        );
        let dec = decode(&u);
        assert!(
            dec.contains("Vaal Greaves") && dec.contains("explicit.stat_2250533757") && dec.contains("pseudo_total_elemental_resistance"),
            "{dec}"
        );
    }

    #[test]
    fn url_is_encoded() {
        let u = urlencode("Conquerors of Wraeclast");
        assert_eq!(u, "Conquerors%20of%20Wraeclast");
    }
}
