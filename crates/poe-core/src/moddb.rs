//! Mod veritabani: RePoE'den uretilen `data/moddb.json` (bkz. tools/moddb-gen).
//! Bir base'de hangi mod ailelerinin hangi tier'larda cikabildigini bilir ve
//! item metnindeki mod satirlarini (Ctrl+C veya Ctrl+Alt+C) gercek tier'larina eslestirir.

use crate::parser::{Affix, ItemMod, ParsedItem};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

const DEFAULT_DB: &str = include_str!("../../../data/moddb.json");
/// Mod spawn weights from Craft of Exile (tools/coe-weights). Estimates; PoE2's game files have none.
const DEFAULT_WEIGHTS: &str = include_str!("../../../data/weights.json");

#[derive(Deserialize)]
struct RawWeights {
    groups: HashMap<String, RawWeightGroup>,
}

#[derive(Deserialize)]
struct RawWeightGroup {
    weights: HashMap<String, u32>,
    #[serde(default)]
    modgroups: HashMap<String, Vec<String>>,
    /// family -> families it blocks through Craft of Exile's tag blocks
    #[serde(default)]
    blocks: HashMap<String, Vec<String>>,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct ModDef {
    pub name: String,
    /// "prefix" | "suffix" | "corrupted"
    pub affix: String,
    pub ilvl: u32,
    pub text: String,
    pub family: String,
    #[serde(default)]
    pub ranges: Vec<[f64; 2]>,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub struct Group {
    pub class: String,
    /// side -> aile -> mod id'leri (dusuk ilvl -> yuksek ilvl)
    pub mods: HashMap<String, BTreeMap<String, Vec<String>>>,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub struct Base {
    pub class: String,
    pub group: usize,
    pub drop_level: u32,
    #[serde(default)]
    pub tags: Vec<String>,
    /// Change to how many prefixes / suffixes a rare of this base can have (an implicit: Absent Amulet -1/-1,
    /// Penumbra Ring +2/-2).
    #[serde(default)]
    pub prefixes: i32,
    #[serde(default)]
    pub suffixes: i32,
}

impl Base {
    /// Most mods a rare of this base can have on one side.
    pub fn side_cap(&self, side: &str) -> u32 {
        let d = if side == "prefix" { self.prefixes } else { self.suffixes };
        // jewels hold two prefixes and two suffixes
        let n = if self.class == "Jewel" { 2 } else { 3 };
        (n + d).max(0) as u32
    }
}

#[derive(Deserialize)]
struct Raw {
    version: String,
    groups: Vec<Group>,
    bases: HashMap<String, Base>,
    mods: HashMap<String, ModDef>,
}

/// Item metnindeki bir mod satirinin veritabanindaki karsiligi.
#[derive(Debug, Clone, Serialize)]
pub struct ModInfo {
    pub id: String,
    pub name: String,
    pub family: String,
    pub affix: String,
    /// 1 = en iyi tier (oyundaki gibi).
    pub tier: u32,
    pub tiers: u32,
    /// Bu item level'da cikabilecek en iyi tier.
    pub best_tier_at_ilvl: Option<u32>,
    pub tier_ilvl: u32,
    /// Tier araligi icindeki deger (0-100). Sabit degerli modlarda None.
    pub roll_pct: Option<f64>,
    pub template: String,
}

/// Bos bir slota eklenebilecek mod ailesi.
#[derive(Debug, Clone, Serialize)]
pub struct FamilyOption {
    pub family: String,
    pub affix: String,
    /// Bu ilvl'da cikabilecek en iyi tier'in metni.
    pub best_text: String,
    pub best_tier: u32,
    pub tiers: u32,
    /// En iyi tier'in gerektirdigi item level.
    pub top_ilvl: u32,
    /// Spawn weight of the whole family at this item level (all reachable tiers); None when unknown.
    pub weight: Option<u32>,
    /// Spawn weight of the best reachable tier alone.
    pub top_weight: Option<u32>,
}

/// A family in `ModDb::roll_pool`.
#[derive(Debug, Clone)]
pub struct PoolFamily {
    pub family: String,
    /// false = prefix, true = suffix
    pub side: bool,
    pub weight: Option<u32>,
    /// mod groups it takes on the item (another family sharing one can't roll)
    pub groups: Vec<String>,
    /// families it blocks by tag
    pub blocks: Vec<String>,
}

#[allow(dead_code)]
/// What `target_weights` returns: the weight that hits a target, the weight of every possible roll, and per target
/// family its hitting weight and the weight of all its reachable tiers.
#[derive(Debug, Clone, Default)]
pub struct TargetWeights {
    pub hit: f64,
    pub total: f64,
    pub weighted: bool,
    pub fams: Vec<(String, f64, f64)>,
    /// every rollable family: (hitting weight, weight of all its reachable tiers)
    pub pool: Vec<(f64, f64)>,
}

impl TargetWeights {
    /// Chance that none of `draws` picks without replacement (a picked family leaves the pool, as Craft of Exile's
    /// Well of Souls reveal does) hits a target.
    pub fn miss_without_replacement(&self, draws: u32) -> f64 {
        fn go(pool: &[(f64, f64)], used: &mut Vec<bool>, left: f64, draws: u32) -> f64 {
            if draws == 0 || left <= 0.0 {
                return 1.0;
            }
            let mut p = 0.0;
            for i in 0..pool.len() {
                if used[i] {
                    continue;
                }
                let (h, a) = pool[i];
                if a - h <= 0.0 {
                    continue;
                }
                used[i] = true;
                p += (a - h) / left * go(pool, used, left - a, draws - 1);
                used[i] = false;
            }
            p
        }
        if self.total <= 0.0 {
            return 1.0;
        }
        go(&self.pool, &mut vec![false; self.pool.len()], self.total, draws)
    }
}

pub struct ModDb {
    pub version: String,
    groups: Vec<Group>,
    bases: HashMap<String, Base>,
    base_names: Vec<(String, String)>,
    mods: HashMap<String, ModDef>,
    /// metin kalibi -> (mod id, hibrit parca indeksi)
    shapes: HashMap<String, Vec<(String, usize)>>,
    /// group index -> mod id -> spawn weight
    weights: HashMap<usize, HashMap<String, u32>>,
    /// group index -> family -> mod groups it shares with others (Craft of Exile); unlisted families block only themselves
    modgroups: HashMap<usize, HashMap<String, Vec<String>>>,
    /// group index -> family -> families its mods block by tag (one element's damage line blocks the others)
    blocks: HashMap<usize, HashMap<String, Vec<String>>>,
    /// Rune-warping runes (data/runewarp.json).
    runes: Vec<RuneDef>,
    /// (group the rune goes on, the group with its mods added, rune index)
    rune_groups: Vec<(usize, usize, usize)>,
    /// (base name, rune name) -> the base with the rune socketed
    rune_bases: HashMap<(String, String), Base>,
}

/// Mods a rune-warping rune lets an item roll once socketed (data/runewarp.json, from Craft of Exile).
const DEFAULT_RUNES: &str = include_str!("../../../data/runewarp.json");

#[derive(Debug, Deserialize)]
struct RawRunes {
    runes: Vec<RuneDef>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RuneDef {
    pub name: String,
    /// "Marksman", "Decay"... (the item then says "Can roll Marksman modifiers")
    pub influence: String,
    pub classes: Vec<String>,
    mods: BTreeMap<String, RuneMod>,
}

#[derive(Debug, Clone, Deserialize)]
struct RuneMod {
    family: String,
    /// the game's mod family, shared with the item's own mods of that kind
    group: String,
    affix: String,
    ilvl: u32,
    text: String,
    #[serde(default)]
    ranges: Vec<[f64; 2]>,
    weight: u32,
    /// only these classes, or only bases of these defence types ("str", "dex_int"...)
    #[serde(default)]
    only: Vec<String>,
}

/// Bir satirin "kalibi": sayilar `#` olur, araliklar degerleriyle birlikte doner.
/// Item satirlarinda `120(100-129)` gibi gelismis aralik ekini atlar.
/// `line` with its first number replaced by `v` (whole numbers stay whole).
fn with_first_number(line: &str, v: f64) -> String {
    let b: Vec<char> = line.chars().collect();
    let Some(i) = b.iter().position(|c| c.is_ascii_digit()) else { return line.to_string() };
    let mut j = i;
    while j < b.len() && (b[j].is_ascii_digit() || b[j] == '.') {
        j += 1;
    }
    let n = if v.fract() == 0.0 { format!("{v:.0}") } else { format!("{v:.1}") };
    format!("{}{n}{}", b[..i].iter().collect::<String>(), b[j..].iter().collect::<String>())
}

pub fn shape(s: &str) -> (String, Vec<[f64; 2]>) {
    let b: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut vals = Vec::new();
    let mut i = 0;
    let num_at = |i: usize| -> Option<(f64, usize)> {
        let mut j = i;
        while j < b.len() && (b[j].is_ascii_digit() || (b[j] == '.' && j > i)) {
            j += 1;
        }
        if j == i {
            return None;
        }
        let t: String = b[i..j].iter().collect();
        t.parse().ok().map(|v| (v, j))
    };
    // "(a-b)" -> Some((a,b,son))
    let range_at = |i: usize| -> Option<(f64, f64, usize)> {
        if b.get(i) != Some(&'(') {
            return None;
        }
        let (a, j) = num_at(i + 1)?;
        if b.get(j) != Some(&'-') && b.get(j) != Some(&'—') {
            return None;
        }
        let (c, k) = num_at(j + 1)?;
        (b.get(k) == Some(&')')).then_some((a, c, k + 1))
    };
    while i < b.len() {
        if let Some((a, c, k)) = range_at(i) {
            out.push('#');
            vals.push([a, c]);
            i = k;
        } else if let Some((v, j)) = num_at(i) {
            out.push('#');
            vals.push([v, v]);
            i = j;
            // Gelismis kopyadaki "(min-max)" eki
            if let Some((_, _, k)) = range_at(i) {
                i = k;
            }
        } else {
            out.extend(b[i].to_lowercase());
            i += 1;
        }
    }
    let collapsed = out.split_whitespace().collect::<Vec<_>>().join(" ");
    (collapsed, vals)
}

fn side_of(a: Affix) -> &'static str {
    match a {
        Affix::Prefix => "prefix",
        Affix::Suffix => "suffix",
    }
}

impl ModDb {
    pub fn load_default() -> Result<Self, String> {
        let mut db = Self::from_json(DEFAULT_DB)?;
        db.set_weights(DEFAULT_WEIGHTS)?;
        db.add_runes(DEFAULT_RUNES)?;
        Ok(db)
    }

    /// Adds the rune-warping runes: for each group a rune goes on, a copy with the rune's mods in its pool, and the
    /// bases of that group with the rune socketed (`rune_base`).
    pub fn add_runes(&mut self, s: &str) -> Result<(), String> {
        let raw: RawRunes = serde_json::from_str(s).map_err(|e| format!("runewarp.json: {e}"))?;
        for r in raw.runes {
            let ri = self.runes.len();
            for (id, m) in &r.mods {
                let def = ModDef {
                    name: r.name.clone(),
                    affix: m.affix.clone(),
                    ilvl: m.ilvl,
                    text: m.text.clone(),
                    family: m.family.clone(),
                    ranges: m.ranges.clone(),
                };
                self.add_shapes(id, &def.text);
                self.mods.insert(id.clone(), def);
            }
            for gi in 0..self.groups.len() {
                if !r.classes.contains(&self.groups[gi].class) {
                    continue;
                }
                // a base's defence type ("str", "dex_int"; "" for none or all three)
                let attr = self
                    .bases
                    .values()
                    .find(|b| b.group == gi)
                    .and_then(|b| b.tags.iter().find_map(|t| t.strip_suffix("_armour").filter(|a| *a != "body" && !a.is_empty())))
                    .filter(|a| *a != "str_dex_int")
                    .unwrap_or("")
                    .to_string();
                let class = self.groups[gi].class.clone();
                let mut g = self.groups[gi].clone();
                for (id, m) in &r.mods {
                    let by_class = m.only.iter().any(|o| o.starts_with(|c: char| c.is_uppercase()));
                    let ok = m.only.is_empty() || m.only.contains(&class) || (!by_class && (attr.is_empty() || m.only.contains(&attr)));
                    if !ok {
                        continue;
                    }
                    let list = g.mods.entry(m.affix.clone()).or_default().entry(m.family.clone()).or_default();
                    list.push(id.clone());
                    list.sort_by_key(|x| (self.mods[x].ilvl, x.clone()));
                }
                let vi = self.groups.len();
                self.groups.push(g);
                self.rune_groups.push((gi, vi, ri));
                let names: Vec<String> = self.bases.iter().filter(|(_, b)| b.group == gi).map(|(n, _)| n.clone()).collect();
                for n in names {
                    let mut b = self.bases[&n].clone();
                    b.group = vi;
                    self.rune_bases.insert((n, r.name.clone()), b);
                }
            }
            self.runes.push(r);
        }
        self.fill_rune_weights();
        Ok(())
    }

    /// Weights, shared mod groups and blocks of the rune groups: their own group's, plus the rune's mods.
    fn fill_rune_weights(&mut self) {
        for &(src, vi, ri) in &self.rune_groups {
            let r = &self.runes[ri];
            let mut w = self.weights.get(&src).cloned().unwrap_or_default();
            let mut mg = self.modgroups.get(&src).cloned().unwrap_or_default();
            let in_pool: HashSet<&String> = self.groups[vi].mods.values().flat_map(|f| f.values().flatten()).collect();
            for (id, m) in &r.mods {
                if !in_pool.contains(id) {
                    continue;
                }
                // a group without weights stays without: its families count one each
                if !w.is_empty() {
                    w.insert(id.clone(), m.weight);
                }
                mg.insert(m.family.clone(), vec![m.group.clone()]);
            }
            self.weights.insert(vi, w);
            self.modgroups.insert(vi, mg);
            if let Some(b) = self.blocks.get(&src).cloned() {
                self.blocks.insert(vi, b);
            }
        }
    }

    /// The runes that can go on this base, by name.
    pub fn runes_for(&self, base_name: &str) -> Vec<&RuneDef> {
        self.runes.iter().filter(|r| self.rune_bases.contains_key(&(base_name.to_string(), r.name.clone()))).collect()
    }

    /// The base with this rune socketed: its mod pool has the rune's mods.
    pub fn rune_base(&self, base_name: &str, rune: &str) -> Option<&Base> {
        self.rune_bases.get(&(base_name.to_string(), rune.to_string()))
    }

    /// Is this mod one a rune brings (not in any base's own pool)?
    pub fn is_rune_mod(&self, id: &str) -> bool {
        self.runes.iter().any(|r| r.mods.contains_key(id))
    }

    fn add_shapes(&mut self, id: &str, text: &str) {
        let parts: Vec<&str> = text.split(" / ").collect();
        self.shapes.entry(shape(text).0).or_default().push((id.to_string(), usize::MAX));
        if parts.len() > 1 {
            for (pi, p) in parts.iter().enumerate() {
                self.shapes.entry(shape(p).0).or_default().push((id.to_string(), pi));
            }
        }
    }

    /// Loads spawn weights (data/weights.json format).
    pub fn set_weights(&mut self, s: &str) -> Result<(), String> {
        let raw: RawWeights = serde_json::from_str(s).map_err(|e| format!("weights.json: {e}"))?;
        self.weights.clear();
        self.modgroups.clear();
        self.blocks.clear();
        for (k, g) in raw.groups {
            let Ok(k) = k.parse() else { continue };
            self.weights.insert(k, g.weights);
            self.modgroups.insert(k, g.modgroups);
            self.blocks.insert(k, g.blocks);
        }
        self.fill_rune_weights();
        Ok(())
    }

    /// Does this base's group have known weights?
    pub fn has_weights(&self, base: &Base) -> bool {
        self.weights.get(&base.group).is_some_and(|w| !w.is_empty())
    }

    pub fn from_json(s: &str) -> Result<Self, String> {
        let raw: Raw = serde_json::from_str(s).map_err(|e| format!("moddb.json: {e}"))?;
        let mut shapes: HashMap<String, Vec<(String, usize)>> = HashMap::new();
        for (id, m) in &raw.mods {
            let parts: Vec<&str> = m.text.split(" / ").collect();
            shapes.entry(shape(&m.text).0).or_default().push((id.clone(), usize::MAX));
            if parts.len() > 1 {
                for (pi, p) in parts.iter().enumerate() {
                    shapes.entry(shape(p).0).or_default().push((id.clone(), pi));
                }
            }
        }
        let mut base_names: Vec<(String, String)> = raw.bases.keys().map(|k| (k.to_lowercase(), k.clone())).collect();
        // Uzun isim once: "Runemastered Runic Fork" "Runic Fork"tan once denenmeli.
        base_names.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.0.cmp(&b.0)));
        Ok(Self {
            version: raw.version,
            groups: raw.groups,
            bases: raw.bases,
            base_names,
            mods: raw.mods,
            shapes,
            weights: HashMap::new(),
            modgroups: HashMap::new(),
            blocks: HashMap::new(),
            runes: Vec::new(),
            rune_groups: Vec::new(),
            rune_bases: HashMap::new(),
        })
    }

    pub fn base_count(&self) -> usize {
        self.bases.len()
    }

    /// Base adini bulur. Magic item adlari ("Hale Conqueror Plate of the Fox") icindeki base'i de yakalar.
    pub fn find_base(&self, item: &ParsedItem) -> Option<(&str, &Base)> {
        for cand in [&item.base_type, &item.name] {
            if let Some((k, b)) = self.bases.get_key_value(cand.as_str()) {
                return Some((k.as_str(), b));
            }
        }
        for cand in [&item.base_type, &item.name] {
            let l = cand.to_lowercase();
            if let Some((_, orig)) = self.base_names.iter().find(|(n, _)| contains_word(&l, n)) {
                return self.bases.get_key_value(orig.as_str()).map(|(k, b)| (k.as_str(), b));
            }
        }
        None
    }

    /// The base whose name appears as whole words in a free text line (OCR), longest name first.
    pub fn base_in_text(&self, line: &str) -> Option<&str> {
        let l = line.to_lowercase();
        self.base_names
            .iter()
            .filter(|(n, _)| contains_word(&l, n))
            .max_by_key(|(n, _)| n.len())
            .and_then(|(_, orig)| self.bases.get_key_value(orig.as_str()).map(|(k, _)| k.as_str()))
    }

    pub fn base_by_name(&self, name: &str) -> Option<&Base> {
        self.bases.get(name)
    }

    pub fn group(&self, base: &Base) -> &Group {
        &self.groups[base.group]
    }

    #[allow(dead_code)]
    pub fn mod_def(&self, id: &str) -> Option<&ModDef> {
        self.mods.get(id)
    }

    /// Bir ailenin bu base'deki tier listesi (dusuk -> yuksek ilvl).
    /// Mod level of the tier just below the one of mod level `level` in this family (None for the lowest tier).
    pub fn lower_tier_level(&self, base: &Base, side: &str, family: &str, level: u32) -> Option<u32> {
        let list = self.family_list(self.group(base), side, family)?;
        let pos = list.iter().position(|id| self.mods[id].ilvl == level)?;
        pos.checked_sub(1).map(|p| self.mods[&list[p]].ilvl)
    }

    /// Mod level of the tier in this family whose ranges are exactly these (an essence's range names its tier;
    /// a value from it can fit two overlapping tiers).
    pub fn level_of_ranges(&self, base: &Base, family: &str, ranges: &[[f64; 2]]) -> Option<u32> {
        let g = self.group(base);
        ["prefix", "suffix"].iter().filter_map(|side| self.family_list(g, side, family)).flatten().find_map(|id| {
            let d = &self.mods[id];
            let r = shape(d.text.split(" / ").next().unwrap_or("")).1;
            (r.len() == ranges.len() && r.iter().zip(ranges).all(|(a, b)| (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01))
                .then_some(d.ilvl)
        })
    }

    fn family_list<'a>(&'a self, g: &'a Group, side: &str, family: &str) -> Option<&'a Vec<String>> {
        g.mods.get(side)?.get(family)
    }

    fn in_group(&self, g: &Group, id: &str) -> Option<(&'static str, String)> {
        let m = self.mods.get(id)?;
        for side in ["prefix", "suffix", "corrupted"] {
            if let Some(list) = self.family_list(g, side, &m.family) {
                if list.iter().any(|x| x == id) {
                    return Some((side, m.family.clone()));
                }
            }
        }
        None
    }

    /// Item'daki bir modu tanir. Gelismis kopyada affix adi, basit kopyada metin kalibi + deger kullanilir.
    /// Whether two lines are one hybrid mod of this base ("+95 to Armour" and "+40 to maximum Life"). A plain copy or a
    /// screenshot shows a hybrid mod's lines one under the other.
    pub fn is_hybrid_pair(&self, base: &Base, a: &str, b: &str) -> bool {
        let g = self.group(base);
        let key = shape(&format!("{a} / {b}")).0;
        self.shapes.get(&key).is_some_and(|v| v.iter().any(|(id, _)| self.in_group(g, id).is_some()))
    }

    /// The lines of this base's prefix and suffix mods (each hybrid part on its own), as templates of the best tier.
    pub fn line_templates(&self, base: &Base) -> Vec<&str> {
        let g = self.group(base);
        let mut out = Vec::new();
        for side in ["prefix", "suffix"] {
            for ids in g.mods.get(side).into_iter().flat_map(|f| f.values()) {
                if let Some(d) = ids.last().and_then(|id| self.mods.get(id)) {
                    out.extend(d.text.split(" / "));
                }
            }
        }
        out
    }

    /// A tooltip line summed from two mods: a plain copy or a screenshot shows equal stats as one line ("137% increased
    /// Energy Shield" = 95% from the % mod + 42% from the Energy Shield / Life hybrid; Fre drik's 1.0 helmet). When the
    /// first value of `m` (one mod, maybe a hybrid's joined lines) is above every tier of the family it matches, and the
    /// rest fits a tier of another family of this base with that line, returns `m`'s text with its share and the other
    /// mod's line. Tiers are tried best first.
    pub fn split_sum(&self, base: &Base, ilvl: u32, m: &ItemMod) -> Option<(String, String)> {
        if m.name.is_some() {
            return None;
        }
        let g = self.group(base);
        let lines: Vec<&str> = m.text.lines().collect();
        let (sh, vals) = shape(lines.first()?);
        if vals.len() != 1 {
            return None;
        }
        let v = vals[0][0];
        let info = self.identify(base, Some(ilvl), m)?;
        // (side, family, per tier best first: [lo, hi] of the line, the mod's other lines' ranges)
        let tiers_of = |side: &str, fam: &str| -> Vec<([f64; 2], Vec<[f64; 2]>, usize)> {
            let mut out = Vec::new();
            for id in self.family_list(g, side, fam).into_iter().flatten().rev() {
                let d = &self.mods[id];
                if d.ilvl > ilvl {
                    continue;
                }
                let parts: Vec<&str> = d.text.split(" / ").collect();
                let Some(at) = parts.iter().position(|p| shape(p).0 == sh) else { continue };
                let r = shape(parts[at]).1;
                if r.len() != 1 {
                    continue;
                }
                let others: Vec<[f64; 2]> = parts.iter().enumerate().filter(|(i, _)| *i != at).flat_map(|(_, p)| shape(p).1).collect();
                out.push((r[0], others, parts.len()));
            }
            out
        };
        let side = info.affix.as_str();
        let own = tiers_of(side, &info.family);
        if own.is_empty() || own.iter().any(|(r, _, _)| v <= r[1]) {
            return None;
        }
        // the mod's other lines (a hybrid's second stat) must fit the tier picked for it
        let rest_vals: Vec<f64> = lines.iter().skip(1).flat_map(|l| shape(l).1).map(|x| x[0]).collect();
        let fits = |others: &Vec<[f64; 2]>| {
            others.len() == rest_vals.len() && others.iter().zip(&rest_vals).all(|(r, x)| *x >= r[0] && *x <= r[1])
        };
        for (r, others, n) in &own {
            if *n != lines.len() || !fits(others) {
                continue;
            }
            for s2 in ["prefix", "suffix"] {
                for fam in g.mods.get(s2).into_iter().flat_map(|f| f.keys()) {
                    if *fam == info.family {
                        continue;
                    }
                    for (r2, _, n2) in tiers_of(s2, fam) {
                        if n2 != 1 || v < r[0] + r2[0] || v > r[1] + r2[1] {
                            continue;
                        }
                        let x = (v - r2[1]).max(r[0]).min(r[1]);
                        let mut a = vec![with_first_number(lines[0], x)];
                        a.extend(lines.iter().skip(1).map(|l| l.to_string()));
                        return Some((a.join("\n"), with_first_number(lines[0], v - x)));
                    }
                }
            }
        }
        None
    }

    pub fn identify(&self, base: &Base, ilvl: Option<u32>, m: &ItemMod) -> Option<ModInfo> {
        let g = self.group(base);
        let lines: Vec<&str> = m.text.lines().collect();
        let first = lines.first().copied().unwrap_or("");
        let (sh, vals) = shape(first);

        let mut cands: Vec<String> = Vec::new();
        // 1) Gelismis kopya: ad + taraf
        if let Some(name) = &m.name {
            for list in g.mods.values().flat_map(|f| f.values()) {
                for id in list {
                    let d = &self.mods[id];
                    let side_ok = m.affix.is_none_or(|a| d.affix == side_of(a));
                    if d.name.eq_ignore_ascii_case(name) && side_ok {
                        cands.push(id.clone());
                    }
                }
            }
        }
        // 2) Metin kalibi
        if cands.is_empty() {
            let full = shape(&m.text.replace('\n', " / ")).0;
            for key in [&full, &sh] {
                if let Some(v) = self.shapes.get(key) {
                    cands.extend(
                        v.iter()
                            .filter(|(id, _)| self.in_group(g, id).is_some_and(|(side, _)| side != "corrupted"))
                            .map(|(id, _)| id.clone()),
                    );
                }
                if !cands.is_empty() {
                    break;
                }
            }
            if let Some(a) = m.affix {
                cands.retain(|id| self.mods[id].affix == side_of(a));
            }
        }
        cands.sort();
        cands.dedup();
        if cands.is_empty() {
            return None;
        }

        // Ayni ailede birden fazla tier aday: degeri araliga en iyi uyan tier'i sec.
        let fit = |id: &String| -> f64 {
            let d = &self.mods[id];
            let parts: Vec<&str> = d.text.split(" / ").collect();
            let idx = parts.iter().position(|p| shape(p).0 == sh).unwrap_or(0);
            let ranges: Vec<[f64; 2]> = shape(parts.get(idx).unwrap_or(&"")).1;
            let mut miss = 0.0;
            for (v, r) in vals.iter().zip(ranges.iter()) {
                let x = v[0];
                if x < r[0] {
                    miss += r[0] - x;
                } else if x > r[1] {
                    miss += x - r[1];
                }
            }
            miss
        };
        let best = cands.iter().min_by(|a, b| fit(a).partial_cmp(&fit(b)).unwrap_or(std::cmp::Ordering::Equal).then(a.cmp(b)))?;
        let (side, family) = self.in_group(g, best)?;
        let list = self.family_list(g, side, &family)?;
        let pos = list.iter().position(|x| x == best)?;
        let d = &self.mods[best];
        let tiers = list.len() as u32;
        let tier = tiers - pos as u32;
        let best_tier_at_ilvl = ilvl.and_then(|lv| list.iter().rposition(|id| self.mods[id].ilvl <= lv).map(|p| tiers - p as u32));

        // Deger yuzdesi
        let parts: Vec<&str> = d.text.split(" / ").collect();
        let idx = parts.iter().position(|p| shape(p).0 == sh).unwrap_or(0);
        let ranges = shape(parts.get(idx).unwrap_or(&"")).1;
        let mut pct = Vec::new();
        for (v, r) in vals.iter().zip(ranges.iter()) {
            if r[1] > r[0] {
                pct.push(((v[0] - r[0]) / (r[1] - r[0]) * 100.0).clamp(0.0, 100.0));
            }
        }
        let roll_pct = (!pct.is_empty()).then(|| pct.iter().sum::<f64>() / pct.len() as f64);

        Some(ModInfo {
            id: best.clone(),
            name: d.name.clone(),
            family,
            affix: side.to_string(),
            tier,
            tiers,
            best_tier_at_ilvl,
            tier_ilvl: d.ilvl,
            roll_pct,
            template: d.text.clone(),
        })
    }

    /// Verilen tarafta, item'da olmayan ve bu ilvl'da cikabilen aileler.
    pub fn open_families(&self, base: &Base, ilvl: u32, side: &str, present: &HashSet<String>) -> Vec<FamilyOption> {
        self.open_families_min(base, ilvl, side, present, 0)
    }

    /// Like `open_families`, for currency with a minimum modifier level (Greater/Perfect orbs, Ancient bones):
    /// only tiers whose level is at least `min_lvl` can roll, and families with no such tier drop out.
    /// Two families that can't be on one item: they share a mod group, or one blocks the other.
    pub fn excludes(&self, base: &Base, a: &str, b: &str) -> bool {
        let mg = self.modgroups.get(&base.group);
        let groups_of = |fam: &str| -> Vec<String> { mg.and_then(|m| m.get(fam)).cloned().unwrap_or_else(|| vec![fam.to_string()]) };
        let ga = groups_of(a);
        let blocks = |x: &str, y: &str| self.blocks.get(&base.group).and_then(|b| b.get(x)).is_some_and(|l| l.iter().any(|f| f == y));
        groups_of(b).iter().any(|g| ga.contains(g)) || blocks(a, b) || blocks(b, a)
    }

    pub fn open_families_min(&self, base: &Base, ilvl: u32, side: &str, present: &HashSet<String>, min_lvl: u32) -> Vec<FamilyOption> {
        let g = self.group(base);
        let Some(fams) = g.mods.get(side) else { return Vec::new() };
        // mod groups taken by the mods already on the item
        let mg = self.modgroups.get(&base.group);
        let groups_of = |fam: &str| -> Vec<String> { mg.and_then(|m| m.get(fam)).cloned().unwrap_or_else(|| vec![fam.to_string()]) };
        let taken: HashSet<String> = present.iter().flat_map(|f| groups_of(f)).collect();
        let bl = self.blocks.get(&base.group);
        let blocked: HashSet<&String> = present.iter().filter_map(|f| bl.and_then(|b| b.get(f))).flatten().collect();
        let mut out = Vec::new();
        for (fam, list) in fams {
            if present.contains(fam) || blocked.contains(fam) || groups_of(fam).iter().any(|g| taken.contains(g)) {
                continue;
            }
            let Some(p) = list.iter().rposition(|id| self.mods[id].ilvl <= ilvl) else { continue };
            let d = &self.mods[&list[p]];
            let tiers = list.len() as u32;
            let w = self.weights.get(&base.group);
            // tiers at or above the minimum level; a family with none rolls its highest available tier
            // (Craft of Exile's rule for Greater/Perfect currency)
            let lo = list[..=p].iter().position(|id| self.mods[id].ilvl >= min_lvl).unwrap_or(p);
            let reach = &list[lo..=p];
            let weight = w.and_then(|w| reach.iter().map(|id| w.get(id).copied()).sum::<Option<u32>>());
            let top_weight = w.and_then(|w| w.get(&list[p]).copied());
            out.push(FamilyOption {
                family: fam.clone(),
                affix: side.to_string(),
                best_text: d.text.clone(),
                best_tier: tiers - p as u32,
                tiers,
                top_ilvl: self.mods[list.last().unwrap()].ilvl,
                weight,
                top_weight,
            });
        }
        out.sort_by(|a, b| a.family.cmp(&b.family));
        out
    }

    /// For one roll on `side`: the weight that lands a target (its family at a tier whose level is at least the
    /// target's) and the weight of everything that can roll, with the same exclusions and minimum-level rule as
    /// `open_families_min`. Without spawn weights every family weighs 1, split over its reachable tiers; the bool
    /// says whether real weights were used.
    pub fn target_weights(
        &self,
        base: &Base,
        ilvl: u32,
        side: &str,
        present: &HashSet<String>,
        min_lvl: u32,
        targets: &HashMap<String, u32>,
    ) -> TargetWeights {
        let mut out = TargetWeights::default();
        let g = self.group(base);
        let Some(fams) = g.mods.get(side) else { return out };
        let mg = self.modgroups.get(&base.group);
        let groups_of = |fam: &str| -> Vec<String> { mg.and_then(|m| m.get(fam)).cloned().unwrap_or_else(|| vec![fam.to_string()]) };
        let taken: HashSet<String> = present.iter().flat_map(|f| groups_of(f)).collect();
        let bl = self.blocks.get(&base.group);
        let blocked: HashSet<&String> = present.iter().filter_map(|f| bl.and_then(|b| b.get(f))).flatten().collect();
        // a group without known weights (swords, axes...) counts families instead
        let w = self.weights.get(&base.group).filter(|m| !m.is_empty());
        out.weighted = w.is_some();
        for (fam, list) in fams {
            if present.contains(fam) || blocked.contains(fam) || groups_of(fam).iter().any(|g| taken.contains(g)) {
                continue;
            }
            let Some(p) = list.iter().rposition(|id| self.mods[id].ilvl <= ilvl) else { continue };
            let lo = list[..=p].iter().position(|id| self.mods[id].ilvl >= min_lvl).unwrap_or(p);
            let reach = &list[lo..=p];
            let each = 1.0 / reach.len() as f64;
            let (mut fh, mut fa) = (0.0, 0.0);
            for id in reach {
                let x = match w {
                    Some(w) => w.get(id).copied().unwrap_or(0) as f64,
                    None => each,
                };
                fa += x;
                if targets.get(fam).is_some_and(|need| self.mods[id].ilvl >= *need) {
                    fh += x;
                }
            }
            out.total += fa;
            out.hit += fh;
            if fa > 0.0 {
                out.pool.push((fh, fa));
            }
            if fh > 0.0 {
                out.fams.push((fam.clone(), fh, fa));
            }
        }
        out
    }

    /// Every family that can roll on an empty item of this base, with what it shuts out once on the item: its own mod
    /// groups (taken) and the families it tag-blocks. For exact multi-roll odds (Forgemaster's Bench, Alchemy).
    pub fn roll_pool(&self, base: &Base, ilvl: u32) -> Vec<PoolFamily> {
        let mg = self.modgroups.get(&base.group);
        let bl = self.blocks.get(&base.group);
        let none = HashSet::new();
        let mut out = Vec::new();
        for side in ["prefix", "suffix"] {
            for f in self.open_families(base, ilvl, side, &none) {
                let groups = mg.and_then(|m| m.get(&f.family)).cloned().unwrap_or_else(|| vec![f.family.clone()]);
                let blocks = bl.and_then(|b| b.get(&f.family)).cloned().unwrap_or_default();
                out.push(PoolFamily { weight: f.weight, side: side == "suffix", groups, blocks, family: f.family });
            }
        }
        out
    }

    /// Bir base'in tum aileleri (planlayici icin).
    pub fn families(&self, base: &Base, ilvl: u32) -> Vec<FamilyOption> {
        let empty = HashSet::new();
        let mut v = self.open_families(base, ilvl, "prefix", &empty);
        v.extend(self.open_families(base, ilvl, "suffix", &empty));
        v
    }

    /// Base grubunda bulunamayan bir satirin tarafini tum veritabanindan tahmin eder.
    pub fn guess_affix(&self, text: &str) -> Option<String> {
        let first = text.lines().next().unwrap_or("");
        let v = self.shapes.get(&shape(first).0)?;
        let mut sides: Vec<&str> = v
            .iter()
            .filter_map(|(id, _)| self.mods.get(id))
            .map(|m| m.affix.as_str())
            .filter(|a| *a == "prefix" || *a == "suffix")
            .collect();
        sides.sort();
        sides.dedup();
        (sides.len() == 1).then(|| sides[0].to_string())
    }

    /// Veritabanindaki tum aile adlari.
    #[cfg(test)]
    pub fn all_families(&self) -> HashSet<String> {
        self.mods.values().map(|m| m.family.clone()).collect()
    }

    /// Sinifa gore base listesi (planlayici secicisi).
    pub fn bases_by_class(&self) -> BTreeMap<String, Vec<(String, u32)>> {
        let mut m: BTreeMap<String, Vec<(String, u32)>> = BTreeMap::new();
        for (n, b) in &self.bases {
            m.entry(b.class.clone()).or_default().push((n.clone(), b.drop_level));
        }
        for v in m.values_mut() {
            v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        }
        m
    }
}

fn contains_word(hay: &str, needle: &str) -> bool {
    let mut start = 0;
    while let Some(i) = hay[start..].find(needle) {
        let a = start + i;
        let e = a + needle.len();
        let ok_l = a == 0 || hay.as_bytes()[a - 1] == b' ';
        let ok_r = e == hay.len() || hay.as_bytes()[e] == b' ';
        if ok_l && ok_r {
            return true;
        }
        start = a + 1;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse;

    fn db() -> ModDb {
        ModDb::load_default().unwrap()
    }

    #[test]
    fn shapes() {
        assert_eq!(shape("+(10-19) to maximum Life").0, "+# to maximum life");
        assert_eq!(shape("+120(100-129) to maximum Life").0, "+# to maximum life");
        assert_eq!(shape("+120(100-129) to maximum Life").1, vec![[120.0, 120.0]]);
        assert_eq!(shape("Adds (3-5) to (7-9) Fire Damage").1, vec![[3.0, 5.0], [7.0, 9.0]]);
        assert_eq!(shape("+22% to Cold Resistance").0, "+#% to cold resistance");
    }

    #[test]
    fn finds_magic_base() {
        let d = db();
        let it = parse("Item Class: Body Armours\nRarity: Magic\nHale Conqueror Plate of the Fox\n--------\nItem Level: 80\n--------\n+15 to maximum Life\n").unwrap();
        let (n, b) = d.find_base(&it).unwrap();
        assert_eq!(n, "Conqueror Plate");
        assert_eq!(b.class, "Body Armour");
    }

    #[test]
    fn identifies_life_tier_from_simple_copy() {
        let d = db();
        let it = parse("Item Class: Body Armours\nRarity: Rare\nDoom Shell\nConqueror Plate\n--------\nItem Level: 82\n--------\n+240 to maximum Life\n+40% to Fire Resistance\n").unwrap();
        let (_, b) = d.find_base(&it).unwrap();
        let life = d.identify(b, it.item_level, &it.mods[0]).unwrap();
        assert_eq!(life.family, "IncreasedLife");
        assert_eq!(life.tier, 1, "{life:?}");
        assert_eq!(life.best_tier_at_ilvl, Some(1));
        let fire = d.identify(b, it.item_level, &it.mods[1]).unwrap();
        assert_eq!(fire.affix, "suffix");
        assert!(fire.tier <= 2, "{fire:?}");
    }

    #[test]
    fn identifies_by_name_in_advanced_copy() {
        let d = db();
        let it = parse("Item Class: Body Armours\nRarity: Rare\nDoom Shell\nConqueror Plate\n--------\nItem Level: 50\n--------\n{ Prefix Modifier \"Hale\" (Tier: 13) — Life }\n+15(10-19) to maximum Life\n").unwrap();
        let (_, b) = d.find_base(&it).unwrap();
        let m = d.identify(b, it.item_level, &it.mods[0]).unwrap();
        assert_eq!(m.name, "Hale");
        assert_eq!(m.tier, m.tiers);
        assert!(m.best_tier_at_ilvl.unwrap() > 1);
    }

    #[test]
    fn open_families_respect_ilvl() {
        let d = db();
        let b = d.base_by_name("Conqueror Plate").unwrap();
        let low = d.open_families(b, 10, "prefix", &HashSet::new());
        let high = d.open_families(b, 82, "prefix", &HashSet::new());
        let life_low = low.iter().find(|f| f.family == "IncreasedLife").unwrap();
        let life_high = high.iter().find(|f| f.family == "IncreasedLife").unwrap();
        assert!(life_low.best_tier > life_high.best_tier);
        assert_eq!(life_high.best_tier, 1);
    }
}

#[cfg(test)]
mod weight_tests {
    use super::*;

    /// Prints the weighted chance for a fixed scenario, to compare with the Craft of Exile simulator by hand.
    #[test]
    #[ignore]
    fn print_exalt_odds_for_coe_check() {
        let db = ModDb::load_default().unwrap();
        let base = db.base_by_name("Dragonscale Boots").unwrap();
        let present: HashSet<String> = ["IncreasedLife".to_string(), "FireResistance".to_string()].into();
        let mut total = 0u32;
        let mut ms = 0u32;
        for side in ["prefix", "suffix"] {
            for f in db.open_families(base, 82, side, &present) {
                let w = f.weight.unwrap_or(0);
                total += w;
                if f.family == "MovementVelocity" {
                    ms = w;
                }
                println!("{side} {} w={w}", f.family);
            }
        }
        println!("movement speed: {ms}/{total} = {:.2}%", 100.0 * ms as f64 / total as f64);
    }

    /// Writes random rare-item scenarios with our expected weights, for tools/coe-check (Craft of Exile comparison).
    /// `COE_SCEN=path cargo test -p poe-core dump_coe_scenarios -- --ignored`
    #[test]
    #[ignore]
    fn dump_coe_scenarios() {
        let Ok(path) = std::env::var("COE_SCEN") else { return };
        let db = ModDb::load_default().unwrap();
        let mut seed: u64 = 0x05ee_dc0e;
        let mut rnd = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((seed >> 33) as usize) % n.max(1)
        };
        let mut out = Vec::new();
        let mut groups: Vec<usize> = db.weights.keys().copied().collect();
        groups.sort();
        for gi in groups {
            // the highest-level base of the group
            let Some((name, base)) = db
                .bases
                .iter()
                .filter(|(n, b)| b.group == gi && !n.starts_with('['))
                .max_by(|a, b| a.1.drop_level.cmp(&b.1.drop_level).then(b.0.cmp(a.0)))
            else {
                continue;
            };
            for ilvl in [48u32, 68, 82] {
                // rare (3 per side): Exalt, Greater (35) and Perfect (50) Exalt; magic (1 per side): Transmute/Augment,
                // Greater (44) and Perfect (70)
                for (k, min, max) in [
                    (0usize, 0u32, 3),
                    (1, 0, 3),
                    (2, 0, 3),
                    (3, 0, 3),
                    (4, 0, 3),
                    (5, 0, 3),
                    (2, 35, 3),
                    (3, 50, 3),
                    (0, 44, 1),
                    (1, 70, 1),
                ] {
                    // random item: k mods, at most 3 per side, random reachable tier
                    let mut present: Vec<&str> = Vec::new();
                    let mut fams: HashSet<String> = HashSet::new();
                    let mut count = HashMap::from([("prefix", 0), ("suffix", 0)]);
                    let mut tries = 0;
                    while present.len() < k && tries < 50 {
                        tries += 1;
                        let side = if rnd(2) == 0 { "prefix" } else { "suffix" };
                        if count[side] >= max {
                            continue;
                        }
                        let opts = db.open_families(base, ilvl, side, &fams);
                        if opts.is_empty() {
                            continue;
                        }
                        let f = &opts[rnd(opts.len())];
                        let list = &db.group(base).mods[side][&f.family];
                        let reach: Vec<&String> = list.iter().filter(|id| db.mods[*id].ilvl <= ilvl).collect();
                        present.push(reach[rnd(reach.len())]);
                        fams.insert(f.family.clone());
                        *count.get_mut(side).unwrap() += 1;
                    }
                    let mut want = serde_json::Map::new();
                    for side in ["prefix", "suffix"] {
                        let mut m = serde_json::Map::new();
                        if count[side] < max {
                            for f in db.open_families_min(base, ilvl, side, &fams, min) {
                                m.insert(f.family, f.weight.into());
                            }
                        }
                        want.insert(side.into(), m.into());
                    }
                    out.push(serde_json::json!({"id": out.len(), "base": name, "group": gi, "ilvl": ilvl, "min": min, "max": max, "present": present, "want": want}));
                }
            }
        }
        std::fs::write(path, serde_json::to_string(&out).unwrap()).unwrap();
    }

    /// Checked against Craft of Exile: chill, freeze and shock duration share one mod group, so one blocks the others.
    #[test]
    fn shared_mod_group_blocks_other_families() {
        let db = ModDb::load_default().unwrap();
        let base = db.base_by_name("Dragonscale Boots").unwrap();
        let present: HashSet<String> = ["ReducedChillDuration".to_string()].into();
        let fams: Vec<String> = db.open_families(base, 82, "suffix", &present).into_iter().map(|f| f.family).collect();
        assert!(!fams.iter().any(|f| f == "ReducedFreezeDuration" || f == "ReducedShockDuration"), "{fams:?}");
        assert!(fams.iter().any(|f| f == "ColdResistance"));
    }

    /// Greater/Perfect currency: only tiers at the minimum level; a family with none keeps its highest tier.
    #[test]
    fn minimum_modifier_level_keeps_only_high_tiers() {
        let db = ModDb::load_default().unwrap();
        let base = db.base_by_name("Dragonscale Boots").unwrap();
        let none = HashSet::new();
        let get = |min| {
            db.open_families_min(base, 82, "suffix", &none, min).into_iter().map(|f| (f.family.clone(), f)).collect::<HashMap<_, _>>()
        };
        let (all, perfect) = (get(0), get(50));
        // Rarity has no tier at level 50 or above: only its top tier stays
        let rarity = &perfect["ItemFoundRarityIncrease"];
        assert_eq!(rarity.weight, rarity.top_weight);
        assert!(all["ItemFoundRarityIncrease"].weight > rarity.weight);
        // fire resistance: Craft of Exile gives 3000 (tiers 60, 71, 82) of 8000
        assert_eq!(perfect["FireResistance"].weight, Some(3000));
        assert_eq!(all["FireResistance"].weight, Some(8000));
    }

    #[test]
    fn weights_load_for_common_bases() {
        let db = ModDb::load_default().unwrap();
        for name in ["Dragonscale Boots", "Warmonger Bow", "Amethyst Ring"] {
            let base = db.base_by_name(name).unwrap_or_else(|| panic!("{name}"));
            assert!(db.has_weights(base), "{name} has no weights");
            assert!(db.families(base, 82).iter().all(|f| f.weight.is_some()), "{name}: a family without weight");
        }
    }
}
