//! RePoE (poe2) `mods.min.json`, `mods_by_base.min.json`, `base_items.min.json` dosyalarindan
//! uygulamanin gomulu kullandigi `data/moddb.json` dosyasini uretir.
//!
//! Kullanim: `cargo run --release -- <repoe-klasoru> <cikti.json> [surum] [trade-stats.json trade-cikti.json]`
//! Dosyalari indirmek icin `tools/update-moddb.ps1` betigine bakin.

use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::Path;

/// Craft edilebilir item siniflari (mods_by_base anahtarlari).
const CLASSES: &[&str] = &[
    "One Hand Swords", "Two Hand Swords", "One Hand Axes", "Two Hand Axes", "One Hand Maces",
    "Two Hand Maces", "Spears", "Claws", "Daggers", "Quarterstaves", "Flails", "Wands", "Staves",
    "Bows", "Crossbows", "Sceptres", "Traps", "Talismans", "Body Armours", "Helmets", "Gloves",
    "Boots", "Tower Shields", "Targes", "Crest Shields", "Bucklers", "Foci", "Quivers", "Amulets",
    "Rings", "Belts", "Jewels", "Life Flasks", "Mana Flasks", "Charms",
];

#[derive(Deserialize)]
struct RawMod {
    name: String,
    domain: String,
    generation_type: String,
    required_level: u32,
    #[serde(default)]
    text: Option<String>,
    #[serde(default, rename = "type")]
    kind: String,
    #[serde(default)]
    stats: Vec<RawStat>,
}

#[derive(Deserialize)]
struct RawStat {
    #[serde(default)]
    id: String,
    min: f64,
    max: f64,
}

#[derive(Deserialize)]
struct RawBase {
    name: String,
    item_class: String,
    domain: String,
    release_state: String,
    #[serde(default)]
    drop_level: u32,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    properties: Value,
    #[serde(default)]
    implicits: Vec<String>,
}

#[derive(Deserialize)]
struct RawGroup {
    bases: Vec<String>,
    mods: HashMap<String, HashMap<String, HashMap<String, u32>>>,
}

/// `+3 to Level of all [Spell|Spell] Skills` -> `+3 to Level of all Spell Skills`
fn clean_text(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let mut chars = t.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '[' {
            let mut inner = String::new();
            for d in chars.by_ref() {
                if d == ']' {
                    break;
                }
                inner.push(d);
            }
            out.push_str(inner.rsplit('|').next().unwrap_or(&inner));
        } else {
            out.push(c);
        }
    }
    out.replace('\n', " / ")
}

fn read<T: for<'de> Deserialize<'de>>(dir: &Path, file: &str) -> T {
    // newer RePoE exports ship only the plain .json files
    let mut p = dir.join(file);
    if !p.exists() {
        p = dir.join(file.replace(".min.json", ".json"));
    }
    let s = fs::read_to_string(&p).unwrap_or_else(|e| panic!("{} okunamadi: {e}", p.display()));
    serde_json::from_str(&s).unwrap_or_else(|e| panic!("{} ayristirilamadi: {e}", p.display()))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("kullanim: moddb-gen <repoe-klasoru> <cikti.json> [surum]");
        std::process::exit(2);
    }
    let dir = Path::new(&args[1]);
    let version = args.get(3).cloned().unwrap_or_else(|| "bilinmiyor".into());

    let mods: HashMap<String, RawMod> = read(dir, "mods.min.json");
    let bases: HashMap<String, RawBase> = read(dir, "base_items.min.json");
    let by_base: HashMap<String, HashMap<String, RawGroup>> = read(dir, "mods_by_base.min.json");

    let mut used_mods: BTreeSet<String> = BTreeSet::new();
    let mut groups: Vec<Value> = Vec::new();
    let mut base_group: HashMap<String, usize> = HashMap::new();
    // Ayni mod listesine sahip etiket kumelerini tek gruba indir.
    let mut seen: HashMap<String, usize> = HashMap::new();

    for class in CLASSES {
        let Some(sets) = by_base.get(*class) else {
            eprintln!("uyari: sinif yok: {class}");
            continue;
        };
        let mut keys: Vec<&String> = sets.keys().collect();
        keys.sort();
        for key in keys {
            let g = &sets[key];
            let mut sides = Map::new();
            for side in ["prefix", "suffix", "corrupted"] {
                let Some(fams) = g.mods.get(side) else { continue };
                let mut fam_out: BTreeMap<String, Vec<String>> = BTreeMap::new();
                for (fam, ids) in fams {
                    // Yalnizca gercekten var olan item/desecrated modlari; dusuk ilvl -> yuksek ilvl.
                    let mut v: Vec<(&String, u32)> = ids
                        .iter()
                        .filter(|(id, _)| mods.get(*id).is_some_and(|m| m.domain == "item" || m.domain == "flask" || m.domain == "misc"))
                        .map(|(id, l)| (id, *l))
                        .collect();
                    if v.is_empty() {
                        continue;
                    }
                    v.sort_by_key(|(id, l)| (*l, (*id).clone()));
                    for (id, _) in &v {
                        used_mods.insert((*id).clone());
                    }
                    fam_out.insert(fam.clone(), v.into_iter().map(|(id, _)| id.clone()).collect());
                }
                if !fam_out.is_empty() {
                    sides.insert(side.into(), json!(fam_out));
                }
            }
            if sides.is_empty() {
                continue;
            }
            let sig = format!("{class}|{}", serde_json::to_string(&sides).unwrap());
            let idx = *seen.entry(sig).or_insert_with(|| {
                groups.push(json!({ "class": class, "mods": sides }));
                groups.len() - 1
            });
            for b in &g.bases {
                base_group.entry(b.clone()).or_insert(idx);
            }
        }
    }

    // Base isimleri -> grup
    let mut out_bases: BTreeMap<String, Value> = BTreeMap::new();
    let mut ids: Vec<&String> = bases.keys().collect();
    ids.sort();
    for id in ids {
        let b = &bases[id];
        if b.domain != "item" && b.domain != "flask" && b.domain != "misc" {
            continue;
        }
        if b.release_state != "released" {
            continue;
        }
        let Some(&g) = base_group.get(id) else { continue };
        if out_bases.contains_key(&b.name) {
            continue;
        }
        let mut def = Map::new();
        for k in ["armour", "evasion", "energy_shield"] {
            if let Some(v) = b.properties.get(k).and_then(|p| p.get("max")).and_then(|x| x.as_f64()) {
                def.insert(k.into(), json!(v));
            }
        }
        let mut v = json!({ "class": b.item_class, "group": g, "drop_level": b.drop_level, "tags": b.tags, "defence": def });
        // an implicit that changes how many prefixes / suffixes a rare can have (Absent Amulet -1/-1, Penumbra Ring
        // +2/-2): written only when not zero, so other bases stay as they were
        for (stat, key) in [("local_maximum_prefixes_allowed_+", "prefixes"), ("local_maximum_suffixes_allowed_+", "suffixes")] {
            let d: f64 = b.implicits.iter().filter_map(|i| mods.get(i)).flat_map(|m| &m.stats).filter(|x| x.id == stat).map(|x| x.min).sum();
            if d != 0.0 {
                v[key] = json!(d as i64);
            }
        }
        out_bases.insert(b.name.clone(), v);
    }

    let mut out_mods: BTreeMap<String, Value> = BTreeMap::new();
    for id in &used_mods {
        let m = &mods[id];
        let ranges: Vec<[f64; 2]> = m.stats.iter().map(|s| [s.min, s.max]).collect();
        out_mods.insert(
            id.clone(),
            json!({
                "name": m.name,
                "affix": m.generation_type,
                "ilvl": m.required_level,
                "text": clean_text(m.text.as_deref().unwrap_or("")),
                "family": m.kind,
                "ranges": ranges,
            }),
        );
    }

    let empty_text = out_mods.values().filter(|m| m["text"].as_str() == Some("")).count();
    if empty_text * 10 > out_mods.len() {
        eprintln!("HATA: modlarin %{}'inde metin bos; export bozuk olabilir.", empty_text * 100 / out_mods.len().max(1));
        std::process::exit(1);
    }

    let out = json!({
        "source": "RePoE fork (poe2) https://repoe-fork.github.io/poe2/",
        "version": version,
        "groups": groups,
        "bases": out_bases,
        "mods": out_mods,
    });
    let s = serde_json::to_string(&out).unwrap();
    fs::write(&args[2], &s).expect("yazilamadi");

    // Istege bagli: resmi trade sitesinin stat listesinden explicit stat metinleri -> id
    if let (Some(src), Some(dst)) = (args.get(4), args.get(5)) {
        let raw: Value = serde_json::from_str(&fs::read_to_string(src).expect("trade stats okunamadi")).expect("trade stats json");
        let mut rows: Vec<Value> = Vec::new();
        for g in raw["result"].as_array().into_iter().flatten() {
            if g["id"] != "explicit" {
                continue;
            }
            for e in g["entries"].as_array().into_iter().flatten() {
                let id = e["id"].as_str().unwrap_or("");
                let text = e["text"].as_str().unwrap_or("");
                if let Some(stat) = id.strip_prefix("explicit.") {
                    rows.push(json!([text, stat]));
                }
            }
        }
        if rows.len() < 500 {
            eprintln!("HATA: trade stat sayisi supheli derecede az ({})", rows.len());
            std::process::exit(1);
        }
        fs::write(dst, serde_json::to_string(&rows).unwrap()).expect("trade cikti yazilamadi");
        eprintln!("trade: {} explicit stat", rows.len());
    }
    eprintln!(
        "tamam: {} grup, {} base, {} mod, {} KB ({} bos metin)",
        groups.len(),
        out_bases.len(),
        out_mods.len(),
        s.len() / 1024,
        empty_text
    );
}
