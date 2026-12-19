//! What to start a craft route from: the plain white base, a white base with an extra socket, a magic base that already
//! has the mod the route fishes for, or a base with the hardest mod fractured. The app doesn't read trade prices, so
//! each bought start comes with the most it is worth: what the route spends to get there itself.

use super::recipe::{recipe_without, Recipe, WHITE_BASE_EX};
use super::{t, Ctx};
use crate::parser::{ItemMod, ModSource, ParsedItem};
use crate::trade::StartSearch;
use serde::Serialize;

/// Below this chance per white base, a magic base with the mod is the better start.
const LOW_ODDS: f64 = 0.1;
/// A fractured start is offered when it takes at least this share off the route.
const MIN_SAVING: f64 = 0.1;

#[derive(Debug, Clone, Serialize)]
pub struct StartItem {
    /// "white" | "sockets" | "magic" | "fractured"
    pub kind: &'static str,
    pub title: String,
    pub detail: String,
    /// Worth buying below this price (exalts).
    pub worth_ex: Option<f64>,
    pub recommended: bool,
    /// The target mod to mark as fractured to see the route from this start.
    pub fracture: Option<String>,
    #[serde(skip)]
    pub search: StartSearch,
}

/// Sockets a normal drop of this class can be given with Artificer's Orbs. High tier maps rarely drop one with one
/// more (poe2wiki, patch notes). None: no sockets, or a class the sources don't settle.
fn socket_cap(class: &str) -> Option<u32> {
    match class {
        "Body Armour" | "Two Hand Mace" | "Two Hand Sword" | "Two Hand Axe" | "Warstaff" | "Bow" | "Crossbow" => Some(2),
        "Gloves" | "Boots" | "Helmet" | "Focus" | "Buckler" | "Targe" | "TowerShield" | "CrestShield" | "One Hand Mace"
        | "One Hand Sword" | "One Hand Axe" | "Dagger" | "Claw" | "Flail" | "Spear" => Some(1),
        _ => None,
    }
}

/// The item with this mod (all lines of a hybrid) fractured.
pub fn with_fracture(item: &ParsedItem, text: &str) -> Option<ParsedItem> {
    let mut out = item.clone();
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let mut hit = 0;
    for m in out.mods.iter_mut().filter(|m| m.source == ModSource::Explicit) {
        if m.text.trim() == text.trim() || lines.contains(&m.text.trim()) {
            m.source = ModSource::Fractured;
            hit += 1;
        }
    }
    (hit > 0).then_some(out)
}

/// A target mod as a trade filter: its first line and the lowest value of its tier.
fn stat(cx: &Ctx, base: &str, ilvl: u32, text: &str) -> (String, Option<f64>) {
    let line = text.lines().next().unwrap_or("").to_string();
    let low = cx.db.base_by_name(base).and_then(|b| {
        let m = ItemMod { text: text.to_string(), source: ModSource::Explicit, affix: None, tier: None, name: None };
        let info = cx.db.identify(b, Some(ilvl), &m)?;
        let shape_len = crate::moddb::shape(&line).1.len();
        let r: Vec<f64> = cx.db.mod_def(&info.id)?.ranges.iter().take(shape_len).map(|r| r[0].min(r[1])).collect();
        // a "reduced" mod is stored negative and the trade site may count it either way: presence only
        (!r.is_empty() && r.iter().all(|v| *v >= 0.0)).then(|| r.iter().sum::<f64>() / r.len() as f64)
    });
    (line, low)
}

/// The ways to start this route, the recommended one marked.
pub fn options(item: &ParsedItem, cx: &Ctx, optional: &[String], exclude: &[String], r: &Recipe) -> Vec<StartItem> {
    let lang = cx.lang;
    if r.targets.iter().any(|x| x.kind == "fractured") {
        // the route already starts from a fractured base: only its search is needed
        let stats: Vec<_> = r.targets.iter().filter(|x| x.kind == "fractured").map(|x| stat(cx, &r.base, r.ilvl, &x.text)).collect();
        let names: Vec<String> = stats.iter().map(|s| format!("\"{}\"", s.0)).collect();
        return vec![StartItem {
            kind: "fractured",
            title: t(lang, &format!("Fractured {}", r.base), &format!("Fractured {}", r.base)),
            detail: t(
                lang,
                &format!(
                    "{} fractured olan bir base. Üzerinde ne kadar az başka mod varsa o kadar iyi: onları temizlemek maliyete dahil değil.",
                    names.join(", ")
                ),
                &format!(
                    "A base with {} fractured. The fewer other mods it has, the better: clearing them isn't in the cost.",
                    names.join(", ")
                ),
            ),
            worth_ex: None,
            recommended: true,
            fracture: None,
            search: StartSearch { rarity: "nonunique", ilvl: r.min_ilvl, sockets: None, stats, any: false, fractured: true },
        }];
    }

    let white = |sockets| StartSearch { rarity: "normal", ilvl: r.min_ilvl, sockets, stats: vec![], any: false, fractured: false };
    let fish = r.steps.iter().find(|s| s.title.ends_with("Orb of Transmutation"));
    let p = fish.and_then(|s| s.p).filter(|p| *p > 0.0);
    let low = p.is_some_and(|p| p < LOW_ODDS);
    let cap = socket_cap(&r.class);
    let mut out = Vec::new();

    if let (Some(s), Some(p)) = (fish, p) {
        let stats: Vec<_> = s.adds.iter().map(|x| stat(cx, &r.base, r.ilvl, x)).collect();
        let names: Vec<String> = stats.iter().map(|s| format!("\"{}\"", s.0)).collect();
        let any = stats.len() > 1;
        let base_ex = cx.prices.ex(&r.base).unwrap_or(WHITE_BASE_EX);
        out.push(StartItem {
            kind: "magic",
            title: t(lang, &format!("Modu hazır magic {}", r.base), &format!("Magic {} with the mod", r.base)),
            detail: t(
                lang,
                &format!(
                    "Üzerinde {}{} olan magic base. Transmute adımını atlarsın; o modu kendin çıkarmak ortalama {:.0} beyaz base ister.",
                    names.join(" / "),
                    if any { " modlarından biri" } else { "" },
                    (1.0 / p).ceil()
                ),
                &format!(
                    "A magic base with {}{}. It skips the Transmute step; landing that yourself takes {:.0} white bases on average.",
                    if any { "one of " } else { "" },
                    names.join(" / "),
                    (1.0 / p).ceil()
                ),
            ),
            worth_ex: s.cost_ex.map(|c| (c + base_ex) / p),
            recommended: low,
            fracture: None,
            search: StartSearch { rarity: "magic", ilvl: r.min_ilvl, sockets: None, stats, any, fractured: false },
        });
    }

    if let Some(cap) = cap {
        let n = cap + 1;
        let has_rune = cx.db.runes_for(&r.base).iter().any(|x| r.steps.iter().any(|s| s.title == x.name));
        let rune = if has_rune {
            t(
                lang,
                " Rotadaki rune bir soketi kalıcı doldurur; fazladan soket normal bir rune'a kalır.",
                " The route's rune fills one socket for good; the extra one stays free for a normal rune.",
            )
        } else {
            String::new()
        };
        let many = if low {
            t(
                lang,
                " Bu rotada çok sayıda base harcandığı için pahalıya gelir; önce modu hazır magic base'e bak.",
                " This route goes through many bases, which gets expensive; look at the magic base with the mod first.",
            )
        } else {
            String::new()
        };
        out.push(StartItem {
            kind: "sockets",
            title: t(lang, &format!("{n} soketli beyaz {}", r.base), &format!("White {} with {n} sockets", r.base)),
            detail: t(
                lang,
                &format!("Bu slot normalde en fazla {cap} soket alır; {n} soketli base nadiren düşer. Craft şansı aynı kalır, biten item bir rune fazla taşır ve daha pahalıya satılır.{rune}{many}"),
                &format!("This slot normally takes {cap} socket(s) at most; a base with {n} is a rare drop. The craft odds stay the same, but the finished item holds one more rune and sells for more.{rune}{many}"),
            ),
            worth_ex: None,
            recommended: !low,
            fracture: None,
            search: white(Some(n)),
        });
    }

    out.push(StartItem {
        kind: "white",
        title: t(lang, &format!("Düz beyaz {}", r.base), &format!("Plain white {}", r.base)),
        detail: t(
            lang,
            "En ucuz başlangıç; aşağıdaki rota bununla hesaplandı.",
            "The cheapest start; the route below is worked out from it.",
        ),
        worth_ex: None,
        recommended: !low && cap.is_none(),
        fracture: None,
        search: white(None),
    });

    // the hardest mod fractured: the route is rebuilt without it, the difference is what the base is worth
    if let Some(total) = r.total_ex.filter(|_| !r.partial) {
        let best = r
            .targets
            .iter()
            .filter(|x| matches!(x.kind, "normal" | "essence"))
            .filter_map(|x| {
                let f = recipe_without(&with_fracture(item, &x.text)?, cx, optional, exclude)?;
                let saved = total - f.total_ex.filter(|_| !f.partial)?;
                (f.targets.iter().any(|y| y.kind == "fractured") && saved >= MIN_SAVING * total).then_some((x, saved))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((x, saved)) = best {
            let s = stat(cx, &r.base, r.ilvl, &x.text);
            let i = out.iter().take_while(|o| o.recommended).count();
            out.insert(
                i,
                StartItem {
                    kind: "fractured",
                    title: t(lang, &format!("Fractured {}", r.base), &format!("Fractured {}", r.base)),
                    detail: t(
                        lang,
                        &format!("\"{}\" fractured olan base: rotanın en çok para yiyen modu baştan garanti olur ve hiçbir currency onu silemez. Sınır, üzerinde başka mod yokmuş gibi hesaplandı; başka modlar varsa temizleme payı bırak.", s.0),
                        &format!("A base with \"{}\" fractured: the mod that costs this route most is there from the start and no currency can remove it. The limit assumes no other mods on it; leave room for clearing them.", s.0),
                    ),
                    worth_ex: Some(saved),
                    recommended: false,
                    fracture: Some(x.text.clone()),
                    search: StartSearch { rarity: "nonunique", ilvl: r.min_ilvl, sockets: None, stats: vec![s], any: false, fractured: true },
                },
            );
        }
    }
    out.sort_by_key(|o| !o.recommended);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::craft::{recipe::test_prices, Knowledge, Lang};
    use crate::moddb::ModDb;
    use crate::parser::parse;

    fn starts(text: &str) -> (Recipe, Vec<StartItem>) {
        let (db, k, p) = (ModDb::load_default().unwrap(), Knowledge::load().unwrap(), test_prices());
        let cx = Ctx { db: &db, k: &k, prices: &p, lang: Lang::En, league: true };
        let it = parse(text).unwrap();
        let r = recipe_without(&it, &cx, &[], &[]).unwrap();
        let o = options(&it, &cx, &[], &[], &r);
        (r, o)
    }

    /// Hard mods on boots: the magic base with the mod is recommended with its break-even price, a two-socket base is
    /// offered, and the fractured start is worth what the route saves with it.
    #[test]
    fn starts_for_expensive_boots() {
        let text = "Item Class: Boots\nRarity: Rare\nX\nBlacksteel Sabatons\n--------\nItem Level: 82\n--------\n+25% to Chaos Resistance\n+38% to Fire Resistance\n+109 to maximum Life\n";
        let (r, o) = starts(text);
        assert_eq!(o.iter().filter(|x| x.recommended).count(), 1);
        assert_eq!(o[0].kind, "magic");
        assert!(o[0].worth_ex.unwrap() > 1.0);
        // the filter asks for the tier's lowest roll, not 85% of the value
        let chaos = o[0].search.stats.iter().find(|s| s.0.contains("Chaos"));
        assert!(chaos.is_none_or(|s| s.1 == Some(24.0)), "{chaos:?}");
        assert_eq!(o.iter().find(|x| x.kind == "sockets").unwrap().search.sockets, Some(2));
        let f = o.iter().find(|x| x.kind == "fractured").expect("a fractured start");
        assert!(f.worth_ex.unwrap() > 0.0 && f.worth_ex.unwrap() < r.total_ex.unwrap());
        // rebuilt from that start, the route is cheaper by that much
        let (db, k, p) = (ModDb::load_default().unwrap(), Knowledge::load().unwrap(), test_prices());
        let cx = Ctx { db: &db, k: &k, prices: &p, lang: Lang::En, league: true };
        let it = with_fracture(&parse(text).unwrap(), f.fracture.as_ref().unwrap()).unwrap();
        let r2 = recipe_without(&it, &cx, &[], &[]).unwrap();
        assert!((r.total_ex.unwrap() - r2.total_ex.unwrap() - f.worth_ex.unwrap()).abs() < 0.01);
        let o2 = options(&it, &cx, &[], &[], &r2);
        assert!(o2.len() == 1 && o2[0].kind == "fractured" && o2[0].search.fractured);
    }

    /// Rings have no sockets: no such start.
    #[test]
    fn no_socket_start_for_rings() {
        let (_, o) = starts("Item Class: Rings\nRarity: Rare\nX\nRuby Ring\n--------\nItem Level: 82\n--------\n+80 to maximum Life\n+30% to Cold Resistance\n");
        assert!(o.iter().all(|x| x.kind != "sockets"));
        assert_eq!(o.iter().filter(|x| x.recommended).count(), 1);
    }
}

#[cfg(test)]
mod print {
    /// Prints the starts for every item in a folder: RECIPE_GEN_DIR=dir cargo test -p poe-core print_starts -- --ignored --nocapture
    #[test]
    #[ignore]
    fn print_starts() {
        use super::*;
        let Ok(dir) = std::env::var("RECIPE_GEN_DIR") else { return };
        let (db, k) = (crate::moddb::ModDb::load_default().unwrap(), crate::craft::Knowledge::load().unwrap());
        let p = crate::craft::recipe::test_prices();
        let ts = crate::trade::TradeStats::load().unwrap();
        let cx = Ctx { db: &db, k: &k, prices: &p, lang: crate::craft::Lang::En, league: true };
        let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()).collect();
        files.sort();
        for f in files {
            let Ok(it) = crate::parser::parse(&std::fs::read_to_string(&f).unwrap()) else { continue };
            let Some(r) = recipe_without(&it, &cx, &[], &[]) else { continue };
            let clock = std::time::Instant::now();
            let o = options(&it, &cx, &[], &[], &r);
            eprintln!(
                "{} total {:?} ({} ms)",
                f.file_name().unwrap().to_string_lossy(),
                r.total_ex.map(f64::round),
                clock.elapsed().as_millis()
            );
            for s in o {
                let link = crate::trade::search_start(&r.base, &r.class, &s.search, "Standard", &ts).is_some();
                eprintln!(
                    "   {}{} worth {:?} link {link} {:?}",
                    if s.recommended { "*" } else { " " },
                    s.kind,
                    s.worth_ex.map(f64::round),
                    s.search.stats
                );
            }
        }
    }
}
