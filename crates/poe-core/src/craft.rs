//! Craft motoru: item'in mevcut durumunu (moddb ile tanimlanmis modlar) okuyup
//! secilen hedefe (archetype) gore sonraki adimlari, isabet oranlarini ve maliyetleri cikarir.
//!
//! Olasiliklar mod agirliklarina dayanir: oyun dosyalarinda agirlik yok, bu yuzden Craft of Exile'in
//! topluluk olcumleri (data/weights.json, tools/coe-weights) kullanilir. Agirligi bilinmeyen base'lerde
//! "k/N aile" esit agirlik varsayimina duser ve arayuz bunu ayri etiketler.

use crate::moddb::{Base, ModDb, ModInfo};
pub mod recipe;
pub mod rework;
pub mod start;

use crate::parser::{ModSource, ParsedItem, Rarity};
use crate::prices::PriceDb;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

const ARCHETYPES: &str = include_str!("../../../data/archetypes.json");
const ESSENCES: &str = include_str!("../../../data/essences.json");
const ROUTES: &str = include_str!("../../../data/routes.json");

// ---------------------------------------------------------------- dil

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Tr,
    En,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct L {
    #[serde(default)]
    pub tr: String,
    #[serde(default)]
    pub en: String,
}

impl L {
    pub fn get(&self, lang: Lang) -> String {
        match lang {
            Lang::Tr if !self.tr.is_empty() => self.tr.clone(),
            _ if !self.en.is_empty() => self.en.clone(),
            _ => self.tr.clone(),
        }
    }
}

fn t(lang: Lang, tr: &str, en: &str) -> String {
    match lang {
        Lang::Tr => tr.to_string(),
        Lang::En => en.to_string(),
    }
}

// ---------------------------------------------------------------- bilgi dosyalari

#[derive(Debug, Clone, Deserialize)]
pub struct Archetype {
    pub id: String,
    pub classes: Vec<String>,
    pub name: L,
    pub core: Vec<String>,
    #[serde(default)]
    pub want: Vec<String>,
    #[serde(default)]
    pub note: Option<L>,
}

#[derive(Deserialize)]
struct ArchetypeFile {
    groups: HashMap<String, Vec<String>>,
    defence_families: Vec<String>,
    resist_families: Vec<String>,
    archetypes: Vec<Archetype>,
}

#[derive(Debug, Clone, Deserialize)]
struct EssenceSlot {
    classes: Vec<String>,
    #[serde(default)]
    normal: Option<String>,
    #[serde(default)]
    greater: Option<String>,
    #[serde(default)]
    family: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct PerfectSlot {
    classes: Vec<String>,
    text: String,
    #[serde(default)]
    family: Option<String>,
    #[serde(default)]
    affix: Option<String>,
    #[serde(default = "yes")]
    verified: bool,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
struct Essence {
    id: String,
    name: String,
    affix: String,
    family: Option<String>,
    slots: Vec<EssenceSlot>,
    #[serde(default)]
    perfect: Vec<PerfectSlot>,
}

#[derive(Debug, Clone, Deserialize)]
struct SpecialEssence {
    name: String,
    classes: Vec<String>,
    text: String,
    affix: String,
    family: Option<String>,
    /// the second line of a two-stat mod (Celestial and Transcendent Alloy)
    #[serde(default)]
    also: Option<String>,
}

#[derive(Deserialize)]
struct EssenceFile {
    essences: Vec<Essence>,
    special: Vec<SpecialEssence>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteUse {
    pub item: String,
    #[serde(default = "one")]
    pub qty: f64,
}

fn one() -> f64 {
    1.0
}

#[derive(Debug, Clone, Deserialize)]
pub struct RouteStep {
    pub stage: String,
    pub text: L,
    #[serde(default)]
    pub uses: Vec<RouteUse>,
    #[serde(default)]
    pub tries: Option<f64>,
    #[serde(default)]
    pub warn: Option<L>,
    #[serde(default)]
    pub league: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Route {
    pub id: String,
    pub classes: Vec<String>,
    #[serde(default)]
    pub archetypes: Vec<String>,
    pub budget: String,
    pub status: String,
    #[serde(default)]
    pub source: String,
    pub name: L,
    pub base: L,
    #[serde(default)]
    pub min_ilvl: Option<u32>,
    #[serde(default)]
    pub league: bool,
    pub steps: Vec<RouteStep>,
}

#[derive(Deserialize)]
struct RouteFile {
    routes: Vec<Route>,
}

pub struct Knowledge {
    groups: HashMap<String, Vec<String>>,
    defence: Vec<String>,
    resist: Vec<String>,
    pub archetypes: Vec<Archetype>,
    essences: Vec<Essence>,
    special: Vec<SpecialEssence>,
    pub routes: Vec<Route>,
}

impl Knowledge {
    pub fn load() -> Result<Self, String> {
        let a: ArchetypeFile = serde_json::from_str(ARCHETYPES).map_err(|e| format!("archetypes.json: {e}"))?;
        let e: EssenceFile = serde_json::from_str(ESSENCES).map_err(|e| format!("essences.json: {e}"))?;
        let r: RouteFile = serde_json::from_str(ROUTES).map_err(|e| format!("routes.json: {e}"))?;
        Ok(Self {
            groups: a.groups,
            defence: a.defence_families,
            resist: a.resist_families,
            archetypes: a.archetypes,
            essences: e.essences,
            special: e.special,
            routes: r.routes,
        })
    }

    /// `@grup` referanslarini acar.
    fn expand_classes(&self, list: &[String], out: &mut HashSet<String>) {
        for c in list {
            if let Some(g) = c.strip_prefix('@') {
                if let Some(v) = self.groups.get(g) {
                    self.expand_classes(v, out);
                }
            } else {
                out.insert(c.clone());
            }
        }
    }

    fn class_in(&self, class: &str, list: &[String]) -> bool {
        let mut s = HashSet::new();
        self.expand_classes(list, &mut s);
        s.contains(class)
    }

    fn expand_families(&self, list: &[String]) -> HashSet<String> {
        let mut s = HashSet::new();
        for f in list {
            match f.as_str() {
                "@resist" => s.extend(self.resist.iter().cloned()),
                "@defence" => s.extend(self.defence.iter().cloned()),
                _ => {
                    s.insert(f.clone());
                }
            }
        }
        s
    }

    pub fn archetypes_for(&self, class: &str) -> Vec<&Archetype> {
        self.archetypes.iter().filter(|a| self.class_in(class, &a.classes)).collect()
    }

    pub fn routes_for(&self, class: &str, archetype: Option<&str>) -> Vec<&Route> {
        let mut v: Vec<&Route> = self
            .routes
            .iter()
            .filter(|r| self.class_in(class, &r.classes))
            .filter(|r| archetype.is_none_or(|a| r.archetypes.is_empty() || r.archetypes.iter().any(|x| x == a)))
            .collect();
        let rank = |b: &str| match b {
            "low" => 0,
            "mid" => 1,
            _ => 2,
        };
        v.sort_by_key(|r| (rank(&r.budget), r.league));
        v
    }

    /// Tum referans edilen aile adlari (veri dogrulama testi icin).
    #[cfg(test)]
    fn referenced_families(&self) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        for a in &self.archetypes {
            v.extend(self.expand_families(&a.core));
            v.extend(self.expand_families(&a.want));
        }
        for e in &self.essences {
            v.extend(e.family.clone());
            for s in &e.slots {
                v.extend(s.family.clone());
            }
            for p in &e.perfect {
                v.extend(p.family.clone());
            }
        }
        for s in &self.special {
            v.extend(s.family.clone());
        }
        v.sort();
        v.dedup();
        v
    }
}

// ---------------------------------------------------------------- item durumu

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Grade {
    Great,
    Good,
    Ok,
    Weak,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Relevance {
    Core,
    Want,
    Other,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModEval {
    pub text: String,
    pub source: ModSource,
    /// "prefix" | "suffix" | null (bilinmiyor)
    pub affix: Option<String>,
    pub info: Option<ModInfo>,
    pub grade: Option<Grade>,
    pub relevance: Relevance,
}

#[derive(Debug, Clone, Serialize)]
pub struct ArchetypeRef {
    pub id: String,
    pub name: String,
    pub score: i32,
}

#[derive(Debug, Clone, Serialize)]
pub struct Odds {
    pub hit: u32,
    pub of: u32,
    /// 0-1
    pub p: f64,
    /// p comes from spawn weights (Craft of Exile), not from counting families.
    pub weighted: bool,
    /// Wanted and total weight, kept to combine the two sides.
    #[serde(skip)]
    pub w: Option<(f64, f64)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Step {
    pub title: String,
    pub detail: String,
    pub uses: Vec<String>,
    pub cost_ex: Option<f64>,
    pub odds: Option<Odds>,
    /// Bir isabet icin beklenen maliyet (cost / p).
    pub expected_ex: Option<f64>,
    /// "dusuk" | "orta" | "yuksek"
    pub risk: &'static str,
    pub warn: Option<String>,
    pub score: i32,
}

#[derive(Debug, Clone, Serialize)]
pub struct Verdict {
    /// "sell" | "craft" | "keep" | "vendor" | "use" | "check"
    pub kind: &'static str,
    pub title: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RouteStepView {
    pub text: String,
    pub stage: String,
    pub uses: Vec<String>,
    pub cost_ex: Option<f64>,
    pub tries: Option<f64>,
    pub warn: Option<String>,
    pub league: bool,
    /// Item'in su anki asamasina gore siradaki adim mi.
    pub current: bool,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct RouteView {
    pub id: String,
    pub name: String,
    pub base: String,
    pub budget: String,
    pub status: String,
    pub source: String,
    pub league: bool,
    pub min_ilvl: Option<u32>,
    pub ilvl_ok: Option<bool>,
    pub total_ex: Option<f64>,
    pub steps: Vec<RouteStepView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CraftReport {
    pub base: Option<String>,
    pub class: Option<String>,
    pub ilvl: Option<u32>,
    pub mods: Vec<ModEval>,
    pub prefixes: u32,
    pub suffixes: u32,
    pub max_per_side: u32,
    pub crafted: bool,
    pub desecrated: bool,
    pub fractured: bool,
    pub archetype: Option<ArchetypeRef>,
    pub archetypes: Vec<ArchetypeRef>,
    pub archetype_note: Option<String>,
    pub verdict: Verdict,
    pub steps: Vec<Step>,
    pub routes: Vec<RouteView>,
    /// Hedefin bu ilvl'da eklenebilecek ama item'da olmayan aileleri.
    pub missing: Vec<MissingFamily>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MissingFamily {
    pub family: String,
    pub affix: String,
    pub best_text: String,
    pub best_tier: u32,
    pub tiers: u32,
    pub core: bool,
    pub side_open: bool,
}

pub struct Ctx<'a> {
    pub db: &'a ModDb,
    pub k: &'a Knowledge,
    pub prices: &'a PriceDb,
    pub lang: Lang,
    /// Conquerors ligi mekanikleri (Reforging) acik mi.
    pub league: bool,
}

fn grade_of(info: &ModInfo) -> Grade {
    let best = info.best_tier_at_ilvl.unwrap_or(1);
    let tiers = info.tiers.max(1);
    if info.tier <= best.max(1) || info.tier == 1 {
        Grade::Great
    } else if info.tier <= 2 || info.tier <= best + 1 || info.tier * 4 <= tiers {
        Grade::Good
    } else if info.tier * 2 <= tiers + 1 {
        Grade::Ok
    } else {
        Grade::Weak
    }
}

fn max_side_for(rarity: Rarity, class: &str) -> u32 {
    match rarity {
        Rarity::Magic => 1,
        Rarity::Rare if class == "Jewel" => 2,
        Rarity::Rare => 3,
        _ => 0,
    }
}

fn bone_for(class: &str, k: &Knowledge) -> Option<&'static str> {
    if class == "Jewel" {
        Some("Cranium")
    } else if k.class_in(class, &["@jewellery".into()]) {
        Some("Collarbone")
    } else if k.class_in(class, &["@armour".into(), "@shield".into(), "Focus".into()]) {
        Some("Rib")
    } else if k.class_in(class, &["@martial".into(), "@caster".into(), "Sceptre".into(), "Quiver".into()]) {
        Some("Jawbone")
    } else {
        None
    }
}

/// The plain, Greater and Perfect Forgemark for this item class (Iron: weapons and quivers, Hide: armour and belts,
/// Gold: jewellery; jewels only have the plain Raw Bloodstone).
fn k_class(class: &str, k: &Knowledge, list: &[&str]) -> bool {
    k.class_in(class, &list.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

/// The Upgrading Forgemark material for this item class (item level 35 or lower): Copper for weapons and quivers,
/// Leather for armour and belts, Silver for jewellery.
pub(crate) fn upgrading_forgemark(class: &str, k: &Knowledge) -> Option<&'static str> {
    if k_class(class, k, &["@martial", "@caster", "Sceptre", "Quiver"]) {
        Some("Crimson Copper")
    } else if k_class(class, k, &["@armour", "@shield", "Focus", "Belt"]) {
        Some("Crimson Leather")
    } else if k_class(class, k, &["Ring", "Amulet"]) {
        Some("Crimson Silver")
    } else {
        None
    }
}

pub(crate) fn forgemark_tiers(class: &str, k: &Knowledge) -> Option<[&'static str; 3]> {
    if class == "Jewel" {
        Some(["Raw Bloodstone"; 3])
    } else if k.class_in(class, &["Ring".into(), "Amulet".into()]) {
        Some(["Vermilion Gold", "Auric Gold", "Eternal Gold"])
    } else if k.class_in(class, &["@armour".into(), "@shield".into(), "Belt".into(), "Focus".into()]) {
        Some(["Scarlet Hide", "Incurable Hide", "Undying Hide"])
    } else if k.class_in(class, &["@martial".into(), "@caster".into(), "Sceptre".into(), "Quiver".into()]) {
        Some(["Crimson Iron", "Sanguine Iron", "Sovereign Iron"])
    } else {
        None
    }
}

fn quality_currency(class: &str, k: &Knowledge) -> Option<&'static str> {
    if k.class_in(class, &["@caster".into(), "Sceptre".into()]) {
        Some("Arcanist's Etcher")
    } else if k.class_in(class, &["@martial".into()]) {
        Some("Blacksmith's Whetstone")
    } else if k.class_in(class, &["@armour".into(), "@shield".into(), "Focus".into()]) {
        Some("Armourer's Scrap")
    } else if k.class_in(class, &["@flask".into()]) {
        Some("Glassblower's Bauble")
    } else {
        None
    }
}

struct State<'a> {
    base: &'a Base,
    class: String,
    ilvl: u32,
    rarity: Rarity,
    mods: Vec<ModEval>,
    pre: u32,
    suf: u32,
    max: u32,
    crafted: bool,
    desecrated: bool,
    fractured: bool,
    present: HashSet<String>,
    core: HashSet<String>,
    want: HashSet<String>,
}

impl State<'_> {
    /// Most mods on one side: a rare takes what its base allows (Absent Amulet 2/2, Penumbra Ring 5/1).
    fn cap(&self, side: &str) -> u32 {
        if self.max == 3 {
            self.base.side_cap(side)
        } else {
            self.max
        }
    }
    fn open(&self, side: &str) -> u32 {
        let used = if side == "prefix" { self.pre } else { self.suf };
        self.cap(side).saturating_sub(used)
    }
    fn wanted(&self, fam: &str) -> bool {
        self.core.contains(fam) || self.want.contains(fam)
    }
    fn on_side(&self, side: &str) -> impl Iterator<Item = &ModEval> {
        let side = side.to_string();
        self.mods.iter().filter(move |m| m.affix.as_deref() == Some(side.as_str()))
    }
    fn junk(m: &ModEval) -> bool {
        m.source != ModSource::Fractured && (m.relevance == Relevance::Other || m.grade.is_some_and(|g| g == Grade::Weak))
    }
    fn keeper(m: &ModEval) -> bool {
        m.relevance != Relevance::Other && m.grade.is_some_and(|g| g <= Grade::Good)
    }
}

impl Ctx<'_> {
    fn price(&self, uses: &[&str]) -> Option<f64> {
        if uses.is_empty() {
            return Some(0.0);
        }
        uses.iter().map(|u| self.prices.ex(u)).sum()
    }

    #[allow(clippy::too_many_arguments)]
    fn step(
        &self,
        out: &mut Vec<Step>,
        title: String,
        detail: String,
        uses: &[&str],
        odds: Option<Odds>,
        risk: &'static str,
        warn: Option<String>,
        score: i32,
    ) {
        let cost = if uses.is_empty() { None } else { self.price(uses) };
        // Pahali adimlar ayni durumda daha asagida: 1 ex -> 0, 10 ex -> ~7, 300 ex -> ~17
        let score = score
            - match cost {
                Some(c) => (c.max(1.0).ln() * 3.0) as i32,
                None if !uses.is_empty() => 5, // fiyati bilinmeyen adimi one cikarma
                None => 0,
            };
        let expected = match (&odds, cost) {
            (Some(o), Some(c)) if o.p > 0.0 => Some(c / o.p),
            _ => None,
        };
        out.push(Step {
            title,
            detail,
            uses: uses.iter().map(|s| s.to_string()).collect(),
            cost_ex: cost,
            odds,
            expected_ex: expected,
            risk,
            warn,
            score,
        });
    }

    /// Bir tarafta acik aileler icinde hedefe uyanlar / toplam.
    fn side_odds(&self, st: &State, side: &str) -> Option<Odds> {
        self.side_odds_min(st, side, 0)
    }

    /// `side_odds` for currency with a minimum modifier level (Greater/Perfect orbs).
    fn side_odds_min(&self, st: &State, side: &str, min_lvl: u32) -> Option<Odds> {
        if st.open(side) == 0 {
            return None;
        }
        let fams = self.db.open_families_min(st.base, st.ilvl, side, &st.present, min_lvl);
        let of = fams.len() as u32;
        if of == 0 {
            return None;
        }
        let hit = fams.iter().filter(|f| st.wanted(&f.family)).count() as u32;
        // with spawn weights: wanted weight / weight of every family that can still roll
        let total: Option<u32> = fams.iter().map(|f| f.weight).sum();
        if let Some(total) = total.filter(|t| *t > 0) {
            let want: u32 = fams.iter().filter(|f| st.wanted(&f.family)).filter_map(|f| f.weight).sum();
            let w = (want as f64, total as f64);
            return Some(Odds { hit, of, p: w.0 / w.1, weighted: true, w: Some(w) });
        }
        Some(Odds { hit, of, p: hit as f64 / of as f64, weighted: false, w: None })
    }

    /// Iki tarafin birlesik olasiligi (rastgele exalt/augment/regal).
    fn any_odds(&self, st: &State) -> Option<Odds> {
        self.any_odds_min(st, 0)
    }

    /// `any_odds` for currency with a minimum modifier level (Greater/Perfect orbs).
    fn any_odds_min(&self, st: &State, min_lvl: u32) -> Option<Odds> {
        let a = self.side_odds_min(st, "prefix", min_lvl);
        let b = self.side_odds_min(st, "suffix", min_lvl);
        match (a, b) {
            (Some(a), Some(b)) => {
                let hit = a.hit + b.hit;
                let of = a.of + b.of;
                if let (Some(x), Some(y)) = (a.w, b.w) {
                    let w = (x.0 + y.0, x.1 + y.1);
                    return Some(Odds { hit, of, p: w.0 / w.1, weighted: true, w: Some(w) });
                }
                Some(Odds { hit, of, p: hit as f64 / of as f64, weighted: false, w: None })
            }
            (x, None) | (None, x) => x,
        }
    }

    fn fmt_odds(&self, o: &Odds) -> String {
        if o.weighted {
            let pct = o.p * 100.0;
            return t(
                self.lang,
                &format!("Hedefe uyan aile: {}/{} · ağırlıklı şans ~%{pct:.0}", o.hit, o.of),
                &format!("Target families: {}/{} · weighted chance ~{pct:.0}%", o.hit, o.of),
            );
        }
        t(self.lang, &format!("Hedefe uyan aile: {}/{}", o.hit, o.of), &format!("Target families: {}/{}", o.hit, o.of))
    }
}

/// Whether a desecrated mod fits the goal: one of its groups is a target family, or it is a hybrid "X and Chaos"
/// resistance and X or chaos resistance is a target.
fn desecrated_fits(st: &State, m: &crate::desecrated::DesecratedMod) -> bool {
    m.groups.iter().any(|g| {
        st.wanted(g)
            || g.strip_suffix("AndChaosDamageResistance")
                .is_some_and(|x| st.wanted(&format!("{x}Resistance")) || st.wanted("ChaosResistance"))
    })
}

/// Item'i degerlendirip rapor uretir. `archetype` None ise item'in modlarindan tahmin edilir.
pub fn report(item: &ParsedItem, archetype: Option<&str>, cx: &Ctx) -> Option<CraftReport> {
    let (base_name, base) = cx.db.find_base(item)?;
    let class = base.class.clone();
    let ilvl = item.item_level.unwrap_or(base.drop_level);
    let lang = cx.lang;
    // a socketed rune-warping rune (Kolr's Hunt...) adds its influence mods to the pool
    let rune = recipe::rune_for(cx.db, base_name, base, item, ilvl);
    let base = rune.map(|(_, b)| b).unwrap_or(base);
    let rune_note = rune.map(|(r, _)| {
        t(
            lang,
            &format!("{} takılı sayıldı: {} modları da bu item'a çıkabilir.", r.name, r.influence),
            &format!("Counted with {} socketed: {} modifiers can roll on this item too.", r.name, r.influence),
        )
    });

    // Modlari tani
    let mut mods: Vec<ModEval> = Vec::new();
    let mut seen_ids: HashSet<String> = HashSet::new();
    for m in item.explicit_mods() {
        let info = cx.db.identify(base, Some(ilvl), m);
        if let Some(i) = &info {
            // Basit kopyada hibrit mod iki satirdir: tek affix say.
            if !seen_ids.insert(i.id.clone()) {
                continue;
            }
        }
        let affix = info
            .as_ref()
            .map(|i| i.affix.clone())
            .filter(|a| a == "prefix" || a == "suffix")
            .or_else(|| m.affix.map(|a| if a == crate::parser::Affix::Prefix { "prefix".into() } else { "suffix".into() }))
            .or_else(|| cx.db.guess_affix(&m.text));
        mods.push(ModEval {
            text: m.text.clone(),
            source: m.source,
            affix,
            grade: info.as_ref().map(grade_of),
            info,
            relevance: Relevance::Other,
        });
    }

    // Archetype secimi
    let cands = cx.k.archetypes_for(&class);
    let score_of = |a: &Archetype, mods: &[ModEval]| -> i32 {
        let core = cx.k.expand_families(&a.core);
        let want = cx.k.expand_families(&a.want);
        mods.iter()
            .filter_map(|m| m.info.as_ref())
            .map(|i| {
                if core.contains(&i.family) {
                    4
                } else if want.contains(&i.family) {
                    1
                } else {
                    0
                }
            })
            .sum()
    };
    let mut refs: Vec<ArchetypeRef> =
        cands.iter().map(|a| ArchetypeRef { id: a.id.clone(), name: a.name.get(lang), score: score_of(a, &mods) }).collect();
    refs.sort_by_key(|a| std::cmp::Reverse(a.score));
    let chosen: Option<&Archetype> = archetype
        .and_then(|id| cands.iter().copied().find(|a| a.id == id))
        .or_else(|| refs.first().and_then(|r| cands.iter().copied().find(|a| a.id == r.id)));
    let chosen_score = chosen.map(|a| score_of(a, &mods)).unwrap_or(0);
    let (core, want) = chosen.map(|a| (cx.k.expand_families(&a.core), cx.k.expand_families(&a.want))).unwrap_or_default();
    for m in &mut mods {
        if let Some(i) = &m.info {
            m.relevance = if core.contains(&i.family) {
                Relevance::Core
            } else if want.contains(&i.family) {
                Relevance::Want
            } else {
                Relevance::Other
            };
        }
    }

    let pre = mods.iter().filter(|m| m.affix.as_deref() == Some("prefix")).count() as u32;
    let suf = mods.iter().filter(|m| m.affix.as_deref() == Some("suffix")).count() as u32;
    let max = max_side_for(item.rarity, &class);
    let present: HashSet<String> = mods.iter().filter_map(|m| m.info.as_ref().map(|i| i.family.clone())).collect();
    let st = State {
        base,
        class: class.clone(),
        ilvl,
        rarity: item.rarity,
        crafted: mods.iter().any(|m| m.source == ModSource::Crafted),
        desecrated: mods.iter().any(|m| m.source == ModSource::Desecrated),
        fractured: mods.iter().any(|m| m.source == ModSource::Fractured),
        mods,
        pre,
        suf,
        max,
        present,
        core,
        want,
    };

    let steps = next_steps(item, &st, cx);
    let verdict = verdict(item, &st, lang);

    // Eksik hedef aileleri
    let mut missing = Vec::new();
    for side in ["prefix", "suffix"] {
        for f in cx.db.open_families(base, ilvl, side, &st.present) {
            if st.wanted(&f.family) {
                missing.push(MissingFamily {
                    core: st.core.contains(&f.family),
                    side_open: st.max == 0 || st.open(side) > 0,
                    family: f.family,
                    affix: f.affix,
                    best_text: f.best_text,
                    best_tier: f.best_tier,
                    tiers: f.tiers,
                });
            }
        }
    }
    missing.sort_by(|a, b| b.core.cmp(&a.core).then(a.best_tier.cmp(&b.best_tier)));

    let routes = route_views(&class, chosen.map(|a| a.id.as_str()), Some(item), Some(&st), cx);

    Some(CraftReport {
        base: Some(base_name.to_string()),
        class: Some(class),
        ilvl: Some(ilvl),
        prefixes: st.pre,
        suffixes: st.suf,
        max_per_side: st.max,
        crafted: st.crafted,
        desecrated: st.desecrated,
        fractured: st.fractured,
        archetype: chosen.map(|a| ArchetypeRef { id: a.id.clone(), name: a.name.get(lang), score: chosen_score }),
        archetype_note: {
            let n: Vec<String> = chosen.and_then(|a| a.note.as_ref().map(|n| n.get(lang))).into_iter().chain(rune_note).collect();
            (!n.is_empty()).then(|| n.join(" "))
        },
        archetypes: refs,
        verdict,
        steps,
        routes,
        missing,
        mods: st.mods,
    })
}

fn stage_of(item: &ParsedItem, st: &State) -> usize {
    // base < magic < fill < desecrate < fix < finish
    match item.rarity {
        Rarity::Normal => 0,
        Rarity::Magic => 1,
        Rarity::Rare => {
            let open = st.open("prefix") + st.open("suffix");
            if open >= 2 {
                2
            } else if open == 1 && !st.desecrated {
                3
            } else {
                4
            }
        }
        _ => 5,
    }
}

fn stage_index(s: &str) -> usize {
    match s {
        "base" => 0,
        "magic" => 1,
        "rare" | "fill" => 2,
        "desecrate" => 3,
        "fix" => 4,
        _ => 5,
    }
}

/// Rota gorunumleri. Item verilirse ilvl uygunlugu ve "siradaki adim" isaretlenir.
fn route_views(class: &str, archetype: Option<&str>, item: Option<&ParsedItem>, st: Option<&State>, cx: &Ctx) -> Vec<RouteView> {
    let stage = match (item, st) {
        (Some(i), Some(s)) => Some(stage_of(i, s)),
        _ => None,
    };
    let ilvl = st.map(|s| s.ilvl);
    cx.k.routes_for(class, archetype)
        .into_iter()
        .filter(|r| cx.league || !r.league)
        .map(|r| {
            let mut current_set = false;
            let steps: Vec<RouteStepView> = r
                .steps
                .iter()
                .filter(|s| cx.league || !s.league)
                .map(|s| {
                    let names: Vec<&str> = s.uses.iter().map(|u| u.item.as_str()).collect();
                    let cost: Option<f64> = s
                        .uses
                        .iter()
                        .map(|u| cx.prices.ex(&u.item).map(|p| p * u.qty))
                        .sum::<Option<f64>>()
                        .map(|c| c * s.tries.unwrap_or(1.0));
                    let si = stage_index(&s.stage);
                    let done = stage.is_some_and(|st| si < st);
                    let current = !done && stage.is_some() && !current_set;
                    if current {
                        current_set = true;
                    }
                    RouteStepView {
                        text: s.text.get(cx.lang),
                        stage: s.stage.clone(),
                        uses: names.iter().map(|n| n.to_string()).collect(),
                        cost_ex: if s.uses.is_empty() { None } else { cost },
                        tries: s.tries,
                        warn: s.warn.as_ref().map(|w| w.get(cx.lang)),
                        league: s.league,
                        current,
                        done,
                    }
                })
                .collect();
            let total = steps.iter().filter(|s| !s.done).filter_map(|s| s.cost_ex).sum::<f64>();
            RouteView {
                id: r.id.clone(),
                name: r.name.get(cx.lang),
                base: r.base.get(cx.lang),
                budget: r.budget.clone(),
                status: r.status.clone(),
                source: r.source.clone(),
                league: r.league,
                min_ilvl: r.min_ilvl,
                ilvl_ok: r.min_ilvl.zip(ilvl).map(|(m, i)| i >= m),
                total_ex: Some(total),
                steps,
            }
        })
        .collect()
}

fn verdict(item: &ParsedItem, st: &State, lang: Lang) -> Verdict {
    let keepers = st.mods.iter().filter(|m| State::keeper(m)).count();
    let great = st.mods.iter().filter(|m| m.relevance != Relevance::Other && m.grade == Some(Grade::Great)).count();
    let junk = st.mods.iter().filter(|m| State::junk(m)).count();
    let open = st.open("prefix") + st.open("suffix");
    let v = |kind, tr: String, en: String, rtr: String, ren: String| Verdict {
        kind,
        title: if lang == Lang::Tr { tr } else { en },
        reason: if lang == Lang::Tr { rtr } else { ren },
    };
    if item.corrupted || item.mirrored {
        return v(
            "use",
            "Değiştirilemez".into(),
            "Cannot be modified".into(),
            "Corrupted/mirrored: kullan ya da olduğu gibi sat.".into(),
            "Corrupted/mirrored: use it or sell it as is.".into(),
        );
    }
    match item.rarity {
        Rarity::Normal => v(
            "craft",
            "Craft tabanı".into(),
            "Crafting base".into(),
            format!("ilvl {}: aşağıdaki rotalardan birine başla.", st.ilvl),
            format!("ilvl {}: start one of the routes below.", st.ilvl),
        ),
        Rarity::Magic => {
            if keepers >= 1 {
                v(
                    "craft",
                    "Devam et".into(),
                    "Keep crafting".into(),
                    format!("{keepers} işe yarar mod var: Regal veya essence ile rare yap."),
                    format!("{keepers} useful mod(s): go rare with Regal or an essence."),
                )
            } else {
                v(
                    "vendor",
                    "Yeni base dene".into(),
                    "Try a new base".into(),
                    "Hedefe uygun iyi mod yok.".into(),
                    "No good mod for the target.".into(),
                )
            }
        }
        Rarity::Rare => {
            if great >= 3 || (keepers >= 4 && junk <= 1) {
                v(
                    "sell",
                    "Değerli: sat veya kullan".into(),
                    "Valuable: sell or use".into(),
                    format!("{great} en üst tier, {keepers} iyi mod. Trade'de fiyat kontrol et."),
                    format!("{great} top-tier and {keepers} good mods. Price check on trade."),
                )
            } else if keepers >= 2 && (open > 0 || junk > 0) {
                v(
                    "craft",
                    "Craft'a değer".into(),
                    "Worth crafting".into(),
                    format!("{keepers} iyi mod; {open} boş slot, {junk} zayıf mod."),
                    format!("{keepers} good mods; {open} open slot(s), {junk} weak mod(s)."),
                )
            } else if keepers == 0 {
                v(
                    "vendor",
                    "Vendor / salvage".into(),
                    "Vendor / salvage".into(),
                    "Hedefe uygun iyi tier mod yok; craft maliyetine değmez.".into(),
                    "No good-tier mods for the target; not worth the crafting cost.".into(),
                )
            } else {
                v(
                    "keep",
                    "Ucuz denemelere değer".into(),
                    "Worth cheap attempts only".into(),
                    format!("{keepers} iyi mod. Yalnızca ucuz currency kullan."),
                    format!("{keepers} good mod(s). Only use cheap currency."),
                )
            }
        }
        Rarity::Unique => v(
            "check",
            "Unique: fiyat kontrol et".into(),
            "Unique: price check".into(),
            "Unique fiyatları için trade sitesine bakın.".into(),
            "Check the trade site for unique prices.".into(),
        ),
        _ => v("check", "—".into(), "—".into(), String::new(), String::new()),
    }
}

fn next_steps(item: &ParsedItem, st: &State, cx: &Ctx) -> Vec<Step> {
    let lang = cx.lang;
    let mut out: Vec<Step> = Vec::new();
    if item.corrupted || item.mirrored || item.unidentified {
        if item.unidentified {
            cx.step(
                &mut out,
                t(lang, "Önce identify et", "Identify first"),
                t(lang, "Modları görmeden karar verilemez.", "Mods must be visible to decide."),
                &["Scroll of Wisdom"],
                None,
                "dusuk",
                None,
                100,
            );
        }
        return out;
    }
    let class = st.class.as_str();
    let bone = bone_for(class, cx.k);

    match st.rarity {
        Rarity::Normal => {
            let o = cx.any_odds(st);
            let detail = o.as_ref().map(|o| cx.fmt_odds(o)).unwrap_or_default();
            cx.step(
                &mut out,
                t(lang, "Transmute + Augment", "Transmute + Augment"),
                format!(
                    "{} {}",
                    t(
                        lang,
                        "İki rastgele mod; ucuz ve hızlı. Hedef mod gelirse essence/Regal ile devam.",
                        "Two random mods; cheap and fast. If a target mod hits, continue with an essence/Regal."
                    ),
                    detail
                ),
                &["Orb of Transmutation", "Orb of Augmentation"],
                o.clone().map(|o| two_shots(&o)),
                "dusuk",
                None,
                50,
            );
            if st.ilvl >= 70 {
                cx.step(
                    &mut out,
                    t(lang, "Greater Transmute + Greater Augment", "Greater Transmute + Greater Augment"),
                    t(lang, "Mod seviyesi 44+: düşük tier'lar elenir.", "Mod level 44+: low tiers are excluded."),
                    &["Greater Orb of Transmutation", "Greater Orb of Augmentation"],
                    cx.any_odds_min(st, 44).map(|o| two_shots(&o)),
                    "dusuk",
                    None,
                    48,
                );
            }
            if st.ilvl >= 80 {
                cx.step(
                    &mut out,
                    t(lang, "Perfect Transmute + Perfect Augment (snipe)", "Perfect Transmute + Perfect Augment (snipe)"),
                    t(
                        lang,
                        "Mod seviyesi 70+: gelen hedef mod T1–T2 olur. Pahalı base'ler için.",
                        "Mod level 70+: any target hit is T1–T2. For valuable bases.",
                    ),
                    &["Perfect Orb of Transmutation", "Perfect Orb of Augmentation"],
                    cx.any_odds_min(st, 70).map(|o| two_shots(&o)),
                    "orta",
                    None,
                    40,
                );
            }
            cx.step(
                &mut out,
                t(lang, "Alchemy → 4 modlu rare", "Alchemy → 4-mod rare"),
                t(lang, "Tek adımda rare; kontrolsüz. Hızlı test için.", "Rare in one step; uncontrolled. For quick tests."),
                &["Orb of Alchemy"],
                None,
                "orta",
                None,
                25,
            );
        }
        Rarity::Magic => {
            if st.pre + st.suf < 2 {
                let o = cx.any_odds(st);
                let detail = o.as_ref().map(|o| cx.fmt_odds(o)).unwrap_or_default();
                cx.step(
                    &mut out,
                    t(lang, "Augmentation", "Augmentation"),
                    format!("{} {}", t(lang, "Boş tarafa bir mod ekler.", "Adds a mod to the open side."), detail),
                    &["Orb of Augmentation"],
                    o,
                    "dusuk",
                    None,
                    60,
                );
            }
            let keepers = st.mods.iter().filter(|m| State::keeper(m)).count();
            if keepers == 0 && st.pre + st.suf >= 2 {
                cx.step(
                    &mut out,
                    t(lang, "Yeni base'e geç", "Move to a new base"),
                    t(
                        lang,
                        "İki mod da hedefe uymuyor; Regal/essence harcama.",
                        "Neither mod fits the target; don't spend a Regal/essence.",
                    ),
                    &[],
                    None,
                    "dusuk",
                    None,
                    70,
                );
            }
            // Regal: rare'e cevirir (magic 1/1 -> rare 3/3) ve bir mod ekler.
            let rare = State { max: max_side_for(Rarity::Rare, class), ..clone_state(st) };
            let o = cx.any_odds(&rare);
            let detail = o.as_ref().map(|o| cx.fmt_odds(o)).unwrap_or_default();
            cx.step(
                &mut out,
                t(lang, "Regal Orb → Rare", "Regal Orb → Rare"),
                format!(
                    "{} {}",
                    t(
                        lang,
                        "Crafted slotu boş kalır (sonra Perfect Essence kullanılabilir).",
                        "Keeps the crafted slot free (a Perfect Essence can follow)."
                    ),
                    detail
                ),
                &["Regal Orb"],
                o,
                "dusuk",
                // a magic item with an open side should get its Augment first: a Regal now leaves a 2-mod rare
                (st.pre + st.suf < 2).then(|| {
                    t(
                        lang,
                        "Önce Augmentation: magic item'ın boş tarafı varken Regal atarsan 2 modlu rare olur, bedava mod kaybolur.",
                        "Augment first: a Regal on a magic item with an open side gives a 2-mod rare and wastes the free mod.",
                    )
                }),
                45 + 10 * keepers as i32 - if st.pre + st.suf < 2 { 15 } else { 0 },
            );
            essence_steps(st, &rare, cx, &mut out, false);
        }
        Rarity::Rare => {
            let open_p = st.open("prefix");
            let open_s = st.open("suffix");
            let open = open_p + open_s;
            let keepers = st.mods.iter().filter(|m| State::keeper(m)).count() as i32;

            // Omen of Putrefaction: the next desecration replaces every mod with up to 6 unrevealed ones (each picked
            // from 3 at the Well of Souls) and corrupts the item. For a good base whose mods are all junk.
            if keepers == 0 && !st.fractured && st.ilvl >= 65 {
                if let Some(b) = bone {
                    let bone_name = format!("Preserved {b}");
                    cx.step(
                        &mut out,
                        t(lang, &format!("{bone_name} + Omen of Putrefaction"), &format!("{bone_name} + Omen of Putrefaction")),
                        t(
                            lang,
                            "Tüm modlar silinir, yerine en fazla 6 gizli mod gelir; Well of Souls'ta her biri için 3 seçenekten birini seçersin. Item CORRUPTED olur: quality ve soketleri önce ekle. Erken lig iyi base'lerde ucuz bir yol; kaç mod geleceği ve havuz ağırlıkları bilinmediği için şans gösterilmiyor.",
                            "Every mod is removed and up to 6 hidden mods take their place; at the Well of Souls you pick one of 3 options for each. The item becomes CORRUPTED: add quality and sockets first. A cheap early-league route on good bases; the mod count and pool weights are unknown, so no odds.",
                        ),
                        &[bone_name.as_str(), "Omen of Putrefaction"],
                        None,
                        "orta",
                        Some(t(lang, "Item corrupted olur; sonra craft yapılamaz.", "The item becomes corrupted; no crafting afterwards.")),
                        52,
                    );
                }
            }

            if open > 0 {
                let o = cx.any_odds(st);
                let detail = o.as_ref().map(|o| cx.fmt_odds(o)).unwrap_or_default();
                cx.step(
                    &mut out,
                    t(lang, "Exalted Orb", "Exalted Orb"),
                    format!(
                        "{} {}",
                        t(lang, &format!("{open} boş slot. Rastgele mod ekler."), &format!("{open} open slot(s). Adds a random mod.")),
                        detail
                    ),
                    &["Exalted Orb"],
                    o.clone(),
                    "orta",
                    None,
                    50 + 5 * keepers,
                );
                // Taraf omenleri: hedef yogunlugu daha yuksek taraf
                for (side, omen, tr, en) in [
                    ("prefix", "Omen of Sinistral Exaltation", "yalnızca prefix", "prefix only"),
                    ("suffix", "Omen of Dextral Exaltation", "yalnızca suffix", "suffix only"),
                ] {
                    if let Some(so) = cx.side_odds(st, side) {
                        let better = o.as_ref().is_none_or(|a| so.p > a.p + 0.05);
                        if so.hit > 0 && (better || st.open(if side == "prefix" { "suffix" } else { "prefix" }) == 0) {
                            let detail = format!(
                                "{} {}",
                                t(lang, &format!("Eklenen mod {tr} olur."), &format!("The added mod is {en}.")),
                                cx.fmt_odds(&so)
                            );
                            cx.step(
                                &mut out,
                                format!("Exalt + {omen}"),
                                detail,
                                &["Exalted Orb", omen],
                                Some(so),
                                "orta",
                                None,
                                60 + 5 * keepers,
                            );
                        }
                    }
                }
                // Omen of Catalysing Exaltation (rings and amulets): the Exalt consumes the catalyst quality to favour
                // that type of mod. Not in the game files; Craft of Exile's emulator multiplies the weight of a mod
                // group with the quality's tag by 1 + 0.2 x quality (x5 at 20 %). Name the catalyst that gives the
                // targets the best chance under that model.
                if matches!(class, "Ring" | "Amulet") && keepers >= 1 {
                    let fams: Vec<_> = ["prefix", "suffix"]
                        .into_iter()
                        .filter(|s| st.open(s) > 0)
                        .flat_map(|s| cx.db.open_families_min(st.base, st.ilvl, s, &st.present, 0))
                        .collect();
                    let total: f64 = fams.iter().map(|f| f.weight.unwrap_or(1) as f64).sum();
                    let weighted = fams.iter().all(|f| f.weight.is_some());
                    let wanted_now: f64 = fams.iter().filter(|f| st.wanted(&f.family)).map(|f| f.weight.unwrap_or(1) as f64).sum();
                    let best = crate::catalysts::all()
                        .iter()
                        .map(|(cat, tag)| {
                            let w_of = |f: &&crate::moddb::FamilyOption| {
                                let w = f.weight.unwrap_or(1) as f64;
                                if crate::catalysts::favours(tag, &f.family) {
                                    w * CATALYSING_BOOST
                                } else {
                                    w
                                }
                            };
                            let fav: Vec<_> = fams.iter().filter(|f| crate::catalysts::favours(tag, &f.family)).collect();
                            let hit: Vec<_> = fav.iter().filter(|f| st.wanted(&f.family)).map(|f| f.family.clone()).collect();
                            let tot: f64 = fams.iter().map(|f| w_of(&f)).sum();
                            let want: f64 = fams.iter().filter(|f| st.wanted(&f.family)).map(|f| w_of(&f)).sum();
                            (cat.as_str(), fav.len(), hit, want, tot)
                        })
                        .filter(|x| !x.2.is_empty())
                        .max_by(|a, b| (a.3 / a.4).partial_cmp(&(b.3 / b.4)).unwrap_or(std::cmp::Ordering::Equal));
                    if let (Some((cat, n_fav, hits, want, tot)), true) = (best, total > 0.0) {
                        let share = 100.0 * wanted_now / total;
                        let list = hits.join(", ");
                        let nh = hits.len();
                        let odds = Odds {
                            hit: fams.iter().filter(|f| st.wanted(&f.family)).count() as u32,
                            of: fams.len() as u32,
                            p: want / tot,
                            weighted,
                            w: Some((want, tot)),
                        };
                        let shown = cx.fmt_odds(&odds);
                        cx.step(
                            &mut out,
                            format!("{cat} + Omen of Catalysing Exaltation + Exalt"),
                            t(
                                lang,
                                &format!("Item'a {cat} ile %20 quality ver, sonra omen'li Exalt: quality tüketilir ve o tipteki modların ağırlığı 5 katına çıkar (Craft of Exile'ın modeli; oyun verisinde yok). Bu tipte {n_fav} açık aile var, {nh} tanesi hedefin: {list}. Hedefler omen'siz havuzun ~%{share:.0}'i. {shown}"),
                                &format!("Give the item 20% {cat} quality, then Exalt with the omen: the quality is consumed and that type of mod gets 5 times the weight (Craft of Exile's model; not in the game files). {n_fav} open families have that type, {nh} of them targets: {list}. Without the omen the targets are ~{share:.0}% of the pool. {shown}"),
                            ),
                            &[cat, "Omen of Catalysing Exaltation", "Exalted Orb"],
                            Some(odds),
                            "orta",
                            None,
                            50 + 5 * keepers,
                        );
                    }
                }
                // Omen of Greater Exaltation: two mods from one orb (with a Greater/Perfect orb both get its mod level
                // floor); stacks with a side omen, which sends both to that side
                if open >= 2 && keepers >= 1 {
                    let orbs: &[(&str, u32)] = if st.ilvl >= 75 {
                        &[("Exalted Orb", 0), ("Greater Exalted Orb", 35), ("Perfect Exalted Orb", 50)]
                    } else {
                        &[("Exalted Orb", 0), ("Greater Exalted Orb", 35)]
                    };
                    let mut lines = Vec::new();
                    #[allow(clippy::type_complexity)]
                    let mut options: Vec<(String, Vec<&str>, Odds, String, Option<f64>)> = Vec::new();
                    for (orb, lvl) in orbs {
                        #[allow(clippy::type_complexity)]
                        let mut combos: Vec<(Option<(&str, &str)>, Option<Odds>)> = vec![(None, exalt_odds_n(st, 2, None, *lvl, cx))];
                        // a side omen only matters while the other side still has room
                        for (side, other, omen) in
                            [("prefix", "suffix", "Omen of Sinistral Exaltation"), ("suffix", "prefix", "Omen of Dextral Exaltation")]
                        {
                            if st.open(side) >= 2 && st.open(other) > 0 {
                                combos.push((Some((side, omen)), exalt_odds_n(st, 2, Some(side), *lvl, cx)));
                            }
                        }
                        for (side, o) in combos {
                            let Some(o) = o.filter(|o| o.p > 0.0) else { continue };
                            let mut uses = vec![*orb, "Omen of Greater Exaltation"];
                            uses.extend(side.map(|s| s.1));
                            let per_hit = cx.price(&uses).map(|c| c / o.p);
                            let name = uses.join(" + ");
                            lines.push(match per_hit {
                                Some(c) => format!("{name}: {:.0}% (~{c:.0} ex/hit)", o.p * 100.0),
                                None => format!("{name}: {:.0}%", o.p * 100.0),
                            });
                            options.push((name, uses, o, side.map_or(String::new(), |s| s.0.to_string()), per_hit));
                        }
                    }
                    // cheapest per success when every option has a price, else the best odds
                    let cmp_f = |a: f64, b: f64| a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal);
                    let best = if options.iter().all(|o| o.4.is_some()) {
                        options.into_iter().min_by(|a, b| cmp_f(a.4.unwrap(), b.4.unwrap()))
                    } else {
                        // on a tie the cheaper orb (listed first) wins
                        options.into_iter().rev().max_by(|a, b| cmp_f(a.2.p, b.2.p))
                    }
                    .map(|(name, uses, o, side, _)| (name, uses, o, side));
                    if let Some((name, uses, o, side)) = best {
                        let pct = o.p * 100.0;
                        let side_tr = match side.as_str() {
                            "prefix" => " İkisi de prefix olur.",
                            "suffix" => " İkisi de suffix olur.",
                            _ => "",
                        };
                        let side_en = match side.as_str() {
                            "prefix" => " Both are prefixes.",
                            "suffix" => " Both are suffixes.",
                            _ => "",
                        };
                        let cmp = if lines.len() > 1 { lines.join(" · ") } else { String::new() };
                        let (cmp_tr, cmp_en) = if cmp.is_empty() {
                            (String::new(), String::new())
                        } else {
                            (format!(" Seçenekler: {cmp}."), format!(" Options: {cmp}."))
                        };
                        cx.step(
                            &mut out,
                            name,
                            t(
                                lang,
                                &format!("Tek orb'la iki mod ekler.{side_tr} En az bir hedef mod gelme şansı ~%{pct:.0}.{cmp_tr}"),
                                &format!("Adds two mods with one orb.{side_en} Chance at least one is a target mod ~{pct:.0}%.{cmp_en}"),
                            ),
                            &uses,
                            Some(o),
                            "orta",
                            None,
                            58 + 5 * keepers,
                        );
                    }
                }
                if st.ilvl >= 75 && keepers >= 2 {
                    cx.step(
                        &mut out,
                        t(lang, "Perfect Exalted Orb", "Perfect Exalted Orb"),
                        t(lang, "Mod seviyesi 50+: düşük tier gelmez. İyi item'larda.", "Mod level 50+: no low tiers. For good items."),
                        &["Perfect Exalted Orb"],
                        cx.any_odds_min(st, 50),
                        "orta",
                        None,
                        45 + 5 * keepers,
                    );
                }
                // Desecrate
                if !st.desecrated {
                    if let Some(b) = bone {
                        let tier = if st.ilvl <= 64 {
                            "Gnawed"
                        } else if keepers >= 3 && b != "Cranium" {
                            "Ancient"
                        } else {
                            "Preserved"
                        };
                        let name = format!("{tier} {b}");
                        let name = if cx.prices.ex(&name).is_some() || b == "Cranium" { name } else { format!("Preserved {b}") };
                        let name = if b == "Cranium" { "Preserved Cranium".to_string() } else { name };
                        // with one side open the bone can only go there: no Necromancy omen needed (Sheepishly's
                        // and SaVeQ's 1.0 crafts); the omens matter only for a full side (the cycle below)
                        let uses: Vec<&str> = vec![name.as_str()];
                        // Sceptre'lerde ozel (exclusive) desecrated mod yok.
                        let excl = if st.ilvl >= 65 && b != "Cranium" && class != "Sceptre" {
                            t(lang, " ilvl 65+: seçeneklerden biri özel (exclusive) mod.", " ilvl 65+: one option is an exclusive mod.")
                        } else {
                            String::new()
                        };
                        let detail = format!(
                            "{}{}",
                            t(lang, "Boş slota gizli desecrated mod ekler; Well of Souls'ta 3 seçenekten birini seçersin. Omen of Abyssal Echoes ile bir kez yeniden atılır.", "Adds a hidden desecrated mod to an open slot; pick 1 of 3 at the Well of Souls. Omen of Abyssal Echoes rerolls the options once."),
                            excl
                        );
                        // the three options come from the desecrated pool of the open side(s) (game files; weights
                        // hidden, assumed equal): chance at least one fits the goal
                        let sides: Vec<&str> = ["prefix", "suffix"].into_iter().filter(|s| st.open(s) > 0).collect();
                        let fits = |m: &crate::desecrated::DesecratedMod| desecrated_fits(st, m);
                        let all = crate::desecrated::pool(&st.base.tags, st.ilvl, &sides, None, &st.present);
                        let all_hit = all.iter().filter(|m| fits(m)).count();
                        let base_p = crate::desecrated::exclusive_odds(all_hit, all.len());
                        let pool_note = if all.is_empty() {
                            String::new()
                        } else {
                            t(
                                lang,
                                &format!(
                                    " Havuz (oyun verisi): {} mod, hedefe uyan {all_hit}; bir seçenek uyar ~%{:.0} (3 seçeneğin 1–3'ü özel mod; Craft of Exile modeli, ağırlıklar eşit varsayıldı).",
                                    all.len(),
                                    base_p * 100.0
                                ),
                                &format!(
                                    " Pool (game files): {} mods, {all_hit} fit the goal; an option fits ~{:.0}% (1 to 3 of the 3 options are exclusive mods; Craft of Exile's model, weights assumed equal).",
                                    all.len(),
                                    base_p * 100.0
                                ),
                            )
                        };
                        let base_odds = (!all.is_empty() && all_hit > 0).then_some(Odds {
                            hit: all_hit as u32,
                            of: all.len() as u32,
                            p: base_p,
                            weighted: false,
                            w: None,
                        });
                        cx.step(
                            &mut out,
                            t(lang, "Desecrate (Abyss kemiği)", "Desecrate (Abyss bone)"),
                            format!("{detail}{pool_note}"),
                            &uses,
                            base_odds,
                            "dusuk",
                            None,
                            // nothing in the pool fits the goal: still listed, but below the steps that can hit
                            55 + 5 * keepers - if !all.is_empty() && all_hit == 0 { 30 } else { 0 },
                        );
                        // Omen of the Sovereign / Liege / Blackblooded: the weapon or jewellery desecration gives a mod
                        // of that Lich; suggest the Lich whose pool fits best, when it beats the plain bone
                        if matches!(b, "Jawbone" | "Collarbone") {
                            let best = crate::desecrated::LICHES
                                .iter()
                                .map(|(id, name, omen)| {
                                    let pool = crate::desecrated::pool(&st.base.tags, st.ilvl, &sides, Some(id), &st.present);
                                    let hit: Vec<_> = pool.iter().filter(|m| fits(m)).collect();
                                    let p = crate::desecrated::lich_odds(hit.len(), pool.len(), all.len());
                                    let names = hit.iter().map(|m| m.text.lines().next().unwrap_or("").to_string()).collect::<Vec<_>>();
                                    (*name, *omen, pool.len(), names, p)
                                })
                                .filter(|x| x.4 > base_p + 0.05)
                                .max_by(|a, b| a.4.partial_cmp(&b.4).unwrap_or(std::cmp::Ordering::Equal));
                            if let Some((name, omen, n, names, p)) = best {
                                let mut lu = uses.clone();
                                lu.push(omen);
                                let pct = p * 100.0;
                                let list = names.join("; ");
                                cx.step(
                                    &mut out,
                                    format!("Desecrate + {omen}"),
                                    t(
                                        lang,
                                        &format!("Desecrated mod {name} havuzundan gelir (oyun metni: rastgele bir {name} modu garanti). Bu item'da {name} havuzu {n} mod, hedefe uyanlar: {list}. bir seçenek uyar ~%{pct:.0} (omen bu Lich'ten bir seçeneği garanti eder; Craft of Exile modeli, ağırlıklar eşit varsayıldı)."),
                                        &format!("The desecrated mod comes from {name}'s pool (game text: guarantees a random {name} modifier). {name}'s pool on this item: {n} mods; the ones that fit: {list}. An option fits ~{pct:.0}% (the omen guarantees one option from this Lich; Craft of Exile's model, weights assumed equal)."),
                                    ),
                                    &lu,
                                    Some(Odds { hit: names.len() as u32, of: n as u32, p, weighted: false, w: None }),
                                    "dusuk",
                                    None,
                                    57 + 5 * keepers,
                                );
                            }
                        }
                    }
                }
            } else if !st.desecrated && keepers >= 3 && bone.is_some() {
                cx.step(
                    &mut out,
                    t(lang, "Dolu item'a desecrate YAPMA", "Do NOT desecrate a full item"),
                    t(
                        lang,
                        "Kemik önce rastgele bir modu siler. Önce bir slotu boşalt.",
                        "The bone first deletes a random mod. Free a slot first.",
                    ),
                    &[],
                    None,
                    "dusuk",
                    None,
                    5,
                );
            }

            // Desecrate/essence cycle: when every mod of a full side but one is fractured, a bone with that side's
            // Necromancy omen can only replace that one mod, and a Perfect Essence of that side can only remove the
            // desecrated mod again (adding its own). Cycle until one of the 3 revealed options fits; no Omen of Light.
            if let Some(b) = bone.filter(|b| *b != "Cranium") {
                for side in ["prefix", "suffix"] {
                    let on: Vec<&ModEval> = st.on_side(side).collect();
                    let free: Vec<&&ModEval> = on.iter().filter(|m| m.source != ModSource::Fractured).collect();
                    if st.open(side) > 0 || free.len() != 1 || on.len() < 2 || !State::junk(free[0]) {
                        continue;
                    }
                    let essence = cx
                        .k
                        .essences
                        .iter()
                        .flat_map(|e| e.perfect.iter().map(move |p| (e, p)))
                        .filter(|(e, p)| cx.k.class_in(class, &p.classes) && p.affix.as_deref().unwrap_or(&e.affix) == side)
                        .map(|(e, _)| format!("Perfect Essence of {}", e.name))
                        // an Alloy or corrupted essence of that side removes a mod the same way (SaVeQ's 1.0 tech:
                        // the cheapest one does)
                        .chain(cx.k.special.iter().filter(|s| s.affix == side && cx.k.class_in(class, &s.classes)).map(|s| s.name.clone()))
                        .min_by(|a, b| {
                            let pa = cx.prices.ex(a).unwrap_or(f64::MAX);
                            let pb = cx.prices.ex(b).unwrap_or(f64::MAX);
                            pa.partial_cmp(&pb).unwrap_or(std::cmp::Ordering::Equal)
                        });
                    let Some(essence) = essence else { continue };
                    let mut taken = st.present.clone();
                    if let Some(i) = &free[0].info {
                        taken.remove(&i.family);
                    }
                    let pool = crate::desecrated::pool(&st.base.tags, st.ilvl, &[side], None, &taken);
                    let hit = pool.iter().filter(|m| desecrated_fits(st, m)).count();
                    let p = crate::desecrated::exclusive_odds(hit, pool.len());
                    if p <= 0.0 {
                        continue;
                    }
                    let bone_name = if st.ilvl <= 64 { format!("Gnawed {b}") } else { format!("Preserved {b}") };
                    let omen = if side == "prefix" { "Omen of Sinistral Necromancy" } else { "Omen of Dextral Necromancy" };
                    let pct = p * 100.0;
                    let n = pool.len();
                    cx.step(
                        &mut out,
                        t(lang, &format!("Desecrate/essence döngüsü ({side})"), &format!("Desecrate/essence cycle ({side})")),
                        t(
                            lang,
                            &format!("Bu tarafta fractured olmayan tek mod var. {bone_name} + {omen} yalnızca onu değiştirir; seçenek kötüyse {essence} yalnızca desecrated modu siler (kendi modunu ekler), sonra tekrar kemik. Omen of Light gerekmez. Havuz {n} mod, {hit} tanesi hedefe uyar: döngü başına bir seçenek uyar ~%{pct:.0} (omen bu Lich'ten bir seçeneği garanti eder; Craft of Exile modeli, ağırlıklar eşit varsayıldı)."),
                            &format!("Only one mod on this side isn't fractured. {bone_name} + {omen} can only replace it; if the options are bad, {essence} can only remove the desecrated mod (adding its own), then bone again. No Omen of Light needed. Pool {n} mods, {hit} fit: per cycle an option fits ~{pct:.0}% (1 to 3 of the 3 options are exclusive mods; Craft of Exile's model)."),
                        ),
                        &[bone_name.as_str(), omen, essence.as_str()],
                        Some(Odds { hit: hit as u32, of: n as u32, p, weighted: false, w: None }),
                        "orta",
                        None,
                        66 + 5 * keepers,
                    );
                }
            }

            // Perfect essence + Crystallisation (crafted slot bos ve zayif mod varsa)
            if !st.crafted {
                essence_steps(st, st, cx, &mut out, true);
            }

            // Whittling: en dusuk mod seviyesi kesin hesaplanir.
            let removable: Vec<&ModEval> = st.mods.iter().filter(|m| m.source != ModSource::Fractured && m.info.is_some()).collect();
            if removable.len() >= 2 {
                let min_lvl = removable.iter().map(|m| m.info.as_ref().unwrap().tier_ilvl).min().unwrap();
                let lowest: Vec<&&ModEval> = removable.iter().filter(|m| m.info.as_ref().unwrap().tier_ilvl == min_lvl).collect();
                let all_junk = lowest.iter().all(|m| State::junk(m));
                if all_junk {
                    let target = &lowest[0].text;
                    let tie = if lowest.len() > 1 {
                        Some(t(
                            lang,
                            &format!("{} mod aynı seviyede; aralarından biri silinir.", lowest.len()),
                            &format!("{} mods share the lowest level; one of them is removed.", lowest.len()),
                        ))
                    } else {
                        None
                    };
                    // the new mod rolls after the removal: on the item without that mod (its slot and its family are
                    // free again); with a tie, each of the lowest mods is equally likely to go
                    let each: Vec<Odds> = lowest.iter().filter_map(|m| cx.any_odds(&without(st, m))).collect();
                    let o = (!each.is_empty()).then(|| Odds {
                        p: each.iter().map(|o| o.p).sum::<f64>() / each.len() as f64,
                        w: None,
                        ..each[0].clone()
                    });
                    let odds_txt = o.as_ref().map(|o| cx.fmt_odds(o)).unwrap_or_default();
                    // Bos slot varken once doldurmak daha mantikli
                    let penalty = if open > 0 { 15 } else { 0 };
                    cx.step(&mut out, t(lang, "Chaos + Omen of Whittling", "Chaos + Omen of Whittling"), format!("{} {odds_txt}", t(lang, &format!("Kesin silinecek mod (en düşük mod seviyesi, ilvl {min_lvl}): \"{target}\". Yerine rastgele bir mod gelir."), &format!("Guaranteed to remove the lowest-level mod (ilvl {min_lvl}): \"{target}\". A random mod replaces it."))), &["Chaos Orb", "Omen of Whittling"], o, "orta", tie, 70 + 5 * keepers - penalty);
                }
            }

            // Annul + taraf omeni
            for (side, omen) in [("prefix", "Omen of Sinistral Annulment"), ("suffix", "Omen of Dextral Annulment")] {
                let on: Vec<&ModEval> = st.on_side(side).filter(|m| m.source != ModSource::Fractured).collect();
                let bad = on.iter().filter(|m| State::junk(m)).count() as u32;
                if bad > 0 && !on.is_empty() && keepers >= 2 {
                    let o = Odds { hit: bad, of: on.len() as u32, p: bad as f64 / on.len() as f64, weighted: false, w: None };
                    let sname = if side == "prefix" { "prefix" } else { "suffix" };
                    cx.step(
                        &mut out,
                        format!("Annul + {omen}"),
                        t(
                            lang,
                            &format!("Yalnızca {sname} siler. Zayıf modun silinme şansı {bad}/{}.", on.len()),
                            &format!("Removes a {sname} only. Chance to hit a weak mod: {bad}/{}.", on.len()),
                        ),
                        &["Orb of Annulment", omen],
                        Some(o),
                        "yuksek",
                        None,
                        50 + 20 * bad as i32 / on.len() as i32,
                    );
                }
            }

            // Essence of the Abyss + that side's Crystallisation omen: removes a random mod of the side like the Annul
            // above and adds the Mark of the Abyssal Lord, which the next bone always turns into a desecrated mod of
            // level 40% of the item level or more (poe2wiki). MazBro's 1.0 chest: the cheapest junk remover when a
            // desecration comes next anyway. Not on an item with a desecrated mod (they exclude each other).
            if !st.desecrated && !st.crafted && keepers >= 2 {
                for side in ["prefix", "suffix"] {
                    let on: Vec<&ModEval> = st.on_side(side).filter(|m| m.source != ModSource::Fractured).collect();
                    let bad = on.iter().filter(|m| State::junk(m)).count() as u32;
                    if bad == 0 || on.is_empty() {
                        continue;
                    }
                    let omen = if side == "prefix" { "Omen of Sinistral Crystallisation" } else { "Omen of Dextral Crystallisation" };
                    let other = if side == "prefix" { "suffix" } else { "prefix" };
                    let o = Odds { hit: bad, of: on.len() as u32, p: bad as f64 / on.len() as f64, weighted: false, w: None };
                    let lvl = st.ilvl * 2 / 5;
                    let land = if st.open(other) > 0 {
                        t(
                            lang,
                            &format!(" Mark yarı yarıya {other} tarafına düşer."),
                            &format!(" The Mark lands on the {other} side half the time."),
                        )
                    } else {
                        String::new()
                    };
                    cx.step(
                        &mut out,
                        format!("Essence of the Abyss + {omen}"),
                        t(
                            lang,
                            &format!("Rastgele bir {side} siler (zayıf mod şansı {bad}/{}), yerine Mark of the Abyssal Lord ekler. Sonraki kemik önce Mark'ı en az mod seviyesi {lvl} olan bir desecrated moda çevirir; zaten desecrate edecekseniz en ucuz silme yolu (MazBro).{land}", on.len()),
                            &format!("Removes a random {side} (chance it's a weak mod {bad}/{}) and adds the Mark of the Abyssal Lord. The next bone turns the Mark into a desecrated mod of level {lvl} or more; the cheapest remover when you desecrate next anyway (MazBro).{land}", on.len()),
                        ),
                        &["Essence of the Abyss", omen],
                        Some(o),
                        "orta",
                        None,
                        48 + 20 * bad as i32 / on.len() as i32,
                    );
                }
            }

            // Chaos + Omen of Sinistral/Dextral Erasure: a random mod of that side goes, then a random mod is added (on
            // the item without it). Success: a weak mod goes and the new one is a target mod.
            for (side, omen) in [("prefix", "Omen of Sinistral Erasure"), ("suffix", "Omen of Dextral Erasure")] {
                let on: Vec<&ModEval> = st.on_side(side).filter(|m| m.source != ModSource::Fractured).collect();
                let bad: Vec<&&ModEval> = on.iter().filter(|m| State::junk(m)).collect();
                if bad.is_empty() || keepers < 2 {
                    continue;
                }
                let n = on.len() as f64;
                let mut p = 0.0;
                let mut weighted = true;
                for m in &bad {
                    if let Some(o) = cx.any_odds(&without(st, m)) {
                        weighted &= o.weighted;
                        p += o.p / n;
                    }
                }
                if p <= 0.0 {
                    continue;
                }
                let o = Odds { hit: 0, of: 0, p, weighted, w: None };
                let pct = p * 100.0;
                let (nb, nt) = (bad.len(), on.len());
                cx.step(
                    &mut out,
                    format!("Chaos + {omen}"),
                    t(
                        lang,
                        &format!(
                            "Yalnızca {side} siler (rastgele), sonra rastgele bir mod ekler. Zayıf modun silinme şansı {nb}/{nt}; zayıf mod gidip yerine hedef mod gelme şansı ~%{pct:.0}."
                        ),
                        &format!(
                            "Removes a {side} only (random), then adds a random mod. Chance to hit a weak mod {nb}/{nt}; chance a weak mod goes and a target mod comes ~{pct:.0}%."
                        ),
                    ),
                    &["Chaos Orb", omen],
                    Some(o),
                    "orta",
                    None,
                    55 + 20 * nb as i32 / nt as i32,
                );
            }

            // Desecrated mod kotuyse Omen of Light
            if st.desecrated && st.mods.iter().any(|m| m.source == ModSource::Desecrated && State::junk(m)) {
                cx.step(
                    &mut out,
                    t(lang, "Annul + Omen of Light", "Annul + Omen of Light"),
                    t(
                        lang,
                        "Yalnızca desecrated modu siler; sonra yeniden desecrate edebilirsin.",
                        "Removes only the desecrated mod; you can desecrate again afterwards.",
                    ),
                    &["Orb of Annulment", "Omen of Light"],
                    Some(Odds { hit: 1, of: 1, p: 1.0, weighted: false, w: None }),
                    "dusuk",
                    None,
                    65,
                );
            }

            // Forgemark over the bad desecrated mod (Keyson's 1.0 boots): a marked mod no longer counts as desecrated,
            // so a bone can go on again, for a fraction of an Omen of Light. The mark becomes a random fractured mod at
            // the Reforging Bench, and a bone on a full side deletes a random mod of that side: for items whose other
            // mods on that side matter little
            if cx.league && !st.fractured && st.mods.iter().any(|m| m.source == ModSource::Desecrated && State::junk(m)) {
                if let Some(tiers) = forgemark_tiers(class, cx.k) {
                    let mat = if st.ilvl <= 64 { tiers[0] } else { tiers[1] };
                    cx.step(
                        &mut out,
                        t(lang, &format!("{mat}: desecrated modu işaretle, yeniden desecrate et"), &format!("{mat}: mark the desecrated mod, desecrate again")),
                        t(
                            lang,
                            &format!("Kötü desecrated modun üzerine {mat} (Forgemark) koy: artık desecrated sayılmaz, yeni bir kemik atabilirsin; Omen of Light'tan çok daha ucuz. İşaret Reforging Bench'te rastgele bir fractured moda döner. Item doluyken kemik, yan omen'in tarafından rastgele bir mod siler (işaretler dahil): o taraftaki diğer modlar önemsizken kullan."),
                            &format!("Put {mat} (a Forgemark) on the bad desecrated mod: it no longer counts as desecrated, so another bone can go on, far cheaper than Omen of Light. The mark turns into a random fractured mod at the Reforging Bench. On a full item the bone deletes a random mod of the omen's side (marks included): use it when that side's other mods matter little."),
                        ),
                        &[mat],
                        Some(Odds { hit: 1, of: 1, p: 1.0, weighted: false, w: None }),
                        "orta",
                        None,
                        62,
                    );
                }
            }

            // Upgrading Forgemark (Crimson Copper / Leather / Silver, item level 35 or lower): the chosen mod goes up
            // one tier at the Reforging Bench and becomes fractured. A leveling tool; the bench reforges an item once,
            // so other marks belong on the same item before it goes in.
            if cx.league && !st.fractured && st.ilvl <= 35 {
                let upgrader = upgrading_forgemark(class, cx.k);
                // every keeper below the top tier can take a mark (essence and desecrated mods too): the bench reforges
                // once, so all of them go in the same go (GhazzyTV's 1.0 minion sceptre: +2 minion levels and the damage mod)
                let mut ups: Vec<(&ModEval, u32)> = st
                    .mods
                    .iter()
                    .filter(|m| m.source != ModSource::Fractured && State::keeper(m))
                    .filter_map(|m| m.info.as_ref().map(|i| (m, i.tier)))
                    .filter(|(_, tier)| *tier > 1)
                    .collect();
                ups.sort_by_key(|(m, tier)| (m.relevance != Relevance::Core, *tier));
                if let (Some(mat), false) = (upgrader, ups.is_empty()) {
                    let list = ups
                        .iter()
                        .map(|(m, tier)| format!("\"{}\" T{tier} → T{}", m.text.lines().next().unwrap_or(""), tier - 1))
                        .collect::<Vec<_>>()
                        .join(", ");
                    let n = ups.len();
                    let mats = vec![mat; n];
                    cx.step(
                        &mut out,
                        format!("{mat}: {}", t(lang, &format!("{n} modu bir tier yükselt"), &format!("upgrade {n} mod(s) one tier"))),
                        t(
                            lang,
                            &format!("Her birine bir Upgrading Forgemark koy (item level 35'e kadar; essence ve desecrated modlarda da çalışır): {list}. Reforging Bench'te hepsi bir tier yükselir (item level'ın izin verdiğinin üstüne de) ve fractured kalır. İşaretlenen desecrated mod artık desecrated sayılmaz: yeniden desecrate edebilirsin. Bench item'ı bir kez reforge eder; zayıf modlara Forgemark'ları da aynı seferde koy."),
                            &format!("Put an Upgrading Forgemark on each (item level 35 or lower; works on essence and desecrated mods too): {list}. At the Reforging Bench each goes up one tier (even past what the item level allows) and stays fractured. A marked desecrated mod no longer counts as desecrated, so you can desecrate again. The bench reforges an item once, so mark weak mods with Forgemarks in the same go."),
                        ),
                        &mats,
                        Some(Odds { hit: 1, of: 1, p: 1.0, weighted: false, w: None }),
                        "dusuk",
                        None,
                        60 + 5 * keepers,
                    );
                }
            }

            // Reforging (Conquerors)
            let junk: Vec<&ModEval> = st.mods.iter().filter(|m| State::junk(m)).collect();
            if cx.league && !st.fractured && !junk.is_empty() && keepers >= 2 {
                if let Some(tiers) = forgemark_tiers(class, cx.k) {
                    let n = junk.len();
                    // a Bloodvial takes one weak suffix instead of a Forgemark. Every Bloodforged mod is level 65, so the
                    // item needs item level 65; the base must be able to roll one (game spawn tags: claws, axes,
                    // flails, shields and foci roll none) after the marked mods are gone
                    let taken: HashSet<String> = st
                        .present
                        .iter()
                        .filter(|f| !junk.iter().any(|m| m.info.as_ref().is_some_and(|i| &i.family == *f)))
                        .cloned()
                        .collect();
                    let blood = blood_for(class, cx.k)
                        .filter(|_| st.ilvl >= 65 && junk.iter().any(|m| m.affix.as_deref() == Some("suffix")))
                        .map(|b| (b, crate::bloodforged::pool(&st.base.tags, b, &taken)))
                        .filter(|(_, p)| !p.is_empty());
                    let blood_note = blood
                        .as_ref()
                        .map(|(b, p)| {
                            let total: u32 = p.iter().map(|(_, w)| w).sum();
                            let each = 100.0 * p[0].1 as f64 / total as f64;
                            let names = p.iter().map(|(m, _)| m.text.lines().next().unwrap_or("")).collect::<Vec<_>>().join("; ");
                            t(
                                lang,
                                &format!("{b}: {} Bloodforged moddan biri (hangileri gelebilir: oyun verisi; ağırlıklar bilinmediği için eşit varsayıldı, her biri ~%{each:.0}): {names}.", p.len()),
                                &format!("{b}: one of {} Bloodforged mods (which ones: game data; weights unknown, assumed equal, ~{each:.0}% each): {names}.", p.len()),
                            )
                        })
                        .unwrap_or_default();
                    let blood = blood.map(|(b, _)| b);
                    let mut marks: Vec<&ModEval> = junk.clone();
                    if blood.is_some() {
                        let i = marks.iter().position(|m| m.affix.as_deref() == Some("suffix")).unwrap();
                        marks.remove(i);
                    }
                    // Each Forgemark tier the item allows (plain ones up to item level 64; Greater rolls mod level 35+,
                    // Perfect 50+), its odds and its cost per success: pick the cheapest per success, or the best odds
                    // when prices are missing
                    let mut options: Vec<(&str, Option<Odds>, Option<f64>)> = Vec::new();
                    for (i, mat) in tiers.iter().enumerate() {
                        if (i == 0 && st.ilvl > 64 && *mat != "Raw Bloodstone") || options.iter().any(|(m, _, _)| m == mat) {
                            continue;
                        }
                        let min_lvl = [0, 35, 50][i];
                        let o = reforge_odds(st, &junk, &marks, if *mat == "Raw Bloodstone" { 0 } else { min_lvl }, cx);
                        let per_hit =
                            o.as_ref().filter(|o| o.p > 0.0).and_then(|o| cx.prices.ex(mat).map(|p| p * marks.len() as f64 / o.p));
                        options.push((mat, o, per_hit));
                    }
                    let best = if options.iter().all(|(_, _, c)| c.is_some()) {
                        options.iter().min_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal))
                    } else {
                        options.iter().max_by(|a, b| {
                            let p = |x: &(&str, Option<Odds>, Option<f64>)| x.1.as_ref().map_or(0.0, |o| o.p);
                            p(a).partial_cmp(&p(b)).unwrap_or(std::cmp::Ordering::Equal)
                        })
                    };
                    if let Some((mat, o, _)) = best.cloned() {
                        let mut uses: Vec<&str> = std::iter::repeat_n(mat, marks.len()).collect();
                        uses.extend(blood);
                        let compare = if options.len() > 1 {
                            let parts = options
                                .iter()
                                .map(|(m, o, c)| {
                                    let p = o.as_ref().map_or("?".into(), |o| format!("{:.0}%", o.p * 100.0));
                                    c.map_or(format!("{m} {p}"), |c| format!("{m} {p} (~{c:.0} ex/hit)"))
                                })
                                .collect::<Vec<_>>()
                                .join(" · ");
                            t(lang, &format!(" Tier karşılaştırması: {parts}."), &format!(" Tiers compared: {parts}."))
                        } else {
                            String::new()
                        };
                        let list =
                            junk.iter().map(|m| format!("\"{}\"", m.text.lines().next().unwrap_or(""))).collect::<Vec<_>>().join(", ");
                        cx.step(&mut out, t(lang, "Reforge: zayıf modları işaretle (Conquerors)", "Reforge: mark weak mods (Conquerors)"), t(lang, &format!("{n} mod işaretle: {list}. Reforging Bench'te her işaret, kendi tarafında (prefix/suffix) item'ın normal havuzundan yeni bir FRACTURED moda dönüşür. Bloodvial yalnızca suffix'e, item başına bir tane; Bloodforged moda döner. {} {blood_note}{compare}", o.as_ref().map(|o| format!("En az bir hedef mod gelme şansı ~%{:.0}.", o.p * 100.0)).unwrap_or_default()), &format!("Mark {n} mod(s): {list}. At the Reforging Bench each mark becomes a new FRACTURED mod on its own side (prefix/suffix), from the item's normal pool. A Bloodvial goes on a suffix only, one per item, and becomes a Bloodforged mod. {} {blood_note}{compare}", o.as_ref().map(|o| format!("Chance of at least one target mod: ~{:.0}%.", o.p * 100.0)).unwrap_or_default())), &uses, o, "orta", Some(t(lang, "Reforge'dan sonra item'da fractured mod olur: artık Forgemark ve Fracturing Orb kullanılamaz.", "After the reforge the item has fractured mods: no more Forgemarks and no Fracturing Orb.")), 58 + 4 * keepers);
                    }
                }
            }

            // Fracturing
            let fracturable: Vec<&ModEval> =
                st.mods.iter().filter(|m| m.source != ModSource::Desecrated && m.source != ModSource::Fractured).collect();
            let top = fracturable.iter().filter(|m| m.relevance == Relevance::Core && m.grade == Some(Grade::Great)).count() as u32;
            if !st.fractured && fracturable.len() >= 4 && top >= 1 {
                // weak mods beyond the 4 needed can go first (Annul + side omen, or Chaos + Omen of Whittling for the
                // lowest-level one), so the orb picks among fewer mods (Baskenater)
                let junk = fracturable.iter().filter(|m| State::junk(m)).count();
                let drop = (fracturable.len() - 4).min(junk);
                let prep = if drop > 0 {
                    t(
                        lang,
                        &format!(" Önce {drop} zayıf modu sil (Orb of Annulment + yan omen'i; en düşük seviyeli modsa Chaos Orb + Omen of Whittling): şans {top}/{} olur.", fracturable.len() - drop),
                        &format!(" Remove {drop} weak mod(s) first (Orb of Annulment + a side omen; Chaos Orb + Omen of Whittling if it's the lowest-level mod): the chance becomes {top}/{}.", fracturable.len() - drop),
                    )
                } else {
                    String::new()
                };
                let o = Odds { hit: top, of: fracturable.len() as u32, p: top as f64 / fracturable.len() as f64, weighted: false, w: None };
                cx.step(
                    &mut out,
                    t(lang, "Fracturing Orb", "Fracturing Orb"),
                    t(
                        lang,
                        &format!("Rastgele bir modu kalıcı yapar. En değerli modu kilitleme şansı {top}/{}.{prep}", fracturable.len()),
                        &format!("Locks a random mod permanently. Chance to lock the best mod: {top}/{}.{prep}", fracturable.len()),
                    ),
                    &["Fracturing Orb"],
                    Some(o),
                    "yuksek",
                    Some(t(
                        lang,
                        "1.0: en az 4 fracture edilebilir mod gerekir (desecrated sayılmaz).",
                        "1.0: needs at least 4 fracturable mods (desecrated mods don't count).",
                    )),
                    30 + 10 * top as i32,
                );
            }

            // Divine: iyi modlarin degerleri dusukse
            let low_rolls: Vec<f64> =
                st.mods.iter().filter(|m| State::keeper(m)).filter_map(|m| m.info.as_ref().and_then(|i| i.roll_pct)).collect();
            if !low_rolls.is_empty() && open == 0 {
                let avg = low_rolls.iter().sum::<f64>() / low_rolls.len() as f64;
                if avg < 50.0 {
                    cx.step(&mut out, t(lang, "Divine Orb", "Divine Orb"), t(lang, &format!("İyi modların değerleri aralığın ortalama %{avg:.0}'ında. Divine tüm değerleri yeniden atar (düşebilir de)."), &format!("Good mods are at an average of {avg:.0}% of their ranges. Divine rerolls all values (they can go down).")), &["Divine Orb"], None, "orta", None, 30);
                }
            }

            if keepers <= 1 && open == 0 {
                cx.step(
                    &mut out,
                    t(lang, "Vendor / salvage", "Vendor / salvage"),
                    t(lang, "Craft maliyetine değmez.", "Not worth the crafting cost."),
                    &[],
                    None,
                    "dusuk",
                    None,
                    75,
                );
            }
        }
        _ => {}
    }

    // Quality ve soket
    if matches!(st.rarity, Rarity::Normal | Rarity::Magic | Rarity::Rare) {
        let q = item.quality.unwrap_or(0);
        if let Some(cur) = quality_currency(class, cx.k) {
            if q < 20 {
                cx.step(
                    &mut out,
                    t(lang, "Quality %20", "Quality to 20%"),
                    t(
                        lang,
                        &format!("Şu an %{q}. Satmadan önce ucuz değer artışı (1.0 üst sınırı %50)."),
                        &format!("Currently {q}%. A cheap value boost before selling (1.0 cap is 50%)."),
                    ),
                    &[cur],
                    None,
                    "dusuk",
                    None,
                    20,
                );
            }
        }
    }

    // Forgemaster's Bench (called Reforging Bench before 1.0): 3 failed items of this base become 1 new random item of
    // the same base
    if matches!(st.rarity, Rarity::Magic | Rarity::Rare) && !st.fractured {
        let keepers = st.mods.iter().filter(|m| State::keeper(m)).count();
        if keepers <= 1 {
            if let Some(o) = bench_reforge_odds(st, cx) {
                let pct = o.p * 100.0;
                cx.step(
                    &mut out,
                    t(lang, "Forgemaster's Bench: 3 başarısız base → 1 yeni", "Forgemaster's Bench: 3 failed bases → 1 new"),
                    t(
                        lang,
                        &format!("Aynı base ve rarity'den 3 item koy, aynı base'in rastgele, identify edilmemiş bir item'ı çıkar. Yeni item'ın işlemeye değer çıkma şansı (hedefin ana modu ve toplam 2 hedef mod) ~%{pct:.0} (ağırlıklarla tam hesap; rare 4 modla çıkar varsayımı)."),
                        &format!("Put in 3 items of the same base and rarity; you get a random, unidentified item of that base. Chance the new item is worth working on (a core mod of the goal and two target mods in all): ~{pct:.0}% (exact, from mod weights; assumes a rare comes out with 4 mods)."),
                    ),
                    &[],
                    Some(o),
                    "dusuk",
                    Some(t(
                        lang,
                        "Üç item de aynı base ve aynı rarity'de olmalı, hiçbiri corrupt olmamalı. Sonuç, en düşük item level'ı alır.",
                        "All three must share the base and rarity, none corrupted. The result takes the lowest item level.",
                    )),
                    30,
                );
            }
        }
    }

    out.sort_by_key(|a| std::cmp::Reverse(a.score));
    out
}

/// Forgemaster's Bench (3 items of one base and rarity -> 1 random unidentified item of that base and rarity; maxroll's
/// guide still calls it by its pre-1.0 name, Reforging Bench): the chance the new item is worth working on (a core mod of the goal and two target mods in
/// all), computed exactly over every weighted order of a fresh roll. Assumes a rare comes out with 4 mods (a 3-mod rare comes out with 4) and a magic item with 2.
fn bench_reforge_odds(st: &State, cx: &Ctx) -> Option<Odds> {
    if st.want.is_empty() {
        return None;
    }
    let (max, n) = match st.rarity {
        Rarity::Rare => (3u32, 4usize),
        Rarity::Magic => (1, 2),
        _ => return None,
    };
    let pool = cx.db.roll_pool(st.base, st.ilvl);
    if pool.is_empty() {
        return None;
    }
    let weighted = pool.iter().all(|f| f.weight.is_some());
    let core: Vec<bool> = pool.iter().map(|f| st.core.contains(&f.family)).collect();
    let want: Vec<bool> = pool.iter().map(|f| st.wanted(&f.family)).collect();
    // exact: every order of n weighted rolls without repeats, each roll from what the earlier ones leave open
    #[allow(clippy::too_many_arguments)]
    fn go(
        pool: &[crate::moddb::PoolFamily],
        core: &[bool],
        want: &[bool],
        on: &mut Vec<usize>,
        used: [u32; 2],
        max: u32,
        left: usize,
        has_core: bool,
        wanted: u32,
    ) -> f64 {
        let any_core = core.iter().any(|c| *c);
        if left == 0 {
            return (((!any_core || has_core) && wanted >= 2) as u8) as f64;
        }
        let open: Vec<usize> = (0..pool.len())
            .filter(|&i| {
                let f = &pool[i];
                used[f.side as usize] < max
                    && !on
                        .iter()
                        .any(|&j| j == i || pool[j].blocks.contains(&f.family) || pool[j].groups.iter().any(|g| f.groups.contains(g)))
            })
            .collect();
        let total: f64 = open.iter().map(|&i| pool[i].weight.unwrap_or(1) as f64).sum();
        if total <= 0.0 {
            return go(pool, core, want, on, used, max, 0, has_core, wanted);
        }
        let mut p = 0.0;
        for i in open {
            let mut u = used;
            u[pool[i].side as usize] += 1;
            on.push(i);
            p += pool[i].weight.unwrap_or(1) as f64 / total
                * go(pool, core, want, on, u, max, left - 1, has_core || core[i], wanted + want[i] as u32);
            on.pop();
        }
        p
    }
    let p = go(&pool, &core, &want, &mut Vec::new(), [0, 0], max, n, false, 0);
    Some(Odds { hit: 0, of: 0, p, weighted, w: None })
}

fn two_shots(o: &Odds) -> Odds {
    // Transmute + Augment: iki bagimsiz atis (yaklasik)
    let p = 1.0 - (1.0 - o.p) * (1.0 - o.p);
    Odds { hit: o.hit, of: o.of, p, weighted: o.weighted, w: None }
}

fn blood_for(class: &str, k: &Knowledge) -> Option<&'static str> {
    // Komaki weapons (the game text also says quivers, but no Bloodforged mod spawns on one), Eldra armour (not
    // belts), Rithva amulets and rings, Sevira amulets and belts (Craft of Exile 1.0); always on a suffix, one per item
    if k.class_in(class, &["@martial".into(), "@caster".into(), "Sceptre".into()]) {
        Some("Bloodvial of Komaki")
    } else if k.class_in(class, &["@armour".into()]) {
        Some("Bloodvial of Eldra")
    } else if class == "Belt" {
        Some("Bloodvial of Sevira")
    } else if k.class_in(class, &["Ring".into(), "Amulet".into()]) {
        Some("Bloodvial of Rithva")
    } else {
        None
    }
}

/// Reforging Bench with Forgemarks (Craft of Exile 1.0's reforge): every marked mod leaves the item, then each Forgemark
/// rolls one fractured mod on its own side from the pool the earlier rolls leave open, with the Greater/Perfect
/// minimum modifier level. The chance at least one of them is a target mod; exact up to 4 marks.
fn reforge_odds(st: &State, removed: &[&ModEval], marks: &[&ModEval], min_lvl: u32, cx: &Ctx) -> Option<Odds> {
    if marks.is_empty() || marks.len() > 4 {
        return None;
    }
    let mut after = clone_state(st);
    for m in removed {
        after = without(&after, m);
    }
    let sides: Vec<&str> = marks.iter().map(|m| m.affix.as_deref().unwrap_or("prefix")).collect();
    let mut weighted = true;
    fn go(st: &State, cx: &Ctx, sides: &[&str], present: &mut HashSet<String>, min_lvl: u32, weighted: &mut bool) -> f64 {
        let Some((side, rest)) = sides.split_first() else { return 0.0 };
        let fams = cx.db.open_families_min(st.base, st.ilvl, side, present, min_lvl);
        let total: f64 = fams.iter().map(|f| f.weight.unwrap_or(1) as f64).sum();
        if total <= 0.0 {
            return go(st, cx, rest, present, min_lvl, weighted);
        }
        let mut p = 0.0;
        for f in &fams {
            *weighted &= f.weight.is_some();
            let w = f.weight.unwrap_or(1) as f64 / total;
            if st.wanted(&f.family) {
                p += w;
            } else {
                present.insert(f.family.clone());
                p += w * go(st, cx, rest, present, min_lvl, weighted);
                present.remove(&f.family);
            }
        }
        p
    }
    let mut present = after.present.clone();
    let p = go(&after, cx, &sides, &mut present, min_lvl, &mut weighted);
    Some(Odds { hit: 0, of: 0, p, weighted, w: None })
}

/// Chance that at least one of `n` mods added one after another (Omen of Greater Exaltation: two) is a target mod.
/// Each pick is weighted over the open families of every side with room (or only `side` with a side omen); a missed
/// pick takes its family and its slot before the next one.
/// Omen of Catalysing Exaltation at 20 % catalyst quality: the weight multiplier for mod groups with the quality's
/// tag, 1 + 0.2 x quality (Craft of Exile's emulator, OmenOnExaltConsumeQuality; not in the game files).
const CATALYSING_BOOST: f64 = 1.0 + 0.2 * 20.0;

fn exalt_odds_n(st: &State, n: u32, side: Option<&str>, min_lvl: u32, cx: &Ctx) -> Option<Odds> {
    #[allow(clippy::too_many_arguments)]
    fn go(
        st: &State,
        cx: &Ctx,
        n: u32,
        side: Option<&str>,
        min_lvl: u32,
        present: &mut HashSet<String>,
        used: (u32, u32),
        weighted: &mut bool,
    ) -> f64 {
        if n == 0 {
            return 0.0;
        }
        let mut cands = Vec::new();
        for (i, s) in ["prefix", "suffix"].into_iter().enumerate() {
            let taken = if i == 0 { used.0 } else { used.1 };
            if side.is_some_and(|x| x != s) || taken >= st.cap(s) {
                continue;
            }
            for f in cx.db.open_families_min(st.base, st.ilvl, s, present, min_lvl) {
                cands.push((i, f.family.clone(), f.weight));
            }
        }
        let total: f64 = cands.iter().map(|c| c.2.unwrap_or(1) as f64).sum();
        if total <= 0.0 {
            return 0.0;
        }
        let mut p = 0.0;
        for (i, fam, w) in &cands {
            *weighted &= w.is_some();
            let w = w.unwrap_or(1) as f64 / total;
            if st.wanted(fam) {
                p += w;
            } else {
                present.insert(fam.clone());
                let next = if *i == 0 { (used.0 + 1, used.1) } else { (used.0, used.1 + 1) };
                p += w * go(st, cx, n - 1, side, min_lvl, present, next, weighted);
                present.remove(fam);
            }
        }
        p
    }
    let room = match side {
        Some(s) => st.open(s),
        None => st.open("prefix") + st.open("suffix"),
    };
    if room == 0 {
        return None;
    }
    let mut weighted = true;
    let mut present = st.present.clone();
    let p = go(st, cx, n.min(room), side, min_lvl, &mut present, (st.pre, st.suf), &mut weighted);
    Some(Odds { hit: 0, of: 0, p, weighted, w: None })
}

/// The item after one of its mods is removed (Chaos, Annulment): its slot and its family are free again.
fn without<'a>(s: &State<'a>, m: &ModEval) -> State<'a> {
    let mut n = clone_state(s);
    if let Some(i) = n.mods.iter().position(|x| x.text == m.text) {
        n.mods.remove(i);
    }
    if let Some(info) = &m.info {
        n.present.remove(&info.family);
        if info.affix == "prefix" {
            n.pre = n.pre.saturating_sub(1);
        } else {
            n.suf = n.suf.saturating_sub(1);
        }
    }
    n
}

fn clone_state<'a>(s: &State<'a>) -> State<'a> {
    State {
        base: s.base,
        class: s.class.clone(),
        ilvl: s.ilvl,
        rarity: s.rarity,
        mods: s.mods.clone(),
        pre: s.pre,
        suf: s.suf,
        max: s.max,
        crafted: s.crafted,
        desecrated: s.desecrated,
        fractured: s.fractured,
        present: s.present.clone(),
        core: s.core.clone(),
        want: s.want.clone(),
    }
}

/// Essence secenekleri. `perfect` true ise rare item icin Perfect/ozel essence + Crystallisation.
fn essence_steps(st: &State, after: &State, cx: &Ctx, out: &mut Vec<Step>, perfect: bool) {
    let lang = cx.lang;
    let class = st.class.as_str();
    if !perfect {
        // Magic -> Rare essence (Lesser/normal/Greater)
        for e in &cx.k.essences {
            for s in &e.slots {
                if !cx.k.class_in(class, &s.classes) {
                    continue;
                }
                let fam = s.family.clone().or(e.family.clone());
                if fam.as_ref().is_some_and(|f| st.present.contains(f)) {
                    continue;
                }
                let rel = fam
                    .as_ref()
                    .map(|f| {
                        if st.core.contains(f) {
                            2
                        } else if st.want.contains(f) {
                            1
                        } else {
                            0
                        }
                    })
                    .unwrap_or(0);
                if rel == 0 {
                    continue;
                }
                let (name, text) = match (&s.greater, &s.normal) {
                    (Some(g), _) => (format!("Greater Essence of {}", e.name), g.clone()),
                    (None, Some(n)) => (format!("Essence of {}", e.name), n.clone()),
                    _ => continue,
                };
                let side_full = after.open(&e.affix) == 0;
                if side_full {
                    continue;
                }
                let detail = t(
                    lang,
                    &format!("Rare yapar ve garantili ekler: {text} ({}). Crafted slotu kullanır.", e.affix),
                    &format!("Goes rare and guarantees: {text} ({}). Uses the crafted slot.", e.affix),
                );
                cx.step(
                    out,
                    name.to_string(),
                    detail,
                    &[name.as_str()],
                    Some(Odds { hit: 1, of: 1, p: 1.0, weighted: false, w: None }),
                    "dusuk",
                    None,
                    50 + 10 * rel,
                );
                let _ = &e.id;
            }
        }
        return;
    }
    // Rare: Perfect / ozel essence + Crystallisation
    let mut opts: Vec<(String, String, String, Option<String>, bool)> = Vec::new(); // (name, text, affix, family, verified)
    for e in &cx.k.essences {
        for p in &e.perfect {
            if cx.k.class_in(class, &p.classes) {
                let affix = p.affix.clone().unwrap_or_else(|| e.affix.clone());
                opts.push((format!("Perfect Essence of {}", e.name), p.text.clone(), affix, p.family.clone(), p.verified));
            }
        }
    }
    for s in &cx.k.special {
        if cx.k.class_in(class, &s.classes) {
            opts.push((s.name.clone(), s.text.clone(), s.affix.clone(), s.family.clone(), true));
        }
    }
    for (name, text, affix, fam, verified) in opts {
        let Some(f) = &fam else { continue };
        if !(st.core.contains(f) || st.want.contains(f)) || st.present.contains(f) {
            continue;
        }
        // Silinecek taraf: once ayni taraf (yer acmak gerekir), zayif mod olmali.
        let side_full = st.open(&affix) == 0;
        let remove_side = if side_full { affix.clone() } else { opposite(&affix).to_string() };
        let on: Vec<&ModEval> = st.on_side(&remove_side).filter(|m| m.source != ModSource::Fractured).collect();
        let bad = on.iter().filter(|m| State::junk(m)).count() as u32;
        if on.is_empty() || bad == 0 {
            continue;
        }
        let omen = if remove_side == "prefix" { "Omen of Sinistral Crystallisation" } else { "Omen of Dextral Crystallisation" };
        let o = Odds { hit: bad, of: on.len() as u32, p: bad as f64 / on.len() as f64, weighted: false, w: None };
        let warn = (!verified).then(|| {
            t(
                lang,
                "1.0 değeri kaynaklarda çelişkili; oyunda üzerine gelerek kontrol et.",
                "1.0 value is disputed; hover in game to check.",
            )
        });
        // a full item leaves the essence no choice: it removes a mod of its own side, no omen needed (FGKorbyn21's and
        // Arkk's 1.0 crafts)
        let item_full = st.open("prefix") == 0 && st.open("suffix") == 0;
        let detail = if item_full {
            t(
                lang,
                &format!("Garantili ekler: {text} ({affix}). Item dolu: essence yer açmak için bir {affix} silmek zorunda, Crystallisation omen'i gerekmez; zayıf mod silinme şansı {bad}/{}. Crafted slotu kullanır.", on.len()),
                &format!("Guarantees: {text} ({affix}). The item is full: the essence must remove a {affix} to make room, so no Crystallisation omen is needed; chance to remove a weak mod {bad}/{}. Uses the crafted slot.", on.len()),
            )
        } else {
            t(
                lang,
                &format!("Garantili ekler: {text} ({affix}). {omen} ile yalnızca {remove_side} silinir; zayıf mod silinme şansı {bad}/{}. Crafted slotu kullanır.", on.len()),
                &format!("Guarantees: {text} ({affix}). With {omen} only a {remove_side} is removed; chance to remove a weak mod {bad}/{}. Uses the crafted slot.", on.len()),
            )
        };
        let score = 62 + if st.core.contains(f) { 10 } else { 0 };
        if item_full {
            cx.step(out, name.clone(), detail, &[name.as_str()], Some(o), "orta", warn, score);
        } else {
            cx.step(out, format!("{name} + {omen}"), detail, &[name.as_str(), omen], Some(o), "orta", warn, score);
        }
    }
}

fn opposite(side: &str) -> &'static str {
    if side == "prefix" {
        "suffix"
    } else {
        "prefix"
    }
}

/// Planlayici: secilen base + ilvl icin hedef aileleri ve rotalar (item olmadan).
#[derive(Debug, Clone, Serialize)]
pub struct BasePlan {
    pub base: String,
    pub class: String,
    pub ilvl: u32,
    pub drop_level: u32,
    pub archetypes: Vec<ArchetypeRef>,
    pub archetype: Option<String>,
    pub archetype_note: Option<String>,
    pub families: Vec<PlanFamily>,
    pub routes: Vec<RouteView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlanFamily {
    pub family: String,
    pub affix: String,
    pub best_text: String,
    pub best_tier: u32,
    pub tiers: u32,
    pub top_ilvl: u32,
    /// "core" | "want" | "other"
    pub relevance: Relevance,
}

pub fn plan_for_base(base_name: &str, ilvl: u32, archetype: Option<&str>, cx: &Ctx) -> Option<BasePlan> {
    let base = cx.db.base_by_name(base_name)?;
    let class = base.class.clone();
    let cands = cx.k.archetypes_for(&class);
    let chosen = archetype.and_then(|id| cands.iter().copied().find(|a| a.id == id)).or_else(|| cands.first().copied());
    let (core, want) = chosen.map(|a| (cx.k.expand_families(&a.core), cx.k.expand_families(&a.want))).unwrap_or_default();
    let mut families: Vec<PlanFamily> = cx
        .db
        .families(base, ilvl)
        .into_iter()
        .map(|f| PlanFamily {
            relevance: if core.contains(&f.family) {
                Relevance::Core
            } else if want.contains(&f.family) {
                Relevance::Want
            } else {
                Relevance::Other
            },
            family: f.family,
            affix: f.affix,
            best_text: f.best_text,
            best_tier: f.best_tier,
            tiers: f.tiers,
            top_ilvl: f.top_ilvl,
        })
        .collect();
    let rank = |r: Relevance| match r {
        Relevance::Core => 0,
        Relevance::Want => 1,
        Relevance::Other => 2,
    };
    families.sort_by(|a, b| rank(a.relevance).cmp(&rank(b.relevance)).then(a.affix.cmp(&b.affix)).then(a.family.cmp(&b.family)));
    let routes = route_views(&class, chosen.map(|a| a.id.as_str()), None, None, cx)
        .into_iter()
        .map(|mut r| {
            r.ilvl_ok = r.min_ilvl.map(|m| ilvl >= m);
            r
        })
        .collect();
    Some(BasePlan {
        base: base_name.to_string(),
        class,
        ilvl,
        drop_level: base.drop_level,
        archetypes: cands.iter().map(|a| ArchetypeRef { id: a.id.clone(), name: a.name.get(cx.lang), score: 0 }).collect(),
        archetype: chosen.map(|a| a.id.clone()),
        archetype_note: chosen.and_then(|a| a.note.as_ref().map(|n| n.get(cx.lang))),
        families,
        routes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse;

    #[test]
    fn report_reads_a_kolrs_hunt_mod() {
        // a crafted Kolr's Hunt glove: the Marksman mod is identified, not unknown
        let db = ModDb::load_default().unwrap();
        let k = Knowledge::load().unwrap();
        let p = prices();
        let cx = Ctx { db: &db, k: &k, prices: &p, lang: Lang::En, league: true };
        let it = parse("Item Class: Gloves\nRarity: Rare\nGrim Grip\nOrnate Gauntlets\n--------\nItem Level: 82\n--------\nAdds 9 to 16 Physical Damage to Attacks\n+2 to Level of all Projectile Skills\n").unwrap();
        let r = report(&it, None, &cx).unwrap();
        assert!(r.mods.iter().all(|m| m.info.is_some()), "{:?}", r.mods.iter().map(|m| (&m.text, m.info.is_some())).collect::<Vec<_>>());
        assert!(r.archetype_note.as_deref().unwrap_or("").contains("Kolr"));
        let plain = parse("Item Class: Gloves\nRarity: Rare\nGrim Grip\nOrnate Gauntlets\n--------\nItem Level: 82\n--------\nAdds 9 to 16 Physical Damage to Attacks\n").unwrap();
        assert!(!report(&plain, None, &cx).unwrap().archetype_note.unwrap_or_default().contains("Kolr"));
    }

    fn prices() -> PriceDb {
        let mut p = PriceDb { league: "T".into(), divine_in_ex: 180.0, ..Default::default() };
        for (n, v) in [
            ("Exalted Orb", 1.0),
            ("Orb of Annulment", 34.0),
            ("Chaos Orb", 6.7),
            ("Omen of Whittling", 300.0),
            ("Omen of Sinistral Exaltation", 6.0),
            ("Omen of Dextral Exaltation", 11.0),
            ("Preserved Rib", 12.0),
            ("Ancient Rib", 183.0),
            ("Regal Orb", 0.5),
            ("Greater Essence of the Body", 3.0),
            ("Greater Essence of Grounding", 3.0),
            ("Orb of Transmutation", 0.1),
            ("Orb of Augmentation", 0.1),
        ] {
            p.insert(n, "Currency", v);
        }
        p
    }

    struct Fx {
        db: ModDb,
        k: Knowledge,
        p: PriceDb,
    }

    fn fx() -> Fx {
        Fx { db: ModDb::load_default().unwrap(), k: Knowledge::load().unwrap(), p: prices() }
    }

    impl Fx {
        fn cx(&self) -> Ctx<'_> {
            Ctx { db: &self.db, k: &self.k, prices: &self.p, lang: Lang::Tr, league: true }
        }
    }

    #[test]
    fn knowledge_families_exist_in_moddb() {
        let f = fx();
        let all: HashSet<String> = f.db.all_families();
        let missing: Vec<String> = f.k.referenced_families().into_iter().filter(|x| !all.contains(x)).collect();
        assert!(missing.is_empty(), "moddb'de olmayan aileler: {missing:?}");
    }

    #[test]
    fn every_class_has_an_archetype_and_route() {
        let f = fx();
        for class in [
            "Boots",
            "Body Armour",
            "Helmet",
            "Gloves",
            "Ring",
            "Amulet",
            "Belt",
            "Wand",
            "Staff",
            "Focus",
            "Sceptre",
            "Quiver",
            "Jewel",
            "Bow",
            "Crossbow",
            "Spear",
            "Two Hand Mace",
            "Warstaff",
            "TowerShield",
        ] {
            assert!(!f.k.archetypes_for(class).is_empty(), "archetype yok: {class}");
            assert!(!f.k.routes_for(class, None).is_empty(), "rota yok: {class}");
        }
    }

    #[test]
    fn boots_report_infers_ms_archetype_and_suggests_prefix_or_suffix() {
        let f = fx();
        let it = parse("Item Class: Boots\nRarity: Rare\nGale Track\nDragonscale Boots\n--------\nItem Level: 82\n--------\n35% increased Movement Speed\n+40% to Fire Resistance\n+38% to Cold Resistance\n+12 to Dexterity\n").unwrap();
        let r = report(&it, None, &f.cx());
        let Some(r) = r else {
            // Base adi verisetinde yoksa testi baska base ile yap
            panic!("base bulunamadi");
        };
        assert_eq!(r.archetype.as_ref().unwrap().id, "boots-ms", "{:?}", r.archetypes);
        assert!(r.mods.iter().any(|m| m.info.as_ref().is_some_and(|i| i.family == "MovementVelocity" && i.affix == "prefix")));
        assert_eq!(r.prefixes, 1);
        assert_eq!(
            r.suffixes,
            3,
            "{:#?}",
            r.mods.iter().map(|m| (&m.text, &m.affix, m.info.as_ref().map(|i| (&i.family, i.tier)))).collect::<Vec<_>>()
        );
        // Suffix'ler dolu: prefix omeni onerilmeli
        assert!(
            r.steps.iter().any(|s| s.title.contains("Sinistral Exaltation")),
            "{:#?}",
            r.steps.iter().map(|s| &s.title).collect::<Vec<_>>()
        );
        assert!(!r.steps.iter().any(|s| s.title.contains("Dextral Exaltation")));
        assert!(!r.routes.is_empty());
    }

    #[test]
    fn whittling_targets_lowest_level_mod() {
        let f = fx();
        // +15 life (Hale/Healthy, dusuk seviye) en dusuk seviyeli mod
        let it = parse("Item Class: Body Armours\nRarity: Rare\nDoom Shell\nConqueror Plate\n--------\nItem Level: 82\n--------\n+15 to maximum Life\n+40% to Fire Resistance\n+40% to Cold Resistance\n+40% to Lightning Resistance\n+30% to Chaos Resistance\n+200 to Armour\n").unwrap();
        let r = report(&it, Some("armour-life-res"), &f.cx()).unwrap();
        let w = r.steps.iter().find(|s| s.title.contains("Whittling")).expect("whittling onerilmeli");
        assert!(w.detail.contains("+15 to maximum Life"), "{}", w.detail);
        // the new mod rolls after the removal, so a full item still has odds (the life slot is free again)
        assert!(w.odds.as_ref().is_some_and(|o| o.p > 0.0), "{:?}", w.odds);
    }

    #[test]
    fn failed_rare_suggests_reforging_bench_with_exact_odds() {
        let f = fx();
        let it = parse(
            "Item Class: Boots
Rarity: Rare
Grim Track
Dragonscale Boots
--------
Item Level: 82
--------
+12 to Stun Threshold
12% reduced Attribute Requirements
+5% to Chaos Resistance
",
        )
        .unwrap();
        let r = report(&it, Some("boots-ms"), &f.cx()).unwrap();
        let s = r.steps.iter().find(|s| s.title.contains("Forgemaster's Bench")).expect("forgemaster's bench step");
        let o = s.odds.as_ref().unwrap();
        // exact enumeration in tools (Node, same weights and block rules) gives 0.2161
        assert!(o.weighted && (o.p - 0.2161).abs() < 0.001, "{o:?}");
        // a weapon with ~40 families stays fast
        let bow = parse(
            "Item Class: Bows
Rarity: Rare
Grim Bane
Warmonger Bow
--------
Item Level: 82
--------
+12 to Dexterity
12% reduced Attribute Requirements
",
        )
        .unwrap();
        let t0 = std::time::Instant::now();
        let r = report(&bow, Some("martial-phys"), &f.cx()).unwrap();
        assert!(r.steps.iter().any(|s| s.title.contains("Forgemaster's Bench")));
        assert!(t0.elapsed().as_millis() < 3000, "{:?}", t0.elapsed());
    }

    #[test]
    fn greater_exaltation_adds_two_mods_with_exact_odds() {
        // the ring from a 1.0 streamer craft: one prefix, full suffixes, then Greater Exalted Orb + Omen of Greater
        // Exaltation puts two prefixes on it
        let f = fx();
        let it = parse(
            "Item Class: Rings
Rarity: Rare
Hypnotic Loop
Sapphire Ring
--------
Item Level: 82
--------
+21% to Cold Resistance
+124 to maximum Life
+38% to Fire Resistance
+16% to Chaos Resistance
",
        )
        .unwrap();
        let r = report(&it, None, &f.cx()).unwrap();
        let ge = r.steps.iter().find(|s| s.uses.iter().any(|u| u == "Omen of Greater Exaltation")).expect("greater exaltation step");
        let one = r.steps.iter().find(|s| s.title == "Exalted Orb").and_then(|s| s.odds.as_ref()).expect("exalt").p;
        let two = ge.odds.as_ref().unwrap().p;
        // two picks from the same prefix pool: 1 - (1-p)(1-p') with p' a little higher, so above 1-(1-p)^2 and below 1
        assert!(two > 1.0 - (1.0 - one).powi(2) - 1e-9 && two < 1.0, "one {one} two {two}");
        assert!(!ge.uses.iter().any(|u| u.contains("Sinistral")), "suffixes are full, no side omen needed: {:?}", ge.uses);
    }

    #[test]
    fn erasure_odds_stay_below_the_chance_to_hit_a_weak_mod() {
        let f = fx();
        let it = parse(
            "Item Class: Boots
Rarity: Rare
Grim Track
Dragonscale Boots
--------
Item Level: 82
--------
+150 to maximum Life
30% increased Movement Speed
+12 to Stun Threshold
12% reduced Attribute Requirements
",
        )
        .unwrap();
        let r = report(&it, Some("boots-ms"), &f.cx()).unwrap();
        let er: Vec<_> = r.steps.iter().filter(|s| s.title.contains("Erasure")).collect();
        assert!(!er.is_empty(), "{:?}", r.steps.iter().map(|s| &s.title).collect::<Vec<_>>());
        for s in er {
            let p = s.odds.as_ref().unwrap().p;
            // prefixes: life, movement speed, weak stun (1 of 3); suffix: weak attribute requirements (1 of 1)
            let cap = if s.title.contains("Sinistral") { 1.0 / 3.0 } else { 1.0 };
            assert!(p > 0.0 && p < cap, "{} {p}", s.title);
            assert!(s.uses.iter().any(|u| u == "Chaos Orb"));
        }
    }

    #[test]
    fn abyss_essence_removes_a_junk_mod_before_a_desecration() {
        let f = fx();
        let text = "Item Class: Boots
Rarity: Rare
Grim Track
Dragonscale Boots
--------
Item Level: 82
--------
+150 to maximum Life
30% increased Movement Speed
+12 to Stun Threshold
12% reduced Attribute Requirements
";
        let r = report(&parse(text).unwrap(), Some("boots-ms"), &f.cx()).unwrap();
        let s = r.steps.iter().find(|s| s.title == "Essence of the Abyss + Omen of Dextral Crystallisation").expect("abyss step");
        assert_eq!(s.odds.as_ref().unwrap().p, 1.0);
        assert!(s.detail.contains(" 32 "), "{}", s.detail);
        // a desecrated mod excludes the Mark
        let r = report(&parse(&format!("{text}+20% to Cold Resistance (desecrated)\n")).unwrap(), Some("boots-ms"), &f.cx()).unwrap();
        assert!(!r.steps.iter().any(|s| s.title.starts_with("Essence of the Abyss")));
    }

    #[test]
    fn lich_omen_targets_the_best_desecrated_pool() {
        let f = fx();
        let it = parse(
            "Item Class: Rings
Rarity: Rare
Hypnotic Loop
Sapphire Ring
--------
Item Level: 82
--------
+124 to maximum Life
+21% to Cold Resistance
+38% to Fire Resistance
",
        )
        .unwrap();
        let r = report(&it, Some("ring-res"), &f.cx()).unwrap();
        let plain = r.steps.iter().find(|s| s.title.starts_with("Desecrate (")).expect("desecrate");
        // every Lich has a resistance suffix here: with one option guaranteed from the Lich (Craft of Exile's model)
        // the omen is no clear gain, so no omen step; when one is listed it beats the plain bone
        if let Some(lich) = r.steps.iter().find(|s| s.title.starts_with("Desecrate + Omen of the")) {
            assert!(lich.odds.as_ref().unwrap().p > plain.odds.as_ref().map_or(0.0, |o| o.p) + 0.05);
            assert!(lich.uses.iter().any(|u| u.contains("Collarbone")));
        }
        assert!(plain.odds.as_ref().is_some_and(|o| o.p > 0.2 && o.p < 0.4), "{:?}", plain.odds);
    }

    #[test]
    fn catalysing_step_uses_craft_of_exiles_boost() {
        let f = fx();
        let it = parse(
            "Item Class: Rings
Rarity: Rare
Hypnotic Loop
Sapphire Ring
--------
Item Level: 82
--------
+124 to maximum Life
+21% to Cold Resistance
+38% to Fire Resistance
",
        )
        .unwrap();
        let r = report(&it, Some("ring-res"), &f.cx()).unwrap();
        let s = r.steps.iter().find(|s| s.uses.iter().any(|u| u == "Omen of Catalysing Exaltation")).expect("catalysing step");
        assert!(s.uses[0].ends_with("Catalyst"));
        // Craft of Exile: x5 weight for the favoured groups at 20 % quality, so better than the plain share
        let o = s.odds.as_ref().expect("odds from the x5 model");
        let plain = r.steps.iter().find(|s| s.uses == ["Exalted Orb"]).and_then(|s| s.odds.as_ref()).map(|o| o.p);
        assert!(o.p > plain.unwrap_or(0.0) && o.p < 1.0);
    }

    #[test]
    fn upgrading_forgemark_only_up_to_item_level_35() {
        let f = fx();
        let text = |ilvl: u32| {
            format!("Item Class: Boots\nRarity: Rare\nGrim Track\nFeatherweight Boots\n--------\nItem Level: {ilvl}\n--------\n+40 to maximum Life\n20% increased Movement Speed\n+12% to Fire Resistance\n")
        };
        let r = report(&parse(&text(30)).unwrap(), Some("boots-ms"), &f.cx()).unwrap();
        let s = r.steps.iter().find(|s| s.uses.iter().any(|u| u == "Crimson Leather")).expect("upgrading step");
        assert!(s.detail.contains("→"), "{}", s.detail);
        let r = report(&parse(&text(40)).unwrap(), Some("boots-ms"), &f.cx()).unwrap();
        assert!(!r.steps.iter().any(|s| s.uses.iter().any(|u| u == "Crimson Leather")));
    }

    #[test]
    fn fracture_step_says_to_drop_weak_mods_first() {
        let f = fx();
        let it = parse("Item Class: Amulets\nRarity: Rare\nHypnotic Choker\nAmber Amulet\n--------\nItem Level: 82\n--------\n+160 to maximum Life\n10% increased Light Radius\n+30 to Accuracy Rating\n+40% to Cold Resistance\n+38% to Fire Resistance\n+12 to Strength\n").unwrap();
        let r = report(&it, Some("ring-res"), &f.cx()).unwrap();
        let s = r
            .steps
            .iter()
            .find(|s| s.uses.iter().any(|u| u == "Fracturing Orb"))
            .unwrap_or_else(|| panic!("{:?}", r.mods.iter().map(|m| (&m.text, &m.relevance, m.grade)).collect::<Vec<_>>()));
        assert!(s.detail.contains("Whittling"), "{}", s.detail);
    }

    #[test]
    fn desecrate_essence_cycle_when_one_side_has_one_free_mod() {
        let f = fx();
        let it = parse("Item Class: Amulets\nRarity: Rare\nHypnotic Choker\nAmber Amulet\n--------\nItem Level: 82\n--------\n+124 to maximum Life\n+40% to Cold Resistance (fractured)\n+38% to Fire Resistance (fractured)\n10% increased Light Radius\n+30 to Accuracy Rating\n").unwrap();
        let r = report(&it, Some("ring-res"), &f.cx()).unwrap();
        let c = r.steps.iter().find(|s| s.title.contains("cycle") || s.title.contains("döngüsü")).expect("cycle step");
        assert!(c.uses.iter().any(|u| u == "Omen of Dextral Necromancy"));
        assert!(c.uses.iter().any(|u| u.starts_with("Perfect Essence")));
        // an Alloy of that side does the same job: the cheapest one is used
        let mut f = fx();
        f.p.insert("Swift Alloy", "Currency", 0.5);
        let ring = parse("Item Class: Rings\nRarity: Rare\nX\nSapphire Ring\n--------\nItem Level: 82\n--------\n+80 to maximum Life\n+40% to Cold Resistance (fractured)\n+38% to Fire Resistance (fractured)\n10% increased Light Radius\n+30 to Accuracy Rating\n").unwrap();
        let r = report(&ring, Some("ring-res"), &f.cx()).unwrap();
        let c = r.steps.iter().find(|s| s.title.contains("cycle") || s.title.contains("döngüsü"));
        assert!(c.is_some_and(|c| c.uses.iter().any(|u| u == "Swift Alloy")), "{:?}", r.steps.iter().map(|s| &s.title).collect::<Vec<_>>());
    }

    #[test]
    fn putrefaction_for_junk_rares_and_regal_waits_for_augment() {
        let f = fx();
        let junk = parse("Item Class: Amulets\nRarity: Rare\nHypnotic Choker\nAmber Amulet\n--------\nItem Level: 82\n--------\n10% increased Light Radius\n+30 to Accuracy Rating\n").unwrap();
        let r = report(&junk, Some("ring-res"), &f.cx()).unwrap();
        let p = r.steps.iter().find(|s| s.uses.iter().any(|u| u == "Omen of Putrefaction")).expect("putrefaction step");
        assert!(p.uses.iter().any(|u| u == "Preserved Collarbone") && p.warn.is_some());
        let magic = parse(
            "Item Class: Amulets\nRarity: Magic\nAmber Amulet of the Kiln\n--------\nItem Level: 82\n--------\n+38% to Fire Resistance\n",
        )
        .unwrap();
        let r = report(&magic, Some("ring-res"), &f.cx()).unwrap();
        let regal = r.steps.iter().find(|s| s.uses.iter().any(|u| u == "Regal Orb")).unwrap();
        let aug = r.steps.iter().position(|s| s.uses.iter().any(|u| u == "Orb of Augmentation")).unwrap();
        assert!(regal.warn.is_some());
        assert!(aug < r.steps.iter().position(|s| s.uses.iter().any(|u| u == "Regal Orb")).unwrap());
    }

    #[test]
    fn essence_on_a_full_item_needs_no_crystallisation_omen() {
        let f = fx();
        // full boots without movement speed: Hysteria must take a prefix, the junk one with chance 1/3
        let it = parse("Item Class: Boots\nRarity: Rare\nGrim Track\nVaal Greaves\n--------\nItem Level: 82\n--------\n+150 to maximum Life\n85% increased Armour\n+20 to Armour\n+38% to Fire Resistance\n+35% to Cold Resistance\n+30% to Lightning Resistance\n").unwrap();
        let r = report(&it, None, &f.cx()).unwrap();
        let titles: Vec<&str> = r.steps.iter().map(|s| s.title.as_str()).collect();
        let h = r.steps.iter().find(|s| s.title.starts_with("Essence of Hysteria")).unwrap_or_else(|| panic!("{titles:?}"));
        assert!(!h.title.contains("Crystallisation") && h.uses == vec!["Essence of Hysteria".to_string()], "{}", h.title);
    }

    #[test]
    fn forgemark_frees_a_bad_desecrated_mod() {
        let f = fx();
        // a resist amulet with an off-goal desecrated suffix: a Forgemark lets the bone go on again
        let it = parse("Item Class: Amulets\nRarity: Rare\nHypnotic Choker\nAmber Amulet\n--------\nItem Level: 82\n--------\n+120 to maximum Life\n+38% to Fire Resistance\n+35% to Cold Resistance\nAura Skills have 12% increased Magnitudes (desecrated)\n").unwrap();
        let r = report(&it, Some("ring-res"), &f.cx()).unwrap();
        let fm = r.steps.iter().find(|s| s.title.contains("desecrated modu işaretle"));
        assert!(r.steps.iter().any(|s| s.uses.iter().any(|u| u == "Omen of Light")));
        let fm = fm.expect("forgemark step next to Omen of Light");
        assert_eq!(fm.uses, vec!["Auric Gold".to_string()]);
    }

    #[test]
    fn reforge_step_has_exact_odds_and_follows_1_0_rules() {
        let f = fx();
        let it = parse(
            "Item Class: Boots
Rarity: Rare
Grim Track
Dragonscale Boots
--------
Item Level: 82
--------
+150 to maximum Life
30% increased Movement Speed
+12 to Stun Threshold
12% reduced Attribute Requirements
",
        )
        .unwrap();
        let r = report(&it, Some("boots-ms"), &f.cx()).unwrap();
        let s = r.steps.iter().find(|s| s.title.contains("Reforge")).expect("reforge step");
        // ilvl 82: Perfect Forgemark (Undying Hide) for armour; a Bloodvial of Eldra takes the weak suffix
        assert!(s.uses.iter().any(|u| u == "Undying Hide") && s.uses.iter().any(|u| u == "Bloodvial of Eldra"), "{:?}", s.uses);
        let o = s.odds.as_ref().expect("odds");
        // the weak stun line is the hybrid evasion prefix: one Perfect prefix mark (level 50+) without life and
        // movement speed: evasion families 6000 of 8000 (checked by hand from weights.json)
        assert!(o.weighted && (o.p - 0.75).abs() < 1e-9, "{o:?}");
        // the Bloodvial's options come from the game's spawn tags: boots roll 3 Bloodforged mods, 33% each
        assert!(s.detail.contains("3 Bloodforged") && s.detail.contains("Immune to Chill"), "{}", s.detail);
        // with prices the cheapest tier per success wins: Greater 71% at 2 ex beats Perfect 75% at 50 ex
        let mut f = fx();
        f.p.insert("Incurable Hide", "Forgemarks", 2.0);
        f.p.insert("Undying Hide", "Forgemarks", 50.0);
        let r = report(&it, Some("boots-ms"), &f.cx()).unwrap();
        let s = r.steps.iter().find(|s| s.title.contains("Reforge")).expect("reforge step");
        assert!(s.uses.iter().any(|u| u == "Incurable Hide"), "{:?}", s.uses);
        assert!(s.detail.contains("Incurable Hide 71%") && s.detail.contains("ex/hit"), "{}", s.detail);
    }

    #[test]
    fn plan_lists_families_with_ilvl_caps() {
        let f = fx();
        let p = plan_for_base("Conqueror Plate", 60, Some("armour-life-res"), &f.cx()).unwrap();
        let life = p.families.iter().find(|x| x.family == "IncreasedLife").unwrap();
        assert_eq!(life.relevance, Relevance::Core);
        assert!(life.best_tier > 1);
        assert!(!p.routes.is_empty());
    }

    /// Prints the advisor's steps for an item text file and target:
    /// ADVISOR_ITEM=path ADVISOR_TARGET=boots-ms cargo test -p poe-core print_advice -- --ignored --nocapture
    #[test]
    #[ignore]
    fn print_advice() {
        let text = std::fs::read_to_string(std::env::var("ADVISOR_ITEM").expect("ADVISOR_ITEM")).unwrap();
        let target = std::env::var("ADVISOR_TARGET").ok();
        let f = fx();
        let cx = Ctx { db: &f.db, k: &f.k, prices: &f.p, lang: Lang::En, league: true };
        let r = report(&parse(&text).unwrap(), target.as_deref(), &cx).unwrap();
        for s in &r.steps {
            println!("STEP {} | {:?} | p={:?}", s.title, s.uses, s.odds.as_ref().map(|o| o.p));
        }
    }

    /// Arayuz onizlemesi icin ornek veri uretir: FIXTURE_OUT=yol cargo test dump_ui_fixture -- --ignored
    #[test]
    #[ignore]
    fn dump_ui_fixture() {
        let out = std::env::var("FIXTURE_OUT").expect("FIXTURE_OUT");
        let prices = std::env::var("PRICES").ok().and_then(|p| crate::prices::load_cache(std::path::Path::new(&p))).unwrap_or_else(|| {
            // the test prices plus what the recipe needs (poe.ninja, Dec 2026)
            let mut p = prices();
            for (n, v) in [
                ("Greater Orb of Transmutation", 1.0),
                ("Perfect Orb of Transmutation", 20.0),
                ("Greater Orb of Augmentation", 1.0),
                ("Perfect Orb of Augmentation", 25.0),
                ("Greater Regal Orb", 3.0),
                ("Perfect Regal Orb", 40.0),
                ("Greater Exalted Orb", 15.7),
                ("Perfect Exalted Orb", 177.1),
                ("Omen of Greater Exaltation", 8.8),
                ("Omen of Sinistral Annulment", 20.0),
                ("Omen of Dextral Annulment", 20.0),
                ("Greater Essence of Opulence", 4.0),
                ("Omen of Light", 250.0),
                ("Omen of Abyssal Echoes", 60.0),
                ("Omen of Sinistral Necromancy", 5.0),
                ("Omen of Dextral Necromancy", 5.0),
            ] {
                p.insert(n, "Currency", v);
            }
            p
        });
        let db = ModDb::load_default().unwrap();
        let k = Knowledge::load().unwrap();
        let ts = crate::trade::TradeStats::load().unwrap();
        let mut res = serde_json::Map::new();
        for lang in [Lang::Tr, Lang::En] {
            let cx = Ctx { db: &db, k: &k, prices: &prices, lang, league: true };
            let text = "Item Class: Boots\nRarity: Rare\nGale Track\nDragonscale Boots\n--------\nQuality: +12% (augment)\n--------\nItem Level: 82\n--------\n30% increased Movement Speed\n+62 to maximum Life\n+40% to Fire Resistance\n+21% to Cold Resistance\n+12 to Dexterity\n";
            let ex = crate::advisor::Extras { craft: Some(&cx), archetype: None, trade: Some((&ts, prices.league.as_str())) };
            let a = crate::advisor::analyze(parse(text).unwrap(), &prices, &[], &[], &ex);
            let plan = plan_for_base("Dragonscale Boots", 82, Some("boots-ms"), &cx).unwrap();
            let l = if lang == Lang::Tr { "tr" } else { "en" };
            res.insert(format!("analysis_{l}"), serde_json::to_value(&a).unwrap());
            res.insert(format!("plan_{l}"), serde_json::to_value(&plan).unwrap());
            let target = "Item Class: Boots\nRarity: Rare\nBramble League\nSandsworn Sandals\n--------\nItem Level: 82\n--------\n35% increased Movement Speed\n+55 to maximum Energy Shield\n88% increased Energy Shield\n+41% to Fire Resistance\n+39% to Cold Resistance\n18% increased Rarity of Items found\n";
            res.insert(format!("recipe_text_{l}"), serde_json::Value::String(target.into()));
            res.insert(format!("recipe_{l}"), serde_json::to_value(recipe::recipe(&parse(target).unwrap(), &cx).unwrap()).unwrap());
            // the rework tool: a full pair of boots whose Intelligence makes way for cold resistance
            let full = parse("Item Class: Boots\nRarity: Rare\nGale Track\nSandsworn Sandals\n--------\nItem Level: 82\n--------\n30% increased Movement Speed\n+88 to maximum Mana\n+20 to maximum Energy Shield\n+41% to Fire Resistance\n+9 to Intelligence\n+10% to Lightning Resistance\n").unwrap();
            let slots = rework::slots(&full, &cx).unwrap();
            let keep: Vec<usize> = (0..slots.mods.len()).filter(|i| !slots.mods[*i].text.contains("Intelligence")).collect();
            let cold = slots.wishes.iter().find(|w| w.kind == "normal" && w.tiers[0].text.ends_with("to Cold Resistance")).unwrap();
            let route = rework::route(&full, &cx, &keep, std::slice::from_ref(&cold.tiers[2].id), &[]).unwrap();
            res.insert(format!("rework_slots_{l}"), serde_json::to_value(&slots).unwrap());
            res.insert(format!("rework_{l}"), serde_json::to_value(&route).unwrap());
        }
        let classes: Vec<serde_json::Value> = db
            .bases_by_class()
            .into_iter()
            .filter(|(c, _)| !k.archetypes_for(c).is_empty())
            .map(|(c, b)| {
                let a: Vec<ArchetypeRef> = k
                    .archetypes_for(&c)
                    .into_iter()
                    .map(|a| ArchetypeRef { id: a.id.clone(), name: a.name.get(Lang::Tr), score: 0 })
                    .collect();
                serde_json::json!({"class": c, "bases": b, "archetypes": a})
            })
            .collect();
        res.insert("classes".into(), serde_json::Value::Array(classes));
        res.insert("status".into(), serde_json::json!({"league": prices.league, "count": prices.entries.len(), "divine_in_ex": prices.divine_in_ex, "updated_unix": prices.updated_unix, "error": null}));
        std::fs::write(out, format!("window.FIXTURE = {};", serde_json::Value::Object(res))).unwrap();
    }

    #[test]
    fn english_output() {
        let f = fx();
        let mut cx = f.cx();
        cx.lang = Lang::En;
        let it = parse("Item Class: Boots\nRarity: Normal\nDragonscale Boots\n--------\nItem Level: 82\n").unwrap();
        let r = report(&it, None, &cx).unwrap();
        assert_eq!(r.verdict.title, "Crafting base");
    }
}
