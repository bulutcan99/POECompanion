//! poe.ninja PoE2 exchange fiyatlari. Tum degerler Exalted Orb cinsinden saklanir.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const BASE: &str = "https://poe.ninja/poe2/api";
const USER_AGENT: &str = "exile-rehber/0.1 (desktop overlay)";

/// poe.ninja exchange kategorileri.
pub const CATEGORIES: &[&str] = &[
    "Currency",
    "Forgemarks",
    "Fragments",
    "Abyss",
    "Essences",
    "Breach",
    "Delirium",
    "Ritual",
    "Runes",
    "SoulCores",
    "Idols",
    "UncutGems",
    "LineageSupportGems",
    "Expedition",
    "Verisium",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PriceEntry {
    pub name: String,
    pub category: String,
    pub ex: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PriceDb {
    pub league: String,
    pub updated_unix: u64,
    pub divine_in_ex: f64,
    pub entries: HashMap<String, PriceEntry>,
}

impl PriceDb {
    pub fn get(&self, name: &str) -> Option<&PriceEntry> {
        self.entries.get(&name.to_lowercase())
    }
    pub fn ex(&self, name: &str) -> Option<f64> {
        self.get(name).map(|e| e.ex)
    }
    pub fn by_category<'a>(&'a self, cat: &'a str) -> impl Iterator<Item = &'a PriceEntry> + 'a {
        self.entries.values().filter(move |e| e.category == cat)
    }
    pub fn insert(&mut self, name: &str, category: &str, ex: f64) {
        self.entries.insert(
            name.to_lowercase(),
            PriceEntry { name: name.to_string(), category: category.to_string(), ex },
        );
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PriceStatus {
    pub league: String,
    pub updated_unix: u64,
    pub count: usize,
    pub divine_in_ex: f64,
    pub error: Option<String>,
}

impl PriceStatus {
    pub fn from_db(db: &PriceDb, error: Option<String>) -> Self {
        Self {
            league: db.league.clone(),
            updated_unix: db.updated_unix,
            count: db.entries.len(),
            divine_in_ex: db.divine_in_ex,
            error,
        }
    }
}

#[derive(Deserialize)]
struct IndexState {
    #[serde(rename = "economyLeagues")]
    economy_leagues: Vec<LeagueRef>,
}

#[derive(Deserialize)]
struct LeagueRef {
    name: String,
    #[serde(default)]
    hardcore: bool,
    #[serde(default)]
    indexed: bool,
}

#[derive(Deserialize)]
struct Overview {
    core: Core,
    lines: Vec<Line>,
    items: Vec<ItemRef>,
}

#[derive(Deserialize)]
struct Core {
    rates: HashMap<String, f64>,
    primary: String,
}

#[derive(Deserialize)]
struct Line {
    id: String,
    #[serde(rename = "primaryValue")]
    primary_value: Option<f64>,
}

#[derive(Deserialize)]
struct ItemRef {
    id: String,
    name: String,
}

fn now_unix() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

async fn get_json<T: for<'de> Deserialize<'de>>(req: reqwest::RequestBuilder) -> Result<T, String> {
    req.send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.to_string())?
        .json::<T>()
        .await
        .map_err(|e| e.to_string())
}

fn merge(db: &mut PriceDb, category: &str, ov: Overview) {
    let ex_per_primary = if ov.core.primary == "exalted" {
        1.0
    } else {
        ov.core.rates.get("exalted").copied().unwrap_or(0.0)
    };
    if ov.core.primary == "divine" && ex_per_primary > 0.0 {
        db.divine_in_ex = ex_per_primary;
    }
    let names: HashMap<&str, &str> = ov.items.iter().map(|i| (i.id.as_str(), i.name.as_str())).collect();
    for line in &ov.lines {
        if let (Some(v), Some(name)) = (line.primary_value, names.get(line.id.as_str())) {
            db.insert(name, category, v * ex_per_primary);
        }
    }
}

/// poe.ninja'nin fiyat topladigi ligler (ayarlar ekrani icin).
pub async fn leagues() -> Result<Vec<String>, String> {
    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;
    let idx: IndexState = get_json(client.get(format!("{BASE}/data/index-state"))).await?;
    Ok(idx.economy_leagues.into_iter().map(|l| l.name).collect())
}

/// Aktif (softcore) ligi bulur ve tum kategorileri paralel ceker.
pub async fn fetch_all(league_override: Option<String>) -> Result<PriceDb, String> {
    let client = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;

    let league = match league_override {
        Some(l) => l,
        None => {
            let idx: IndexState = get_json(client.get(format!("{BASE}/data/index-state"))).await?;
            idx.economy_leagues
                .iter()
                .find(|l| !l.hardcore && l.indexed)
                .or_else(|| idx.economy_leagues.first())
                .map(|l| l.name.clone())
                .ok_or("poe.ninja aktif lig listesi bos")?
        }
    };

    let url = format!("{BASE}/economy/exchange/current/overview");
    let requests = CATEGORIES.iter().map(|cat| {
        let req = client.get(&url).query(&[("league", league.as_str()), ("type", cat)]);
        async move { (*cat, get_json::<Overview>(req).await) }
    });
    let results = futures::future::join_all(requests).await;

    let mut db = PriceDb { league, updated_unix: now_unix(), ..Default::default() };
    let mut errors = Vec::new();
    for (cat, res) in results {
        match res {
            Ok(ov) => merge(&mut db, cat, ov),
            Err(e) => errors.push(format!("{cat}: {e}")),
        }
    }
    if db.entries.is_empty() {
        return Err(format!("Fiyat alinamadi: {}", errors.join("; ")));
    }
    Ok(db)
}

pub fn load_cache(path: &Path) -> Option<PriceDb> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

pub fn save_cache(path: &Path, db: &PriceDb) -> Result<(), String> {
    let s = serde_json::to_string(db).map_err(|e| e.to_string())?;
    std::fs::write(path, s).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ag gerektirir: `cargo test -- --ignored live_fetch`
    #[test]
    #[ignore]
    fn live_fetch() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let db = rt.block_on(fetch_all(None)).unwrap();
        println!("lig={} kayit={} divine={:.1}ex", db.league, db.entries.len(), db.divine_in_ex);
        assert!(db.entries.len() > 100);
        let ex = db.ex("Exalted Orb").unwrap();
        assert!((ex - 1.0).abs() < 0.05, "exalted ~1ex olmali, {ex}");
        assert!(db.ex("Divine Orb").unwrap() > 10.0);
    }
}
