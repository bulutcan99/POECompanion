//! Built-in guides for new players (farming, endgame, leveling, loot), researched from sourced PoE2 1.0 material
//! and kept as JSON in `data/guides/`. Every human text is `{ "tr": …, "en": … }`; the UI renders the JSON as it
//! is, and the assistant searches it through `search`.

use serde_json::{json, Value};

pub const TOPICS: &[&str] = &["farming", "endgame", "leveling", "loot"];

const FARMING: &str = include_str!("../../../data/guides/farming.json");
const ENDGAME: &str = include_str!("../../../data/guides/endgame.json");
const LEVELING: &str = include_str!("../../../data/guides/leveling.json");
const LOOT: &str = include_str!("../../../data/guides/loot.json");

pub struct Guides {
    pub topics: Vec<(String, Value)>,
    /// Every link the guides cite; only these (and the app's fixed allowlist) may be opened.
    urls: std::collections::HashSet<String>,
}

impl Guides {
    pub fn load() -> Result<Self, String> {
        let mut topics = Vec::new();
        for (name, raw) in [("farming", FARMING), ("endgame", ENDGAME), ("leveling", LEVELING), ("loot", LOOT)] {
            let v: Value = serde_json::from_str(raw).map_err(|e| format!("data/guides/{name}.json: {e}"))?;
            topics.push((name.to_string(), v));
        }
        let mut urls = std::collections::HashSet::new();
        for (_, v) in &topics {
            collect_urls(v, &mut urls);
        }
        Ok(Self { topics, urls })
    }

    pub fn get(&self, topic: &str) -> Option<&Value> {
        self.topics.iter().find(|(t, _)| t == topic).map(|(_, v)| v)
    }

    /// Every searchable entry: (topic, section, entry). Sections are the topic object's array fields.
    fn entries(&self) -> impl Iterator<Item = (&str, &str, &Value)> {
        self.topics.iter().flat_map(|(t, v)| {
            v.as_object()
                .into_iter()
                .flatten()
                .filter_map(|(k, arr)| arr.as_array().map(|a| (k, a)))
                .flat_map(move |(k, a)| a.iter().map(move |e| (t.as_str(), k.as_str(), e)))
        })
    }

    /// Simple keyword search over both languages; best matches first.
    pub fn search(&self, query: &str, limit: usize) -> Vec<Value> {
        let words: Vec<String> =
            query.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 2).map(String::from).collect();
        if words.is_empty() {
            return Vec::new();
        }
        let mut hits: Vec<(usize, Value)> = self
            .entries()
            .filter_map(|(topic, section, e)| {
                let text = flatten(e).to_lowercase();
                let score: usize = words.iter().map(|w| text.matches(w.as_str()).count().min(3)).sum();
                (score > 0).then(|| (score, json!({ "topic": topic, "section": section, "entry": e })))
            })
            .collect();
        hits.sort_by_key(|h| std::cmp::Reverse(h.0));
        hits.into_iter().take(limit).map(|(_, v)| v).collect()
    }

    pub fn has_url(&self, url: &str) -> bool {
        self.urls.contains(url)
    }

    /// Entries in all guides, for the stats line and tests.
    pub fn count(&self) -> usize {
        self.entries().count()
    }
}

fn collect_urls(v: &Value, out: &mut std::collections::HashSet<String>) {
    match v {
        Value::Object(o) => {
            if let Some(Value::String(u)) = o.get("url") {
                out.insert(u.clone());
            }
            o.values().for_each(|c| collect_urls(c, out));
        }
        Value::Array(a) => a.iter().for_each(|c| collect_urls(c, out)),
        _ => {}
    }
}

fn flatten(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().map(flatten).collect::<Vec<_>>().join(" "),
        Value::Object(o) => o.values().map(flatten).collect::<Vec<_>>().join(" "),
        other => other.to_string(),
    }
}

/// Every `{tr, en}` pair in a guide must have both languages; returns the paths that don't.
pub fn missing_translations(v: &Value, path: &str, out: &mut Vec<String>) {
    match v {
        Value::Object(o) => {
            let has_tr = o.get("tr").is_some_and(|s| s.as_str().is_some_and(|s| !s.trim().is_empty()));
            let has_en = o.get("en").is_some_and(|s| s.as_str().is_some_and(|s| !s.trim().is_empty()));
            if (o.contains_key("tr") || o.contains_key("en")) && !(has_tr && has_en) {
                out.push(path.to_string());
            }
            for (k, c) in o {
                missing_translations(c, &format!("{path}.{k}"), out);
            }
        }
        Value::Array(a) => {
            for (i, c) in a.iter().enumerate() {
                missing_translations(c, &format!("{path}[{i}]"), out);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guides_load_and_are_bilingual() {
        let g = Guides::load().unwrap();
        assert_eq!(g.topics.len(), 4);
        assert!(g.count() > 40, "only {} guide entries", g.count());
        let mut bad = Vec::new();
        for (t, v) in &g.topics {
            missing_translations(v, t, &mut bad);
        }
        assert!(bad.is_empty(), "missing tr/en: {bad:?}");
    }

    #[test]
    fn every_source_is_a_link() {
        let g = Guides::load().unwrap();
        let text = serde_json::to_string(&g.topics.iter().map(|(_, v)| v).collect::<Vec<_>>()).unwrap();
        let v: Value = serde_json::from_str(&text).unwrap();
        fn walk(v: &Value, bad: &mut Vec<String>) {
            match v {
                Value::Object(o) => {
                    if let Some(Value::String(u)) = o.get("url") {
                        if !u.starts_with("https://") {
                            bad.push(u.clone());
                        }
                    }
                    o.values().for_each(|c| walk(c, bad));
                }
                Value::Array(a) => a.iter().for_each(|c| walk(c, bad)),
                _ => {}
            }
        }
        let mut bad = Vec::new();
        walk(&v, &mut bad);
        assert!(bad.is_empty(), "non-https urls: {bad:?}");
    }

    #[test]
    fn search_finds_by_either_language() {
        let g = Guides::load().unwrap();
        assert!(!g.search("resistance", 5).is_empty());
        assert!(g.search("", 5).is_empty());
    }
}
