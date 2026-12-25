//! Target recipe: from a finished item (pasted text, or a screenshot read by OCR) to the steps that build it from a
//! white base. Which base and item level to buy, then which orbs, omens, essences and bones in which order, with the
//! chance of each slam, the tries it takes and the expected cost.
//!
//! The order follows the 1.0 meta crafts: fish the magic stage on cheap white bases (Transmute + Augment), go rare
//! with a Greater Essence (or a Regal), fill each side with side-omen Exalts (Greater Exaltation when two mods are
//! still missing on a side), and desecrate the last slot. A target counts as hit at its own tier or better.

use super::{blood_for, bone_for, t, Ctx};
use crate::moddb::{shape, Base, ModInfo};
use crate::parser::{Affix, ItemMod, ModSource, ParsedItem, Rarity};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Serialize)]
pub struct TargetMod {
    pub text: String,
    /// "normal" | "essence" | "perfect_essence" | "special_essence" | "desecrated" | "fractured" | "bloodforged" |
    /// "optional" (the user takes whatever lands there) | "unknown"
    pub kind: &'static str,
    pub family: Option<String>,
    pub affix: Option<String>,
    pub tier: Option<u32>,
    pub tiers: Option<u32>,
    /// Minimum item level for this tier.
    pub level: Option<u32>,
    /// The currency that brings it (essence, bone, Bloodvial).
    pub via: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RecipeStep {
    pub title: String,
    pub detail: String,
    pub uses: Vec<String>,
    /// The target mods this step brings.
    pub adds: Vec<String>,
    pub p: Option<f64>,
    pub tries: Option<f64>,
    /// Cost of one try.
    pub cost_ex: Option<f64>,
    /// Expected cost of the step until it lands, misses and their fixes included (approximate).
    pub expected_ex: Option<f64>,
    pub on_miss: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Recipe {
    pub base: String,
    pub class: String,
    pub min_ilvl: u32,
    pub ilvl: u32,
    pub targets: Vec<TargetMod>,
    pub steps: Vec<RecipeStep>,
    pub total_ex: Option<f64>,
    /// Some step with odds had no price: the total leaves it out.
    pub partial: bool,
    pub notes: Vec<String>,
    /// What to buy for the whole route: each step's items times its expected tries (misses' fixes not included).
    pub shopping: Vec<ShopItem>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ShopItem {
    pub item: String,
    pub qty: f64,
    pub unit_ex: Option<f64>,
}

/// A normal target still to roll.
#[derive(Clone)]
struct Want {
    text: String,
    family: String,
    side: String,
    level: u32,
}

struct Plan<'a> {
    cx: &'a Ctx<'a>,
    base: &'a Base,
    class: String,
    ilvl: u32,
    present: HashSet<String>,
    pre: u32,
    suf: u32,
    steps: Vec<RecipeStep>,
    total: f64,
    partial: bool,
}

/// Currency with a minimum modifier level: (name, level, item level it needs).
pub(super) const TRANSMUTES: [(&str, u32, u32); 3] =
    [("Orb of Transmutation", 0, 0), ("Greater Orb of Transmutation", 44, 70), ("Perfect Orb of Transmutation", 70, 80)];
const AUGMENTS: [(&str, u32, u32); 3] =
    [("Orb of Augmentation", 0, 0), ("Greater Orb of Augmentation", 44, 70), ("Perfect Orb of Augmentation", 70, 80)];
/// A white base of a high item level, when the price list has none: FGKorbyn21's 1.0 sword guide puts them at 1 to 30
/// exalts, so the low end. Each Transmute try on a fresh base uses one.
pub(super) const WHITE_BASE_EX: f64 = 1.0;
/// Beyond this many fresh bases a Transmute stage is bought on trade, not fished (MinionCasualMaster bought his +4
/// minion sceptre base).
const MAX_FISHED_BASES: f64 = 200.0;
pub(super) const REGALS: [(&str, u32, u32); 3] = [("Regal Orb", 0, 0), ("Greater Regal Orb", 35, 0), ("Perfect Regal Orb", 50, 75)];
pub(super) const EXALTS: [(&str, u32, u32); 3] = [("Exalted Orb", 0, 0), ("Greater Exalted Orb", 35, 0), ("Perfect Exalted Orb", 50, 75)];

pub(super) fn side_omen(kind: &str, side: &str) -> String {
    let lr = if side == "prefix" { "Sinistral" } else { "Dextral" };
    format!("Omen of {lr} {kind}")
}

fn other(side: &str) -> &'static str {
    if side == "prefix" {
        "suffix"
    } else {
        "prefix"
    }
}

/// "+120–139 maximum Life" -> "+129 maximum Life": the middle of every range, to read an essence's tier.
/// The first number in a mod line ("30% increased..." -> 30).
fn first_num(text: &str) -> Option<f64> {
    let start = text.find(|c: char| c.is_ascii_digit())?;
    let num: String = text[start..].chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    num.parse().ok()
}

fn mid_value(text: &str) -> String {
    let mut out = String::new();
    let cs: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        if cs[i].is_ascii_digit() {
            let s = i;
            while i < cs.len() && (cs[i].is_ascii_digit() || cs[i] == '.') {
                i += 1;
            }
            let a: f64 = cs[s..i].iter().collect::<String>().parse().unwrap_or(0.0);
            if i + 1 < cs.len() && (cs[i] == '–' || cs[i] == '-') && cs[i + 1].is_ascii_digit() {
                let mut j = i + 1;
                while j < cs.len() && (cs[j].is_ascii_digit() || cs[j] == '.') {
                    j += 1;
                }
                let b: f64 = cs[i + 1..j].iter().collect::<String>().parse().unwrap_or(a);
                out.push_str(&format!("{}", ((a + b) / 2.0).floor()));
                i = j;
            } else {
                out.push_str(&cs[s..i].iter().collect::<String>());
            }
        } else {
            out.push(cs[i]);
            i += 1;
        }
    }
    out
}

/// Whether every value of `text` lies within the ranges of `ranges` ("Adds 16–24 to 28–42 Physical Damage"), the same
/// line shape: an essence whose own roll can give the target's values, though its middle maps to a lower normal tier.
/// "16–24" ranges of essence text as the "(16-24)" of mod templates
fn wrap_ranges(ranges: &str) -> String {
    let cs: Vec<char> = ranges.chars().collect();
    let mut wrapped = String::new();
    let mut i = 0;
    while i < cs.len() {
        if cs[i].is_ascii_digit() {
            let s = i;
            while i < cs.len() && (cs[i].is_ascii_digit() || cs[i] == '.') {
                i += 1;
            }
            let a: String = cs[s..i].iter().collect();
            if i + 1 < cs.len() && (cs[i] == '–' || cs[i] == '-') && cs[i + 1].is_ascii_digit() {
                let t = i + 1;
                i = t;
                while i < cs.len() && (cs[i].is_ascii_digit() || cs[i] == '.') {
                    i += 1;
                }
                let b: String = cs[t..i].iter().collect();
                wrapped.push_str(&format!("({a}-{b})"));
            } else {
                wrapped.push_str(&a);
            }
        } else {
            wrapped.push(cs[i]);
            i += 1;
        }
    }
    wrapped
}

/// Mod level of the tier an essence's range gives (identified by the exact ranges; by the middle value when the
/// game data has no tier with those ranges)
pub(super) fn essence_level(db: &crate::moddb::ModDb, base: &crate::moddb::Base, family: &str, ranges: &str) -> Option<u32> {
    let r = shape(&wrap_ranges(ranges)).1;
    db.level_of_ranges(base, family, &r).or_else(|| {
        let im = ItemMod { text: mid_value(ranges), source: ModSource::Explicit, affix: None, tier: None, name: None };
        db.identify(base, Some(100), &im).filter(|i| i.family == family).map(|i| i.tier_ilvl)
    })
}

fn within_range(ranges: &str, text: &str) -> bool {
    let wrapped = wrap_ranges(ranges);
    let (sa, ra) = shape(&wrapped);
    let (sb, rb) = shape(text.lines().next().unwrap_or(""));
    sa.eq_ignore_ascii_case(&sb) && ra.len() == rb.len() && ra.iter().zip(&rb).all(|(r, v)| v[0] >= r[0] && v[0] <= r[1])
}

fn same_shape(a: &str, b: &str) -> bool {
    let first = |s: &str| s.split(" / ").next().unwrap_or("").lines().next().unwrap_or("").trim().to_string();
    shape(&first(a)).0.eq_ignore_ascii_case(&shape(&first(b)).0)
}

impl Plan<'_> {
    fn price(&self, uses: &[String]) -> Option<f64> {
        uses.iter().map(|u| self.cx.prices.ex(u)).sum()
    }

    /// Most mods this base takes on one side (3, or what its implicit allows).
    fn cap(&self, side: &str) -> u32 {
        self.base.side_cap(side)
    }
    fn used(&self, side: &str) -> u32 {
        if side == "prefix" {
            self.pre
        } else {
            self.suf
        }
    }

    fn add(&mut self, side: &str, family: Option<&str>) {
        if side == "prefix" {
            self.pre += 1;
        } else {
            self.suf += 1;
        }
        if let Some(f) = family {
            self.present.insert(f.to_string());
        }
    }

    fn targets_of(wants: &[Want], side: &str) -> HashMap<String, u32> {
        wants.iter().filter(|w| w.side == side).map(|w| (w.family.clone(), w.level)).collect()
    }

    fn weights(&self, side: &str, min_lvl: u32, wants: &[Want]) -> crate::moddb::TargetWeights {
        self.cx.db.target_weights(self.base, self.ilvl, side, &self.present, min_lvl, &Self::targets_of(wants, side))
    }

    /// Cost to undo a missed slam on `side`: Annul with the side omen until it takes the bad mod (n mods there).
    fn fix_cost(&self, side: &str) -> Option<f64> {
        let n = (self.used(side) + 1) as f64;
        Some((self.cx.prices.ex("Orb of Annulment")? + self.cx.prices.ex(&side_omen("Annulment", side))?) * n)
    }

    #[allow(clippy::too_many_arguments)]
    fn push(
        &mut self,
        title: String,
        detail: String,
        uses: Vec<String>,
        adds: Vec<String>,
        p: Option<f64>,
        expected: Option<f64>,
        on_miss: Option<String>,
    ) {
        let cost = if uses.is_empty() { None } else { self.price(&uses) };
        let expected = expected.filter(|e| e.is_finite());
        match expected {
            Some(e) => self.total += e,
            None if p.is_some() || !uses.is_empty() => self.partial = true,
            None => {}
        }
        self.steps.push(RecipeStep {
            title,
            detail,
            uses,
            adds,
            tries: p.filter(|p| *p > 0.0).map(|p| 1.0 / p),
            p,
            cost_ex: cost,
            expected_ex: expected,
            on_miss,
        });
    }

    /// Picks the orb tier for one slam: cheapest expected cost when every option is priced, else the best chance.
    /// Returns (orb, min level, p, expected cost).
    fn pick(
        &self,
        orbs: &[(&'static str, u32, u32)],
        extra: &[String],
        p_of: impl Fn(u32) -> f64,
        fix: Option<f64>,
    ) -> Option<(&'static str, f64, Option<f64>)> {
        let mut best: Option<(&'static str, f64, Option<f64>)> = None;
        let opts: Vec<(&'static str, f64, Option<f64>)> = orbs
            .iter()
            .filter(|(_, _, need)| self.ilvl >= *need)
            .map(|(name, lvl, _)| {
                let p = p_of(*lvl);
                let mut uses = vec![name.to_string()];
                uses.extend(extra.iter().cloned());
                let e = self.price(&uses).filter(|_| p > 0.0).map(|c| (c + (1.0 - p) * fix.unwrap_or(0.0)) / p);
                (*name, p, e)
            })
            .filter(|o| o.1 > 0.0)
            .collect();
        let all_priced = opts.iter().all(|o| o.2.is_some());
        for o in opts {
            best = match best {
                None => Some(o),
                Some(b) => {
                    let better = if all_priced { o.2.unwrap() < b.2.unwrap() } else { o.1 > b.1 + 1e-9 };
                    Some(if better { o } else { b })
                }
            };
        }
        best
    }

    /// The target most likely to land among `wants` on `side` (to carry the item state forward).
    fn likely(&self, side: &str, min_lvl: u32, wants: &[Want]) -> Option<Want> {
        let w = self.weights(side, min_lvl, wants);
        let fam = w.fams.iter().max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))?.0.clone();
        wants.iter().find(|x| x.family == fam && x.side == side).cloned()
    }
}

/// Writes a mod template with values: each "(a-b)" range or number takes the next read value.
fn fill(template: &str, vals: &[[f64; 2]]) -> String {
    let cs: Vec<char> = template.chars().collect();
    let mut out = String::new();
    let mut k = 0;
    let mut i = 0;
    let fmt = |x: f64| if x.fract() == 0.0 { format!("{}", x as i64) } else { format!("{x}") };
    while i < cs.len() {
        let c = cs[i];
        if c == '(' {
            if let Some(end) = cs[i..].iter().position(|x| *x == ')') {
                let inner: String = cs[i + 1..i + end].iter().collect();
                if inner.chars().all(|x| x.is_ascii_digit() || x == '-' || x == '.' || x == '—') {
                    out.push_str(&vals.get(k).map(|v| fmt(v[0])).unwrap_or(inner));
                    k += 1;
                    i += end + 1;
                    continue;
                }
            }
        }
        if c.is_ascii_digit() {
            let s = i;
            while i < cs.len() && (cs[i].is_ascii_digit() || cs[i] == '.') {
                i += 1;
            }
            out.push_str(&vals.get(k).map(|v| fmt(v[0])).unwrap_or_else(|| cs[s..i].iter().collect()));
            k += 1;
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

/// One OCR line cleaned of the usual misreads: curly quotes, spaced percent signs, doubled spaces.
fn clean_ocr(line: &str) -> String {
    let s: String = line
        .chars()
        .map(|c| match c {
            '’' | '‘' => '\'',
            '—' => '–',
            _ => c,
        })
        .collect();
    let s = s.replace(" %", "%").replace("°/o", "%").replace("0/o", "%");
    let s = drop_garbled_ranges(&s);
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Removes a tier range the OCR garbled, right after a value: "+115(10M19) to" -> "+115 to", "44(37•46)%" -> "44%". A
/// clean range ("(100-119)") stays for the template match.
fn drop_garbled_ranges(s: &str) -> String {
    let cs: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < cs.len() {
        if cs[i] == '(' && i > 0 && cs[i - 1].is_ascii_digit() {
            if let Some(end) = cs[i..].iter().take(14).position(|c| *c == ')') {
                let inner = &cs[i + 1..i + end];
                let clean = inner.iter().all(|c| c.is_ascii_digit() || matches!(c, '-' | '.' | '–' | '—'));
                if !clean && inner.len() >= 3 && inner.iter().any(char::is_ascii_digit) && !inner.contains(&' ') {
                    i += end + 1;
                    continue;
                }
            }
        }
        out.push(cs[i]);
        i += 1;
    }
    out
}

/// Letters to change, add or remove to turn `a` into `b`.
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for j in 0..b.len() {
            let cur = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != b[j])).min(row[j] + 1).min(cur + 1);
            prev = cur;
        }
    }
    row[b.len()]
}

/// Rebuilds a Ctrl+C style item text from the OCR lines of a tooltip screenshot, so the normal parser and the
/// recipe can read it. Finds the base by name, the item level, and the mod lines (a wrapped mod is joined with the
/// next line; a lost leading "+" is put back). None when no known base name is on the image.
pub fn item_text_from_ocr(raw: &str, db: &crate::moddb::ModDb) -> Option<String> {
    let lines: Vec<String> = raw.lines().map(clean_ocr).filter(|l| !l.is_empty()).collect();
    let (bi, base_name) = lines.iter().enumerate().find_map(|(i, l)| db.base_in_text(l).map(|b| (i, b.to_string())))?;
    let base = db.base_by_name(&base_name)?;
    let name = (bi > 0)
        .then(|| lines[bi - 1].clone())
        .filter(|n| !n.chars().any(|c| c.is_ascii_digit()) && db.base_in_text(n).is_none())
        .unwrap_or_else(|| "Target".into());
    let ilvl = lines.iter().find_map(|l| {
        let low = l.to_lowercase();
        let rest = &low[low.find("item level")? + 10..];
        let d: String = rest.chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit()).collect();
        (!d.is_empty()).then_some(d)
    });
    let corrupted = lines.iter().any(|l| l.eq_ignore_ascii_case("corrupted"));
    let sanctified = lines.iter().any(|l| l.eq_ignore_ascii_case("sanctified"));
    // the line as the game writes it: the mod's own template with the read values put in
    let canonical = |text: &str| -> Option<String> {
        let m = ItemMod { text: text.to_string(), source: ModSource::Explicit, affix: None, tier: None, name: None };
        if let Some(info) = db.identify(base, None, &m) {
            let (sh, vals) = shape(text);
            let part = info.template.split(" / ").find(|p| shape(p).0 == sh)?;
            return Some(fill(part, &vals));
        }
        let (sh, vals) = shape(text);
        crate::desecrated::all()
            .iter()
            .map(|d| d.text.as_str())
            .chain(crate::bloodforged::all().iter().map(|b| b.text.as_str()))
            .flat_map(|t| t.split(" / "))
            .find(|p| shape(p).0 == sh)
            .map(|p| fill(p, &vals))
    };
    // the read values sit inside one tier of the mod
    let fits = |text: &str| -> bool {
        let m = ItemMod { text: text.to_string(), source: ModSource::Explicit, affix: None, tier: None, name: None };
        let Some(info) = db.identify(base, None, &m) else { return true };
        let (sh, vals) = shape(text);
        let Some(part) = info.template.split(" / ").find(|p| shape(p).0 == sh) else { return true };
        vals.iter().zip(shape(part).1.iter()).all(|(v, r)| v[0] >= r[0] - 1e-9 && v[0] <= r[1] + 1e-9)
    };
    // a mod whose tier ranges have decimals: only there can OCR have lost a point (a sum of two mods, like 137% ES from
    // a hybrid, is above every tier too and must not become 13.7%)
    let decimal = |text: &str| -> bool {
        let m = ItemMod { text: text.to_string(), source: ModSource::Explicit, affix: None, tier: None, name: None };
        db.identify(base, None, &m).is_some_and(|i| i.template.contains('.'))
    };
    let variants = |text: &str| -> Option<String> {
        let mut v = vec![text.to_string()];
        // a lost or misread leading "+"
        let t = text.trim_start_matches(['•', '*', '·', '-', '‡', '†', '.', ',']);
        if t.starts_with(|c: char| c.is_ascii_digit()) {
            v.push(format!("+{t}"));
            v.push(t.to_string());
        }
        // "%" read as "96": "1896 increased" -> "18% increased"
        if !text.contains('%') {
            for cand in v.clone() {
                let words: Vec<&str> = cand.split(' ').collect();
                for (i, w) in words.iter().enumerate() {
                    let digits = w.trim_start_matches('+');
                    if digits.len() >= 3 && digits.ends_with("96") && digits.chars().all(|c| c.is_ascii_digit()) {
                        let mut ws: Vec<String> = words.iter().map(|x| x.to_string()).collect();
                        ws[i] = format!("{}%", &w[..w.len() - 2]);
                        v.push(ws.join(" "));
                    }
                }
            }
        }
        let read: Vec<String> = v.iter().filter_map(|x| canonical(x)).collect();
        // a lost decimal point ("134 LIFE REGENERATION PER SECOND" for 28.4): when the value is above every tier of the
        // mod, the reading with a point before its last digit that fits a tier
        if read.first().is_some_and(|r| !fits(r)) {
            for cand in &v {
                let words: Vec<&str> = cand.split(' ').collect();
                for (i, w) in words.iter().enumerate() {
                    let (sign, rest) = w.split_at(w.find(|c: char| c.is_ascii_digit()).unwrap_or(w.len()));
                    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                    if digits.len() < 2 || rest.contains('.') {
                        continue;
                    }
                    let mut ws: Vec<String> = words.iter().map(|x| x.to_string()).collect();
                    let cut = digits.len() - 1;
                    ws[i] = format!("{sign}{}.{}{}", &digits[..cut], &digits[cut..], &rest[digits.len()..]);
                    if let Some(r) = canonical(&ws.join(" ")).filter(|r| fits(r) && decimal(r)) {
                        return Some(r);
                    }
                }
            }
        }
        read.into_iter().next()
    };
    // a line cut off at the screenshot's edge ("35% REDUCED ATTRIBUTE REQUIREMEN"): the one mod line of this base that
    // starts with it
    let templates = db.line_templates(base);
    let truncated = |text: &str| -> Option<String> {
        [text.to_string(), format!("+{text}")].iter().find_map(|t| {
            let (sh, vals) = shape(t);
            if sh.len() < 12 || vals.is_empty() {
                return None;
            }
            let mut hits: Vec<(String, &str)> =
                templates.iter().map(|p| (shape(p).0, *p)).filter(|(s, _)| s.len() > sh.len() && s.starts_with(&sh)).collect();
            hits.sort();
            hits.dedup_by(|a, b| a.0 == b.0);
            match hits.as_slice() {
                [(_, p)] if shape(p).1.len() == vals.len() => Some(fill(p, &vals)),
                _ => None,
            }
        })
    };
    // a line cut at the left edge or with a misread word ("IN YOUR PRESENS! REGENERATE 284 LIFE PER SECOND" for
    // "Allies in your Presence Regenerate 28.4 ..."): the one mod line that ends with these words, up to 2 letters off;
    // up to 2 leading words may be the cut-off scrap (".1ES")
    let fuzzy = |text: &str| -> Option<String> {
        let words: Vec<&str> = text.split(' ').collect();
        for drop in 0..=2.min(words.len()) {
            let (sh, vals) = shape(&words[drop..].join(" "));
            let toks: Vec<String> =
                sh.split(' ').map(|w| w.trim_matches(|c: char| !c.is_alphanumeric() && c != '#' && c != '%').to_string()).collect();
            let alpha = toks.iter().filter(|w| w.chars().all(char::is_alphabetic)).count();
            // a short line ("28% INCREASED SPtQIT" for Spirit): only whole, from its value on, with a clear winner
            let short = toks.len() == 3 && drop == 0 && alpha == 2 && toks[0].contains('#');
            if !short && (toks.len() < 4 || alpha < 3) {
                continue;
            }
            let mut scored: Vec<(usize, &str)> = Vec::new();
            for p in &templates {
                let (tsh, tv) = shape(p);
                // the same trimming as the read words ("+#%" and "•#%" are both "#%")
                let tt: Vec<&str> =
                    tsh.split(' ').map(|w| w.trim_matches(|c: char| !c.is_alphanumeric() && c != '#' && c != '%')).collect();
                if tt.len() < toks.len() || tv.len() != vals.len() || (drop > 0 && tt.len() == toks.len()) || (short && tt.len() != 3) {
                    continue;
                }
                let tail = &tt[tt.len() - toks.len()..];
                let mut cost = 0;
                for (a, b) in toks.iter().zip(tail) {
                    let d = if a.contains('#') || b.contains('#') {
                        if a == b {
                            0
                        } else {
                            9
                        }
                    } else {
                        // one word at most 2 letters off
                        match edit_distance(a, b) {
                            d if d > 2 => 9,
                            d => d,
                        }
                    };
                    cost += d;
                }
                // 2 letters off, more on a long line (two misread words: "APPUES TO ELEMENTAL DAMACE")
                let most = if short { 3 } else { (toks.len() * 2 / 3).max(2) };
                if cost <= most && (cost > 0 || tt.len() > toks.len()) {
                    scored.push((cost, p));
                }
            }
            scored.sort();
            scored.dedup_by(|a, b| shape(a.1).0 == shape(b.1).0);
            let margin = if short { 3 } else { 1 };
            match scored.as_slice() {
                [(_, p)] => return Some(fill(p, &vals)),
                [(a, p), (b, _), ..] if a + margin <= *b => return Some(fill(p, &vals)),
                [_, _, ..] => return None,
                [] => {}
            }
        }
        None
    };
    let skip = |l: &str| {
        let low = l.to_lowercase();
        l.contains(':')
            || low == "corrupted"
            || low == "sanctified"
            || low.starts_with("requires")
            || low.starts_with("level ")
            || l.len() < 4
    };
    let mut mods: Vec<String> = Vec::new();
    let mut i = bi + 1;
    while i < lines.len() {
        let l = &lines[i];
        if skip(l) {
            i += 1;
            continue;
        }
        if let Some(m) = variants(l).or_else(|| truncated(l)).or_else(|| fuzzy(l).map(|f| variants(&f).unwrap_or(f))) {
            mods.push(m);
            i += 1;
            continue;
        }
        if let Some(next) = lines.get(i + 1).filter(|n| !skip(n)) {
            if let Some(m) = variants(&format!("{l} {next}")) {
                mods.push(m);
                i += 2;
                continue;
            }
        }
        // an unread line with a number is likely a mod, and so is one that ends like a mod line whose value OCR lost
        // ("TO MAXIMUM LIFE" from "+115(100-119) to maximum Life" over a coloured mark): keep it so the user sees it
        let low = l.to_lowercase();
        let tail = low.len() >= 10 && !low.contains(char::is_numeric) && templates.iter().any(|p| shape(p).0.ends_with(&format!(" {low}")));
        if l.chars().any(|c| c.is_ascii_digit()) || tail {
            mods.push(format!("?{l}"));
        }
        i += 1;
    }
    // unread lines above the first read mod are the implicit, rune or property block
    if let Some(first) = mods.iter().position(|m| !m.starts_with('?')) {
        mods.drain(..first);
    }
    // a rare has at most 6 explicit mods: extra recognised lines above them are the implicit or rune block
    let read: Vec<usize> = mods.iter().enumerate().filter(|(_, m)| !m.starts_with('?')).map(|(i, _)| i).collect();
    if read.len() > 6 {
        let drop: HashSet<usize> = read[..read.len() - 6].iter().copied().collect();
        mods = mods.into_iter().enumerate().filter(|(i, _)| !drop.contains(i)).map(|(_, m)| m).collect();
    }
    let mut out = format!("Item Class: {}\nRarity: Rare\n{name}\n{base_name}\n--------\n", base.class);
    // the parser reads mods after the item level; a screenshot without one is taken as an endgame item (82)
    out.push_str(&format!("Item Level: {}\n--------\n", ilvl.unwrap_or_else(|| "82".into())));
    for m in &mods {
        out.push_str(m.trim_start_matches('?'));
        out.push('\n');
    }
    if corrupted {
        out.push_str("--------\nCorrupted\n");
    }
    if sanctified {
        out.push_str("--------\nSanctified\n");
    }
    Some(out)
}

/// Item text from several OCR readings of one screenshot (differently prepared images: each loses some coloured lines
/// or digits the others keep). A mod line read the same way in two readings is kept; a mod family only one reading has
/// comes from the first reading that has it. Two lines of one family both stay when both are confirmed (the recipe
/// keeps the better: an implicit and an explicit of one family, as on Arkk's 1.0 Warlord Cuirass).
pub fn item_text_from_ocr_passes(raws: &[String], db: &crate::moddb::ModDb) -> Option<String> {
    let reads: Vec<(usize, String)> = raws.iter().enumerate().filter_map(|(i, r)| item_text_from_ocr(r, db).map(|t| (i, t))).collect();
    let (_, first) = reads.first()?;
    if reads.len() == 1 {
        return Some(first.clone());
    }
    // header up to the mods (an item level read in any pass beats the 82 put in for a missing one)
    let split = |t: &str| -> (String, Vec<String>, String) {
        let parts: Vec<&str> = t.splitn(3, "--------\n").collect();
        let head = format!("{}--------\n{}--------\n", parts[0], parts.get(1).unwrap_or(&""));
        let rest = parts.get(2).copied().unwrap_or("");
        let (mods, tail) = rest.split_once("--------\n").map_or((rest, String::new()), |(m, t)| (m, format!("--------\n{t}")));
        (head, mods.lines().map(str::to_string).collect(), tail)
    };
    let base_line = first.lines().nth(3).unwrap_or("").to_string();
    let same_base: Vec<(usize, String)> = reads.iter().filter(|(_, t)| t.lines().nth(3) == Some(base_line.as_str())).cloned().collect();
    let base = db.base_by_name(&base_line)?;
    let (mut head, _, mut tail) = split(first);
    if let Some((i, t)) = same_base.iter().find(|(i, _)| raws[*i].to_lowercase().contains("item level")) {
        if *i != reads[0].0 {
            head = split(t).0;
        }
    }
    let family = |line: &str| -> String {
        let m = ItemMod { text: line.to_string(), source: ModSource::Explicit, affix: None, tier: None, name: None };
        db.identify(base, None, &m).map(|i| i.family).unwrap_or_else(|| shape(line).0)
    };
    // per line: in how many readings, and its mean relative position (to keep the tooltip's order)
    let mut seen: Vec<(String, String, usize, f64, usize)> = Vec::new();
    for (pass, (_, t)) in same_base.iter().enumerate() {
        let (_, mods, tl) = split(t);
        if tail.is_empty() {
            tail = tl;
        }
        let n = mods.len().max(1) as f64;
        let mut here: HashSet<String> = HashSet::new();
        for (k, m) in mods.iter().enumerate() {
            if !here.insert(m.clone()) {
                continue;
            }
            // a line whose value OCR lost counts only when another reading has it the same way
            if !m.chars().any(|c| c.is_ascii_digit())
                && same_base.len() > 1
                && !same_base.iter().filter(|(_, o)| o != t).any(|(_, o)| o.lines().any(|x| x == m))
            {
                continue;
            }
            match seen.iter_mut().find(|s| s.0 == *m) {
                Some(s) => {
                    s.2 += 1;
                    s.3 += k as f64 / n;
                }
                None => seen.push((m.clone(), family(m), 1, k as f64 / n, pass)),
            }
        }
    }
    let mut keep: Vec<(f64, String)> = Vec::new();
    let mut fams: Vec<String> = Vec::new();
    for s in &seen {
        if !fams.contains(&s.1) {
            fams.push(s.1.clone());
        }
    }
    for fam in fams {
        let lines: Vec<&(String, String, usize, f64, usize)> = seen.iter().filter(|s| s.1 == fam).collect();
        let sure: Vec<&&(String, String, usize, f64, usize)> = lines.iter().filter(|s| s.2 >= 2).collect();
        if sure.is_empty() {
            let pass = lines.iter().map(|s| s.4).min().unwrap_or(0);
            keep.extend(lines.iter().filter(|s| s.4 == pass).map(|s| (s.3 / s.2 as f64, s.0.clone())));
        } else {
            keep.extend(sure.iter().map(|s| (s.3 / s.2 as f64, s.0.clone())));
        }
    }
    keep.sort_by(|a, b| a.0.total_cmp(&b.0));
    // a line whose value OCR lost ("TO FIRE RESISTANCE") goes when another line has the same words with its value
    let words = |l: &str| l.to_lowercase().split(' ').filter(|w| !w.contains(|c: char| c.is_ascii_digit())).collect::<Vec<_>>().join(" ");
    let valued: Vec<String> = keep.iter().filter(|(_, m)| m.contains(|c: char| c.is_ascii_digit())).map(|(_, m)| words(m)).collect();
    keep.retain(|(_, m)| m.contains(|c: char| c.is_ascii_digit()) || !valued.iter().any(|v| v.ends_with(&m.to_lowercase())));
    // a rare has at most 6 explicit mods: lines no mod template matches go first, then the top ones (the implicit block)
    let known = |line: &str| {
        let m = ItemMod { text: line.to_string(), source: ModSource::Explicit, affix: None, tier: None, name: None };
        let sh = shape(line).0;
        db.identify(base, None, &m).is_some()
            || crate::desecrated::all()
                .iter()
                .map(|d| d.text.as_str())
                .chain(crate::bloodforged::all().iter().map(|b| b.text.as_str()))
                .flat_map(|t| t.split(" / "))
                .any(|p| shape(p).0 == sh)
    };
    while keep.len() > 6 {
        let i = keep.iter().position(|(_, m)| !known(m)).unwrap_or(0);
        keep.remove(i);
    }
    let mut out = head;
    for (_, m) in keep.iter() {
        out.push_str(m);
        out.push('\n');
    }
    out.push_str(&tail);
    Some(out)
}

/// Builds the recipe for a target item. None when the base is unknown or the item is not a craftable rare/magic base.
pub fn recipe(item: &ParsedItem, cx: &Ctx) -> Option<Recipe> {
    recipe_with(item, cx, &[])
}

/// Like [recipe], with some mods marked optional: the route doesn't aim for them (a lucky slam is taken as it comes;
/// asking for every exact tier is what makes a route expensive).
pub fn recipe_with(item: &ParsedItem, cx: &Ctx, optional: &[String]) -> Option<Recipe> {
    // the magic stage either fishes for any target, or for the one that would cost most to slam later (the +4 minion
    // sceptre of MinionCasualMaster's 1.0 craft: the base was bought with it); both are built, the cheaper is kept
    let any = build(item, cx, optional, false)?;
    let Some(hard) = build(item, cx, optional, true) else { return Some(any) };
    match (any.total_ex, hard.total_ex) {
        (Some(a), Some(h)) if h < a => Some(hard),
        _ => Some(any),
    }
}

/// The price given to a currency the player left out: no route that needs it can win.
const EXCLUDED_EX: f64 = 1e9;

/// Like [recipe_with], going around currencies the player won't use (doesn't have, won't buy). A currency the
/// route can't do without is put back (and named in a note); the others stay left out.
pub fn recipe_without(item: &ParsedItem, cx: &Ctx, optional: &[String], exclude: &[String]) -> Option<Recipe> {
    let normal = recipe_with(item, cx, optional)?;
    let mut left_out: Vec<&String> = exclude.iter().collect();
    let mut needed: Vec<&String> = Vec::new();
    let mut route = normal;
    while !left_out.is_empty() {
        let mut dear = cx.prices.clone();
        for n in &left_out {
            dear.insert(n, "Currency", EXCLUDED_EX);
        }
        let Some(r) = recipe_with(item, &Ctx { prices: &dear, ..*cx }, optional) else { break };
        let used: Vec<&String> = left_out
            .iter()
            .copied()
            .filter(|n| r.steps.iter().any(|s| s.uses.contains(n)) || r.shopping.iter().any(|x| &&x.item == n))
            .collect();
        if used.is_empty() && !r.total_ex.is_some_and(|t| t >= EXCLUDED_EX / 10.0) {
            route = r;
            break;
        }
        if used.is_empty() {
            // priced out somewhere the steps don't name: give up on all of them
            needed.append(&mut left_out);
            break;
        }
        left_out.retain(|n| !used.contains(n));
        needed.extend(used);
    }
    if left_out.is_empty() {
        route = recipe_with(item, cx, optional)?;
    }
    if !needed.is_empty() {
        let names = needed.iter().map(|n| n.as_str()).collect::<Vec<_>>().join(", ");
        route.notes.insert(
            0,
            t(
                cx.lang,
                &format!("Bu item'ın rotası şunlar olmadan kurulamıyor, onlar kullanıldı: {names}."),
                &format!("No route for this item works without {names}, so the route uses them."),
            ),
        );
    }
    Some(route)
}

/// The rune-warping rune this item needs: one socketed on it ("Can roll Marksman modifiers"), or one whose mods the
/// item has and its own pool lacks. With the base that has the rune's mods in its pool.
pub(crate) fn rune_for<'a>(
    db: &'a crate::moddb::ModDb,
    base_name: &str,
    base: &Base,
    item: &ParsedItem,
    ilvl: u32,
) -> Option<(&'a crate::moddb::RuneDef, &'a Base)> {
    db.runes_for(base_name).into_iter().find_map(|r| {
        let rb = db.rune_base(base_name, &r.name)?;
        let socketed = item.mods.iter().any(|m| {
            m.source == ModSource::Rune && (m.text.contains(&r.name) || m.text.contains(&format!("Can roll {} modifiers", r.influence)))
        });
        let needs = item
            .explicit_mods()
            .any(|m| db.identify(base, Some(ilvl), m).is_none() && db.identify(rb, Some(ilvl), m).is_some_and(|i| db.is_rune_mod(&i.id)));
        (socketed || needs).then_some((r, rb))
    })
}

fn build(item: &ParsedItem, cx: &Ctx, optional: &[String], aim_hard: bool) -> Option<Recipe> {
    let lang = cx.lang;
    let (base_name, base) = cx.db.find_base(item)?;
    if matches!(item.rarity, Rarity::Unique | Rarity::Currency | Rarity::Gem | Rarity::Other) {
        return None;
    }
    let class = base.class.clone();
    let mut notes: Vec<String> = Vec::new();
    let mut targets: Vec<TargetMod> = Vec::new();
    let probe_ilvl = item.item_level.unwrap_or(82).max(1);
    // a rune-warping rune (Kolr's Hunt on gloves...) socketed first lets the item roll its mods (Flower's 1.0 gloves)
    let rune = rune_for(cx.db, base_name, base, item, probe_ilvl);
    let base = rune.map(|(_, b)| b).unwrap_or(base);
    let rune = rune.map(|(r, _)| r);

    // 1. Read the target mods
    let mut wants: Vec<Want> = Vec::new();
    let mut fractured: Vec<(ModInfo, String)> = Vec::new();
    let mut desecrated: Vec<(&'static crate::desecrated::DesecratedMod, String)> = Vec::new();
    let mut blood: Option<(&'static crate::bloodforged::BloodMod, String)> = None;
    let mut perfect_ess: Option<(String, String, String)> = None; // (essence, side, text)
                                                                  // join the lines of a hybrid mod (a plain copy or a screenshot shows them one under the other)
    let raw: Vec<&ItemMod> = item.explicit_mods().collect();
    let mut mods: Vec<ItemMod> = Vec::new();
    // a two-stat special mod (Celestial / Transcendent Alloy) for this class whose lines are a and b
    let special_pair = |a: &str, b: &str| {
        cx.k.special.iter().find(|e| {
            cx.k.class_in(&class, &e.classes)
                && same_shape(&mid_value(&e.text), a)
                && e.also.as_deref().is_some_and(|x| same_shape(&mid_value(x), b))
        })
    };
    let mut i = 0;
    while i < raw.len() {
        let m = raw[i];
        if let Some(n) = raw.get(i + 1) {
            let pair = special_pair(&m.text, &n.text).is_some() || cx.db.is_hybrid_pair(base, &m.text, &n.text);
            if !m.text.contains('\n') && n.source == m.source && pair {
                let mut j = m.clone();
                j.text = format!("{}\n{}", m.text, n.text);
                mods.push(j);
                i += 2;
                continue;
            }
        }
        mods.push(m.clone());
        i += 1;
    }
    // a screenshot or plain copy sums equal stats of two mods into one line: split it back
    let mut k = 0;
    while k < mods.len() {
        if let Some((a, b)) = cx.db.split_sum(base, probe_ilvl, &mods[k]) {
            notes.push(t(
                lang,
                &format!(
                    "\"{}\" satırı iki modun toplamı olarak okundu: \"{}\" + \"{b}\" (oyun aynı stat'ları tek satırda gösterir).",
                    mods[k].text.lines().next().unwrap_or(""),
                    a.replace('\n', " / ")
                ),
                &format!(
                    "Read \"{}\" as the sum of two mods: \"{}\" + \"{b}\" (the game shows equal stats on one line).",
                    mods[k].text.lines().next().unwrap_or(""),
                    a.replace('\n', " / ")
                ),
            ));
            let mut n = mods[k].clone();
            n.text = b;
            n.affix = None;
            n.tier = None;
            mods[k].text = a;
            mods.insert(k + 1, n);
            k += 2;
        } else {
            k += 1;
        }
    }
    for m in &mods {
        let text = m.text.clone();
        if optional.iter().any(|o| o.trim() == text.trim()) {
            let info = cx.db.identify(base, Some(probe_ilvl), m);
            targets.push(TargetMod {
                text,
                kind: "optional",
                family: info.as_ref().map(|i| i.family.clone()),
                affix: info.as_ref().map(|i| i.affix.clone()),
                tier: info.as_ref().map(|i| i.tier),
                tiers: info.as_ref().map(|i| i.tiers),
                level: None,
                via: None,
            });
            continue;
        }
        // an Alloy's two-stat mod: its lines can look like low tiers of normal mods, so it's matched first
        let alloy_pair = m.text.split_once('\n').and_then(|(a, b)| special_pair(a, b));
        let special_line = alloy_pair.or_else(|| {
            if m.source == ModSource::Fractured || cx.db.identify(base, Some(probe_ilvl), m).is_some() {
                return None;
            }
            // Alloys (Runes of Aldur, core in 1.0) and the corrupted essences give mods outside the normal pool
            cx.k.special.iter().find(|e| e.also.is_none() && cx.k.class_in(&class, &e.classes) && same_shape(&mid_value(&e.text), &text))
        });
        if let Some(e) = special_line {
            targets.push(TargetMod {
                text: text.clone(),
                kind: "special_essence",
                family: e.family.clone(),
                affix: Some(e.affix.clone()),
                tier: None,
                tiers: None,
                level: None,
                via: Some(e.name.clone()),
            });
            match &perfect_ess {
                None => perfect_ess = Some((e.name.clone(), e.affix.clone(), text)),
                Some((other, _, _)) => notes.push(t(
                    lang,
                    &format!("Bir item'da yalnızca bir crafted mod olur: {other} ve {} ikisi birden konamaz. Rota ilkini kurar.", e.name),
                    &format!("An item holds one crafted mod only: {other} and {} can't both go on. The route builds the first.", e.name),
                )),
            }
            continue;
        }
        if let Some(info) = cx.db.identify(base, Some(probe_ilvl), m) {
            // Essence of Hysteria/Delirium/Horror/Insanity work like a Perfect Essence (a rare loses a random mod and
            // gets theirs, steered with a Crystallisation omen): the way to a mod they give at its value or better,
            // e.g. movement speed on boots (Arkk's 1.0 boots)
            if m.source != ModSource::Fractured && perfect_ess.is_none() {
                let special = cx.k.special.iter().find(|e| {
                    e.family.as_deref() == Some(info.family.as_str())
                        && cx.k.class_in(&class, &e.classes)
                        && matches!((first_num(&mid_value(&e.text)), first_num(&text)), (Some(ev), Some(tv)) if ev >= tv)
                });
                if let Some(e) = special {
                    targets.push(TargetMod {
                        text: text.clone(),
                        kind: "special_essence",
                        family: Some(info.family.clone()),
                        affix: Some(e.affix.clone()),
                        tier: Some(info.tier),
                        tiers: Some(info.tiers),
                        level: None,
                        via: Some(e.name.clone()),
                    });
                    perfect_ess = Some((e.name.clone(), e.affix.clone(), text));
                    continue;
                }
            }
            let kind = match m.source {
                ModSource::Fractured => "fractured",
                _ => "normal",
            };
            targets.push(TargetMod {
                text: text.clone(),
                kind,
                family: Some(info.family.clone()),
                affix: Some(info.affix.clone()),
                tier: Some(info.tier),
                tiers: Some(info.tiers),
                level: Some(info.tier_ilvl),
                via: None,
            });
            if kind == "fractured" {
                fractured.push((info, text));
            } else {
                wants.push(Want { text, family: info.family, side: info.affix, level: info.tier_ilvl });
            }
            continue;
        }
        if let Some(d) = crate::desecrated::all()
            .iter()
            .find(|d| same_shape(&d.text, &text) && d.spawn.iter().any(|(tag, w)| *w > 0 && base.tags.contains(tag)))
        {
            targets.push(TargetMod {
                text: text.clone(),
                kind: "desecrated",
                family: d.groups.first().cloned(),
                affix: Some(d.affix.clone()),
                tier: None,
                tiers: None,
                level: Some(d.level),
                via: bone_for(&class, cx.k).map(|b| b.to_string()),
            });
            desecrated.push((d, text));
            continue;
        }
        if let Some(b) = crate::bloodforged::all().iter().find(|b| same_shape(&b.text, &text)) {
            targets.push(TargetMod {
                text: text.clone(),
                kind: "bloodforged",
                family: b.groups.first().cloned(),
                affix: Some(b.affix.clone()),
                tier: None,
                tiers: None,
                level: Some(b.level),
                via: b.only.clone().or_else(|| blood_for(&class, cx.k).map(|v| v.to_string())),
            });
            blood = Some((b, text));
            continue;
        }
        let perfect =
            cx.k.essences
                .iter()
                .flat_map(|e| e.perfect.iter().map(move |p| (e, p)))
                .find(|(_, p)| cx.k.class_in(&class, &p.classes) && same_shape(&mid_value(&p.text), &text));
        if let Some((e, p)) = perfect {
            let side = p.affix.clone().unwrap_or_else(|| e.affix.clone());
            let name = format!("Perfect Essence of {}", e.name);
            targets.push(TargetMod {
                text: text.clone(),
                kind: "perfect_essence",
                family: p.family.clone(),
                affix: Some(side.clone()),
                tier: None,
                tiers: None,
                level: None,
                via: Some(name.clone()),
            });
            perfect_ess = Some((name, side, text));
            continue;
        }
        targets.push(TargetMod { text, kind: "unknown", family: None, affix: None, tier: None, tiers: None, level: None, via: None });
    }
    // one text on both sides (an amulet's prefix and suffix Rarity of Items found): a second line of a family is the
    // other side's family when that side has the text
    let mut fam_lines: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, w) in wants.iter().enumerate() {
        fam_lines.entry(w.family.clone()).or_default().push(i);
    }
    for idx in fam_lines.into_values().filter(|v| v.len() > 1) {
        // the line with the lower mod level moves first
        let mut idx = idx;
        idx.sort_by_key(|&i| wants[i].level);
        for &i in idx.iter().take(idx.len() - 1) {
            let other_side = if wants[i].side == "prefix" { Affix::Suffix } else { Affix::Prefix };
            let m = ItemMod { text: wants[i].text.clone(), source: ModSource::Explicit, affix: Some(other_side), tier: None, name: None };
            let Some(info) = cx.db.identify(base, Some(probe_ilvl), &m) else { continue };
            if info.family == wants[i].family || wants.iter().any(|w| w.family == info.family) {
                continue;
            }
            if let Some(tm) = targets.iter_mut().find(|x| x.text == wants[i].text) {
                tm.family = Some(info.family.clone());
                tm.affix = Some(info.affix.clone());
                tm.tier = Some(info.tier);
                tm.tiers = Some(info.tiers);
                tm.level = Some(info.tier_ilvl);
            }
            wants[i] = Want { text: wants[i].text.clone(), family: info.family, side: info.affix, level: info.tier_ilvl };
        }
    }
    // two mods of one family can't share an item: usually the lines of one hybrid mod, or a misread line
    // keep the better tier (higher mod level) of each family
    let mut best: HashMap<String, u32> = HashMap::new();
    for w in &wants {
        let e = best.entry(w.family.clone()).or_insert(w.level);
        *e = (*e).max(w.level);
    }
    let mut seen: HashSet<String> = HashSet::new();
    let mut dup: Vec<String> = Vec::new();
    wants.retain(|w| {
        if best.get(&w.family) == Some(&w.level) && seen.insert(w.family.clone()) {
            true
        } else {
            dup.push(w.text.clone());
            false
        }
    });
    if !dup.is_empty() {
        notes.push(t(
            lang,
            &format!("Aynı mod ailesinden ikinci satır rotaya alınmadı (bir item'da iki tane olamaz; büyük ihtimalle hibrit bir modun parçası ya da yanlış okundu): {}", dup.join(" · ")),
            &format!("A second line of the same mod family was left out (an item can't hold two; most likely part of a hybrid mod or misread): {}", dup.join(" · ")),
        ));
    }
    // families that share a mod group can't be on one item (e.g. a staff's +level of Cold / Fire / Chaos Spell
    // Skills): keep the first, say so instead of reporting the rest as unrollable
    let mut kept: Vec<Want> = Vec::new();
    let mut clash: Vec<(String, String)> = Vec::new();
    for w in std::mem::take(&mut wants) {
        let other = kept
            .iter()
            .map(|k| (k.family.as_str(), k.text.as_str()))
            .chain(fractured.iter().map(|(i, t)| (i.family.as_str(), t.as_str())))
            .find(|(f, _)| cx.db.excludes(base, f, &w.family));
        match other {
            Some((_, t)) => clash.push((w.text.clone(), t.to_string())),
            None => kept.push(w),
        }
    }
    wants = kept;
    for (a, b) in &clash {
        notes.push(t(
            lang,
            &format!("\"{a}\" ile \"{b}\" aynı mod grubunda: bir item'da ikisi birden olamaz. Rota \"{b}\" modunu kurar."),
            &format!("\"{a}\" and \"{b}\" share a mod group: an item can't hold both. The route builds \"{b}\"."),
        ));
    }
    let unknown: Vec<String> = targets.iter().filter(|x| x.kind == "unknown").map(|x| x.text.clone()).collect();
    if !unknown.is_empty() {
        notes.push(t(
            lang,
            &format!("Tanınmayan satırlar rotaya alınmadı: {}", unknown.join(" · ")),
            &format!("Lines not recognised, left out of the route: {}", unknown.join(" · ")),
        ));
    }

    // 1.0 Upgrading Forgemark (Crimson Copper / Leather / Silver, item level 35 or lower): on such an item a mod
    // above the item level came from a mark the Reforging Bench raised one tier, so the route aims one tier lower
    // and marks it at the end (CaptainLance9's 1.0 leveling daggers: Greater Essence of Abrasion, then upgraded).
    // The tier below must roll at the item level, or come from a Greater Essence.
    let upgrader = item.item_level.filter(|&l| l <= 35 && cx.league).and_then(|_| crate::craft::upgrading_forgemark(&class, cx.k));
    let mut upgraded: Vec<String> = Vec::new();
    if let (Some(il), Some(mat)) = (item.item_level, upgrader) {
        let ess_level = |family: &str| -> u32 {
            let mut best = 0;
            for e in &cx.k.essences {
                for s in &e.slots {
                    if s.family.as_deref().or(e.family.as_deref()) != Some(family) || !cx.k.class_in(&class, &s.classes) {
                        continue;
                    }
                    let Some(g) = &s.greater else { continue };
                    if let Some(l) = essence_level(cx.db, base, family, g) {
                        best = best.max(l);
                    }
                }
            }
            best
        };
        for w in wants.iter_mut() {
            if w.level <= il {
                continue;
            }
            let Some(lower) = cx.db.lower_tier_level(base, &w.side, &w.family, w.level) else { continue };
            if lower > il && ess_level(&w.family) < lower {
                continue;
            }
            w.level = lower;
            if let Some(tm) = targets.iter_mut().find(|x| x.text == w.text) {
                tm.level = Some(lower);
                tm.via = Some(mat.to_string());
            }
            upgraded.push(w.text.clone());
        }
    }

    // item level the base needs: the best tier asked for, and the level-65 Desecrated/Bloodforged mods; with upgraded
    // mods the item level read (an essence's mod needs no item level)
    let min_ilvl = targets.iter().filter(|x| x.kind != "unknown").filter_map(|x| x.level).max().unwrap_or(1).max(base.drop_level.min(1));
    let (min_ilvl, ilvl) = match item.item_level.filter(|_| !upgraded.is_empty()) {
        Some(il) => (min_ilvl.min(il), il),
        None => (min_ilvl, item.item_level.unwrap_or(82).max(min_ilvl)),
    };
    let mut plan = Plan {
        cx,
        base,
        class: class.clone(),
        ilvl,
        present: HashSet::new(),
        pre: 0,
        suf: 0,
        steps: Vec::new(),
        total: 0.0,
        partial: false,
    };

    // which normal target a Greater Essence can give at its tier or better (one essence per item; none if a Perfect
    // Essence mod is wanted)
    let mut essence: Option<(String, Want)> = None;
    if perfect_ess.is_none() {
        let mut best: Option<(String, Want, f64, String)> = None;
        for w in &wants {
            for e in &cx.k.essences {
                for s in &e.slots {
                    let fam = s.family.clone().or(e.family.clone());
                    if fam.as_deref() != Some(w.family.as_str()) || !cx.k.class_in(&class, &s.classes) {
                        continue;
                    }
                    let Some(g) = &s.greater else { continue };
                    let Some(lvl) = essence_level(cx.db, base, &w.family, g) else { continue };
                    // the essence's own range can also cover the target (Sheepishly's 1.0 bow: Greater Essence of
                    // Abrasion rolled the "Adds 24 to 33" a normal T3 also gives)
                    if lvl < w.level && !within_range(g, &w.text) {
                        continue;
                    }
                    // the hardest target to slam is the best use of the essence
                    let tw = plan.weights(&w.side, 0, std::slice::from_ref(w));
                    let p = if tw.total > 0.0 { tw.hit / tw.total } else { 1.0 };
                    if best.as_ref().is_none_or(|b| p < b.2) {
                        best = Some((format!("Greater Essence of {}", e.name), w.clone(), p, g.clone()));
                    }
                }
            }
        }
        if let Some((name, w, _, g)) = best {
            // the essence's own value needs no Upgrading Forgemark
            if within_range(&g, &w.text) {
                upgraded.retain(|x| x != &w.text);
            }
            if let Some(tm) = targets.iter_mut().find(|x| x.text == w.text) {
                tm.kind = "essence";
                tm.via = Some(name.clone());
            }
            wants.retain(|x| x.text != w.text);
            essence = Some((name, w));
        }
    }

    // slots kept for the mods that come later (desecrated, Perfect Essence, Bloodforged)
    let mut reserved: HashMap<&str, u32> = HashMap::new();
    for (d, _) in desecrated.iter().take(1) {
        *reserved.entry(if d.affix == "prefix" { "prefix" } else { "suffix" }).or_default() += 1;
    }
    if let Some((_, side, _)) = &perfect_ess {
        *reserved.entry(if side == "prefix" { "prefix" } else { "suffix" }).or_default() += 1;
    }
    if blood.is_some() {
        *reserved.entry("suffix").or_default() += 1;
    }

    // 2. Base
    let base_detail = if fractured.is_empty() {
        t(
            lang,
            &format!("Beyaz (normal) {base_name}, item level en az {min_ilvl}. İlk aşama tuttuğunda yenisi gerekir; birkaç tane ucuz al."),
            &format!("A white (normal) {base_name}, item level {min_ilvl} or higher. Each failed first stage needs a new one; buy a few cheap ones."),
        )
    } else {
        let list: Vec<String> = fractured.iter().map(|(_, s)| format!("\"{s}\"")).collect();
        t(
            lang,
            &format!("{base_name}, item level en az {min_ilvl}, üzerinde FRACTURED {} olan bir base al (trade). Fracturing Orb rastgele mod seçtiği için hazır almak daha ucuz.", list.join(", ")),
            &format!("Buy a {base_name}, item level {min_ilvl}+, with {} FRACTURED (trade). A Fracturing Orb picks a random mod, so buying one is cheaper.", list.join(", ")),
        )
    };
    plan.push(t(lang, "Base", "Base"), base_detail, vec![], vec![], None, None, None);
    if let Some(r) = rune {
        let adds: Vec<String> = targets
            .iter()
            .filter(|x| x.family.as_deref().is_some_and(|f| f.starts_with(&format!("{}:", r.influence))))
            .map(|x| x.text.clone())
            .collect();
        plan.push(
            r.name.clone(),
            t(
                lang,
                &format!("{}'u base'in soketine tak, sonra craft'a başla: item artık {} modlarını da çıkarabilir. Rune geri çıkmaz ve soketi kalıcı olarak tutar.", r.name, r.influence),
                &format!("Socket {} into the base before crafting: the item can then roll {} modifiers too. The rune can't be taken out and keeps the socket.", r.name, r.influence),
            ),
            vec![r.name.clone()],
            adds,
            None,
            None,
            None,
        );
    }
    for (info, _) in &fractured {
        plan.add(&info.affix, Some(&info.family));
    }

    // 3. Magic stage: Transmute fishes on fresh bases for any target, Augment adds the other side
    let magic = fractured.is_empty();
    let base_ex = cx.prices.ex(base_name).unwrap_or(WHITE_BASE_EX);
    if magic && !wants.is_empty() {
        let has_p = wants.iter().any(|w| w.side == "prefix");
        let has_s = wants.iter().any(|w| w.side == "suffix");
        let pt = |lvl: u32| {
            let a = plan.weights("prefix", lvl, &wants);
            let b = plan.weights("suffix", lvl, &wants);
            let tot = a.total + b.total;
            if tot > 0.0 {
                (a.hit + b.hit) / tot
            } else {
                0.0
            }
        };
        // aim_hard: fish for the target that would cost most to slam later, alone
        let focus: Option<Want> = (|| {
            if !aim_hard {
                return None;
            }
            let (any_name, _, _) = plan.pick(&TRANSMUTES, &[], pt, None)?;
            let slam = |w: &Want| -> Option<f64> {
                let one = vec![w.clone()];
                let pw = |lvl: u32| {
                    let x = plan.weights(&w.side, lvl, &one);
                    if x.total > 0.0 {
                        x.hit / x.total
                    } else {
                        0.0
                    }
                };
                plan.pick(&EXALTS, &[side_omen("Exaltation", &w.side)], pw, plan.fix_cost(&w.side)).and_then(|x| x.2)
            };
            let (hard, _) = wants.iter().filter_map(|w| slam(w).map(|e| (w.clone(), e))).max_by(|a, b| a.1.total_cmp(&b.1))?;
            let one = vec![hard.clone()];
            let pf = |lvl: u32| {
                let a = plan.weights("prefix", lvl, &one);
                let b = plan.weights("suffix", lvl, &one);
                let tot = a.total + b.total;
                if tot > 0.0 {
                    (a.hit + b.hit) / tot
                } else {
                    0.0
                }
            };
            plan.pick(&TRANSMUTES, &[], pf, None)?;
            // with any target, the likeliest lands first and the hard one is slammed later
            let lvl = TRANSMUTES.iter().find(|x| x.0 == any_name).map(|x| x.1).unwrap_or(0);
            let side = if plan.weights("prefix", lvl, &wants).hit >= plan.weights("suffix", lvl, &wants).hit { "prefix" } else { "suffix" };
            let first = plan.likely(side, lvl, &wants)?;
            (first.text != hard.text).then_some(hard)
        })();
        let tw: Vec<Want> = focus.clone().map(|f| vec![f]).unwrap_or_else(|| wants.clone());
        let pt = |lvl: u32| {
            let a = plan.weights("prefix", lvl, &tw);
            let b = plan.weights("suffix", lvl, &tw);
            let tot = a.total + b.total;
            if tot > 0.0 {
                (a.hit + b.hit) / tot
            } else {
                0.0
            }
        };
        if let Some((tname, p1, _)) = plan.pick(&TRANSMUTES, &[], pt, None) {
            let lvl = TRANSMUTES.iter().find(|x| x.0 == tname).map(|x| x.1).unwrap_or(0);
            let a = plan.weights("prefix", lvl, &tw);
            let b = plan.weights("suffix", lvl, &tw);
            let first_side = if a.hit >= b.hit { "prefix" } else { "suffix" };
            let first = plan.likely(first_side, lvl, &tw);
            // Augment on the other side, if a target is wanted there
            let aug_side = other(first_side);
            let mut aug: Option<(&'static str, f64)> = None;
            // a base fished for the hard target isn't thrown away on an Augment miss: no Augment, the rest is slammed
            if focus.is_none() && ((aug_side == "prefix" && has_p) || (aug_side == "suffix" && has_s)) {
                if let Some(f) = &first {
                    plan.present.insert(f.family.clone());
                }
                let rest: Vec<Want> = wants.iter().filter(|w| Some(&w.text) != first.as_ref().map(|f| &f.text)).cloned().collect();
                let pa = |l: u32| {
                    let w = plan.weights(aug_side, l, &rest);
                    if w.total > 0.0 {
                        w.hit / w.total
                    } else {
                        0.0
                    }
                };
                aug = plan.pick(&AUGMENTS, &[], pa, None).map(|(n, p, _)| (n, p));
                if let Some(f) = &first {
                    plan.present.remove(&f.family);
                }
            }
            let p2 = aug.map(|a| a.1).unwrap_or(1.0);
            let ct = plan.cx.prices.ex(tname);
            let e1 = ct.map(|c| (c + base_ex) / p1 / p2);
            let names: Vec<String> = tw.iter().map(|w| w.text.clone()).collect();
            plan.push(
                tname.to_string(),
                t(
                    lang,
                    &format!(
                        "Beyaz base'e at; {} gelene kadar her denemede yeni base. Şans ~%{:.1} (~{:.0} base, her biri {base_ex} ex sayıldı).{}",
                        focus
                            .as_ref()
                            .map(|f| format!("\"{}\" (sonra slam ile en pahalı mod)", f.text))
                            .unwrap_or_else(|| "hedef modlardan biri".into()),
                        p1 * 100.0,
                        1.0 / p1,
                        if p1 < 1.0 / MAX_FISHED_BASES {
                            format!(
                                " Elle bu kadar base denemek pratik değil: trade'den {} magic bir {base_name} al. Buradaki maliyet bunu kendin çıkarmanın maliyeti; fiyatı için kaba bir ölçü.",
                                if focus.is_some() { "bu modla" } else { "bu modlardan biriyle" }
                            )
                        } else if p1 < 0.1 {
                            format!(
                                " Şans düşük: trade'de {} magic bir {base_name} almak çoğu zaman daha ucuzdur.",
                                if focus.is_some() { "bu modla" } else { "bu modlardan biriyle" }
                            )
                        } else {
                            String::new()
                        }
                    ),
                    &format!(
                        "On a white base; a new base each try until {} lands. Chance ~{:.1}% (~{:.0} bases, each counted at {base_ex} ex).{}",
                        focus
                            .as_ref()
                            .map(|f| format!("\"{}\" (the costliest mod to slam later)", f.text))
                            .unwrap_or_else(|| "one of the target mods".into()),
                        p1 * 100.0,
                        1.0 / p1,
                        if p1 < 1.0 / MAX_FISHED_BASES {
                            format!(
                                " Too many bases to try by hand: buy a magic {base_name} with {} on trade. The cost here is what making it yourself would take, a rough guide to its price.",
                                if focus.is_some() { "this mod" } else { "one of these mods" }
                            )
                        } else if p1 < 0.1 {
                            format!(
                                " Low odds: a magic {base_name} with {} bought on trade is often cheaper.",
                                if focus.is_some() { "this mod" } else { "one of these mods" }
                            )
                        } else {
                            String::new()
                        }
                    ),
                ),
                vec![tname.to_string()],
                names,
                Some(p1),
                e1,
                Some(t(lang, "Yeni base ile tekrar.", "Again on a new base.")),
            );
            if let Some(f) = &first {
                plan.add(&f.side, Some(&f.family));
                wants.retain(|w| w.text != f.text);
            }
            if let Some((aname, pa)) = aug {
                let second = plan.likely(aug_side, AUGMENTS.iter().find(|x| x.0 == aname).map(|x| x.1).unwrap_or(0), &wants);
                let ea = plan.cx.prices.ex(aname).map(|c| c / pa);
                plan.push(
                    aname.to_string(),
                    t(
                        lang,
                        &format!("Boş {aug_side} tarafına ekler. Şans ~%{:.1}.", pa * 100.0),
                        &format!("Adds to the open {aug_side} side. Chance ~{:.1}%.", pa * 100.0),
                    ),
                    vec![aname.to_string()],
                    wants.iter().filter(|w| w.side == aug_side).map(|w| w.text.clone()).collect(),
                    Some(pa),
                    ea,
                    Some(t(
                        lang,
                        "Kaçarsa base'i bırakıp Transmute'tan tekrar başla (maliyete dahil).",
                        "On a miss, drop the base and start again from Transmute (included in the cost).",
                    )),
                );
                if let Some(s) = second {
                    plan.add(&s.side, Some(&s.family));
                    wants.retain(|w| w.text != s.text);
                }
            }
        }
    } else if magic && essence.is_some() {
        plan.push(
            "Orb of Transmutation".into(),
            t(lang, "Essence magic item ister: önce magic yap.", "Essences need a magic item: make it magic first."),
            vec!["Orb of Transmutation".into()],
            vec![],
            Some(1.0),
            cx.prices.ex("Orb of Transmutation"),
            None,
        );
        plan.pre += 1; // filler, any side
    }

    // 4. Rare: Greater Essence (guaranteed) or Regal
    if let Some((name, w)) = &essence {
        plan.push(
            name.clone(),
            t(
                lang,
                &format!("Item'ı rare yapar ve garanti ekler: \"{}\".", w.text),
                &format!("Makes the item rare and guarantees: \"{}\".", w.text),
            ),
            vec![name.clone()],
            vec![w.text.clone()],
            Some(1.0),
            cx.prices.ex(name),
            None,
        );
        plan.add(&w.side, Some(&w.family));
    } else if magic {
        let fixes = [plan.fix_cost("prefix"), plan.fix_cost("suffix")];
        let fix = fixes.iter().flatten().cloned().fold(None, |a: Option<f64>, b| Some(a.map_or(b, |a: f64| a.max(b))));
        let pr = |lvl: u32| {
            let a = plan.weights("prefix", lvl, &wants);
            let b = plan.weights("suffix", lvl, &wants);
            let tot = a.total + b.total;
            if tot > 0.0 {
                (a.hit + b.hit) / tot
            } else {
                0.0
            }
        };
        if let Some((rname, p, e)) = plan.pick(&REGALS, &[], pr, fix) {
            let a = plan.weights("prefix", 0, &wants);
            let b = plan.weights("suffix", 0, &wants);
            let side = if a.hit >= b.hit { "prefix" } else { "suffix" };
            let got = plan.likely(side, 0, &wants);
            plan.push(
                rname.to_string(),
                t(
                    lang,
                    &format!("Rare yapar ve bir mod ekler; hedef gelme şansı ~%{:.1}.", p * 100.0),
                    &format!("Makes it rare and adds a mod; chance of a target ~{:.1}%.", p * 100.0),
                ),
                vec![rname.to_string()],
                wants.iter().map(|w| w.text.clone()).collect(),
                Some(p),
                e,
                Some(t(
                    lang,
                    "Kaçan mod: Annul + o tarafın Annulment omen'i ile sil (maliyete yaklaşık dahil).",
                    "A missed mod: remove it with Annul + that side's Annulment omen (roughly included in the cost).",
                )),
            );
            if let Some(g) = got {
                plan.add(&g.side, Some(&g.family));
                wants.retain(|w| w.text != g.text);
            }
        } else if !desecrated.is_empty() || perfect_ess.is_some() || blood.is_some() {
            // the magic stage brought every slam target, but a bone, an essence that removes a mod or a Bloodvial
            // needs a rare: a plain Regal adds one mod, on the side that has more room left
            let need = |side: &str| desecrated.iter().filter(|d| d.0.affix == side).count() as u32;
            let room = |side: &str| plan.cap(side).saturating_sub(plan.used(side) + need(side));
            let side = if room("prefix") >= room("suffix") { "prefix" } else { "suffix" };
            plan.push(
                "Regal Orb".into(),
                t(
                    lang,
                    "Item'ı rare yapar ve rastgele bir mod ekler (kemik ve sonraki adımlar rare item ister).",
                    "Makes the item rare and adds a random mod (bones and the steps after need a rare item).",
                ),
                vec!["Regal Orb".into()],
                vec![],
                Some(1.0),
                cx.prices.ex("Regal Orb"),
                None,
            );
            plan.add(side, None);
        }
    }

    // 5. Bloodvial (it takes a weak mod's place, so it comes once the item is rare)
    if let Some((b, text)) = &blood {
        // a mod only one vial gives names it: amulets take Rithva and Sevira, each with mods of its own (Belton, 1.0)
        if let Some(vial) = b.only.as_deref().or_else(|| blood_for(&class, cx.k)) {
            let pool = crate::bloodforged::pool(&base.tags, vial, &HashSet::new());
            let tot: u32 = pool.iter().map(|x| x.1).sum();
            let hit: u32 = pool.iter().filter(|x| x.0.id == b.id).map(|x| x.1).sum();
            let p = (tot > 0).then(|| hit as f64 / tot as f64);
            plan.push(
                format!("{vial} + Reforging Bench"),
                t(
                    lang,
                    &format!("Zayıf bir suffix'e Bloodvial koy ve Reforging Bench'te reforge et: \"{text}\" gelme şansı ~%{:.0} (havuz eşit varsayıldı). Reforge item'ı fractured yapar ve tekrar reforge edilemez; bu yüzden başka fractured mod istenmiyorsa erken yap.", p.unwrap_or(0.0) * 100.0),
                    &format!("Put the Bloodvial on a weak suffix and reforge at the Reforging Bench: chance of \"{text}\" ~{:.0}% (pool assumed equal). The reforge makes the item fractured and it can't be reforged again, so do it early.", p.unwrap_or(0.0) * 100.0),
                ),
                vec![vial.to_string()],
                vec![text.clone()],
                p,
                p.and_then(|p| cx.prices.ex(vial).map(|c| c / p)),
                Some(t(lang, "Kaçarsa item'ı yeniden reforge edemezsin; yeni base gerekir.", "On a miss the item can't be reforged again; a new base is needed.")),
            );
            plan.add("suffix", None);
        }
    }

    // a Greater Forgemark on a missed mod rerolls just that mod at the Reforging Bench; the item comes out fractured,
    // so it works once per item (Fre drik's ES helmets): a cheap save before throwing the base away
    let mark = (cx.league && !targets.iter().any(|t| t.kind == "fractured"))
        .then(|| crate::craft::forgemark_tiers(&class, cx.k))
        .flatten()
        .map(|t| if ilvl <= 64 { t[0] } else { t[1] });
    let mark_tip = |lang: crate::craft::Lang| -> String {
        match mark {
            Some(m) => t(
                lang,
                &format!(" Ya da bir kereye mahsus: kaçan moda {m} ile Forgemark koy, Reforging Bench'te yalnızca o mod yeniden gelir (item fractured olur, ikinci Forgemark olmaz)."),
                &format!(" Or, once per item: mark the missed mod with {m} and reforge it at the Reforging Bench; only that mod rerolls (the item becomes fractured, so no second Forgemark)."),
            ),
            None => String::new(),
        }
    };
    // 6. Exalts with side omens, two at once with Omen of Greater Exaltation where cheaper; one desecration per item
    // where it beats a slam (3 options to pick from, and a miss costs only Annul + Omen of Light)
    let mut desec_used = !desecrated.is_empty();
    let mut guard = 0;
    while !wants.is_empty() && guard < 8 {
        guard += 1;
        let side = {
            let np = wants.iter().filter(|w| w.side == "prefix").count();
            let ns = wants.len() - np;
            if np >= ns {
                "prefix"
            } else {
                "suffix"
            }
        };
        let need = wants.iter().filter(|w| w.side == side).count() as u32;
        if plan.used(side) >= plan.cap(side) {
            notes.push(t(
                lang,
                &format!("{side} tarafında yer kalmadı; kalan hedefler alınamadı."),
                &format!("No room left on the {side} side; remaining targets left out."),
            ));
            wants.retain(|w| w.side != side);
            continue;
        }
        let other_open = plan.used(other(side)) < plan.cap(other(side));
        let mut extra: Vec<String> = Vec::new();
        if other_open {
            extra.push(side_omen("Exaltation", side));
        }
        let fix = plan.fix_cost(side);
        let p_one = |lvl: u32| {
            let w = plan.weights(side, lvl, &wants);
            if w.total > 0.0 {
                w.hit / w.total
            } else {
                0.0
            }
        };
        let single = plan.pick(&EXALTS, &extra, p_one, fix);
        // two at once: both must be targets
        let mut double: Option<(&'static str, f64, Option<f64>)> = None;
        if need >= 2 && plan.used(side) + 2 <= plan.cap(side) {
            let mut ex2 = extra.clone();
            ex2.push("Omen of Greater Exaltation".into());
            let p_two = |lvl: u32| {
                let w = plan.weights(side, lvl, &wants);
                if w.total <= 0.0 {
                    return 0.0;
                }
                w.fams.iter().map(|(_, fh, fa)| (fh / w.total) * ((w.hit - fh).max(0.0) / (w.total - fa).max(1e-9))).sum()
            };
            double = plan.pick(&EXALTS, &ex2, p_two, fix.map(|f| f * 2.0));
        }
        let single_twice = single.and_then(|s| s.2).map(|e| e * 2.0);
        let use_double = match (double, single_twice) {
            (Some((_, _, Some(d))), Some(s2)) => d < s2,
            (Some(_), None) => single.is_none(),
            _ => false,
        };
        if use_double {
            let (orb, p, e) = double.unwrap();
            let mut uses = vec![orb.to_string()];
            uses.extend(extra.iter().cloned());
            uses.push("Omen of Greater Exaltation".into());
            let adds: Vec<String> = wants.iter().filter(|w| w.side == side).map(|w| w.text.clone()).collect();
            plan.push(
                format!(
                    "{orb} + Omen of Greater Exaltation{}",
                    if other_open { format!(" + {}", side_omen("Exaltation", side)) } else { String::new() }
                ),
                t(
                    lang,
                    &format!("Tek orb'la {side} tarafına iki mod ekler; ikisinin de hedef olma şansı ~%{:.2}.", p * 100.0),
                    &format!("One orb adds two {side} mods; chance both are targets ~{:.2}%.", p * 100.0),
                ),
                uses,
                adds,
                Some(p),
                e,
                Some(
                    t(
                        lang,
                        "Kaçan modları Annul + Annulment omen'i ile sil (maliyete yaklaşık dahil).",
                        "Remove missed mods with Annul + the Annulment omen (roughly included in the cost).",
                    ) + &mark_tip(lang),
                ),
            );
            for _ in 0..2 {
                if let Some(g) = plan.likely(side, 0, &wants) {
                    plan.add(side, Some(&g.family));
                    wants.retain(|w| w.text != g.text);
                }
            }
            continue;
        }
        // a desecration shows 3 options: 1 to 3 of them exclusive desecrated mods when the side has any (Craft of
        // Exile's model), the rest normal mods by weight; a miss costs only Annul + Omen of Light, which removes just
        // the desecrated mod
        if !desec_used {
            if let Some(b) = bone_for(&class, cx.k) {
                let exclusive = !crate::desecrated::pool(&base.tags, ilvl, &[side], None, &plan.present).is_empty();
                // chance that no normal option of one reveal fits: the normal options are drawn without replacement (a
                // drawn family leaves the pool; Craft of Exile's getRevealPicks)
                let miss = |w: &crate::moddb::TargetWeights| {
                    if exclusive {
                        crate::desecrated::EXCLUSIVE_PICKS.iter().map(|&(k, pk)| pk * w.miss_without_replacement(3 - k as u32)).sum::<f64>()
                    } else {
                        w.miss_without_replacement(3)
                    }
                };
                let fix = cx.prices.ex("Orb of Annulment").and_then(|a| cx.prices.ex("Omen of Light").map(|l| a + l));
                let plain = if ilvl <= 64 { format!("Gnawed {b}") } else { format!("Preserved {b}") };
                // the other side open: the Necromancy omen on every try, or filler Exalts there once when nothing
                // else is meant to go there (Sheepishly's 1.0 bow: suffixes first, then the bone needs no omen)
                let o = other(side);
                let fill_n = plan.cap(o).saturating_sub(plan.used(o));
                let can_fill = other_open && !wants.iter().any(|w| w.side == o) && reserved.get(o).copied().unwrap_or(0) == 0;
                let filler = vec!["Exalted Orb".to_string(), side_omen("Exaltation", o)];
                let fill_cost = plan.price(&filler).map(|c| c * fill_n as f64);
                let mut best: Option<(Vec<String>, f64, Option<f64>, bool)> = None;
                // an Ancient bone's options are of level 40 or more: below item level 40 no tier is, so only the plain
                // bone (CaptainLance9's 1.0 leveling daggers use a Jawbone)
                let bones = if ilvl >= 40 { vec![(plain, 0), (format!("Ancient {b}"), 40)] } else { vec![(plain, 0)] };
                for (bone, lvl) in bones {
                    let w = plan.weights(side, lvl, &wants);
                    // nothing to hit (targets that don't roll on this base): no desecration step at a 0% chance
                    if w.total <= 0.0 || w.hit <= 0.0 {
                        continue;
                    }
                    let m1 = miss(&w);
                    for (echo, fill) in [(false, false), (true, false), (false, true), (true, true)] {
                        if fill && !can_fill {
                            continue;
                        }
                        let p = 1.0 - m1.powi(if echo { 2 } else { 1 });
                        let mut uses = vec![bone.clone()];
                        if other_open && !fill {
                            uses.push(side_omen("Necromancy", side));
                        }
                        if echo {
                            uses.push("Omen of Abyssal Echoes".into());
                        }
                        let mut e = plan.price(&uses).map(|c| (c + (1.0 - p) * fix.unwrap_or(0.0)) / p);
                        if fill {
                            e = e.zip(fill_cost).map(|(a, b)| a + b);
                        }
                        let better = match &best {
                            None => true,
                            Some((_, bp, be, _)) => match (e, be) {
                                (Some(x), Some(y)) => x < *y,
                                _ => p > *bp,
                            },
                        };
                        if better {
                            best = Some((uses, p, e, fill));
                        }
                    }
                }
                let exalt_e = single.and_then(|x| x.2);
                if let Some((uses, p, e, fill)) = best {
                    let take = match (e, exalt_e) {
                        (Some(d), Some(x)) => d < x,
                        _ => single.is_none_or(|x| p > x.1),
                    };
                    if take {
                        let e = if fill {
                            plan.push(
                                filler.join(" + "),
                                t(
                                    lang,
                                    &format!("{fill_n}× Exalt ile {o} tarafını doldur (herhangi bir mod): kemik sonra yalnızca {side} tarafına gider, her denemede Necromancy omen'i gerekmez."),
                                    &format!("Fill the {o} side with {fill_n} Exalt(s) (any mod): the bone then can only go to the {side} side, with no Necromancy omen on each try."),
                                ),
                                filler.clone(),
                                Vec::new(),
                                None,
                                fill_cost,
                                None,
                            );
                            for _ in 0..fill_n {
                                plan.add(o, None);
                            }
                            e.zip(fill_cost).map(|(a, b)| a - b)
                        } else {
                            e
                        };
                        let text = wants.iter().filter(|w| w.side == side).map(|w| w.text.clone()).collect::<Vec<_>>().join(" / ");
                        plan.push(
                            uses.join(" + "),
                            t(
                                lang,
                                &format!("Boş bir {side} slotuna gizli mod; Well of Souls'ta 3 seçenekten bir hedefi seç ({text}; aynı veya daha iyi tier). En az bir seçeneğin uyma şansı ~%{:.0} (özel olmayan seçenekler normal mod ağırlıklarıyla gelir; Craft of Exile modeli).", p * 100.0),
                                &format!("A hidden mod in an open {side} slot; at the Well of Souls pick a target among 3 options ({text}; same or better tier). Chance one option fits ~{:.0}% (the options that aren't exclusive mods follow normal mod weights; Craft of Exile's model).", p * 100.0),
                            ),
                            uses,
                            vec![text],
                            Some(p),
                            e,
                            Some(t(lang, "Kaçarsa Orb of Annulment + Omen of Light yalnızca desecrated modu siler; tekrar kemik.", "On a miss, Orb of Annulment + Omen of Light removes only the desecrated mod; bone again.")),
                        );
                        let got = plan.likely(side, 0, &wants);
                        if let Some(g) = got {
                            plan.add(side, Some(&g.family));
                            wants.retain(|w| w.text != g.text);
                        }
                        desec_used = true;
                        continue;
                    }
                }
            }
        }
        let Some((orb, p, e)) = single else {
            let left: Vec<String> = wants.iter().filter(|w| w.side == side).map(|w| w.text.clone()).collect();
            notes.push(t(
                lang,
                &format!("Bu {side} hedefleri bu base/item level'da slam ile gelmiyor: {}", left.join(" · ")),
                &format!("These {side} targets don't roll from slams on this base/item level: {}", left.join(" · ")),
            ));
            wants.retain(|w| w.side != side);
            continue;
        };
        let mut uses = vec![orb.to_string()];
        uses.extend(extra.iter().cloned());
        let adds: Vec<String> = wants.iter().filter(|w| w.side == side).map(|w| w.text.clone()).collect();
        plan.push(
            if other_open { format!("{orb} + {}", side_omen("Exaltation", side)) } else { orb.to_string() },
            t(
                lang,
                &format!("Yalnızca {side} tarafına bir mod ekler; hedef gelme şansı ~%{:.1} (~{:.0} deneme).", p * 100.0, 1.0 / p),
                &format!("Adds a {side} mod; chance of a target ~{:.1}% (~{:.0} tries).", p * 100.0, 1.0 / p),
            ),
            uses,
            adds,
            Some(p),
            e,
            Some(
                t(
                    lang,
                    &format!(
                        "Kaçan modu Orb of Annulment + {} ile sil (yalnızca {side} siler; maliyete yaklaşık dahil).",
                        side_omen("Annulment", side)
                    ),
                    &format!(
                        "Remove the missed mod with Orb of Annulment + {} (removes only a {side}; roughly included in the cost).",
                        side_omen("Annulment", side)
                    ),
                ) + &mark_tip(lang),
            ),
        );
        if let Some(g) = plan.likely(side, 0, &wants) {
            plan.add(side, Some(&g.family));
            wants.retain(|w| w.text != g.text);
        }
    }

    // 7. Desecration last: bone (+ side and Lich omens), pick the target among 3 options. An item holds one revealed
    // desecrated mod; more come only from Omen of Putrefaction (up to 6, the item corrupted) or Kulemak's Grip
    if desecrated.len() > 1 {
        notes.push(t(
            lang,
            &format!("Bu item'da {} desecrated mod var; normal yoldan bir item'a yalnızca bir tane eklenir. Fazlası Omen of Putrefaction'dan gelir: tüm modları en fazla 6 gizli modla değiştirir ve item'ı corrupt eder (önce quality ve socket). Rota yalnızca ilkini kurar.", desecrated.len()),
            &format!("This item has {} desecrated mods; the normal way adds only one per item. More come from Omen of Putrefaction: it replaces every mod with up to 6 hidden ones and corrupts the item (quality and sockets first). The route builds the first one only.", desecrated.len()),
        ));
    }
    for (d, text) in desecrated.iter().take(1) {
        let Some(b) = bone_for(&class, cx.k) else { continue };
        let bone = if ilvl <= 64 { format!("Gnawed {b}") } else { format!("Preserved {b}") };
        let side = d.affix.as_str();
        let mut uses = vec![bone.clone()];
        // open slots on the other side: the bone needs the side's Necromancy omen on every try, or the other side
        // is filled first with Exalts and that side's Exaltation omen, once (SaVeQ's 1.0 belts)
        let fill_n = plan.cap(other(side)).saturating_sub(plan.used(other(side)));
        let filler = vec!["Exalted Orb".to_string(), side_omen("Exaltation", other(side))];
        let necro = side_omen("Necromancy", side);
        let lich = d.lich.as_deref().filter(|_| b == "Jawbone" || b == "Collarbone");
        if let Some(l) = lich {
            if let Some((_, _, omen)) = crate::desecrated::LICHES.iter().find(|x| x.0 == l) {
                uses.push(omen.to_string());
            }
        }
        let pool = crate::desecrated::pool(&base.tags, ilvl, &[side], lich, &plan.present);
        // 1 to 3 of the 3 options are exclusive mods; a Lich omen guarantees one from that Lich (Craft of Exile's model)
        let p = match lich {
            Some(_) => crate::desecrated::lich_odds(
                1,
                pool.len().max(1),
                crate::desecrated::pool(&base.tags, ilvl, &[side], None, &plan.present).len(),
            ),
            None => crate::desecrated::exclusive_odds(1, pool.len().max(1)),
        };
        let fix = cx.prices.ex("Orb of Annulment").and_then(|a| cx.prices.ex("Omen of Light").map(|l| a + l));
        let mut with_echo = uses.clone();
        with_echo.push("Omen of Abyssal Echoes".into());
        let p_echo = 1.0 - (1.0 - p) * (1.0 - p);
        let e = |u: &[String], p: f64| plan.price(u).map(|c| (c + (1.0 - p) * fix.unwrap_or(0.0)) / p);
        let best = |u: Vec<String>, w: Vec<String>| match (e(&u, p), e(&w, p_echo)) {
            (Some(a), Some(b)) if b < a => (w, p_echo),
            _ => (u, p),
        };
        let with_omen = |u: &[String]| {
            let mut u = u.to_vec();
            u.insert(1, necro.clone());
            u
        };
        let (mut uses, mut p) = best(uses.clone(), with_echo.clone());
        let fill_cost = plan.price(&filler).map(|c| c * fill_n as f64);
        let mut do_fill = false;
        if fill_n > 0 {
            let (nu, np) = best(with_omen(&uses), with_omen(&with_echo));
            // the omen on every expected try against the fillers once (other prices, like a Lich omen, cancel out)
            let omen_cost = cx.prices.ex(&necro).map(|c| c / np);
            if fill_cost.zip(omen_cost).is_some_and(|(f, o)| f < o) {
                do_fill = true;
            } else {
                (uses, p) = (nu, np);
            }
        }
        let ex = e(&uses, p);
        if do_fill {
            let o = other(side);
            plan.push(
                filler.join(" + "),
                t(
                    lang,
                    &format!("{fill_n}× Exalt ile {o} tarafını doldur (herhangi bir mod): kemik sonra yalnızca {side} tarafına gider, her denemede Necromancy omen'i gerekmez."),
                    &format!("Fill the {o} side with {fill_n} Exalt(s) (any mod): the bone then can only go to the {side} side, with no Necromancy omen on each try."),
                ),
                filler.clone(),
                Vec::new(),
                None,
                fill_cost,
                None,
            );
            for _ in 0..fill_n {
                plan.add(o, None);
            }
        }
        plan.push(
            uses.join(" + "),
            t(
                lang,
                &format!("Boş {side} slotuna gizli mod; Well of Souls'ta 3 seçenekten \"{text}\" gelirse seç. Havuz {} mod; 3 seçeneğin 1–3'ü özel mod (Craft of Exile modeli, ağırlıklar eşit varsayıldı): şans ~%{:.0}.", pool.len(), p * 100.0),
                &format!("A hidden mod in the open {side} slot; at the Well of Souls pick \"{text}\" if it is among the 3 options. Pool {} mods; 1 to 3 of the 3 options are exclusive mods (Craft of Exile's model, weights assumed equal): chance ~{:.0}%.", pool.len(), p * 100.0),
            ),
            uses,
            vec![text.clone()],
            Some(p),
            ex,
            Some(t(lang, "Kaçarsa Orb of Annulment + Omen of Light yalnızca desecrated modu siler; tekrar kemik.", "On a miss, Orb of Annulment + Omen of Light removes only the desecrated mod; bone again.")),
        );
        plan.add(side, None);
    }

    // 8. Perfect / special essence last: on a full item it must take a mod of its own side, so no Crystallisation
    // omen is needed (FGKorbyn21's and Arkk's 1.0 crafts)
    if let Some((name, side, text)) = &perfect_ess {
        // with the side omen it removes one random mod of that side before adding its own: add a filler there
        // first (an Exalt, any mod), then the filler goes with chance 1/(mods there). A lost target is rolled again.
        let side = side.as_str();
        let omen = side_omen("Crystallisation", side);
        let on_side = plan.used(side);
        let mut uses: Vec<String> = Vec::new();
        if on_side < plan.cap(side) {
            uses.push("Exalted Orb".into());
            if plan.used(other(side)) < plan.cap(other(side)) {
                uses.push(side_omen("Exaltation", side));
            }
        }
        uses.push(name.clone());
        let n = (on_side + u32::from(on_side < plan.cap(side))).max(1);
        // on a full item the essence has to take a mod of its own side to make room (FGKorbyn21's and Arkk's 1.0
        // crafts): no Crystallisation omen needed
        let mut full = n >= plan.cap(side) && plan.used(other(side)) >= plan.cap(other(side));
        // the other side still open: plain Exalts there (its side is the only one left once this side is full) are
        // usually cheaper than the Crystallisation omen, and make the item full
        let mut other_fill = 0;
        if !full && n >= plan.cap(side) {
            let k = plan.cap(other(side)) - plan.used(other(side));
            let fill = cx.prices.ex("Exalted Orb").map(|c| c * k as f64);
            if fill.zip(cx.prices.ex(&omen)).is_some_and(|(a, b)| a < b) {
                other_fill = k;
                full = true;
                let at = uses.iter().position(|u| u == name).unwrap_or(uses.len());
                for _ in 0..k {
                    uses.insert(at, "Exalted Orb".into());
                }
            }
        }
        if !full {
            uses.push(omen.clone());
        }
        let p = 1.0 / n as f64;
        // cost of rolling a removed target again: one side-omen slam for any of the targets now on that side
        let lost: Vec<Want> = targets
            .iter()
            .filter(|x| x.kind == "normal" || x.kind == "essence")
            .filter(|x| x.affix.as_deref() == Some(side) && x.family.as_ref().is_some_and(|f| plan.present.contains(f)))
            .map(|x| Want {
                text: x.text.clone(),
                family: x.family.clone().unwrap_or_default(),
                side: side.to_string(),
                level: x.level.unwrap_or(0),
            })
            .collect();
        for w in &lost {
            plan.present.remove(&w.family);
        }
        let reslam = (!lost.is_empty())
            .then(|| {
                let pw = |lvl: u32| {
                    let w = plan.weights(side, lvl, &lost);
                    if w.total > 0.0 {
                        w.hit / w.total
                    } else {
                        0.0
                    }
                };
                plan.pick(&EXALTS, &[side_omen("Exaltation", side)], pw, plan.fix_cost(side)).and_then(|x| x.2)
            })
            .flatten();
        for w in &lost {
            plan.present.insert(w.family.clone());
        }
        let e = plan.price(&uses).map(|c| c + (1.0 - p) * reslam.unwrap_or(0.0));
        plan.push(
            uses.join(" + "),
            t(
                lang,
                &format!(
                    "Garanti ekler: \"{text}\". {}{} {name} {n} {side}'tan birini siler; dolgunun gitme şansı ~%{:.0}. Hedef mod giderse yeniden slam (maliyete dahil). Tek crafted mod hakkını kullanır.",
                    if full { format!("Item dolu: essence yer açmak için bir {side} silmek zorunda, Crystallisation omen'i gerekmez.") } else { format!("{omen} ile yalnızca {side} silinir.") },
                    if on_side < plan.cap(side) { " Önce o tarafa bir dolgu mod ekle (Exalt)." } else { "" }.to_string()
                        + &if other_fill > 0 { format!(" Sonra {other_fill}× düz Exalt diğer tarafı doldurur (artık tek açık taraf o); item dolar.") } else { String::new() },
                    p * 100.0
                ),
                &format!(
                    "Guarantees: \"{text}\". {}{} {name} removes one of {n} {side}es, the filler with chance ~{:.0}%. If a target goes, slam it again (included in the cost). Uses the one crafted mod.",
                    if full { format!("The item is full: the essence must remove a {side} to make room, so no Crystallisation omen is needed.") } else { format!("With {omen} only a {side} is removed.") },
                    if on_side < plan.cap(side) { " Add a filler there first (Exalt)." } else { "" }.to_string()
                        + &if other_fill > 0 { format!(" Then {other_fill} plain Exalt(s) fill the other side (the only open side left), so the item is full.") } else { String::new() },
                    p * 100.0
                ),
            ),
            uses,
            vec![text.clone()],
            Some(p),
            e,
            Some(t(lang, "Hedef mod silinirse onu yeniden slam et.", "If a target is removed, slam it again.")),
        );
        plan.add(side, None);
        for _ in 0..other_fill {
            plan.add(other(side), None);
        }
    }

    // the Upgrading Forgemarks go on once every mod is there: the bench reforges the item once
    if let (Some(mat), false) = (upgrader, upgraded.is_empty()) {
        let n = upgraded.len();
        let list = upgraded.iter().map(|s| format!("\"{s}\"")).collect::<Vec<_>>().join(", ");
        let uses = vec![mat.to_string(); n];
        let e = plan.price(&uses);
        plan.push(
            format!("{mat} ×{n} + Reforging Bench"),
            t(
                lang,
                &format!("Her birine bir Upgrading Forgemark koy (item level 35'e kadar), Reforging Bench'te hepsi bir tier yükselir (item level'ın izin verdiğinin üstüne de) ve fractured olur: {list}. Bench item'ı bir kez reforge eder; işaretlerin hepsi aynı seferde. Yalnızca hedef modları işaretle. Yükselen essence modu da sayılır ve item'ın gereken seviyesi düşer."),
                &format!("Put an Upgrading Forgemark on each (item level 35 or lower); at the Reforging Bench each goes up one tier (even past what the item level allows) and becomes fractured: {list}. The bench reforges an item once, so all marks go in the same go. Mark only the target mods. An essence mod can be upgraded too, and the item's level requirement drops back."),
            ),
            uses,
            vec![],
            Some(1.0),
            e,
            None,
        );
    }

    // Sanctification (Divine Orb + Omen of Sanctification, rare items only): each mod value times 0.78-1.22, then
    // the item can't be changed (poe2wiki, 0.5.1 values). It goes last; the values read count as the mods' own rolls
    if item.sanctified && !item.corrupted {
        let uses = vec!["Divine Orb".to_string(), "Omen of Sanctification".to_string()];
        let e = plan.price(&uses);
        plan.push(
            t(lang, "Divine Orb + Omen of Sanctification", "Divine Orb + Omen of Sanctification"),
            t(
                lang,
                "Hedef item sanctified: en son, her şey bittikten sonra. Her modun değeri ayrı ayrı ×0,78–1,22 ile çarpılır ve item kilitlenir (artık değiştirilemez, corrupt edilemez). Rota okunan değerleri modların kendi değeri sayar; sanctify öncesi değerler biraz farklı olabilir.",
                "The target is sanctified: last, after everything else. Each mod value is multiplied by 0.78–1.22 on its own and the item is locked (no more changes, no corruption). The route counts the values read as the mods' own rolls; before sanctifying they may have been a little different.",
            ),
            uses,
            Vec::new(),
            None,
            e,
            None,
        );
    }
    if item.corrupted {
        notes.push(t(
            lang,
            "Hedef item corrupted: Vaal Orb en son, her şey bittikten sonra. Omen of Corruption ile Vaal hiç \"değişiklik yok\" sonucu vermez.",
            "The target is corrupted: Vaal Orb goes last, after everything else. With Omen of Corruption the Vaal Orb always changes something.",
        ));
    }
    if item.quality.is_some_and(|q| q > 0) {
        notes.push(t(
            lang,
            "Quality'yi craft'tan önce ekle (Catalysing omen'i kullanacaksan quality o adımda tüketilir).",
            "Add quality before crafting (a Catalysing omen consumes it).",
        ));
    }
    notes.push(t(
        lang,
        "Şanslar oyun ağırlıklarıyla hesaplanır ve hedefi kendi tier'ı veya daha iyisi sayar. Beklenen maliyet kaçanları düzeltmeyi yaklaşık içerir; Transmute aşamasındaki beyaz base'ler fiyat listesinde yoksa tanesi 1 ex sayılır.",
        "Chances use the game's spawn weights and count a target at its own tier or better. Expected cost roughly includes fixing misses; the white bases of the Transmute stage count at 1 ex each when the price list has none.",
    ));

    let total = (!plan.steps.is_empty()).then_some(plan.total);
    // one step carrying most of the cost is usually one exact high tier: a tier lower is far cheaper
    if let Some(top) = plan
        .steps
        .iter()
        .filter(|x| !x.adds.is_empty())
        .max_by(|a, b| a.expected_ex.unwrap_or(0.0).total_cmp(&b.expected_ex.unwrap_or(0.0)))
    {
        if total.is_some_and(|tot| tot > 0.0 && top.expected_ex.unwrap_or(0.0) > 0.5 * tot) {
            let list = top.adds.join(" / ");
            notes.push(t(
                lang,
                &format!("Maliyetin çoğu \"{}\" adımında ({list}). Bu modun bir alt tier'ını kabul etmek rotayı çok ucuzlatır.", top.title),
                &format!(
                    "Most of the cost is the \"{}\" step ({list}). Accepting a lower tier of that mod makes the route far cheaper.",
                    top.title
                ),
            ));
        }
    }
    // Hinekora's Lock shows what the next currency will do (omens included) before it is used: on the costliest
    // long-odds step whose try (the currency plus undoing a miss) costs more than a Lock, a bad preview can be cleared
    // with something cheap (quality, a socket) instead of spent (poe2wiki)
    let lock = cx.prices.ex("Hinekora's Lock");
    let long = plan
        .steps
        .iter()
        .filter(|x| !x.adds.is_empty() && x.p.is_some_and(|p| p < 0.1))
        .filter_map(|x| x.expected_ex.zip(x.tries).filter(|(_, n)| *n > 1.0).map(|(e, n)| (x, e, e / n)))
        .filter(|(_, _, c)| lock.is_some_and(|l| *c > l))
        .max_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((st, _, per_try)) = long {
        notes.push(t(
            lang,
            &format!("\"{}\" adımında Hinekora's Lock düşün: bir sonraki currency'nin sonucunu (omen dahil) kullanmadan önce gösterir. Önizleme kötüyse ucuz bir şeyle (quality, socket) bozup yeniden kilitle; bir deneme ~{per_try:.0} ex, Lock daha ucuz.", st.title),
            &format!("Consider Hinekora's Lock on the \"{}\" step: it shows what the next currency will do (omens included) before you use it. If the preview is bad, clear it with something cheap (quality, a socket) and lock again; a try costs ~{per_try:.0} ex, more than a Lock.", st.title),
        ));
    }
    let mut shopping: Vec<ShopItem> = Vec::new();
    for (i, st) in plan.steps.iter().enumerate() {
        let mut n = st.tries.unwrap_or(1.0);
        // an Augment miss spends the magic base: every one of them needs a new base and Transmute
        if st.title.ends_with("Orb of Transmutation") {
            if let Some(aug) = plan.steps.get(i + 1).filter(|x| x.title.ends_with("Orb of Augmentation")) {
                n *= aug.tries.unwrap_or(1.0);
            }
            shopping.push(ShopItem { item: base_name.to_string(), qty: n, unit_ex: None });
        }
        for u in &st.uses {
            match shopping.iter_mut().find(|x| &x.item == u) {
                Some(x) => x.qty += n,
                None => shopping.push(ShopItem { item: u.clone(), qty: n, unit_ex: cx.prices.ex(u) }),
            }
        }
    }
    for x in &mut shopping {
        x.qty = x.qty.ceil();
    }
    Some(Recipe {
        base: base_name.to_string(),
        class: plan.class.clone(),
        min_ilvl,
        ilvl,
        targets,
        steps: plan.steps,
        total_ex: total,
        partial: plan.partial,
        notes,
        shopping,
    })
}

#[cfg(test)]
pub(super) use tests::prices as test_prices;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::craft::{Knowledge, Lang};
    use crate::moddb::ModDb;
    use crate::parser::parse;
    use crate::prices::PriceDb;

    pub(crate) fn prices() -> PriceDb {
        let mut p = PriceDb { league: "T".into(), divine_in_ex: 180.0, ..Default::default() };
        for (n, v) in [
            ("Orb of Transmutation", 0.1),
            ("Greater Orb of Transmutation", 1.0),
            ("Perfect Orb of Transmutation", 20.0),
            ("Orb of Augmentation", 0.1),
            ("Greater Orb of Augmentation", 1.0),
            ("Perfect Orb of Augmentation", 25.0),
            ("Regal Orb", 0.5),
            ("Greater Regal Orb", 3.0),
            ("Perfect Regal Orb", 40.0),
            ("Exalted Orb", 1.0),
            ("Greater Exalted Orb", 15.0),
            ("Perfect Exalted Orb", 177.0),
            ("Omen of Sinistral Exaltation", 6.0),
            ("Omen of Dextral Exaltation", 11.0),
            ("Omen of Greater Exaltation", 9.0),
            ("Orb of Annulment", 34.0),
            ("Omen of Sinistral Annulment", 20.0),
            ("Omen of Dextral Annulment", 20.0),
            ("Greater Essence of the Body", 3.0),
            ("Greater Essence of Haste", 3.0),
            ("Greater Essence of Opulence", 4.0),
            ("Preserved Rib", 12.0),
            ("Ancient Rib", 183.0),
            ("Omen of Light", 250.0),
            ("Omen of Abyssal Echoes", 60.0),
            ("Perfect Essence of Battle", 40.0),
            ("Essence of Hysteria", 30.0),
            ("Omen of Sinistral Crystallisation", 30.0),
            ("Omen of Dextral Crystallisation", 30.0),
            ("Preserved Jawbone", 10.0),
            ("Omen of Sinistral Necromancy", 5.0),
            ("Omen of Dextral Necromancy", 5.0),
            ("Ancient Jawbone", 120.0),
            ("Preserved Collarbone", 20.0),
            ("Greater Essence of Abrasion", 2.0),
        ] {
            p.insert(n, "Currency", v);
        }
        p
    }

    #[test]
    fn boots_recipe_orders_magic_rare_exalts() {
        let db = ModDb::load_default().unwrap();
        let k = Knowledge::load().unwrap();
        let p = prices();
        let cx = Ctx { db: &db, k: &k, prices: &p, lang: Lang::En, league: true };
        // the boots TheMidTierGamer crafted in "3 EASY Profit Crafts" (1.0)
        let it = parse("Item Class: Boots\nRarity: Rare\nBramble League\nSandsworn Sandals\n--------\nItem Level: 82\n--------\n35% increased Movement Speed\n+55 to maximum Energy Shield\n88% increased Energy Shield\n+41% to Fire Resistance\n+39% to Cold Resistance\n18% increased Rarity of Items found\n").unwrap();
        let r = recipe(&it, &cx).expect("recipe");
        assert_eq!(r.steps[0].title, "Base");
        assert!(r.targets.iter().all(|x| x.kind != "unknown"), "{:?}", r.targets.iter().map(|x| &x.text).collect::<Vec<_>>());
        let titles: Vec<&str> = r.steps.iter().map(|s| s.title.as_str()).collect();
        // magic stage, then the guaranteed rarity essence makes it rare, then the side slams
        let pos = |needle: &str| titles.iter().position(|t| t.contains(needle)).unwrap_or_else(|| panic!("{needle} in {titles:?}"));
        // (no Augment when the magic stage fishes for the costliest target alone)
        if titles.iter().any(|t| t.contains("Augmentation")) {
            assert!(pos("Transmutation") < pos("Augmentation"));
            assert!(pos("Augmentation") < pos("Essence of Opulence"));
        }
        assert!(pos("Transmutation") < pos("Essence of Opulence"));
        assert!(pos("Essence of Opulence") < pos("Sinistral Exaltation"));
        // one mod comes from a desecration (a miss costs only Annul + Omen of Light)
        assert_eq!(titles.iter().filter(|t| t.contains("Rib")).count(), 1, "{titles:?}");
        // every target lands in exactly one step
        let added: usize = r.steps.iter().filter(|s| s.p.is_some()).count();
        assert_eq!(added, 6, "{titles:?}");
        assert!(r.total_ex.is_some_and(|t| t > 0.0));
    }

    #[test]
    fn sword_recipe_models_the_perfect_essence_filler() {
        let db = ModDb::load_default().unwrap();
        let k = Knowledge::load().unwrap();
        let p = prices();
        let cx = Ctx { db: &db, k: &k, prices: &p, lang: Lang::En, league: true };
        // shaped like Arkk's 1.0 two-handed sword: phys prefixes, +3 attack skills from Perfect Essence of Battle
        let it = parse("Item Class: Two Hand Swords\nRarity: Rare\nDoom Edge\nPrimordial Blade\n--------\nItem Level: 82\n--------\n165% increased Physical Damage\nAdds 30 to 60 Physical Damage\n+3 to Level of all Attack Skills\n22% increased Attack Speed\n40% increased Critical Hit Chance\n").unwrap();
        let r = recipe(&it, &cx).expect("recipe");
        let ess = r.steps.iter().find(|s| s.title.contains("Perfect Essence of Battle")).expect("essence step");
        // the essence takes a suffix: with Omen of Dextral Crystallisation, or (cheaper here) with plain Exalts making the
        // item full first
        assert!(
            ess.title.contains("Dextral Crystallisation") || ess.detail.contains("so the item is full"),
            "{}: {}",
            ess.title,
            ess.detail
        );
        assert!(ess.p.is_some_and(|p| p > 0.0 && p <= 1.0));
        assert!(r.targets.iter().any(|t| t.kind == "perfect_essence"));
    }

    #[test]
    fn boots_movement_speed_comes_from_essence_of_hysteria() {
        let db = ModDb::load_default().unwrap();
        let k = Knowledge::load().unwrap();
        let p = prices();
        let cx = Ctx { db: &db, k: &k, prices: &p, lang: Lang::En, league: true };
        // shaped like Arkk's 1.0 Master-at-Arms boots
        let it = parse("Item Class: Boots\nRarity: Rare\nOnslaught Track\nVaal Greaves\n--------\nItem Level: 82\n--------\n+150 to maximum Life\n85% increased Armour\n30% increased Movement Speed\n+38% to Fire Resistance\n+21% to Chaos Resistance\n+30% to Cold Resistance\n").unwrap();
        let r = recipe(&it, &cx).expect("recipe");
        let ms = r.targets.iter().find(|t| t.text.contains("Movement Speed")).unwrap();
        assert_eq!(ms.kind, "special_essence");
        let titles: Vec<&str> = r.steps.iter().map(|s| s.title.as_str()).collect();
        let h = r.steps.iter().find(|s| s.title.contains("Essence of Hysteria")).expect("{titles:?}");
        // six mods: the item is full when the essence goes on, so it takes a prefix without a Crystallisation omen
        assert!(!h.title.contains("Crystallisation"), "{}", h.title);
        assert_eq!(r.steps.last().map(|s| s.title.as_str()), Some(h.title.as_str()));
        // the only crafted mod: no Greater Essence before it
        assert!(!titles.iter().any(|t| t.starts_with("Greater Essence")), "{titles:?}");
        // T1 movement speed (35%) is beyond the essence: slammed instead
        let it =
            parse("Item Class: Boots\nRarity: Rare\nX\nVaal Greaves\n--------\nItem Level: 82\n--------\n35% increased Movement Speed\n")
                .unwrap();
        let r = recipe(&it, &cx).expect("recipe");
        assert_eq!(r.targets[0].kind, "normal");
    }

    #[test]
    fn alloy_mods_come_from_their_alloy() {
        let db = ModDb::load_default().unwrap();
        let k = Knowledge::load().unwrap();
        let p = prices();
        let cx = Ctx { db: &db, k: &k, prices: &p, lang: Lang::En, league: true };
        // attack speed on a ring only comes from Swift Alloy (poe2db: Rings, suffix)
        let it = parse("Item Class: Rings\nRarity: Rare\nX\nSapphire Ring\n--------\nItem Level: 82\n--------\n+80 to maximum Life\n+40% to Fire Resistance\n8% increased Attack Speed\n").unwrap();
        let r = recipe(&it, &cx).expect("recipe");
        let a = r.targets.iter().find(|t| t.text.contains("Attack Speed")).unwrap();
        assert_eq!((a.kind, a.via.as_deref(), a.affix.as_deref()), ("special_essence", Some("Swift Alloy"), Some("suffix")));
        assert!(r.steps.iter().any(|s| s.title.contains("Swift Alloy")), "{:?}", r.steps.iter().map(|s| &s.title).collect::<Vec<_>>());
        assert!(!r.notes.iter().any(|n| n.contains("not recognised")), "{:?}", r.notes);
        // Transcendent Alloy's two lines on a sword are one mod, not a low tier of physical damage
        let it = parse("Item Class: One Hand Swords\nRarity: Rare\nX\nDark Blade\n--------\nItem Level: 82\n--------\n18% increased Physical Damage\n+8 to all Attributes\n").unwrap();
        let r = recipe(&it, &cx).expect("recipe");
        assert_eq!(r.targets.len(), 1, "{:?}", r.targets);
        assert_eq!(r.targets[0].via.as_deref(), Some("Transcendent Alloy"));
    }

    #[test]
    fn an_essence_range_can_cover_a_higher_tier_target() {
        assert!(within_range("Adds 16–24 to 28–42 Physical Damage", "Adds 24 to 33 Physical Damage"));
        assert!(!within_range("Adds 16–24 to 28–42 Physical Damage", "Adds 25 to 33 Physical Damage"));
        assert!(!within_range("+100–119 maximum Life", "+120 to maximum Life"));
        let db = ModDb::load_default().unwrap();
        let k = Knowledge::load().unwrap();
        let p = prices();
        let cx = Ctx { db: &db, k: &k, prices: &p, lang: Lang::En, league: true };
        let it = parse("Item Class: Bows\nRarity: Rare\nX\nWarmonger Bow\n--------\nItem Level: 82\n--------\n138% increased Physical Damage\nAdds 24 to 33 Physical Damage\n19% increased Attack Speed\n").unwrap();
        let r = recipe(&it, &cx).expect("recipe");
        assert!(r.targets.iter().any(|t| t.via.as_deref() == Some("Greater Essence of Abrasion")), "{:?}", r.targets);
    }

    #[test]
    fn reveal_options_are_drawn_without_replacement() {
        // two families of weight 1, one a target: 3 draws always reach it (with replacement it would miss 1/8)
        let w = crate::moddb::TargetWeights { hit: 1.0, total: 2.0, pool: vec![(1.0, 1.0), (0.0, 1.0)], ..Default::default() };
        assert!(w.miss_without_replacement(3).abs() < 1e-12);
        assert!((w.miss_without_replacement(1) - 0.5).abs() < 1e-12);
        // a large even pool is close to the with-replacement value
        let mut pool = vec![(1.0, 1.0)];
        pool.extend(std::iter::repeat_n((0.0, 1.0), 99));
        let w = crate::moddb::TargetWeights { hit: 1.0, total: 100.0, pool, ..Default::default() };
        assert!((w.miss_without_replacement(3) - 0.97).abs() < 1e-9, "{}", w.miss_without_replacement(3));
    }

    #[test]
    fn a_summed_line_splits_into_two_mods() {
        let db = ModDb::load_default().unwrap();
        let k = Knowledge::load().unwrap();
        let p = prices();
        let cx = Ctx { db: &db, k: &k, prices: &p, lang: Lang::En, league: true };
        // Fre drik's 1.0 helmet: 137% = the % mod + the Energy Shield / Life hybrid, shown as one line
        let it = parse("Item Class: Helmets\nRarity: Rare\nX\nSorcerous Tiara\n--------\nItem Level: 82\n--------\n+29% to Cold Resistance\n137% increased Energy Shield\n+48 to maximum Life\n+38% to Lightning Resistance\n+66 to maximum Energy Shield\n18% increased Rarity of Items found\n").unwrap();
        let r = recipe(&it, &cx).expect("recipe");
        let fams: Vec<&str> = r.targets.iter().filter_map(|t| t.family.as_deref()).collect();
        assert!(fams.contains(&"LocalEnergyShieldPercent"), "{fams:?}");
        assert!(fams.contains(&"LocalIncreasedEnergyShieldAndLife"), "{fams:?}");
        assert_eq!(r.targets.len(), 6, "{:?}", r.targets);
        assert!(r.notes.iter().any(|n| n.contains("sum of two mods")));
    }

    #[test]
    fn a_base_implicit_changes_room_per_side() {
        let db = ModDb::load_default().unwrap();
        assert_eq!(db.base_by_name("Absent Amulet").map(|b| (b.side_cap("prefix"), b.side_cap("suffix"))), Some((2, 2)));
        assert_eq!(db.base_by_name("Penumbra Ring").map(|b| (b.side_cap("prefix"), b.side_cap("suffix"))), Some((5, 1)));
        assert_eq!(db.base_by_name("Ruby").map(|b| b.side_cap("prefix")), Some(2));
        let k = Knowledge::load().unwrap();
        let p = prices();
        let cx = Ctx { db: &db, k: &k, prices: &p, lang: Lang::En, league: true };
        // an Absent Amulet holds two prefixes: the route can not add a third
        let it = parse("Item Class: Amulets\nRarity: Rare\nX\nAbsent Amulet\n--------\nItem Level: 82\n--------\n+129 to maximum Life\n+40 to maximum Energy Shield\n+160 to maximum Mana\n").unwrap();
        let r = recipe(&it, &cx).expect("recipe");
        assert!(r.notes.iter().any(|n| n.contains("No room")), "{:?}", r.notes);
    }

    #[test]
    fn filler_exalts_beat_a_costly_necromancy_omen() {
        let db = ModDb::load_default().unwrap();
        let k = Knowledge::load().unwrap();
        let mut p = prices();
        let it = parse("Item Class: Belts\nRarity: Rare\nX\nFine Belt\n--------\nItem Level: 82\n--------\n+120 to maximum Life\n+15% to Cold and Chaos Resistances (desecrated)\n").unwrap();
        // a cheap Necromancy omen: the bone takes it on each try
        p.insert("Omen of Dextral Necromancy", "Currency", 0.2);
        let cx = Ctx { db: &db, k: &k, prices: &p, lang: Lang::En, league: true };
        let r = recipe(&it, &cx).expect("recipe");
        assert!(
            r.steps.iter().any(|s| s.uses.iter().any(|u| u == "Omen of Dextral Necromancy")),
            "{:?}",
            r.steps.iter().map(|s| &s.title).collect::<Vec<_>>()
        );
        // a costly one: fill the prefixes first (SaVeQ's 1.0 belts)
        p.insert("Omen of Dextral Necromancy", "Currency", 400.0);
        let cx = Ctx { db: &db, k: &k, prices: &p, lang: Lang::En, league: true };
        let r = recipe(&it, &cx).expect("recipe");
        let titles: Vec<&String> = r.steps.iter().map(|s| &s.title).collect();
        assert!(r.steps.iter().all(|s| !s.uses.iter().any(|u| u == "Omen of Dextral Necromancy")), "{titles:?}");
        let fill = r.steps.iter().position(|s| s.title == "Exalted Orb + Omen of Sinistral Exaltation" && s.adds.is_empty());
        let bone = r.steps.iter().position(|s| s.uses.iter().any(|u| u.ends_with("Collarbone")));
        assert!(fill.is_some() && fill < bone, "{titles:?}");
    }

    #[test]
    fn one_text_on_both_sides_keeps_both_lines() {
        let db = ModDb::load_default().unwrap();
        let k = Knowledge::load().unwrap();
        let p = prices();
        let cx = Ctx { db: &db, k: &k, prices: &p, lang: Lang::En, league: true };
        // amulets roll Rarity of Items found as a prefix and as a suffix
        let it = parse("Item Class: Amulets\nRarity: Rare\nX\nGold Amulet\n--------\nItem Level: 82\n--------\n8% increased Rarity of Items found\n17% increased Rarity of Items found\n+129 to maximum Life\n").unwrap();
        let r = recipe(&it, &cx).expect("recipe");
        assert!(!r.notes.iter().any(|n| n.contains("second line")), "{:?}", r.notes);
        let sides: HashSet<_> = r.targets.iter().filter(|t| t.text.contains("Rarity")).filter_map(|t| t.affix.clone()).collect();
        assert_eq!(sides.len(), 2, "{:?}", r.targets);
    }

    #[test]
    fn mods_of_one_group_are_named_not_called_unrollable() {
        let db = ModDb::load_default().unwrap();
        let k = Knowledge::load().unwrap();
        let p = prices();
        let cx = Ctx { db: &db, k: &k, prices: &p, lang: Lang::En, league: true };
        // a staff's spell level families share one mod group (Craft of Exile data)
        let it = parse("Item Class: Staves\nRarity: Rare\nX\nPermafrost Staff\n--------\nItem Level: 82\n--------\n+4 to Level of all Chaos Spell Skills\n+3 to Level of all Cold Spell Skills\n40% increased Cast Speed\n").unwrap();
        let r = recipe(&it, &cx).expect("recipe");
        assert!(r.notes.iter().any(|n| n.contains("share a mod group") && n.contains("Cold Spell")), "{:?}", r.notes);
        assert!(!r.notes.iter().any(|n| n.contains("don't roll")), "{:?}", r.notes);
        assert!(r.total_ex.is_some_and(f64::is_finite));
    }

    #[test]
    fn hinekoras_lock_when_a_long_odds_try_costs_more() {
        let db = ModDb::load_default().unwrap();
        let k = Knowledge::load().unwrap();
        let it = parse("Item Class: One Hand Swords\nRarity: Rare\nX\nDark Blade\n--------\nItem Level: 82\n--------\n170% increased Physical Damage\nAdds 20 to 38 Physical Damage\n+5 to Level of all Melee Skills\n24% increased Attack Speed\n+28% to Critical Damage Bonus\n").unwrap();
        let note = |lock: f64| {
            let mut p = prices();
            p.insert("Hinekora's Lock", "Currency", lock);
            let cx = Ctx { db: &db, k: &k, prices: &p, lang: Lang::En, league: true };
            recipe(&it, &cx).expect("recipe").notes.iter().any(|n| n.contains("Hinekora's Lock"))
        };
        assert!(note(20.0));
        assert!(!note(100_000.0));
    }

    #[test]
    fn sanctified_target_ends_with_sanctification() {
        let db = ModDb::load_default().unwrap();
        let k = Knowledge::load().unwrap();
        let p = prices();
        let cx = Ctx { db: &db, k: &k, prices: &p, lang: Lang::En, league: true };
        let it = parse("Item Class: Rings\nRarity: Rare\nX\nSapphire Ring\n--------\nItem Level: 82\n--------\n+80 to maximum Life\n+40% to Fire Resistance\n--------\nSanctified\n").unwrap();
        assert!(it.sanctified);
        let r = recipe(&it, &cx).expect("recipe");
        assert!(r.targets.iter().all(|t| t.kind != "unknown"), "{:?}", r.targets);
        assert_eq!(r.steps.last().map(|s| s.title.as_str()), Some("Divine Orb + Omen of Sanctification"));
    }

    #[test]
    fn duplicate_family_keeps_the_better_line() {
        let db = ModDb::load_default().unwrap();
        let k = Knowledge::load().unwrap();
        let p = prices();
        let cx = Ctx { db: &db, k: &k, prices: &p, lang: Lang::En, league: true };
        // two pure life lines (a misread): the better one stays
        let it = parse("Item Class: Helmets\nRarity: Rare\nX\nImperial Greathelm\n--------\nItem Level: 81\n--------\n+60 to maximum Life\n+40% to Cold Resistance\n+133 to maximum Life\n").unwrap();
        let r = recipe(&it, &cx).expect("recipe");
        assert!(r.notes.iter().any(|n| n.contains("same mod family") && n.contains("+60 to maximum Life")), "{:?}", r.notes);
        assert!(r.steps.iter().any(|s| s.adds.iter().any(|a| a.contains("+133 to maximum Life"))));
        // a hybrid mod's two lines, one under the other, are one target
        let it = parse("Item Class: Helmets\nRarity: Rare\nX\nImperial Greathelm\n--------\nItem Level: 81\n--------\n10% increased Armour\n+8 to maximum Life\n+133 to maximum Life\n").unwrap();
        let r = recipe(&it, &cx).expect("recipe");
        assert!(
            r.targets.iter().any(|t| t.text.contains("Armour") && t.text.contains("+8 to maximum Life") && t.kind == "normal"),
            "{:?}",
            r.targets.iter().map(|t| &t.text).collect::<Vec<_>>()
        );
        assert!(!r.notes.iter().any(|n| n.contains("same mod family")), "{:?}", r.notes);
    }

    #[test]
    fn optional_mods_leave_the_route_and_shopping_adds_up() {
        let db = ModDb::load_default().unwrap();
        let k = Knowledge::load().unwrap();
        let p = prices();
        let cx = Ctx { db: &db, k: &k, prices: &p, lang: Lang::En, league: true };
        let it = parse("Item Class: Boots\nRarity: Rare\nOnslaught Track\nVaal Greaves\n--------\nItem Level: 82\n--------\n+150 to maximum Life\n85% increased Armour\n30% increased Movement Speed\n+38% to Fire Resistance\n+21% to Chaos Resistance\n+30% to Cold Resistance\n").unwrap();
        let all = recipe(&it, &cx).unwrap();
        let some = recipe_with(&it, &cx, &["+21% to Chaos Resistance".to_string()]).unwrap();
        assert_eq!(some.targets.iter().find(|t| t.text.contains("Chaos")).unwrap().kind, "optional");
        assert!(!some.steps.iter().any(|s| s.adds.iter().any(|a| a.contains("Chaos"))));
        assert!(some.total_ex.unwrap() < all.total_ex.unwrap());
        // the shopping list counts each item over the expected tries
        let ex = all.shopping.iter().find(|x| x.item == "Orb of Transmutation" || x.item.ends_with("Orb of Transmutation")).unwrap();
        assert!(ex.qty >= 1.0 && ex.unit_ex.is_some());
    }

    #[test]
    fn a_missed_slam_suggests_one_forgemark() {
        let db = ModDb::load_default().unwrap();
        let k = Knowledge::load().unwrap();
        let p = prices();
        let it = parse("Item Class: Boots\nRarity: Rare\nOnslaught Track\nVaal Greaves\n--------\nItem Level: 82\n--------\n+150 to maximum Life\n85% increased Armour\n30% increased Movement Speed\n+38% to Fire Resistance\n+21% to Chaos Resistance\n+30% to Cold Resistance\n").unwrap();
        let miss = |league| {
            let cx = Ctx { db: &db, k: &k, prices: &p, lang: Lang::En, league };
            recipe(&it, &cx).unwrap().steps.iter().filter_map(|s| s.on_miss.clone()).collect::<Vec<_>>().join(" ")
        };
        assert!(miss(true).contains("Incurable Hide"), "{}", miss(true));
        assert!(!miss(false).contains("Forgemark"));
    }

    #[test]
    fn a_low_level_item_with_higher_tiers_gets_upgrading_forgemarks() {
        // CaptainLance9's 1.0 leveling dagger: item level 35, flat phys T2 (level 65), crit T3 (44), attack speed T4 (37)
        let db = ModDb::load_default().unwrap();
        let k = Knowledge::load().unwrap();
        let p = prices();
        let it = parse("Item Class: Dagger\nRarity: Rare\nOblivion Bite\nObsidian Dagger\n--------\nItem Level: 35\n--------\nAdds 29 to 37 Physical Damage\n41% increased Elemental Damage with Attacks\n98% increased Physical Damage\nCauses 33% increased Stun Buildup\n44% increased Critical Hit Chance\n17% increased Attack Speed\n").unwrap();
        let route = |league| {
            let cx = Ctx { db: &db, k: &k, prices: &p, lang: Lang::En, league };
            recipe(&it, &cx).unwrap()
        };
        let r = route(true);
        let titles: Vec<&str> = r.steps.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(r.ilvl, 35, "{titles:?}");
        // Greater Essence of Abrasion gives the tier below T2; the mark raises it
        assert!(titles.contains(&"Greater Essence of Abrasion"), "{titles:?}");
        let mark = r.steps.iter().find(|s| s.title.starts_with("Crimson Copper ×3")).expect("mark step");
        assert!(
            mark.detail.contains("Adds 29 to 37") && mark.detail.contains("Critical Hit") && mark.detail.contains("Attack Speed"),
            "{}",
            mark.detail
        );
        // without the league there are no marks, and the base must reach the tiers itself
        let r = route(false);
        assert!(r.steps.iter().all(|s| !s.title.contains("Crimson")) && r.ilvl >= 65);
    }

    #[test]
    fn an_amulet_bloodforged_mod_names_its_own_vial() {
        // amulets take Rithva and Sevira; "Opening Blows Leech" comes only from Sevira (Belton, 1.0)
        let db = ModDb::load_default().unwrap();
        let k = Knowledge::load().unwrap();
        let p = prices();
        let it = parse("Item Class: Amulets\nRarity: Rare\nRune Locket\nAmber Amulet\n--------\nItem Level: 82\n--------\n+120 to maximum Life\n+40% to Fire Resistance\n+38% to Cold Resistance\nOpening Blows Leech 1% of Physical Attack Damage as Life (fractured)\n").unwrap();
        let cx = Ctx { db: &db, k: &k, prices: &p, lang: Lang::En, league: true };
        let r = recipe(&it, &cx).unwrap();
        let s = r.steps.iter().find(|s| s.title.contains("Bloodvial")).expect("bloodvial step");
        assert!(s.title.starts_with("Bloodvial of Sevira"), "{}", s.title);
        assert!(s.p.is_some_and(|p| p > 0.0), "{:?}", s.p);
    }

    #[test]
    fn projectile_gloves_socket_kolrs_hunt_first() {
        // +2 Projectile Skills on gloves is a Marksman mod: Kolr's Hunt must go in before crafting (Flower, 1.0)
        let db = ModDb::load_default().unwrap();
        let k = Knowledge::load().unwrap();
        let p = prices();
        let it = parse("Item Class: Gloves\nRarity: Rare\nGrim Grip\nOrnate Gauntlets\n--------\nItem Level: 82\n--------\nAdds 9 to 16 Physical Damage to Attacks\n+2 to Level of all Projectile Skills\n18% increased Attack Speed\n").unwrap();
        let cx = Ctx { db: &db, k: &k, prices: &p, lang: Lang::En, league: true };
        let r = recipe(&it, &cx).unwrap();
        assert_eq!(r.steps[1].title, "Kolr's Hunt", "{:?}", r.steps.iter().map(|s| &s.title).collect::<Vec<_>>());
        assert!(r.targets.iter().all(|t| t.kind != "unknown"), "{:?}", r.targets);
        // a plain gloves craft needs no rune
        let it = parse("Item Class: Gloves\nRarity: Rare\nGrim Grip\nOrnate Gauntlets\n--------\nItem Level: 82\n--------\nAdds 9 to 16 Physical Damage to Attacks\n18% increased Attack Speed\n").unwrap();
        let r = recipe(&it, &cx).unwrap();
        assert!(r.steps.iter().all(|s| s.title != "Kolr's Hunt"));
    }

    /// Prints the route for an item text file: RECIPE_ITEM=path cargo test -p poe-core print_recipe -- --ignored --nocapture
    #[test]
    #[ignore]
    fn print_recipe() {
        let path = std::env::var("RECIPE_ITEM").expect("RECIPE_ITEM");
        let text = std::fs::read_to_string(path).unwrap();
        let db = ModDb::load_default().unwrap();
        let k = Knowledge::load().unwrap();
        let p = prices();
        let cx = Ctx { db: &db, k: &k, prices: &p, lang: Lang::En, league: true };
        let r = recipe(&parse(&text).unwrap(), &cx).expect("recipe");
        for t in &r.targets {
            eprintln!("TARGET {} [{}] T{:?}/{:?} lvl {:?} via {:?}", t.text, t.kind, t.tier, t.tiers, t.level, t.via);
        }
        for (i, s) in r.steps.iter().enumerate() {
            eprintln!(
                "{}. {} | p {:?} | tries {:?} | e {:?}\n   {}",
                i + 1,
                s.title,
                s.p.map(|p| (p * 1000.0).round() / 10.0),
                s.tries,
                s.expected_ex.map(|e| e.round()),
                s.detail
            );
        }
        eprintln!("TOTAL {:?} ex partial {} | ilvl {} min {}", r.total_ex, r.partial, r.ilvl, r.min_ilvl);
        for n in &r.notes {
            eprintln!("NOTE {n}");
        }
    }

    /// Writes target items to check routes with: for every item class with an archetype, its highest base at item
    /// level 82 with 4-6 of the archetype's families (core first) at tier 1-3, values at mid-range.
    /// RECIPE_GEN_DIR=dir cargo test -p poe-core dump_target_items -- --ignored
    #[test]
    #[ignore]
    fn dump_target_items() {
        let Ok(dir) = std::env::var("RECIPE_GEN_DIR") else { return };
        std::fs::create_dir_all(&dir).unwrap();
        let db = ModDb::load_default().unwrap();
        let k = Knowledge::load().unwrap();
        let mut seed: u64 = 0x0c0e_5eed;
        let mut rnd = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((seed >> 33) as usize) % n.max(1)
        };
        let mut n = 0;
        for (class, bases) in db.bases_by_class() {
            let Some((name, _)) = bases.iter().find(|(b, _)| !b.starts_with('[')) else { continue };
            let Some(base) = db.base_by_name(name) else { continue };
            for a in k.archetypes_for(&class).into_iter().take(2) {
                let mut fams: Vec<String> = Vec::new();
                for f in k.expand_families(&a.core).into_iter().collect::<std::collections::BTreeSet<_>>() {
                    fams.push(f);
                }
                for f in k.expand_families(&a.want).into_iter().collect::<std::collections::BTreeSet<_>>() {
                    if !fams.contains(&f) {
                        fams.push(f);
                    }
                }
                let want_n = 4 + rnd(3);
                let mut lines: Vec<String> = Vec::new();
                let mut side_n: HashMap<&str, usize> = HashMap::from([("prefix", 0), ("suffix", 0)]);
                let mut picked: Vec<&String> = Vec::new();
                let g = db.group(base);
                for f in &fams {
                    if lines.len() >= want_n {
                        break;
                    }
                    // an item the game can make: no two families of one mod group
                    if picked.iter().any(|p| db.excludes(base, p, f)) {
                        continue;
                    }
                    for side in ["prefix", "suffix"] {
                        let Some(list) = g.mods.get(side).and_then(|m| m.get(f)) else { continue };
                        let reach: Vec<&String> = list.iter().filter(|id| db.mod_def(id).is_some_and(|d| d.ilvl <= 82)).collect();
                        if reach.is_empty() || side_n[side] >= base.side_cap(side) as usize {
                            continue;
                        }
                        let id = reach[reach.len() - 1 - rnd(reach.len().min(3))];
                        let d = db.mod_def(id).unwrap();
                        lines.push(mid_value(&d.text).replace(" / ", "\n").replace(['(', ')'], ""));
                        *side_n.get_mut(side).unwrap() += 1;
                        picked.push(f);
                        break;
                    }
                }
                if lines.len() < 3 {
                    continue;
                }
                let text = format!(
                    "Item Class: {class}\nRarity: Rare\nTarget\n{name}\n--------\nItem Level: 82\n--------\n{}\n",
                    lines.join("\n")
                );
                std::fs::write(format!("{dir}/{n:02}-{}-{}.txt", class.replace(' ', "_"), a.id), text).unwrap();
                n += 1;
            }
        }
        eprintln!("{n} items");
    }

    /// Writes one Craft of Exile scenario per slam of each route (the item as the route has it right before the
    /// slam), for tools/coe-check/run.mjs:
    /// RECIPE_DIR=dir-of-item-texts COE_SCEN=out.json cargo test -p poe-core dump_recipe_scenarios -- --ignored
    #[test]
    #[ignore]
    fn dump_recipe_scenarios() {
        let (Ok(dir), Ok(out_path)) = (std::env::var("RECIPE_DIR"), std::env::var("COE_SCEN")) else { return };
        let db = ModDb::load_default().unwrap();
        let k = Knowledge::load().unwrap();
        let p = prices();
        let cx = Ctx { db: &db, k: &k, prices: &p, lang: Lang::En, league: true };
        let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).collect();
        files.sort();
        let mut out = Vec::new();
        for f in files.iter().filter(|f| f.extension().is_some_and(|x| x == "txt")) {
            let name = f.file_name().unwrap().to_string_lossy().to_string();
            let Ok(item) = parse(&std::fs::read_to_string(f).unwrap()) else { continue };
            let Some(r) = recipe(&item, &cx) else {
                eprintln!("{name}: no recipe");
                continue;
            };
            let Some((_, base)) = db.find_base(&item) else { continue };
            let mut ids: Vec<String> = Vec::new();
            let mut fams: HashSet<String> = HashSet::new();
            let mut count: HashMap<&str, u32> = HashMap::from([("prefix", 0), ("suffix", 0)]);
            for (si, s) in r.steps.iter().enumerate() {
                let cur = [&TRANSMUTES, &AUGMENTS, &REGALS, &EXALTS]
                    .iter()
                    .enumerate()
                    .find_map(|(i, l)| l.iter().find(|c| s.uses.iter().any(|u| u == c.0)).map(|c| (i, c.1)));
                // a step lists every target it may bring; the one it brings is the one no later step aims for
                let later: HashSet<&String> = r.steps[si + 1..].iter().flat_map(|x| x.adds.iter()).collect();
                let n = if s.uses.iter().any(|u| u == "Omen of Greater Exaltation") { 2 } else { 1 };
                let added: Vec<&TargetMod> = s
                    .adds
                    .iter()
                    .filter(|a| !later.contains(a))
                    .filter_map(|a| r.targets.iter().find(|t| &t.text == a && t.kind == "normal"))
                    .take(if cur.is_some() { n } else { usize::MAX })
                    .collect();
                // the chance a slam brings one of the targets it lists
                let aims: Vec<&TargetMod> =
                    s.adds.iter().filter_map(|a| r.targets.iter().find(|t| &t.text == a && t.kind == "normal")).collect();
                if let Some((kind, min)) = cur.filter(|_| !aims.is_empty()) {
                    let max = if kind < 2 { 1 } else { 3 };
                    let only = if s.uses.iter().any(|u| u.starts_with("Omen of Sinistral")) {
                        Some("prefix")
                    } else if s.uses.iter().any(|u| u.starts_with("Omen of Dextral")) {
                        Some("suffix")
                    } else {
                        None
                    };
                    let mut want = serde_json::Map::new();
                    for side in ["prefix", "suffix"] {
                        let mut m = serde_json::Map::new();
                        if count[side] < max && only.is_none_or(|o| o == side) {
                            for o in db.open_families_min(base, r.ilvl, side, &fams, min) {
                                m.insert(o.family, o.weight.into());
                            }
                        }
                        want.insert(side.into(), m.into());
                    }
                    let targets: Vec<_> = aims.iter().map(|t| serde_json::json!({"side": t.affix, "family": t.family})).collect();
                    out.push(serde_json::json!({
                        "id": out.len(), "base": r.base, "group": base.group, "ilvl": r.ilvl, "min": min, "max": max,
                        "present": ids, "want": want, "only": only,
                        "recipe": {"item": name, "step": s.title, "p": s.p, "targets": targets}
                    }));
                }
                for t in added {
                    let m = ItemMod { text: t.text.clone(), source: ModSource::Explicit, affix: None, tier: None, name: None };
                    if let Some(info) = db.identify(base, Some(r.ilvl), &m) {
                        ids.push(info.id);
                        fams.insert(info.family);
                        *count.entry(if info.affix == "prefix" { "prefix" } else { "suffix" }).or_default() += 1;
                    }
                }
            }
        }
        eprintln!("{} scenarios", out.len());
        std::fs::write(out_path, serde_json::to_string(&out).unwrap()).unwrap();
    }

    #[test]
    fn ocr_lines_become_item_text() {
        let db = ModDb::load_default().unwrap();
        // what Windows OCR read from a real tooltip (small caps, "%" read as "96", "+" as "•")
        let raw = "BRAMBLE LEAGUE\nSANDSWORN SANDALS\nBoots\nQUALITY: +20%\nENERGY SHIHO: 329\nREQUIRES: Levu 75, 101\n1896 INCREASED ARMOUR, EVASION AND ENERGY SHIELD\n35% INCREASED MOVEMENT SPEED\n•55 TO MAXIMUM ENERGY SHIELD\n88% INCREASED ENERGY SHIELD\n+41% TO FIRE RESISTANCE\n+39% TO COLD RESISTANCE\n18% INCREASED RARITY OF ITEMS FOUND\n@ Equip\nCompare\n";
        let text = item_text_from_ocr(raw, &db).expect("base");
        assert!(text.contains("Sandsworn Sandals\n"));
        assert!(text.contains("\n+55 to maximum Energy Shield\n"), "{text}");
        assert!(text.contains("\n35% increased Movement Speed\n"));
        assert!(!text.to_lowercase().contains("armour, evasion"), "implicit/rune line dropped: {text}");
        let item = parse(&text).unwrap();
        assert_eq!(item.explicit_mods().count(), 6, "{text}");
    }

    #[test]
    fn ocr_completes_a_line_cut_at_the_edge() {
        let db = ModDb::load_default().unwrap();
        // Sheepishly's 1.0 bow, the tooltip cut at the frame's right edge
        let raw = "DEMON TWINE\nWARMONGER Bow\nBow\nPHYSICAL DAMAGE: 247-362\nREQUIRES: LEVEL 77, 105 DEX\n138% INCREASED PHYSICAL DAMAGE\n19% INCREASED ATTACK SPEED\n35% REDUCED ATTRIBUTE REQUIREMEN\nGAIN 75 LIFE PER ENEMY KILLED\n71% INCREASED PHYSICAL DAMAGE\n+170 TO ACCURACY RATING\nADDS 24 TO 33 PHYSICAL DAMAGE\n";
        let text = item_text_from_ocr(raw, &db).expect("base");
        assert!(text.contains("\n35% reduced Attribute Requirements\n"), "{text}");
        // too short to say which mod it is: left as it was read
        let raw = "DEMON TWINE\nWARMONGER Bow\n138% INCREASED PHYSICAL DAMAGE\n19% INCREASED\n";
        let text = item_text_from_ocr(raw, &db).expect("base");
        assert!(!text.contains("19% increased Attack Speed"), "{text}");
    }

    #[test]
    fn ocr_reads_a_line_cut_at_the_left_edge() {
        let db = ModDb::load_default().unwrap();
        // MinionCasualMaster's 1.0 sceptre, the tooltip cut at the frame's left edge
        let raw = "APOCALYPSE BLOW\nRATTLING SCEPTRE\nMINIONS HAVE 43% INCREASED MAXIMUM LIFE\nIN YOUR PRESENS! REGENERATE 284 LIFE PER SECOND\n+4 TO LEVEL OF ALL MINION SKILLS\n.1ES IN YOUR PRESENCE DEAL 80% INCREASED DAMAGE\n";
        let text = item_text_from_ocr(raw, &db).expect("base");
        assert!(text.contains("\nAllies in your Presence Regenerate 28.4 Life per second\n"), "{text}");
        assert!(text.contains("\nAllies in your Presence deal 80% increased Damage\n"), "{text}");
    }

    #[test]
    fn ocr_reads_garbled_ranges_and_short_misreads() {
        // a scaled-down JPEG of Arkk's 1.0 boots and MinionCasualMaster's sceptre: a garbled tier range after the value,
        // a short line with a misread word, and a line whose value is read in another pass only
        let db = ModDb::load_default().unwrap();
        let raw = "ONSLAUGHT TRACK\nTASALIAN GREAVES\nItem Level: 81\n30% INCREASED MOVEMENT SPEED\n+115(10M19) TO MAXIMUM LIFE\n+35% TO FIRE RESISTANCE\n";
        let t = item_text_from_ocr(raw, &db).unwrap();
        assert!(t.contains("\n+115 to maximum Life\n"), "{t}");
        let raw = "APOCALYPSE BLOW\nRATTLING SCEPTRE\nItem Level: 82\n+33 TO INTELLIGENCE\n28% 'NCREASED SPtQIT\n";
        let t = item_text_from_ocr(raw, &db).unwrap();
        assert!(t.contains("\n28% increased Spirit\n"), "{t}");
        let a = "ONSLAUGHT TRACK\nTASALIAN GREAVES\nItem Level: 81\n30% INCREASED MOVEMENT SPEED\n+35% TO FIRE RESISTANCE\n".to_string();
        let b = "ONSLAUGHT TRACK\nTASALIAN GREAVES\nItem Level: 81\n30% INCREASED MOVEMENT SPEED\nTO FIRE RESISTANCE\n".to_string();
        let t = item_text_from_ocr_passes(&[b.clone(), b, a], &db).unwrap();
        assert!(t.contains("+35% to Fire Resistance") && !t.contains("TO FIRE"), "{t}");
    }

    #[test]
    fn ocr_passes_are_merged() {
        let db = ModDb::load_default().unwrap();
        // Arkk's 1.0 Warlord Cuirass read three ways: each pass loses a line the others keep; "+22%" is the implicit
        let head = "GALE PELT\nWARLORD CUIRASS\nBODY ARMOUR\nQUALITY: •20%\n";
        let raws = [
            format!("{head}•22% OF ARMOUR ALSO APPLIES TO ELEMENTAL DAMAGE\n•172 TO ARMOUR\n.49 TO SPIRIT\n103% INCREASED ARMOUR\nOf ARMOUR ALSO APPUES TO ELEMENTAL DAMAGE\n• TO FIRE AND CHAOS RESISTANCES\n•35% TO COLD RESISTANCE\n"),
            format!("{head}•22% OF ARMOUR ALSO APPUES TO ELEMENTAL DAMAGE\n•172 TO ARMOUR\n•49 TO SPIRIT\n103% INCREASED ARMOUR\n•48% Of ARMOUR ALSO APPLIES TO ELEMENTAL DAMACE\n• TO FIRE AND CHAOS RESISTANCES\n•35% TO COLD RESISTANCE\n"),
            format!("{head}•172 TO ARMOUR\n•49 TO SPIRIT\n103% INCREASED ARMOUR\n•48% OF ARMOUR ALSO APPUES TO ELEMENTAL DAMACÉ\n•13% TO FIRE AND CHAOS RESISTANCES\n•35% TO COLD RESISTANCE\n"),
        ];
        let one = item_text_from_ocr(&raws[1], &db).unwrap();
        assert!(one.contains("\n+48% of Armour also applies to Elemental Damage\n"), "{one}");
        let text = item_text_from_ocr_passes(&raws, &db).expect("base");
        let mods: Vec<&str> = text.split("--------\n").nth(2).unwrap().lines().collect();
        assert_eq!(
            mods,
            [
                "+172 to Armour",
                "+49 to Spirit",
                "103% increased Armour",
                "+48% of Armour also applies to Elemental Damage",
                "+13% to Fire and Chaos Resistances",
                "+35% to Cold Resistance"
            ],
            "{text}"
        );
    }

    #[test]
    fn ocr_puts_back_a_lost_decimal_point() {
        let db = ModDb::load_default().unwrap();
        let raw = "GLOOM LOOP\nPRISMATIC RING\n134 LIFE REGENERATION PER SECOND\n+41% TO FIRE RESISTANCE\n";
        let text = item_text_from_ocr(raw, &db).expect("base");
        assert!(text.contains("\n13.4 Life Regeneration per second\n"), "{text}");
        assert!(text.contains("\n+41% to Fire Resistance\n"), "{text}");
        // whole-number mods are never given a point
        let raw = "GLOOM LOOP\nPRISMATIC RING\n+410% TO FIRE RESISTANCE\n";
        let text = item_text_from_ocr(raw, &db).expect("base");
        assert!(!text.contains("41.0"), "{text}");
    }

    #[test]
    fn ocr_keeps_a_mod_line_whose_value_was_lost() {
        let db = ModDb::load_default().unwrap();
        // Arkk's 1.0 boots: the life roll sat on a red mark and OCR kept only its words; "+4" read as ".4"
        let raw = "ONSLAUGHT TRACK\nTASALIAN GREAVES\nBoors: ITEM LEVEL 81\n30% INCREASED MOVEMENT SPEED\n66(56-67)% INCREASED ARMOUR\nTO MAXIMUM LIFE\n•26(24-27)% TO CHAOS RESISTANCE\n.35% TO FIRE RESISTANCE\nCOMPARE\n";
        let text = item_text_from_ocr(raw, &db).expect("base");
        assert!(text.contains("\nTO MAXIMUM LIFE\n"), "{text}");
        assert!(text.contains("\n+35% to Fire Resistance\n"), "{text}");
        assert!(!text.contains("COMPARE"), "{text}");
    }

    /// Leaving out a currency: the route goes another way (here an Exalt for the Spirit mod instead of an Ancient
    /// bone), and one that can't be left out keeps the normal route with a note.
    #[test]
    fn route_goes_around_a_left_out_currency() {
        let db = ModDb::load_default().unwrap();
        let k = Knowledge::load().unwrap();
        let p = prices();
        let cx = Ctx { db: &db, k: &k, prices: &p, lang: Lang::En, league: true };
        let text = "Item Class: Body Armours\nRarity: Rare\nX\nAustere Garb\n--------\nItem Level: 82\n--------\n+55 to Spirit\n+33% to Cold Resistance\n+25% to Chaos Resistance\n";
        let item = parse(text).unwrap();
        let uses = |r: &Recipe, n: &str| r.steps.iter().any(|s| s.uses.iter().any(|u| u == n));
        let normal = recipe_without(&item, &cx, &[], &[]).unwrap();
        let Some(bone) = ["Ancient Rib", "Ancient Collarbone", "Ancient Jawbone"].into_iter().find(|b| uses(&normal, b)) else {
            panic!("expected an Ancient bone in {:?}", normal.steps.iter().map(|s| &s.uses).collect::<Vec<_>>());
        };
        let r = recipe_without(&item, &cx, &[], &[bone.to_string()]).unwrap();
        assert!(!uses(&r, bone) && r.notes.iter().all(|n| !n.contains("No route")), "{:?}", r.steps);
        assert!(r.total_ex.unwrap() < 1e8);
        // a currency the route can't do without comes back with a note; a bone left out with it stays out
        let needed = normal
            .steps
            .iter()
            .flat_map(|s| s.uses.iter())
            .filter(|c| *c != bone)
            .find(|c| recipe_without(&item, &cx, &[], &[c.to_string()]).unwrap().notes[0].contains("No route"))
            .expect("some currency the route needs")
            .clone();
        let r = recipe_without(&item, &cx, &[], &[needed.clone(), bone.to_string()]).unwrap();
        assert!(uses(&r, &needed) && !uses(&r, bone), "{needed}: {:?}", r.steps);
        assert!(r.notes[0].contains(&needed) && !r.notes[0].contains(bone));
    }
}
