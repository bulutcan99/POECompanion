//! Item analizi: fiyat, mekanik tier'i, donusum tarifleri ve craft onerileri.

use crate::craft::Lang;
use crate::data::{self, Mechanic, Recipe};
use crate::parser::{Affix, ParsedItem, Rarity};
use crate::prices::PriceDb;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Suggestion {
    pub title: String,
    pub detail: String,
    /// Gereken currency/omen'ler (fiyat icin).
    pub uses: Vec<String>,
    pub cost_ex: Option<f64>,
    /// "dusuk" | "orta" | "yuksek"
    pub risk: &'static str,
    pub score: i32,
}

#[derive(Debug, Clone, Serialize)]
pub struct RecipeLine {
    pub item: String,
    pub qty: f64,
    pub chance: f64,
    pub unit_ex: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RecipeResult {
    pub id: String,
    pub name: String,
    pub how: String,
    pub note: String,
    pub verified: bool,
    pub inputs: Vec<RecipeLine>,
    pub outputs: Vec<RecipeLine>,
    pub cost_ex: Option<f64>,
    pub value_ex: Option<f64>,
    pub profit_ex: Option<f64>,
    pub roi_pct: Option<f64>,
    /// Elindeki yigindan bu tarif kac kez yapilabilir.
    pub crafts_from_stack: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PriceInfo {
    pub unit_ex: f64,
    pub unit_div: Option<f64>,
    pub stack_ex: Option<f64>,
    pub category: String,
    /// uniques: poe.ninja listing count, and whether its line has this item's base and corruption
    #[serde(skip_serializing_if = "Option::is_none")]
    pub listings: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exact: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MechanicMatch {
    pub mechanic: String,
    pub tier: Option<String>,
    pub notes: Vec<String>,
    pub value_tier: &'static str,
    pub verified: bool,
    pub source: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Summary {
    pub explicit: u32,
    pub prefixes: Option<u32>,
    pub suffixes: Option<u32>,
    pub max_per_side: Option<u32>,
    pub open_slots: Option<u32>,
    pub good_mods: u32,
    pub bad_mods: u32,
    /// Ctrl+Alt+C ile: tier puanlarinin toplami (T1=5 ... T5+=1).
    pub tier_score: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Analysis {
    pub item: ParsedItem,
    pub price: Option<PriceInfo>,
    pub mechanic: Option<MechanicMatch>,
    pub summary: Summary,
    pub suggestions: Vec<Suggestion>,
    pub recipes: Vec<RecipeResult>,
    pub warnings: Vec<String>,
    /// Mod veritabani + craft motoru raporu (base taninirsa).
    pub craft: Option<crate::craft::CraftReport>,
    /// Tarayicida acilacak trade arama linki.
    pub trade_url: Option<String>,
    /// Waystone check, for a copied Waystone.
    pub waystone: Option<crate::waystone::WaystoneCheck>,
    /// Gear a character can wear, so it can be saved as worn.
    pub wearable: bool,
    /// Against the item worn in the same slot, when the player saved one.
    pub compare: Option<crate::compare::Comparison>,
    /// The resistances of all worn items, now and with this one in its place (filled in by the app).
    pub swap: Option<crate::gear::Swap>,
    /// A weapon's own damage per second (filled in by the app, from the raw text).
    pub weapon: Option<crate::compare::WeaponDps>,
}

/// Craft motoru ve trade linki icin istege bagli baglam.
pub struct Extras<'a> {
    pub craft: Option<&'a crate::craft::Ctx<'a>>,
    pub archetype: Option<&'a str>,
    pub trade: Option<(&'a crate::trade::TradeStats, &'a str)>,
}

// ---------------------------------------------------------------- tarifler

pub fn evaluate_recipe(r: &Recipe, db: &PriceDb, stack: Option<u32>, held_item: Option<&str>) -> RecipeResult {
    let line = |q: &data::Qty| RecipeLine { item: q.item.clone(), qty: q.qty, chance: q.chance, unit_ex: db.ex(&q.item) };
    let inputs: Vec<RecipeLine> = r.inputs.iter().map(line).collect();
    let outputs: Vec<RecipeLine> = r.outputs.iter().map(line).collect();
    let sum = |ls: &[RecipeLine]| -> Option<f64> { ls.iter().map(|l| l.unit_ex.map(|p| p * l.qty * l.chance)).sum() };
    let cost = sum(&inputs);
    let value = sum(&outputs);
    let profit = cost.zip(value).map(|(c, v)| v - c);
    let roi = cost.zip(profit).filter(|(c, _)| *c > 0.0).map(|(c, p)| p / c * 100.0);
    let crafts = held_item
        .zip(stack)
        .and_then(|(name, n)| r.inputs.iter().find(|q| q.item.eq_ignore_ascii_case(name)).map(|q| (n as f64 / q.qty).floor() as u32));
    RecipeResult {
        id: r.id.clone(),
        name: r.name.clone(),
        how: r.how.clone(),
        note: r.note.clone(),
        verified: r.verified,
        inputs,
        outputs,
        cost_ex: cost,
        value_ex: value,
        profit_ex: profit,
        roi_pct: roi,
        crafts_from_stack: crafts,
    }
}

fn sort_by_profit(v: &mut [RecipeResult]) {
    v.sort_by(|a, b| {
        let pa = a.profit_ex.unwrap_or(f64::NEG_INFINITY);
        let pb = b.profit_ex.unwrap_or(f64::NEG_INFINITY);
        pb.partial_cmp(&pa).unwrap_or(std::cmp::Ordering::Equal)
    });
}

/// Tum tarifler, kara gore siralanmis ("Firsatlar" sekmesi).
pub fn opportunities(recipes: &[Recipe], db: &PriceDb) -> Vec<RecipeResult> {
    let mut v: Vec<_> = recipes.iter().map(|r| evaluate_recipe(r, db, None, None)).collect();
    sort_by_profit(&mut v);
    v
}

fn recipes_for(name: &str, stack: Option<u32>, recipes: &[Recipe], db: &PriceDb) -> Vec<RecipeResult> {
    let mut v: Vec<_> = recipes
        .iter()
        .filter(|r| {
            let hit = |q: &crate::data::Qty| q.item.eq_ignore_ascii_case(name);
            // Rastgele sonuclu tariflerde havuzdaki her item'i listelememek icin cikti eslesmesi yalnizca tek ciktida.
            r.inputs.iter().any(hit) || (r.outputs.len() == 1 && r.outputs.iter().any(hit))
        })
        .map(|r| evaluate_recipe(r, db, stack, Some(name)))
        .collect();
    sort_by_profit(&mut v);
    v
}

// ---------------------------------------------------------------- craft onerileri

#[derive(Clone, Copy, PartialEq, Eq)]
enum Slot {
    Weapon,
    Armour,
    Jewellery,
    Jewel,
    Other,
}

fn slot_of(class: &str) -> Slot {
    let c = class.to_lowercase();
    let has = |keys: &[&str]| keys.iter().any(|k| c.contains(k));
    if c.contains("jewel") && !c.contains("jewell") {
        Slot::Jewel
    } else if has(&["ring", "amulet", "belt"]) {
        Slot::Jewellery
    } else if has(&["body armour", "helmet", "glove", "boot", "shield", "buckler", "foci", "focus"]) {
        Slot::Armour
    } else if has(&[
        "bow", "sword", "axe", "mace", "spear", "staff", "staves", "wand", "sceptre", "flail", "claw", "dagger", "talisman", "quiver",
        "trap",
    ]) {
        Slot::Weapon
    } else {
        Slot::Other
    }
}

fn bone_suffix(slot: Slot) -> Option<&'static str> {
    match slot {
        Slot::Weapon => Some("Jawbone"),
        Slot::Armour => Some("Rib"),
        Slot::Jewellery => Some("Collarbone"),
        Slot::Jewel => Some("Cranium"),
        Slot::Other => None,
    }
}

fn tier_points(t: u8) -> u32 {
    match t {
        1 => 5,
        2 => 4,
        3 => 3,
        4 => 2,
        _ => 1,
    }
}

struct Ctx<'a> {
    db: &'a PriceDb,
    out: Vec<Suggestion>,
}

impl Ctx<'_> {
    fn add(&mut self, title: &str, detail: String, uses: &[&str], risk: &'static str, score: i32) {
        let cost = if uses.is_empty() { None } else { uses.iter().map(|u| self.db.ex(u)).sum::<Option<f64>>() };
        self.out.push(Suggestion {
            title: title.to_string(),
            detail,
            uses: uses.iter().map(|s| s.to_string()).collect(),
            cost_ex: cost,
            risk,
            score,
        });
    }
}

fn summarize(item: &ParsedItem) -> Summary {
    let ex: Vec<_> = item.explicit_mods().collect();
    let n = ex.len() as u32;
    let max_side: Option<u32> = match item.rarity {
        Rarity::Magic => Some(1),
        Rarity::Rare if slot_of(&item.item_class) == Slot::Jewel => Some(2),
        Rarity::Rare => Some(3),
        _ => None,
    };
    let (prefixes, suffixes) = if item.advanced {
        (
            Some(ex.iter().filter(|m| m.affix == Some(Affix::Prefix)).count() as u32),
            Some(ex.iter().filter(|m| m.affix == Some(Affix::Suffix)).count() as u32),
        )
    } else {
        (None, None)
    };
    let open = max_side.map(|m| (m * 2).saturating_sub(n));
    let good = ex.iter().filter(|m| m.tier.is_some_and(|t| t <= 2)).count() as u32;
    let bad = ex.iter().filter(|m| m.tier.is_some_and(|t| t >= 5)).count() as u32;
    let tier_score = item.advanced.then(|| ex.iter().filter_map(|m| m.tier).map(tier_points).sum());
    Summary { explicit: n, prefixes, suffixes, max_per_side: max_side, open_slots: open, good_mods: good, bad_mods: bad, tier_score }
}

fn gear_suggestions(item: &ParsedItem, s: &Summary, db: &PriceDb, warnings: &mut Vec<String>, lang: Lang) -> Vec<Suggestion> {
    let mut c = Ctx { db, out: Vec::new() };
    let slot = slot_of(&item.item_class);
    let ilvl = item.item_level.unwrap_or(0);
    let tr = lang == Lang::Tr;
    let t = |a: &str, b: &str| if tr { a.to_string() } else { b.to_string() };
    let tf = |a: String, b: String| if tr { a } else { b };

    if item.corrupted {
        warnings.push(t(
            "Corrupted: currency ile değiştirilemez. Kullan ya da sat.",
            "Corrupted: currency can't change it. Use it or sell it.",
        ));
        return c.out;
    }
    if item.mirrored {
        warnings.push(t("Mirrored: değiştirilemez.", "Mirrored: can't be modified."));
        return c.out;
    }
    if item.unidentified {
        c.add(
            &t("Önce identify et", "Identify first"),
            t("Modları görmeden karar verilemez.", "You can't decide without seeing the mods."),
            &["Scroll of Wisdom"],
            "dusuk",
            100,
        );
        return c.out;
    }
    if !item.advanced && matches!(item.rarity, Rarity::Magic | Rarity::Rare) {
        warnings.push(t(
            "Daha iyi öneri için item'ı Ctrl+Alt+C ile kopyala: prefix/suffix ve tier bilgisi gelir.",
            "Copy the item with Ctrl+Alt+C for better advice: it includes prefix/suffix and tier info.",
        ));
    }

    match item.rarity {
        Rarity::Normal => {
            c.add(
                "Transmute → Magic",
                t(
                    "En ucuz başlangıç. Greater/Perfect versiyonlar daha yüksek minimum mod seviyesi verir.",
                    "The cheapest start. Greater/Perfect versions give a higher minimum mod level.",
                ),
                &["Orb of Transmutation"],
                "dusuk",
                40,
            );
            c.add(
                "Alchemy → Rare (4 mod)",
                t("Tek adımda rare. Base iyiyse hızlı test için.", "Rare in one step. A quick test if the base is good."),
                &["Orb of Alchemy"],
                "orta",
                35,
            );
            c.add(
                &t("Essence ile garantili mod", "Guaranteed mod with an Essence"),
                t(
                    "Base'e uygun Essence, istenen modu garantiler. Essence fiyatlarını Mekanikler → Essence'tan karşılaştır.",
                    "An Essence for this base guarantees its mod. Compare essence prices under Mechanics → Essence.",
                ),
                &[],
                "dusuk",
                45,
            );
            if ilvl >= 81 {
                c.add(
                    &t("Yüksek ilvl base", "High item level base"),
                    tf(
                        format!("Item level {ilvl}: en yüksek tier modlar açılabilir. Bu base'i ucuz orb'larla harcama."),
                        format!("Item level {ilvl}: the top mod tiers can roll. Don't waste this base on cheap orbs."),
                    ),
                    &[],
                    "dusuk",
                    50,
                );
            }
        }
        Rarity::Magic => {
            if s.explicit < 2 {
                c.add(
                    "Augmentation",
                    t("Boş affix'e bir mod ekler.", "Adds a mod to the open affix."),
                    &["Orb of Augmentation"],
                    "dusuk",
                    50,
                );
            }
            let score = if s.good_mods > 0 { 70 } else { 45 };
            c.add(
                "Regal → Rare",
                t(
                    "Magic'i rare yapar ve bir mod ekler. İyi bir mod varsa en verimli sonraki adım.",
                    "Makes the magic item rare and adds a mod. The best next step when a good mod is there.",
                ),
                &["Regal Orb"],
                "orta",
                score,
            );
            if item.advanced && s.good_mods == 0 && s.explicit == 2 {
                c.add(
                    &t("Harcama, yeniden başla", "Don't spend, start over"),
                    t("İki zayıf mod var. Regal'e değmez, yeni base dene.", "Two weak mods. Not worth a Regal; try a new base."),
                    &[],
                    "dusuk",
                    30,
                );
            }
        }
        Rarity::Rare => {
            let open = s.open_slots.unwrap_or(0);
            let max = s.max_per_side.unwrap_or(3);
            if open > 0 {
                let base_score = 55 + 10 * s.good_mods as i32;
                c.add(
                    "Exalted Orb",
                    tf(format!("{open} boş slot var. Rastgele bir mod ekler."), format!("{open} open slot(s). Adds a random mod.")),
                    &["Exalted Orb"],
                    "orta",
                    base_score,
                );
                if let (Some(p), Some(sf)) = (s.prefixes, s.suffixes) {
                    if p < max && sf >= max {
                        c.add(
                            "Exalt + Sinistral Exaltation",
                            t(
                                "Suffix'ler dolu: omen ile eklenen mod kesin prefix olur.",
                                "Suffixes are full: with the omen the added mod is a prefix.",
                            ),
                            &["Exalted Orb", "Omen of Sinistral Exaltation"],
                            "orta",
                            base_score + 10,
                        );
                    } else if sf < max && p >= max {
                        c.add(
                            "Exalt + Dextral Exaltation",
                            t(
                                "Prefix'ler dolu: omen ile eklenen mod kesin suffix olur.",
                                "Prefixes are full: with the omen the added mod is a suffix.",
                            ),
                            &["Exalted Orb", "Omen of Dextral Exaltation"],
                            "orta",
                            base_score + 10,
                        );
                    }
                }
                if open >= 2 && s.good_mods >= 2 {
                    c.add(
                        "Exalt + Greater Exaltation",
                        t("İki boş slotu tek seferde doldurur.", "Fills two open slots at once."),
                        &["Exalted Orb", "Omen of Greater Exaltation"],
                        "orta",
                        base_score + 5,
                    );
                }
                if let Some(bone) = bone_suffix(slot) {
                    let tier = if ilvl <= 64 {
                        "Gnawed"
                    } else if s.good_mods >= 2 {
                        "Ancient"
                    } else {
                        "Preserved"
                    };
                    let name = format!("{tier} {bone}");
                    let name = if db.ex(&name).is_some() { name } else { format!("Preserved {bone}") };
                    c.add(
                        &t("Desecrate (Abyss kemiği)", "Desecrate (Abyss bone)"),
                        tf(
                            format!(
                                "{name}: boş slota gizli desecrated mod ekler, Well of Souls'ta açılır. Seçim: ilvl {ilvl}, {} iyi mod.",
                                s.good_mods
                            ),
                            format!(
                                "{name}: adds a hidden desecrated mod to an open slot, revealed at the Well of Souls. Chosen for item level {ilvl}, {} good mod(s).",
                                s.good_mods
                            ),
                        ),
                        &[name.as_str()],
                        "orta",
                        base_score - 5,
                    );
                }
            } else {
                if s.good_mods >= 4 {
                    c.add(
                        &t("Sat", "Sell"),
                        tf(
                            format!("{} adet T1–T2 mod var ve slot kalmadı. Trade'de fiyat kontrol et.", s.good_mods),
                            format!("{} T1–T2 mods and no open slot. Check the price on trade.", s.good_mods),
                        ),
                        &[],
                        "dusuk",
                        95,
                    );
                }
                if s.bad_mods >= 1 && s.good_mods >= 3 {
                    c.add(
                        "Chaos + Omen of Whittling",
                        t(
                            "En düşük seviyeli modu siler (genelde en zayıf tier) ve yerine yenisini ekler.",
                            "Removes the lowest-level mod (usually the weakest tier) and adds a new one.",
                        ),
                        &["Chaos Orb", "Omen of Whittling"],
                        "orta",
                        75,
                    );
                    if let (Some(p), Some(sf)) = (s.prefixes, s.suffixes) {
                        let ex: Vec<_> = item.explicit_mods().collect();
                        let bad_p = ex.iter().filter(|m| m.affix == Some(Affix::Prefix) && m.tier.is_some_and(|t| t >= 5)).count();
                        let bad_s = ex.iter().filter(|m| m.affix == Some(Affix::Suffix) && m.tier.is_some_and(|t| t >= 5)).count();
                        if bad_p > 0 && p > 0 {
                            c.add(
                                "Annul + Sinistral Annulment",
                                tf(
                                    format!("Sadece prefix siler. Kötü prefix silinme şansı: {bad_p}/{p}."),
                                    format!("Removes a prefix only. Chance it hits a bad prefix: {bad_p}/{p}."),
                                ),
                                &["Orb of Annulment", "Omen of Sinistral Annulment"],
                                "yuksek",
                                60 + 20 * bad_p as i32 / p as i32,
                            );
                        }
                        if bad_s > 0 && sf > 0 {
                            c.add(
                                "Annul + Dextral Annulment",
                                tf(
                                    format!("Sadece suffix siler. Kötü suffix silinme şansı: {bad_s}/{sf}."),
                                    format!("Removes a suffix only. Chance it hits a bad suffix: {bad_s}/{sf}."),
                                ),
                                &["Orb of Annulment", "Omen of Dextral Annulment"],
                                "yuksek",
                                60 + 20 * bad_s as i32 / sf as i32,
                            );
                        }
                    }
                }
                if s.good_mods >= 3 {
                    c.add(
                        &t("Vaal Orb (kumar)", "Vaal Orb (gamble)"),
                        t(
                            "Sonucu geri alınamaz. Yalnızca satış değerini kaybetmeyi göze alıyorsan.",
                            "Can't be undone. Only if you can afford to lose the sale value.",
                        ),
                        &["Vaal Orb"],
                        "yuksek",
                        20,
                    );
                }
            }
            if s.good_mods == 1 && s.explicit >= 4 {
                c.add(
                    "Fracturing Orb",
                    tf(
                        format!("Rastgele bir modu kalıcı yapar. İyi modun seçilme şansı 1/{}.", s.explicit),
                        format!("Makes a random mod permanent. Chance it picks the good mod: 1/{}.", s.explicit),
                    ),
                    &["Fracturing Orb"],
                    "yuksek",
                    35,
                );
            }
            if item.advanced && s.good_mods == 0 && s.explicit >= 4 {
                c.add(
                    "Vendor / disenchant",
                    t("T1–T2 mod yok. Craft maliyetine değmez.", "No T1–T2 mods. Not worth the craft cost."),
                    &[],
                    "dusuk",
                    80,
                );
            }
        }
        Rarity::Unique => {
            let known = db.unique(&item.name, &item.base_type, item.corrupted);
            let text = match known {
                Some((u, true)) if u.listings >= 5 => tf(
                    format!("poe.ninja: ~{:.0} ex ({} ilan). Roll'ları iyiyse trade'de daha yükseğe bakılabilir.", u.ex, u.listings),
                    format!("poe.ninja: ~{:.0} ex ({} listings). With good rolls, look higher on trade.", u.ex, u.listings),
                ),
                Some((u, true)) => tf(
                    format!("poe.ninja: ~{:.0} ex ama yalnızca {} ilan var; fiyatı trade sitesinden doğrula.", u.ex, u.listings),
                    format!("poe.ninja: ~{:.0} ex but only {} listings; check the price on the trade site.", u.ex, u.listings),
                ),
                Some((u, false)) => tf(
                    format!(
                        "poe.ninja'da bu base/corruption için satır yok; en yakın satır ~{:.0} ex ({} ilan, {}). Trade sitesinden doğrula.",
                        u.ex, u.listings, u.base
                    ),
                    format!(
                        "poe.ninja has no line for this base/corruption; the closest line is ~{:.0} ex ({} listings, {}). Check the trade site.",
                        u.ex, u.listings, u.base
                    ),
                ),
                None => t("poe.ninja'da bu unique'in fiyatı yok; trade sitesinden kontrol et.", "poe.ninja has no price for this unique; check the trade site."),
            };
            c.add(&t("Fiyat kontrol", "Price check"), text, &[], "dusuk", 60);
            c.add(
                &t("Vaal Orb (kumar)", "Vaal Orb (gamble)"),
                t(
                    "Corrupt sonucu rastgele. Yalnızca ucuz kopyalarda dene.",
                    "The corruption result is random. Try it only on cheap copies.",
                ),
                &["Vaal Orb"],
                "yuksek",
                20,
            );
        }
        _ => {}
    }

    let q = item.quality.unwrap_or(0);
    if q < 20 && matches!(slot, Slot::Weapon | Slot::Armour) && item.rarity != Rarity::Unique {
        let orb = if slot == Slot::Weapon { "Blacksmith's Whetstone" } else { "Armourer's Scrap" };
        c.add(
            &t("Quality'yi 20'ye çıkar", "Raise quality to 20"),
            tf(format!("Şu an {q}%. Satmadan önce ucuz bir değer artışı."), format!("Now {q}%. A cheap value boost before selling.")),
            &[orb],
            "dusuk",
            25,
        );
    }

    c.out.sort_by_key(|a| std::cmp::Reverse(a.score));
    c.out
}

// ---------------------------------------------------------------- ana giris

pub fn analyze(item: ParsedItem, db: &PriceDb, recipes: &[Recipe], mechanics: &[Mechanic], ex: &Extras) -> Analysis {
    let mut warnings = Vec::new();
    let lang = ex.craft.map_or(Lang::Tr, |c| c.lang);
    let tr = lang == Lang::Tr;
    let summary = summarize(&item);

    // Stackable / mekanik itemlerde ad, gear'da base yerine ad aranir.
    let entry = db.get(&item.name).or_else(|| db.get(&item.base_type));
    let price = entry.map(|e| PriceInfo {
        unit_ex: e.ex,
        unit_div: (db.divine_in_ex > 0.0).then(|| e.ex / db.divine_in_ex),
        stack_ex: item.stack_size.map(|n| n as f64 * e.ex),
        category: e.category.clone(),
        listings: None,
        exact: None,
    });
    // uniques: poe.ninja's stash listings by name, base and corruption
    let price = price.or_else(|| {
        (item.rarity == Rarity::Unique).then(|| db.unique(&item.name, &item.base_type, item.corrupted)).flatten().map(|(u, exact)| {
            PriceInfo {
                unit_ex: u.ex,
                unit_div: (db.divine_in_ex > 0.0).then(|| u.ex / db.divine_in_ex),
                stack_ex: None,
                category: "Unique".into(),
                listings: Some(u.listings),
                exact: Some(exact),
            }
        })
    });
    let mechanic = entry.and_then(|e| {
        data::mechanic_for_category(mechanics, &e.category).map(|m| {
            let c = data::classify(m, &e.name);
            MechanicMatch {
                mechanic: m.name.clone(),
                tier: c.tier,
                notes: c.notes,
                value_tier: data::value_tier(Some(e.ex)),
                verified: c.verified,
                source: m.source.clone(),
            }
        })
    });

    let lookup_name = entry.map(|e| e.name.clone()).unwrap_or_else(|| item.name.clone());
    let recipes = recipes_for(&lookup_name, item.stack_size, recipes, db);

    let craft = if item.is_gear() { ex.craft.and_then(|cx| crate::craft::report(&item, ex.archetype, cx)) } else { None };
    let suggestions = if item.is_gear() {
        if craft.is_some() {
            Vec::new()
        } else {
            gear_suggestions(&item, &summary, db, &mut warnings, lang)
        }
    } else {
        if entry.is_none() {
            if db.entries.is_empty() {
                warnings.push(if tr { "Fiyatlar henüz yüklenmedi." } else { "Prices are not loaded yet." }.into());
            } else {
                warnings.push(if tr {
                    format!("\"{}\" için poe.ninja fiyatı bulunamadı.", item.name)
                } else {
                    format!("No poe.ninja price for \"{}\".", item.name)
                });
            }
        }
        Vec::new()
    };

    let trade_url =
        ex.trade.and_then(|(ts, league)| if item.is_gear() { crate::trade::search_url(&item, craft.as_ref(), league, ts) } else { None });
    let wearable = crate::compare::is_wearable(&item);
    Analysis {
        item,
        price,
        mechanic,
        summary,
        suggestions,
        recipes,
        warnings,
        craft,
        trade_url,
        waystone: None,
        wearable,
        compare: None,
        swap: None,
        weapon: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse;

    const NO_EXTRAS: Extras = Extras { craft: None, archetype: None, trade: None };

    fn db() -> PriceDb {
        let mut db = PriceDb { league: "Test".into(), divine_in_ex: 170.0, ..Default::default() };
        db.insert("Breach Splinter", "Breach", 0.27);
        db.insert("Breachstone", "Breach", 107.0);
        db.insert("Exalted Orb", "Currency", 1.0);
        db.insert("Omen of Sinistral Exaltation", "Ritual", 40.0);
        db.insert("Ancient Jawbone", "Abyss", 340.0);
        db.insert("Preserved Rib", "Abyss", 12.0);
        db
    }

    #[test]
    fn unique_gets_poe_ninja_price() {
        let mut db = db();
        db.uniques.insert(
            "alpha's howl".into(),
            vec![crate::prices::UniquePrice {
                name: "Alpha's Howl".into(),
                base: "Plumed Cap".into(),
                corrupted: false,
                ex: 900.0,
                listings: 294,
            }],
        );
        let it = parse(
            "Item Class: Helmets
Rarity: Unique
Alpha's Howl
Plumed Cap
--------
Item Level: 80
--------
+2 to Level of all Minion Skills
",
        )
        .unwrap();
        let a = analyze(it, &db, &[], &[], &NO_EXTRAS);
        let p = a.price.expect("unique price");
        assert_eq!((p.unit_ex, p.listings, p.exact), (900.0, Some(294), Some(true)));
        assert!((p.unit_div.unwrap() - 900.0 / 170.0).abs() < 1e-9);
        assert!(a.suggestions.iter().any(|s| s.detail.contains("~900 ex (294 ilan)")), "{:?}", a.suggestions);
    }

    #[test]
    fn splinter_recipe_profit() {
        let (recipes, _) = data::load_recipes(None);
        let (mechs, _) = data::load_mechanics(None);
        let item = parse("Item Class: Stackable Currency\nRarity: Currency\nBreach Splinter\n--------\nStack Size: 650/300\n").unwrap();
        let a = analyze(item, &db(), &recipes, &mechs, &NO_EXTRAS);
        let p = a.price.unwrap();
        assert!((p.stack_ex.unwrap() - 175.5).abs() < 0.01);
        let r = &a.recipes[0];
        assert_eq!(r.id, "breachstone");
        assert!((r.profit_ex.unwrap() - (107.0 - 81.0)).abs() < 0.01);
        assert_eq!(r.crafts_from_stack, Some(2));
        assert_eq!(a.mechanic.unwrap().tier.as_deref(), Some("Splinter"));
    }

    #[test]
    fn abyss_bone_tier() {
        let (mechs, _) = data::load_mechanics(None);
        let item = parse("Item Class: Stackable Currency\nRarity: Currency\nAncient Jawbone\n--------\nStack Size: 1/20\n").unwrap();
        let a = analyze(item, &db(), &[], &mechs, &NO_EXTRAS);
        let m = a.mechanic.unwrap();
        assert_eq!(m.mechanic, "Abyss");
        assert_eq!(m.tier.as_deref(), Some("Yüksek (Ancient)"));
        assert_eq!(m.value_tier, "A");
    }

    #[test]
    fn rare_with_open_prefix_suggests_omen() {
        let text = "Item Class: Body Armours\nRarity: Rare\nDoom Shell\nVile Robe\n--------\nItem Level: 82\n--------\n\
{ Prefix Modifier \"Hale\" (Tier: 1) — Life }\n+120(120-149) to maximum Life\n\
{ Suffix Modifier \"of A\" (Tier: 2) }\n+40% to Fire Resistance\n\
{ Suffix Modifier \"of B\" (Tier: 1) }\n+40% to Cold Resistance\n\
{ Suffix Modifier \"of C\" (Tier: 2) }\n+40% to Lightning Resistance\n";
        let a = analyze(parse(text).unwrap(), &db(), &[], &[], &NO_EXTRAS);
        assert_eq!(a.summary.open_slots, Some(2));
        assert_eq!(a.summary.good_mods, 4);
        let top = &a.suggestions[0];
        assert_eq!(top.title, "Exalt + Sinistral Exaltation", "{:#?}", a.suggestions);
        assert!((top.cost_ex.unwrap() - 41.0).abs() < 0.01);
    }
}
