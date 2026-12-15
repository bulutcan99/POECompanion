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
            if let Some(b) = &r.base {
                query["type"] = json!(b);
            }
            let mut filters: Vec<Value> = Vec::new();
            for m in &r.mods {
                if m.relevance == Relevance::Other && m.grade.is_none_or(|g| g != crate::craft::Grade::Great) {
                    continue;
                }
                let line = m.text.lines().next().unwrap_or("");
                if let Some((id, v)) = ts.lookup(line, local_class(&class)) {
                    let mut f = json!({ "id": id, "disabled": false });
                    if let Some(v) = v {
                        f["value"] = json!({ "min": (v * 0.85).floor() });
                    }
                    filters.push(f);
                }
            }
            if !filters.is_empty() {
                query["stats"] = json!([{ "type": "and", "filters": filters }]);
            }
            query["filters"] = json!({ "type_filters": { "filters": { "rarity": { "option": "nonunique" } } } });
        }
        _ => {
            query["type"] = json!(item.name);
        }
    }
    let q = json!({ "query": query, "sort": { "price": "asc" } });
    let encoded = urlencode(&q.to_string());
    Some(format!("https://www.pathofexile.com/trade2/search/poe2/{}?q={}", urlencode(league), encoded))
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
    fn url_is_encoded() {
        let u = urlencode("Conquerors of Wraeclast");
        assert_eq!(u, "Conquerors%20of%20Wraeclast");
    }
}
