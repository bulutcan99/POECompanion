//! Rework: from the rare item in hand (usually with every slot full) to the item the player wants.
//!
//! Some mods stay, the others make way for chosen ones. Every orb can also take a mod that should stay, so this isn't a
//! fixed list of steps but a decision problem: each state (which wanted mods are on, how much junk is on each side)
//! gets the action with the lowest expected cost to the finished item, what comes after a miss included. The numbers are
//! solved exactly for the model (policy iteration), and the model is the same as the rest of the craft engine: spawn
//! weights, side omens, Craft of Exile's reveal odds.
//!
//! Simplifications, all on the careful side: Omen of Whittling is only counted while the item is as pasted (later the
//! levels of new junk aren't known), and a slot filled by a bone counts as the item's one desecrated mod for good.

use super::recipe::{essence_level, recipe, rune_for, side_omen, RecipeStep, ShopItem, EXALTS, REGALS, TRANSMUTES, WHITE_BASE_EX};
use super::{bone_for, t, Ctx};
use crate::moddb::Base;
use crate::parser::{ItemMod, ModSource, ParsedItem, Rarity};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};

const CHAOS: [(&str, u32, u32); 3] = [("Chaos Orb", 0, 0), ("Greater Chaos Orb", 35, 0), ("Perfect Chaos Orb", 50, 75)];
const SIDES: [&str; 2] = ["prefix", "suffix"];
/// The cost of an item nothing can save (a mod that can't be made again was lost). Far above any real route.
const RUINED_EX: f64 = 300_000.0;

// ---------------------------------------------------------------- what the page shows first

/// A mod on the item now.
#[derive(Debug, Clone, Serialize)]
pub struct SlotMod {
    pub text: String,
    pub affix: Option<String>,
    pub tier: Option<u32>,
    pub tiers: Option<u32>,
    pub fractured: bool,
    /// It can be made again if an orb takes it.
    pub renewable: bool,
}

/// One tier (or the only version) of a mod the item can get.
#[derive(Debug, Clone, Serialize)]
pub struct WishTier {
    pub id: String,
    pub tier: Option<u32>,
    pub text: String,
}

/// A mod the item can get.
#[derive(Debug, Clone, Serialize)]
pub struct Wish {
    pub affix: String,
    /// "normal" | "essence" | "desecrated"
    pub kind: &'static str,
    pub via: Option<String>,
    /// Best tier first.
    pub tiers: Vec<WishTier>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Slots {
    pub base: String,
    pub class: String,
    pub ilvl: u32,
    pub max_prefix: u32,
    pub max_suffix: u32,
    pub mods: Vec<SlotMod>,
    pub wishes: Vec<Wish>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Rework {
    pub base: String,
    pub class: String,
    pub ilvl: u32,
    /// The finished item's mods (for the trade search).
    pub targets: Vec<String>,
    /// The likely way through: each step's cost is what it takes until it lands, so they add up to the total.
    pub steps: Vec<RecipeStep>,
    pub total_ex: f64,
    /// Making the same item from a white base, by the same model.
    pub scratch_ex: Option<f64>,
    /// A white base is clearly the cheaper start.
    pub start_over: bool,
    /// Chance that a mod that can't be made again is lost on the way (0-1).
    pub ruin: f64,
    pub notes: Vec<String>,
    pub shopping: Vec<ShopItem>,
}

// ---------------------------------------------------------------- reading the item

/// A mod of the finished item and the ways to get it.
#[derive(Clone)]
struct Goal {
    text: String,
    side: usize,
    /// Normal mod: family and the level its tier needs.
    slam: Option<(String, u32)>,
    /// Perfect or special essence, Alloy.
    essence: Option<String>,
    desecrated: Option<&'static crate::desecrated::DesecratedMod>,
}

impl Goal {
    fn renewable(&self) -> bool {
        self.slam.is_some() || self.essence.is_some() || self.desecrated.is_some()
    }
}

struct Current {
    goal: Goal,
    source: ModSource,
    tier: Option<u32>,
    tiers: Option<u32>,
    level: Option<u32>,
    known_side: bool,
}

struct Reading<'a> {
    base_name: String,
    base: &'a Base,
    class: String,
    ilvl: u32,
    mods: Vec<Current>,
}

fn side_index(affix: &str) -> usize {
    usize::from(affix == "suffix")
}

fn first_line(s: &str) -> &str {
    s.lines().next().unwrap_or("").trim()
}

fn read<'a>(item: &ParsedItem, cx: &'a Ctx) -> Result<Reading<'a>, String> {
    let lang = cx.lang;
    let (base_name, base) = cx.db.find_base(item).ok_or_else(|| t(lang, "Base tanınmadı.", "Unknown base."))?;
    if item.corrupted || item.mirrored || item.sanctified {
        return Err(t(
            lang,
            "Bu item corrupted, mirrored ya da sanctified: artık değiştirilemez.",
            "This item is corrupted, mirrored or sanctified: it can't be changed any more.",
        ));
    }
    if item.unidentified {
        return Err(t(lang, "Önce item'ı identify et.", "Identify the item first."));
    }
    if item.rarity != Rarity::Rare {
        return Err(t(
            lang,
            "Bu araç rare item'lar için. Beyaz ya da magic bir base'ten başlıyorsan \"İstediğim item'ı yap\" aracını kullan.",
            "This tool is for rare items. To start from a white or magic base, use \"Make the item I want\".",
        ));
    }
    let ilvl = item.item_level.unwrap_or(82).max(1);
    // the recipe engine already reads every kind of mod (hybrids, essences, desecrated...)
    let targets = recipe(item, cx).map(|r| r.targets).ok_or_else(|| t(lang, "Bu item craft edilemez.", "This item can't be crafted."))?;
    let base = rune_for(cx.db, base_name, base, item, ilvl).map(|(_, b)| b).unwrap_or(base);
    let mut mods: Vec<Current> = Vec::new();
    for m in targets {
        let raw = item.explicit_mods().find(|x| first_line(&x.text) == first_line(&m.text));
        let source = raw.map(|x| x.source).unwrap_or(ModSource::Explicit);
        let as_mod = ItemMod {
            text: m.text.clone(),
            ..raw.cloned().unwrap_or(ItemMod { text: String::new(), source, affix: None, tier: None, name: None })
        };
        let info = cx.db.identify(base, Some(ilvl), &as_mod);
        let essence = matches!(m.kind, "perfect_essence" | "special_essence").then(|| m.via.clone()).flatten();
        let desecrated = (m.kind == "desecrated")
            .then(|| {
                let pool = crate::desecrated::pool(&base.tags, ilvl, &SIDES, None, &HashSet::new());
                let shape = |s: &str| crate::moddb::shape(first_line(s.split(" / ").next().unwrap_or(""))).0.to_lowercase();
                pool.into_iter().find(|d| shape(&d.text) == shape(&m.text))
            })
            .flatten();
        let affix = m
            .affix
            .clone()
            .or_else(|| raw.and_then(|x| x.affix).map(|a| if a == crate::parser::Affix::Prefix { "prefix" } else { "suffix" }.to_string()))
            .or_else(|| cx.db.guess_affix(&m.text));
        mods.push(Current {
            level: info.as_ref().map(|i| i.tier_ilvl).or(m.level),
            goal: Goal {
                side: affix.as_deref().map(side_index).unwrap_or(0),
                slam: info.as_ref().map(|i| (i.family.clone(), i.tier_ilvl)).filter(|(_, l)| *l <= ilvl),
                essence,
                desecrated,
                text: m.text,
            },
            source,
            tier: info.as_ref().map(|i| i.tier),
            tiers: info.as_ref().map(|i| i.tiers),
            known_side: affix.is_some(),
        });
    }
    // a mod of an unknown side goes where there is room
    for i in 0..mods.len() {
        if !mods[i].known_side {
            let used =
                |s: usize| mods.iter().enumerate().filter(|(j, m)| *j != i && m.goal.side == s && (m.known_side || *j < i)).count() as u32;
            mods[i].goal.side = usize::from(used(0) >= base.side_cap("prefix"));
        }
    }
    for (s, side) in SIDES.iter().enumerate() {
        if mods.iter().filter(|m| m.goal.side == s).count() as u32 > base.side_cap(side) {
            return Err(t(
                lang,
                "Modların prefix mi suffix mi olduğu bu metinden anlaşılmıyor. Oyunda item'ın üzerindeyken Ctrl+Alt+C ile kopyala ve yeniden yapıştır.",
                "This text doesn't tell which mods are prefixes and which are suffixes. In game, copy the item with Ctrl+Alt+C and paste it again.",
            ));
        }
    }
    Ok(Reading { base_name: base_name.to_string(), base, class: base.class.clone(), ilvl, mods })
}

/// The mods on the item, and every mod it can get instead.
pub fn slots(item: &ParsedItem, cx: &Ctx) -> Result<Slots, String> {
    let r = read(item, cx)?;
    Ok(Slots {
        max_prefix: r.base.side_cap("prefix"),
        max_suffix: r.base.side_cap("suffix"),
        mods: r
            .mods
            .iter()
            .map(|m| SlotMod {
                text: m.goal.text.clone(),
                affix: Some(SIDES[m.goal.side].to_string()),
                tier: m.tier,
                tiers: m.tiers,
                fractured: m.source == ModSource::Fractured,
                renewable: m.goal.renewable(),
            })
            .collect(),
        wishes: wishes(&r, cx).into_iter().map(|(w, _)| w).collect(),
        base: r.base_name,
        class: r.class,
        ilvl: r.ilvl,
    })
}

/// Everything the item can get, with the goal behind each tier.
fn wishes(r: &Reading, cx: &Ctx) -> Vec<(Wish, Vec<Goal>)> {
    let mut out = Vec::new();
    let none = HashSet::new();
    for (s, side) in SIDES.iter().enumerate() {
        for f in cx.db.open_families(r.base, r.ilvl, side, &none) {
            if f.weight == Some(0) {
                continue;
            }
            let ids = cx.db.group(r.base).mods.get(*side).and_then(|m| m.get(&f.family)).cloned().unwrap_or_default();
            let n = ids.len() as u32;
            let (mut tiers, mut goals) = (Vec::new(), Vec::new());
            for (i, id) in ids.iter().enumerate().rev() {
                let Some(d) = cx.db.mod_def(id).filter(|d| d.ilvl <= r.ilvl) else { continue };
                let text = d.text.replace(" / ", "\n");
                tiers.push(WishTier { id: format!("mod:{id}"), tier: Some(n - i as u32), text: text.clone() });
                goals.push(Goal { text, side: s, slam: Some((f.family.clone(), d.ilvl)), essence: None, desecrated: None });
            }
            if !tiers.is_empty() {
                out.push((Wish { affix: side.to_string(), kind: "normal", via: None, tiers }, goals));
            }
        }
    }
    let mut special = |name: String, text: String, affix: &str| {
        let goal = Goal { text: text.clone(), side: side_index(affix), slam: None, essence: Some(name.clone()), desecrated: None };
        let tiers = vec![WishTier { id: format!("ess:{name}"), tier: None, text }];
        out.push((Wish { affix: affix.to_string(), kind: "essence", via: Some(name), tiers }, vec![goal]));
    };
    for e in &cx.k.essences {
        for p in e.perfect.iter().filter(|p| cx.k.class_in(&r.class, &p.classes)) {
            special(format!("Perfect Essence of {}", e.name), p.text.clone(), p.affix.as_deref().unwrap_or(&e.affix));
        }
    }
    // the Abyss essence only leaves a mark for the next bone, not a mod to want
    for e in cx.k.special.iter().filter(|e| e.name != "Essence of the Abyss" && cx.k.class_in(&r.class, &e.classes)) {
        let text = e.also.as_ref().map(|a| format!("{}\n{a}", e.text)).unwrap_or_else(|| e.text.clone());
        special(e.name.clone(), text, &e.affix);
    }
    if let Some(bone) = bone_for(&r.class, cx.k) {
        for d in crate::desecrated::pool(&r.base.tags, r.ilvl, &SIDES, None, &none) {
            let text = d.text.replace(" / ", "\n");
            let goal = Goal { text: text.clone(), side: side_index(&d.affix), slam: None, essence: None, desecrated: Some(d) };
            let tiers = vec![WishTier { id: format!("des:{}", d.id), tier: None, text }];
            out.push((Wish { affix: d.affix.clone(), kind: "desecrated", via: Some(bone.to_string()), tiers }, vec![goal]));
        }
    }
    out
}

// ---------------------------------------------------------------- the model

/// `has` / `blocked`: bit per goal. Blocked: a mod of its family (a lower tier, or one that excludes it) is on the item.
/// `junk`: other mods per side. `des` / `ess`: the one desecrated / crafted mod is free (0), used (1) or a junk mod that
/// was on the item (2).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct State {
    has: u8,
    blocked: u8,
    junk: [u8; 2],
    des: u8,
    ess: u8,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Exalt { side: Option<usize>, two: bool },
    Chaos { side: Option<usize> },
    Whittle,
    Annul { side: Option<usize> },
    Light,
    Essence { goal: usize },
    Bone { side: usize },
    Restart,
}

/// Currency of an action, with how many of each.
struct Tool {
    kind: Kind,
    uses: Vec<(String, f64)>,
    cost: f64,
}

struct Action {
    tool: usize,
    /// Expected cost (a bone's until it hits).
    cost: f64,
    /// Chance of one try, where the outcomes don't show it (a bone, repeated until it hits).
    p: Option<f64>,
    out: Vec<(usize, f64)>,
}

type Outcomes = Vec<(State, f64)>;
/// Goals a bone can bring, with the share of each.
type Hits = Vec<(usize, f64)>;
/// A bone option: (tool, cost until it hits, chance of one reveal, what it brings).
type BoneWay = (usize, f64, f64, Hits);

struct Model<'a> {
    cx: &'a Ctx<'a>,
    base: &'a Base,
    base_name: &'a str,
    class: &'a str,
    ilvl: u32,
    goals: Vec<Goal>,
    all: u8,
    cap: [u8; 2],
    /// Families of fractured mods: always there.
    fixed: Vec<String>,
    /// Where the item's own junk desecrated / crafted mod sits: its side, and the goal it blocks.
    des_junk: Option<(usize, Option<usize>)>,
    ess_junk: Option<(usize, Option<usize>)>,
    exclude: &'a [String],
    unpriced: std::cell::RefCell<HashSet<String>>,
    tools: Vec<Tool>,
    tool_ids: HashMap<String, Option<usize>>,
    #[allow(clippy::type_complexity)]
    rolls: HashMap<(u8, usize, u32), (Vec<(usize, f64, f64)>, f64)>,
    bones: HashMap<(u8, usize, bool), Vec<BoneWay>>,
}

fn merge(list: impl IntoIterator<Item = (State, f64)>) -> Outcomes {
    let mut out: Outcomes = Vec::new();
    for (s, p) in list {
        if p <= 0.0 {
            continue;
        }
        match out.iter_mut().find(|x| x.0 == s) {
            Some(x) => x.1 += p,
            None => out.push((s, p)),
        }
    }
    out
}

impl Model<'_> {
    fn bits(&self, mask: u8, side: usize) -> impl Iterator<Item = usize> + '_ {
        (0..self.goals.len()).filter(move |&i| mask & (1 << i) != 0 && self.goals[i].side == side)
    }
    fn used(&self, s: &State, side: usize) -> u8 {
        self.bits(s.has | s.blocked, side).count() as u8 + s.junk[side]
    }
    fn open(&self, s: &State, side: usize) -> u8 {
        self.cap[side].saturating_sub(self.used(s, side))
    }
    /// Mods on a side the player doesn't want.
    fn bad(&self, s: &State, side: usize) -> u8 {
        self.bits(s.blocked, side).count() as u8 + s.junk[side]
    }

    /// The tool for these currencies; None when one has no price or the player won't use it.
    fn tool(&mut self, kind: Kind, uses: Vec<(String, f64)>) -> Option<usize> {
        let key = format!("{kind:?}|{uses:?}");
        if let Some(t) = self.tool_ids.get(&key) {
            return *t;
        }
        let mut cost = Some(0.0);
        for (u, n) in &uses {
            let own = if u == self.base_name { Some(self.cx.prices.ex(u).unwrap_or(WHITE_BASE_EX)) } else { self.cx.prices.ex(u) };
            if self.exclude.contains(u) {
                cost = None;
            } else if own.is_none() {
                self.unpriced.borrow_mut().insert(u.clone());
                cost = None;
            }
            cost = cost.zip(own).map(|(c, p)| c + p * n);
        }
        let id = cost.map(|cost| {
            self.tools.push(Tool { kind, uses, cost });
            self.tools.len() - 1
        });
        self.tool_ids.insert(key, id);
        id
    }

    fn one(&mut self, kind: Kind, uses: &[&str]) -> Option<usize> {
        self.tool(kind, uses.iter().map(|u| (u.to_string(), 1.0)).collect())
    }

    /// One mod rolled on a side: per missing goal the weight that hits it and the weight of its lower tiers, and the
    /// weight of everything.
    fn roll(&mut self, taken: u8, side: usize, min_lvl: u32) -> &(Vec<(usize, f64, f64)>, f64) {
        if !self.rolls.contains_key(&(taken, side, min_lvl)) {
            let mut present: HashSet<String> = self.fixed.iter().cloned().collect();
            let mut want: HashMap<String, u32> = HashMap::new();
            for (i, g) in self.goals.iter().enumerate() {
                let Some((fam, lvl)) = &g.slam else { continue };
                if taken & (1 << i) != 0 {
                    present.insert(fam.clone());
                } else if g.side == side {
                    want.insert(fam.clone(), *lvl);
                }
            }
            let w = self.cx.db.target_weights(self.base, self.ilvl, SIDES[side], &present, min_lvl, &want);
            let hits = w
                .fams
                .iter()
                .filter_map(|(f, hit, all)| {
                    let i = self.goals.iter().position(|g| g.slam.as_ref().is_some_and(|s| &s.0 == f))?;
                    Some((i, *hit, all - hit))
                })
                .collect();
            self.rolls.insert((taken, side, min_lvl), (hits, w.total));
        }
        &self.rolls[&(taken, side, min_lvl)]
    }

    /// A random mod added on the open sides (or one of them).
    fn add(&mut self, s: &State, only: Option<usize>, min_lvl: u32) -> Outcomes {
        let sides: Vec<usize> = (0..2).filter(|&x| only.is_none_or(|o| o == x) && self.open(s, x) > 0).collect();
        let rolls: Vec<_> = sides.iter().map(|&x| (x, self.roll(s.has | s.blocked, x, min_lvl).clone())).collect();
        let total: f64 = rolls.iter().map(|r| r.1 .1).sum();
        if total <= 0.0 {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (side, (hits, all)) in rolls {
            let mut rest = all;
            for (i, hit, low) in hits {
                out.push((State { has: s.has | 1 << i, ..*s }, hit / total));
                out.push((State { blocked: s.blocked | 1 << i, ..*s }, low / total));
                rest -= hit + low;
            }
            let mut n = *s;
            n.junk[side] += 1;
            out.push((n, rest.max(0.0) / total));
        }
        merge(out)
    }

    /// A random mod removed (from one side); fractured mods can't go.
    fn remove(&self, s: &State, only: Option<usize>) -> Outcomes {
        let sides: Vec<usize> = (0..2).filter(|x| only.is_none_or(|o| o == *x)).collect();
        let n: u8 = sides.iter().map(|&x| self.used(s, x)).sum();
        if n == 0 {
            return Vec::new();
        }
        let each = 1.0 / n as f64;
        let mut out = Vec::new();
        for side in sides {
            for i in self.bits(s.has, side) {
                let mut x = State { has: s.has & !(1 << i), ..*s };
                // only these mods are certain to be the desecrated / crafted one
                if self.goals[i].desecrated.is_some() {
                    x.des = 0;
                }
                if self.goals[i].essence.is_some() && self.goals[i].slam.is_none() {
                    x.ess = 0;
                }
                out.push((x, each));
            }
            for i in self.bits(s.blocked, side) {
                let mut x = State { blocked: s.blocked & !(1 << i), ..*s };
                if s.des == 2 && self.des_junk == Some((side, Some(i))) {
                    x.des = 0;
                }
                if s.ess == 2 && self.ess_junk == Some((side, Some(i))) {
                    x.ess = 0;
                }
                out.push((x, each));
            }
            let mut left = s.junk[side];
            if left == 0 {
                continue;
            }
            let mut x = *s;
            x.junk[side] -= 1;
            if s.des == 2 && self.des_junk == Some((side, None)) {
                out.push((State { des: 0, ..x }, each));
                left -= 1;
            }
            if s.ess == 2 && self.ess_junk == Some((side, None)) && left > 0 {
                out.push((State { ess: 0, ..x }, each));
                left -= 1;
            }
            out.push((x, each * left as f64));
        }
        merge(out)
    }

    fn then(&mut self, first: Outcomes, f: impl Fn(&mut Self, &State) -> Outcomes) -> Outcomes {
        let mut out = Vec::new();
        for (s, p) in first {
            for (n, q) in f(self, &s) {
                out.push((n, p * q));
            }
        }
        merge(out)
    }

    /// Everything worth doing in a state: (tool, cost, chance of one try, outcomes).
    fn actions(&mut self, s: &State) -> Vec<(usize, f64, Option<f64>, Outcomes)> {
        let mut out: Vec<(usize, f64, Option<f64>, Outcomes)> = Vec::new();
        let open = [self.open(s, 0), self.open(s, 1)];
        let bad = [self.bad(s, 0), self.bad(s, 1)];
        let used = [self.used(s, 0), self.used(s, 1)];
        let ilvl = self.ilvl;
        let both_open = open[0] > 0 && open[1] > 0;
        let sides_if = |both: bool| if both { vec![None, Some(0), Some(1)] } else { vec![None] };

        // Exalts
        if open[0] + open[1] > 0 {
            for (orb, lvl, _) in EXALTS.iter().filter(|x| ilvl >= x.2) {
                for side in sides_if(both_open) {
                    let omen = side.map(|x| side_omen("Exaltation", SIDES[x]));
                    let mut uses = vec![*orb];
                    uses.extend(omen.as_deref());
                    if let Some(id) = self.one(Kind::Exalt { side, two: false }, &uses) {
                        let o = self.add(s, side, *lvl);
                        out.push((id, self.tools[id].cost, None, o));
                    }
                    if side.map_or(open[0] + open[1], |x| open[x]) >= 2 {
                        uses.push("Omen of Greater Exaltation");
                        if let Some(id) = self.one(Kind::Exalt { side, two: true }, &uses) {
                            let first = self.add(s, side, *lvl);
                            let o = self.then(first, |m, x| m.add(x, side, *lvl));
                            out.push((id, self.tools[id].cost, None, o));
                        }
                    }
                }
            }
        }

        // taking a mod off only makes sense while a bad one is there
        for side in sides_if(used[0] > 0 && used[1] > 0) {
            if side.map_or(bad[0] + bad[1], |x| bad[x]) == 0 {
                continue;
            }
            let omen = side.map(|x| side_omen("Annulment", SIDES[x]));
            let mut uses = vec!["Orb of Annulment"];
            uses.extend(omen.as_deref());
            if let Some(id) = self.one(Kind::Annul { side }, &uses) {
                let o = self.remove(s, side);
                out.push((id, self.tools[id].cost, None, o));
            }
            for (orb, lvl, _) in CHAOS.iter().filter(|x| ilvl >= x.2) {
                let omen = side.map(|x| side_omen("Erasure", SIDES[x]));
                let mut uses = vec![*orb];
                uses.extend(omen.as_deref());
                if let Some(id) = self.one(Kind::Chaos { side }, &uses) {
                    let gone = self.remove(s, side);
                    let o = self.then(gone, |m, x| m.add(x, None, *lvl));
                    out.push((id, self.tools[id].cost, None, o));
                }
            }
        }
        if let (2, Some((side, blocks))) = (s.des, self.des_junk) {
            if let Some(id) = self.one(Kind::Light, &["Orb of Annulment", "Omen of Light"]) {
                let mut n = State { des: 0, ..*s };
                match blocks {
                    Some(i) => n.blocked &= !(1 << i),
                    None => n.junk[side] = n.junk[side].saturating_sub(1),
                }
                out.push((id, self.tools[id].cost, None, vec![(n, 1.0)]));
            }
        }

        // Perfect and special essences: a random mod goes, theirs comes
        for g in 0..self.goals.len() {
            let Some(name) = self.goals[g].essence.clone() else { continue };
            if (s.has | s.blocked) & (1 << g) != 0 || s.ess != 0 {
                continue;
            }
            let own = self.goals[g].side;
            let full = open[0] + open[1] == 0;
            // a full side has to give up a mod of its own; on a full item no omen is needed for that
            let ways: Vec<(Option<usize>, bool)> = if full {
                vec![(Some(own), false)]
            } else if open[own] == 0 {
                vec![(Some(own), true)]
            } else {
                vec![(None, false), (Some(0), true), (Some(1), true)]
            };
            for (from, with_omen) in ways {
                let omen = from.filter(|_| with_omen).map(|x| side_omen("Crystallisation", SIDES[x]));
                let mut uses = vec![name.as_str()];
                uses.extend(omen.as_deref());
                let Some(id) = self.one(Kind::Essence { goal: g }, &uses) else { continue };
                let o = self.remove(s, from).into_iter().map(|(x, p)| (State { has: x.has | 1 << g, ess: 1, ..x }, p));
                let o = merge(o);
                out.push((id, self.tools[id].cost, None, o));
            }
        }

        // Bones, repeated until an option fits: a miss is taken off again without touching the other mods
        if s.des == 0 {
            for side in 0..2 {
                if open[side] == 0 {
                    continue;
                }
                for (id, cost, p, hits) in self.bone_ways(s.has | s.blocked, side, open[1 - side] > 0) {
                    let o = hits.into_iter().map(|(g, q)| (State { has: s.has | 1 << g, des: 1, ..*s }, q));
                    out.push((id, cost, Some(p), merge(o)));
                }
            }
        }

        out.retain(|a| !a.3.is_empty());
        out
    }

    /// Bone options for a side.
    fn bone_ways(&mut self, taken: u8, side: usize, other_open: bool) -> Vec<BoneWay> {
        if let Some(w) = self.bones.get(&(taken, side, other_open)) {
            return w.clone();
        }
        let mut out = Vec::new();
        let fix = self.cx.prices.ex("Orb of Annulment").zip(self.cx.prices.ex("Omen of Light")).map(|(a, b)| a + b);
        let fix = fix.filter(|_| !self.exclude.iter().any(|e| e == "Orb of Annulment" || e == "Omen of Light"));
        if let (Some(fix), Some(b)) = (fix, bone_for(self.class, self.cx.k)) {
            let mut present: HashSet<String> = self.fixed.iter().cloned().collect();
            for (i, g) in self.goals.iter().enumerate().filter(|(i, _)| taken & (1 << i) != 0) {
                present.extend(g.slam.iter().map(|x| x.0.clone()));
                present.extend(self.goals[i].desecrated.iter().flat_map(|d| d.groups.iter().cloned()));
            }
            let name = SIDES[side];
            let exclusive = crate::desecrated::pool(&self.base.tags, self.ilvl, &[name], None, &present);
            let plain = if self.ilvl <= 64 { format!("Gnawed {b}") } else { format!("Preserved {b}") };
            let mut tries: Vec<(Vec<String>, f64, Hits)> = Vec::new();
            // normal goals among the options
            let mut bones = vec![(plain.clone(), 0)];
            if self.ilvl >= 40 && b != "Cranium" {
                bones.push((format!("Ancient {b}"), 40));
            }
            for (bone, lvl) in bones {
                let want: HashMap<String, u32> = self
                    .goals
                    .iter()
                    .enumerate()
                    .filter(|(i, g)| taken & (1 << i) == 0 && g.side == side)
                    .filter_map(|(_, g)| g.slam.clone())
                    .collect();
                let w = self.cx.db.target_weights(self.base, self.ilvl, name, &present, lvl, &want);
                if w.hit <= 0.0 {
                    continue;
                }
                let miss = if exclusive.is_empty() {
                    w.miss_without_replacement(3)
                } else {
                    crate::desecrated::EXCLUSIVE_PICKS.iter().map(|&(k, p)| p * w.miss_without_replacement(3 - k as u32)).sum()
                };
                let hits = w
                    .fams
                    .iter()
                    .filter_map(|(f, h, _)| {
                        let i = self.goals.iter().position(|g| g.slam.as_ref().is_some_and(|s| &s.0 == f))?;
                        Some((i, h / w.hit))
                    })
                    .collect();
                tries.push((vec![bone], 1.0 - miss, hits));
            }
            // a desecrated goal
            for (i, g) in self.goals.iter().enumerate() {
                let Some(d) = g.desecrated.filter(|_| g.side == side && taken & (1 << i) == 0) else { continue };
                if !exclusive.iter().any(|x| x.id == d.id) {
                    continue;
                }
                tries.push((vec![plain.clone()], crate::desecrated::exclusive_odds(1, exclusive.len()), vec![(i, 1.0)]));
                if let Some((lich, _, omen)) = crate::desecrated::LICHES.iter().find(|l| Some(l.0) == d.lich.as_deref()) {
                    if b == "Jawbone" || b == "Collarbone" {
                        let own = crate::desecrated::pool(&self.base.tags, self.ilvl, &[name], Some(lich), &present).len();
                        let p = crate::desecrated::lich_odds(1, own, exclusive.len());
                        tries.push((vec![plain.clone(), omen.to_string()], p, vec![(i, 1.0)]));
                    }
                }
            }
            for (uses, p, hits) in tries {
                for echo in [false, true] {
                    let mut u = uses.clone();
                    if other_open {
                        u.push(side_omen("Necromancy", name));
                    }
                    if echo {
                        u.push("Omen of Abyssal Echoes".into());
                    }
                    let p = if echo { 1.0 - (1.0 - p) * (1.0 - p) } else { p };
                    if p <= 0.0 {
                        continue;
                    }
                    let u: Vec<&str> = u.iter().map(|x| x.as_str()).collect();
                    if let Some(id) = self.one(Kind::Bone { side }, &u) {
                        out.push((id, (self.tools[id].cost + (1.0 - p) * fix) / p, p, hits.clone()));
                    }
                }
            }
        }
        self.bones.insert((taken, side, other_open), out.clone());
        out
    }

    /// Making the item from white bases instead, to compare: fish a goal with Transmutes (or take any mod), then a Greater Essence that gives a
    /// goal, or a Regal. Not for an item with fractured mods: a white base doesn't have them.
    fn restart_ways(&mut self) -> Vec<(usize, f64, Outcomes)> {
        let mut out = Vec::new();
        if self.fixed.is_empty() {
            let blank = State { has: 0, blocked: 0, junk: [0, 0], des: 0, ess: 0 };
            let has_ess = self.goals.iter().any(|g| g.essence.is_some());
            // (goal, essence)
            let mut essences: Vec<(usize, String)> = Vec::new();
            for (i, g) in self.goals.iter().enumerate() {
                let Some((fam, lvl)) = &g.slam else { continue };
                for e in &self.cx.k.essences {
                    for s in &e.slots {
                        let gives = s.family.as_ref().or(e.family.as_ref()) == Some(fam) && self.cx.k.class_in(self.class, &s.classes);
                        let Some(text) = s.greater.as_ref().filter(|_| gives) else { continue };
                        if essence_level(self.cx.db, self.base, fam, text).is_some_and(|l| l >= *lvl) {
                            essences.push((i, format!("Greater Essence of {}", e.name)));
                        }
                    }
                }
            }
            let base = self.base_name.to_string();
            let ilvl = self.ilvl;
            // (magic item, currency spent)
            let mut magic: Vec<(Outcomes, Vec<(String, f64)>)> = Vec::new();
            for (orb, lvl, _) in TRANSMUTES.iter().filter(|x| ilvl >= x.2) {
                let any = self.add(&blank, None, *lvl);
                if *lvl == 0 {
                    magic.push((any.clone(), vec![(base.clone(), 1.0), (orb.to_string(), 1.0)]));
                }
                for (s, p) in any.into_iter().filter(|(s, _)| s.has != 0) {
                    magic.push((vec![(s, 1.0)], vec![(base.clone(), 1.0 / p), (orb.to_string(), 1.0 / p)]));
                }
            }
            for (state, uses) in magic {
                for (i, name) in &essences {
                    let bit = 1u8 << i;
                    if state.iter().any(|(s, p)| *p > 0.999 && s.has & bit != 0) {
                        continue;
                    }
                    let mut u = uses.clone();
                    u.push((name.clone(), 1.0));
                    let o = state.iter().map(|(s, p)| {
                        let ess = u8::from(has_ess);
                        (State { has: s.has | bit, blocked: s.blocked & !bit, ess, ..*s }, *p)
                    });
                    let o = merge(o);
                    if let Some(id) = self.tool(Kind::Restart, u) {
                        out.push((id, self.tools[id].cost, o));
                    }
                }
                for (orb, lvl, _) in REGALS.iter().filter(|x| ilvl >= x.2) {
                    let mut u = uses.clone();
                    u.push((orb.to_string(), 1.0));
                    if let Some(id) = self.tool(Kind::Restart, u) {
                        let o = self.then(state.clone(), |m, x| m.add(x, None, *lvl));
                        out.push((id, self.tools[id].cost, o));
                    }
                }
            }
        }
        out
    }
}

// ---------------------------------------------------------------- the solver

/// Every state that can come up, node 0 the item as pasted.
struct Graph {
    states: Vec<State>,
    acts: Vec<Vec<Action>>,
    /// Ways to a rare item on a white base: (cost, the item that comes out).
    white: Vec<(f64, Vec<(usize, f64)>)>,
}

struct Solved {
    v: Vec<f64>,
    /// Chosen action per node; None: finished, or nothing left to do.
    policy: Vec<Option<usize>>,
}

impl Graph {
    fn done(&self, all: u8, i: usize) -> bool {
        self.states[i].has & all == all
    }

    /// x = c + P x for the chosen actions (BiCGSTAB with a Gauss-Seidel sweep as preconditioner): plain iteration would
    /// need as many rounds as the rarest mod needs tries.
    fn solve(&self, policy: &[Option<usize>], c: &[f64], x: &mut [f64]) {
        let n = c.len();
        let row = |i: usize| policy[i].map(|a| self.acts[i][a].out.as_slice()).unwrap_or(&[]);
        let mul = |x: &[f64]| -> Vec<f64> { (0..n).map(|i| x[i] - row(i).iter().map(|(j, p)| p * x[*j]).sum::<f64>()).collect() };
        let pre = |r: &[f64]| -> Vec<f64> {
            let mut z = vec![0.0; n];
            for i in (0..n).rev() {
                let (mut sum, mut diag) = (r[i], 1.0);
                for (j, p) in row(i) {
                    match j.cmp(&i) {
                        std::cmp::Ordering::Greater => sum += p * z[*j],
                        std::cmp::Ordering::Equal => diag -= p,
                        std::cmp::Ordering::Less => {}
                    }
                }
                z[i] = sum / diag.max(1e-12);
            }
            z
        };
        let dot = |a: &[f64], b: &[f64]| -> f64 { a.iter().zip(b).map(|(x, y)| x * y).sum() };
        let goal = 1e-11 * dot(c, c).sqrt().max(1e-9);
        for _ in 0..20 {
            let mut r: Vec<f64> = mul(x).iter().zip(c).map(|(a, b)| b - a).collect();
            if dot(&r, &r).sqrt() <= goal {
                return;
            }
            let r0 = r.clone();
            let (mut rho, mut alpha, mut omega) = (1.0, 1.0, 1.0);
            let (mut v, mut p) = (vec![0.0; n], vec![0.0; n]);
            for _ in 0..400 {
                let rho1 = dot(&r0, &r);
                if rho1.abs() < 1e-300 || omega == 0.0 {
                    break;
                }
                let beta = rho1 / rho * alpha / omega;
                rho = rho1;
                for i in 0..n {
                    p[i] = r[i] + beta * (p[i] - omega * v[i]);
                }
                let y = pre(&p);
                v = mul(&y);
                let d = dot(&r0, &v);
                if d == 0.0 {
                    break;
                }
                alpha = rho / d;
                let s: Vec<f64> = r.iter().zip(&v).map(|(r, v)| r - alpha * v).collect();
                let z = pre(&s);
                let tt = mul(&z);
                let td = dot(&tt, &tt);
                omega = if td > 0.0 { dot(&tt, &s) / td } else { 0.0 };
                for i in 0..n {
                    x[i] += alpha * y[i] + omega * z[i];
                    r[i] = s[i] - omega * tt[i];
                }
                if dot(&r, &r).sqrt() <= goal {
                    break;
                }
            }
        }
    }

    fn best(&self, all: u8) -> Solved {
        let n = self.states.len();
        let mut policy: Vec<Option<usize>> = vec![None; n];
        let mut v: Vec<f64> = (0..n).map(|i| if self.done(all, i) { 0.0 } else { RUINED_EX }).collect();
        for _ in 0..200 {
            let mut changed = false;
            for i in (0..n).filter(|&i| !self.done(all, i)) {
                let mut best = v[i] - 1e-7 * v[i].max(1.0);
                for (a, act) in self.acts[i].iter().enumerate() {
                    let q = act.cost + act.out.iter().map(|(j, p)| p * v[*j]).sum::<f64>();
                    if q < best && policy[i] != Some(a) {
                        best = q;
                        policy[i] = Some(a);
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
            let c: Vec<f64> = (0..n)
                .map(|i| match policy[i] {
                    Some(a) => self.acts[i][a].cost,
                    None if self.done(all, i) => 0.0,
                    None => RUINED_EX,
                })
                .collect();
            self.solve(&policy, &c, &mut v);
        }
        Solved { v, policy }
    }
}

// ---------------------------------------------------------------- the route

/// The cheapest way from the item to one that keeps the mods `keep` (indexes of [Slots::mods]) and has the `want`
/// ones ([WishTier::id]). Slots left over may hold anything.
pub fn route(item: &ParsedItem, cx: &Ctx, keep: &[usize], want: &[String], exclude: &[String]) -> Result<Rework, String> {
    let lang = cx.lang;
    let r = read(item, cx)?;
    let mut wanted: Vec<Goal> = Vec::new();
    if !want.is_empty() {
        let all = wishes(&r, cx);
        for id in want {
            let g = all.iter().find_map(|(w, g)| w.tiers.iter().position(|t| &t.id == id).map(|i| g[i].clone()));
            wanted.push(g.ok_or_else(|| t(lang, "Seçilen mod bu item'a gelemez.", "The chosen mod can't roll on this item."))?);
        }
    }
    if wanted.is_empty() {
        return Err(t(lang, "Önce item'a gelmesini istediğin en az bir mod seç.", "Choose at least one mod you want on the item first."));
    }
    let kept: Vec<&Current> =
        r.mods.iter().enumerate().filter(|(i, m)| keep.contains(i) || m.source == ModSource::Fractured).map(|x| x.1).collect();

    // what can't be together
    let cap = [r.base.side_cap("prefix"), r.base.side_cap("suffix")];
    let everyone: Vec<&Goal> = kept.iter().map(|m| &m.goal).chain(&wanted).collect();
    for (s, side) in SIDES.iter().enumerate() {
        let n = everyone.iter().filter(|g| g.side == s).count() as u32;
        if n > cap[s] {
            return Err(t(
                lang,
                &format!("{n} {side} seçtin, bu item en fazla {} {side} alır. Kalan {side} modlarından birini bırak.", cap[s]),
                &format!("You chose {n} {side}es, but this item holds {} at most. Let go of one of the {side}es you keep.", cap[s]),
            ));
        }
    }
    let clash = |a: &Goal, b: &Goal| match (&a.slam, &b.slam) {
        (Some((x, _)), Some((y, _))) => x == y || cx.db.excludes(r.base, x, y),
        _ => false,
    };
    for (i, a) in everyone.iter().enumerate() {
        if let Some(b) = everyone[..i].iter().find(|b| clash(a, b)) {
            let (a, b) = (first_line(&a.text), first_line(&b.text));
            return Err(t(
                lang,
                &format!("\"{a}\" ile \"{b}\" aynı item'da olamaz (aynı mod grubu). Birini bırak."),
                &format!("\"{a}\" and \"{b}\" can't be on one item (same mod group). Let go of one of them."),
            ));
        }
    }
    let crafted = kept.iter().filter(|m| m.source == ModSource::Crafted || (m.goal.essence.is_some() && m.goal.slam.is_none())).count();
    if crafted + wanted.iter().filter(|g| g.essence.is_some()).count() > 1 {
        return Err(t(
            lang,
            "Bir item'da yalnızca bir crafted (essence) mod olur. Birini bırak.",
            "An item holds only one crafted (essence) mod. Let go of one.",
        ));
    }
    let desecrated = kept.iter().filter(|m| m.source == ModSource::Desecrated || m.goal.desecrated.is_some()).count();
    if desecrated + wanted.iter().filter(|g| g.desecrated.is_some()).count() > 1 {
        return Err(t(
            lang,
            "Bir item'a normal yoldan yalnızca bir desecrated mod eklenir. Birini bırak.",
            "An item takes only one desecrated mod the normal way. Let go of one.",
        ));
    }

    // the start state
    let fixed: Vec<&Current> = kept.iter().copied().filter(|m| m.source == ModSource::Fractured).collect();
    let mut goals: Vec<Goal> = kept.iter().filter(|m| m.source != ModSource::Fractured).map(|m| m.goal.clone()).collect();
    let have = goals.len();
    goals.extend(wanted);
    let mut start =
        State { has: ((1u16 << have) - 1) as u8, blocked: 0, junk: [0, 0], des: u8::from(desecrated > 0), ess: u8::from(crafted > 0) };
    let (mut des_junk, mut ess_junk) = (None, None);
    let leaving: Vec<&Current> =
        r.mods.iter().enumerate().filter(|(i, m)| !keep.contains(i) && m.source != ModSource::Fractured).map(|x| x.1).collect();
    for m in &leaving {
        let s = m.goal.side;
        let blocks = (have..goals.len()).find(|&i| start.blocked & (1 << i) == 0 && goals[i].side == s && clash(&m.goal, &goals[i]));
        match blocks {
            Some(i) => start.blocked |= 1 << i,
            None => start.junk[s] += 1,
        }
        if m.source == ModSource::Desecrated || m.goal.desecrated.is_some() {
            des_junk = Some((s, blocks));
            start.des = 2;
        }
        if m.source == ModSource::Crafted || (m.goal.essence.is_some() && m.goal.slam.is_none()) {
            ess_junk = Some((s, blocks));
            start.ess = 2;
        }
    }
    // the crafted slot only matters when an essence is to go on
    if !goals.iter().any(|g| g.essence.is_some()) {
        start.ess = 0;
        ess_junk = None;
    }
    let all = ((1u16 << goals.len()) - 1) as u8;
    let mut m = Model {
        cx,
        base: r.base,
        base_name: &r.base_name,
        class: &r.class,
        ilvl: r.ilvl,
        all,
        cap: [0, 1].map(|s| (cap[s] as u8).saturating_sub(fixed.iter().filter(|m| m.goal.side == s).count() as u8)),
        fixed: fixed.iter().filter_map(|m| m.goal.slam.as_ref().map(|x| x.0.clone())).collect(),
        goals,
        des_junk,
        ess_junk,
        exclude,
        unpriced: Default::default(),
        tools: Vec::new(),
        tool_ids: HashMap::new(),
        rolls: HashMap::new(),
        bones: HashMap::new(),
    };
    let g = explore(&mut m, start, &r, &leaving);
    let s = g.best(all);
    build(&m, &g, &s, &r, kept.len())
}

/// Omen of Whittling takes the mod of the lowest level: known only for the item as pasted.
fn whittle(m: &mut Model, start: &State, r: &Reading, leaving: &[&Current]) -> Vec<(usize, f64, Outcomes)> {
    let loose: Vec<&Current> = r.mods.iter().filter(|x| x.source != ModSource::Fractured).collect();
    let Some(low) = loose.iter().map(|x| x.level).collect::<Option<Vec<u32>>>().and_then(|l| l.into_iter().min()) else {
        return Vec::new();
    };
    let lowest: Vec<&&Current> = loose.iter().filter(|x| x.level == Some(low)).collect();
    // only when a mod that should go is certain to go
    if !lowest.iter().all(|x| leaving.iter().any(|l| std::ptr::eq(*l, **x))) {
        return Vec::new();
    }
    let each = 1.0 / lowest.len() as f64;
    let gone = lowest.iter().map(|x| {
        let s = x.goal.side;
        let mut n = *start;
        let here = |j: Option<(usize, Option<usize>)>, own: bool| own && j.is_some();
        let des = x.source == ModSource::Desecrated || x.goal.desecrated.is_some();
        let ess = x.source == ModSource::Crafted || (x.goal.essence.is_some() && x.goal.slam.is_none());
        let blocks = (0..m.goals.len()).find(|&i| {
            start.blocked & (1 << i) != 0
                && m.goals[i].side == s
                && match (&m.goals[i].slam, &x.goal.slam) {
                    (Some((a, _)), Some((b, _))) => a == b || m.cx.db.excludes(m.base, a, b),
                    _ => false,
                }
        });
        match blocks {
            Some(i) => n.blocked &= !(1 << i),
            None => n.junk[s] = n.junk[s].saturating_sub(1),
        }
        if here(m.des_junk, des) {
            n.des = 0;
        }
        if here(m.ess_junk, ess) {
            n.ess = 0;
        }
        (n, each)
    });
    let gone = merge(gone);
    let mut out = Vec::new();
    for (orb, lvl, _) in CHAOS.iter().filter(|x| r.ilvl >= x.2) {
        if let Some(id) = m.one(Kind::Whittle, &[orb, "Omen of Whittling"]) {
            let o = m.then(gone.clone(), |m, x| m.add(x, None, *lvl));
            out.push((id, m.tools[id].cost, o));
        }
    }
    out
}

fn explore(m: &mut Model, start: State, r: &Reading, leaving: &[&Current]) -> Graph {
    fn node(g: &mut Graph, ids: &mut HashMap<State, usize>, s: State) -> usize {
        *ids.entry(s).or_insert_with(|| {
            g.states.push(s);
            g.states.len() - 1
        })
    }
    // node 0 is the item as pasted: only there Omen of Whittling is known
    let mut g = Graph { states: vec![start], acts: Vec::new(), white: Vec::new() };
    let mut ids: HashMap<State, usize> = HashMap::new();
    for (_, cost, o) in m.restart_ways() {
        let out = o.into_iter().map(|(n, q)| (node(&mut g, &mut ids, n), q)).collect();
        g.white.push((cost, out));
    }
    let mut i = 0;
    while i < g.states.len() {
        let s = g.states[i];
        let mut acts = Vec::new();
        if s.has & m.all != m.all {
            let mut list = m.actions(&s);
            if i == 0 {
                list.extend(whittle(m, &start, r, leaving).into_iter().map(|(id, c, o)| (id, c, None, o)));
            }
            for (tool, cost, p, o) in list {
                debug_assert!((o.iter().map(|x| x.1).sum::<f64>() - 1.0).abs() < 1e-6, "{:?} {o:?}", m.tools[tool].kind);
                let out = o.into_iter().map(|(n, q)| (node(&mut g, &mut ids, n), q)).collect();
                acts.push(Action { tool, cost, p, out });
            }
        }
        g.acts.push(acts);
        i += 1;
    }
    g
}

fn build(m: &Model, g: &Graph, s: &Solved, r: &Reading, n_kept: usize) -> Result<Rework, String> {
    let lang = m.cx.lang;
    let n = g.states.len();
    // chance of ending with an item nothing can save
    let lost: Vec<f64> = (0..n).map(|i| f64::from(s.policy[i].is_none() && !g.done(m.all, i))).collect();
    let mut ruin = vec![0.0; n];
    if lost.iter().any(|x| *x > 0.0) {
        g.solve(&s.policy, &lost, &mut ruin);
    }
    let ruin = ruin[0].clamp(0.0, 1.0);
    if s.policy[0].is_none() || ruin > 0.99 {
        let missing = m.unpriced.borrow();
        let why = if missing.is_empty() {
            String::new()
        } else {
            let mut v: Vec<&str> = missing.iter().map(|x| x.as_str()).collect();
            v.sort();
            v.truncate(6);
            t(
                lang,
                &format!(" Fiyatı bilinmediği için sayılmayanlar: {}.", v.join(", ")),
                &format!(" Left out because their price is unknown: {}.", v.join(", ")),
            )
        };
        return Err(t(lang, "Bu hale getiren bir rota bulunamadı: seçtiğin modlardan biri bu item'a craft ile gelmiyor ya da gereken currency listeden çıkarılmış.", "No route gets there: one of the mods you chose can't be crafted onto this item, or the currency it needs is on your skip list.") + &why);
    }
    // the cost without the price put on a ruined item
    let cost_at = |i: usize| s.v[i];
    let total = (s.v[0] - RUINED_EX * ruin).max(0.0);

    // the likely way through: always on to the most likely outcome that brings the item closer
    let mut steps: Vec<RecipeStep> = Vec::new();
    let mut i = 0;
    while let Some(a) = s.policy[i] {
        let act = &g.acts[i][a];
        let here = cost_at(i);
        let better = |j: usize| cost_at(j) < here - 1e-9 * here.max(1.0);
        // a hit brings the item closer and takes nothing the player keeps (unless every way forward does)
        let whole = |j: usize| g.states[i].has & !g.states[j].has == 0;
        let clean = act.out.iter().any(|o| better(o.0) && whole(o.0));
        let hit = |j: usize| better(j) && (whole(j) || !clean);
        let Some(next) = act.out.iter().filter(|o| hit(o.0)).max_by(|x, y| x.1.total_cmp(&y.1)).map(|o| o.0) else { break };
        steps.push(describe(m, g, s, i, act, next, hit));
        i = next;
        if steps.len() > 40 {
            break;
        }
    }
    // a ruined item's price is spread over the steps that risk it: leave it out there too
    let sum: f64 = steps.iter().filter_map(|x| x.expected_ex).sum();
    if ruin > 0.0 && sum > 0.0 {
        for x in &mut steps {
            x.expected_ex = x.expected_ex.map(|e| e * total / sum);
        }
    }

    // what it uses up on average
    let mut need: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let mut reached = vec![false; n];
    let mut todo = vec![0];
    while let Some(i) = todo.pop() {
        if std::mem::replace(&mut reached[i], true) {
            continue;
        }
        let Some(a) = s.policy[i] else { continue };
        let act = &g.acts[i][a];
        let tries = act.p.map(|p| 1.0 / p).unwrap_or(1.0);
        for (u, q) in &m.tools[act.tool].uses {
            need.entry(u.clone()).or_insert_with(|| vec![0.0; n])[i] += q * tries;
        }
        if act.p.is_some() && tries > 1.0 {
            for u in ["Orb of Annulment", "Omen of Light"] {
                need.entry(u.to_string()).or_insert_with(|| vec![0.0; n])[i] += tries - 1.0;
            }
        }
        todo.extend(act.out.iter().map(|o| o.0));
    }
    let mut shopping: Vec<ShopItem> = need
        .into_iter()
        .map(|(item, c)| {
            let mut x = vec![0.0; n];
            g.solve(&s.policy, &c, &mut x);
            ShopItem { unit_ex: m.cx.prices.ex(&item), item, qty: (x[0] * 10.0).round() / 10.0 }
        })
        .filter(|x| x.qty > 0.0)
        .collect();
    let worth = |x: &ShopItem| x.qty * x.unit_ex.unwrap_or(0.0);
    shopping.sort_by(|a, b| worth(b).total_cmp(&worth(a)));

    let scratch = g.white.iter().map(|(c, o)| c + o.iter().map(|(j, p)| p * s.v[*j]).sum::<f64>()).min_by(|a, b| a.total_cmp(b));
    let scratch = scratch.filter(|x| *x < RUINED_EX / 2.0);
    let start_over = scratch.is_some_and(|x| x < 0.9 * total);

    let mut notes = Vec::new();
    let fragile: Vec<&str> = m.goals.iter().take(n_kept).filter(|g| !g.renewable()).map(|g| first_line(&g.text)).collect();
    if !fragile.is_empty() {
        let list = fragile.join("\", \"");
        notes.push(t(
            lang,
            &format!("\"{list}\" bir kez silinirse bu yollarla geri gelmez; rota onu riske atmamaya çalışır."),
            &format!("\"{list}\" can't be made again once it is gone; the route avoids putting it at risk."),
        ));
    }
    notes.push(t(
        lang,
        "Her adımdan sonra item'ı yeniden kopyalayıp yapıştır: rota yeni duruma göre baştan hesaplanır.",
        "After each step copy the item again and paste it: the route is worked out anew for what you have.",
    ));
    notes.push(t(
        lang,
        "Maliyet ortalamadır: kaçan denemeler ve yanlışlıkla silinen iyi modları geri getirmek dahil. Şansın iyiyse çok daha ucuza, kötüyse birkaç katına çıkar.",
        "The cost is an average, with misses and winning back good mods that got removed included. With luck it costs far less, with bad luck several times more.",
    ));
    notes.push(t(
        lang,
        "Modlar oyun ağırlıklarıyla hesaplanır; seçtiğin tier ya da daha iyisi hedef sayılır. Omen of Whittling yalnızca item'ın şu anki hali için hesaba katılır.",
        "Mods follow the game's spawn weights; the tier you chose or a better one counts as a hit. Omen of Whittling is only counted for the item as it is now.",
    ));
    let missing = m.unpriced.borrow();
    if !missing.is_empty() {
        let mut v: Vec<&str> = missing.iter().map(|x| x.as_str()).collect();
        v.sort();
        let list = v.join(", ");
        notes.push(t(
            lang,
            &format!("Fiyatı bilinmediği için hesaba katılmayanlar: {list}."),
            &format!("Left out because their price is unknown: {list}."),
        ));
    }
    let fixed = r.mods.iter().filter(|x| x.source == ModSource::Fractured).map(|x| x.goal.text.clone());
    Ok(Rework {
        base: r.base_name.clone(),
        class: r.class.clone(),
        ilvl: r.ilvl,
        targets: fixed.chain(m.goals.iter().map(|g| g.text.clone())).collect(),
        steps,
        total_ex: total,
        scratch_ex: scratch,
        start_over,
        ruin,
        notes,
        shopping,
    })
}

fn tool_name(tool: &Tool) -> String {
    tool.uses.iter().map(|u| u.0.as_str()).collect::<Vec<_>>().join(" + ")
}

fn describe(m: &Model, g: &Graph, s: &Solved, at: usize, act: &Action, next: usize, hit: impl Fn(usize) -> bool) -> RecipeStep {
    let lang = m.cx.lang;
    let tool = &m.tools[act.tool];
    let here = g.states[at];
    let quote = |mask: u8| -> String {
        let v: Vec<String> =
            (0..m.goals.len()).filter(|i| mask & (1 << i) != 0).map(|i| format!("\"{}\"", first_line(&m.goals[i].text))).collect();
        v.join(", ")
    };
    let gained = act.out.iter().filter(|o| o.1 > 0.0).fold(0, |a, o| a | (g.states[o.0].has & !here.has));
    let p_gain: f64 = act.out.iter().filter(|o| g.states[o.0].has & !here.has != 0).map(|o| o.1).sum();
    let p_loss: f64 = act.out.iter().filter(|o| here.has & !g.states[o.0].has != 0).map(|o| o.1).sum();
    let side = |x: Option<usize>| x.map(|x| SIDES[x]);
    let what = match tool.kind {
        Kind::Exalt { side: x, two } => {
            let n = if two { 2 } else { 1 };
            match side(x) {
                Some(x) => t(lang, &format!("{x} tarafına {n} rastgele mod ekler."), &format!("Adds {n} random {x} mod(s).")),
                None => t(lang, &format!("Boş yere {n} rastgele mod ekler."), &format!("Adds {n} random mod(s) in the open slots.")),
            }
        }
        Kind::Chaos { side: x } => match side(x) {
            Some(x) => t(
                lang,
                &format!("Rastgele bir {x} siler, yerine rastgele bir mod ekler."),
                &format!("Removes a random {x} and adds a random mod."),
            ),
            None => t(lang, "Rastgele bir modu siler, yerine rastgele bir mod ekler.", "Removes a random mod and adds a random one."),
        },
        Kind::Whittle => t(
            lang,
            "En düşük seviyeli modu siler (bu item'da istemediğin bir mod), yerine rastgele bir mod ekler.",
            "Removes the lowest-level mod (on this item, one you don't want) and adds a random one.",
        ),
        Kind::Annul { side: x } => match side(x) {
            Some(x) => t(lang, &format!("Rastgele bir {x} siler."), &format!("Removes a random {x}.")),
            None => t(lang, "Rastgele bir modu siler.", "Removes a random mod."),
        },
        Kind::Light => t(lang, "Yalnızca desecrated modu siler.", "Removes only the desecrated mod."),
        Kind::Essence { goal } => {
            let x = first_line(&m.goals[goal].text);
            t(
                lang,
                &format!("Rastgele bir modu siler ve garanti ekler: \"{x}\"."),
                &format!("Removes a random mod and guarantees \"{x}\"."),
            )
        }
        Kind::Bone { side: x } => {
            let (x, list, p) = (SIDES[x], quote(gained), act.p.unwrap_or(1.0) * 100.0);
            t(
                lang,
                &format!("Boş {x} slotuna gizli bir mod ekler; Well of Souls'ta 3 seçenekten hedefi seç: {list}. Bir denemede çıkma şansı ~%{p:.0}."),
                &format!("Adds a hidden mod in the open {x} slot; at the Well of Souls pick the target among 3 options: {list}. Chance per try ~{p:.0}%."),
            )
        }
        // never a step of a route
        Kind::Restart => String::new(),
    };
    let mut detail = what;
    if act.p.is_none() && p_gain > 0.0 && !matches!(tool.kind, Kind::Essence { .. }) {
        let (list, p) = (quote(gained), p_gain * 100.0);
        let p = if p < 1.0 { format!("{p:.2}") } else { format!("{p:.1}") };
        detail +=
            &t(lang, &format!(" İstediğin bir modun gelme şansı ~%{p}: {list}."), &format!(" Chance of a mod you want ~{p}%: {list}."));
    }
    if p_loss > 0.0 {
        let p = p_loss * 100.0;
        detail += &t(
            lang,
            &format!(" Kalmasını istediğin bir modu götürme riski ~%{p:.0}."),
            &format!(" Risk of taking a mod you want to keep ~{p:.0}%."),
        );
    }
    let p = act.p.unwrap_or_else(|| act.out.iter().filter(|o| hit(o.0)).map(|o| o.1).sum::<f64>().min(1.0));
    // the most likely setback, and what to do then
    let miss = act.out.iter().filter(|o| !hit(o.0)).max_by(|a, b| a.1.total_cmp(&b.1)).map(|o| o.0);
    let on_miss = if act.p.is_some_and(|p| p < 1.0) {
        Some(t(
            lang,
            "Orb of Annulment + Omen of Light yalnızca desecrated modu siler; sonra yeni kemik (maliyete dahil).",
            "Orb of Annulment + Omen of Light removes only the desecrated mod; then another bone (included in the cost).",
        ))
    } else {
        miss.and_then(|j| s.policy[j].map(|a| (j, a))).map(|(j, a)| {
            let again = &g.acts[j][a];
            if again.tool == act.tool {
                t(lang, "aynısını tekrarla.", "repeat the same.")
            } else {
                let name = tool_name(&m.tools[again.tool]);
                t(lang, &format!("sıradaki en ucuz hamle: {name}."), &format!("the cheapest next move: {name}."))
            }
        })
    };
    RecipeStep {
        title: tool_name(tool),
        detail,
        uses: tool.uses.iter().map(|u| u.0.clone()).collect(),
        adds: (0..m.goals.len()).filter(|i| g.states[next].has & !here.has & (1 << i) != 0).map(|i| m.goals[i].text.clone()).collect(),
        p: Some(p),
        tries: None,
        cost_ex: Some(tool.cost),
        expected_ex: Some(s.v[at] - s.v[next]),
        on_miss,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::craft::{recipe::test_prices, Knowledge, Lang};
    use crate::moddb::ModDb;
    use crate::parser::parse;
    use crate::prices::PriceDb;

    /// Boots with every slot full: movement speed, life and fire resistance are good, the rest isn't.
    const BOOTS: &str = "Item Class: Boots\nRarity: Rare\nGale Track\nSandsworn Sandals\n--------\nItem Level: 82\n--------\n30% increased Movement Speed\n+88 to maximum Mana\n+20 to maximum Energy Shield\n+41% to Fire Resistance\n+9 to Intelligence\n+10% to Lightning Resistance\n";

    struct Fx {
        db: ModDb,
        k: Knowledge,
        p: PriceDb,
    }
    fn fx() -> Fx {
        let mut p = test_prices();
        for (n, v) in [
            ("Chaos Orb", 5.0),
            ("Greater Chaos Orb", 20.0),
            ("Omen of Whittling", 300.0),
            ("Omen of Sinistral Erasure", 15.0),
            ("Omen of Dextral Erasure", 15.0),
        ] {
            p.insert(n, "Currency", v);
        }
        Fx { db: ModDb::load_default().unwrap(), k: Knowledge::load().unwrap(), p }
    }
    impl Fx {
        fn cx(&self) -> Ctx<'_> {
            Ctx { db: &self.db, k: &self.k, prices: &self.p, lang: Lang::En, league: true }
        }
    }

    fn index(s: &Slots, text: &str) -> usize {
        s.mods.iter().position(|m| m.text.contains(text)).unwrap_or_else(|| panic!("{text} in {:?}", s.mods))
    }
    fn wish(s: &Slots, text: &str, tier: u32) -> String {
        s.wishes
            .iter()
            .filter(|w| w.kind == "normal")
            .flat_map(|w| &w.tiers)
            .find(|t| t.text.contains(text) && !t.text.contains('\n') && t.tier == Some(tier))
            .unwrap_or_else(|| panic!("{text} T{tier}"))
            .id
            .clone()
    }

    #[test]
    fn a_full_item_shows_its_mods_and_what_can_replace_them() {
        let f = fx();
        let s = slots(&parse(BOOTS).unwrap(), &f.cx()).unwrap();
        assert_eq!(s.mods.len(), 6);
        assert_eq!(s.mods.iter().filter(|m| m.affix.as_deref() == Some("prefix")).count(), 3);
        assert!(s.mods.iter().all(|m| m.renewable), "{:?}", s.mods);
        assert!(s.wishes.iter().all(|w| !w.tiers[0].text.contains("Mark of the Abyssal")));
        assert!(s.wishes.iter().any(|w| w.kind == "desecrated") && s.wishes.iter().any(|w| w.kind == "essence"));
        // tiers are listed best first
        let cold = s.wishes.iter().find(|w| w.kind == "normal" && w.tiers[0].text.contains("Cold Resistance")).unwrap();
        assert!(cold.tiers[0].tier < cold.tiers[1].tier);
    }

    #[test]
    fn a_route_costs_what_playing_it_out_costs() {
        let f = fx();
        let cx = f.cx();
        let item = parse(BOOTS).unwrap();
        let s = slots(&item, &cx).unwrap();
        let keep = [index(&s, "Movement"), index(&s, "Fire")];
        let want = [wish(&s, "to Cold Resistance", 4), wish(&s, "to maximum Life", 6)];
        let r = route(&item, &cx, &keep, &want, &[]).unwrap();
        assert!(r.total_ex > 0.0 && !r.steps.is_empty(), "{r:?}");
        assert!(r.ruin < 1e-6, "every kept mod can be made again");
        // the steps add up to the total, and so does the shopping list
        let sum: f64 = r.steps.iter().filter_map(|x| x.expected_ex).sum();
        assert!((sum - r.total_ex).abs() < 1e-3 * r.total_ex, "{sum} {}", r.total_ex);
        let shop: f64 = r.shopping.iter().map(|x| x.qty * x.unit_ex.unwrap_or(WHITE_BASE_EX)).sum();
        assert!((shop - r.total_ex).abs() < 0.1 * r.total_ex, "{shop} {}", r.total_ex);
        // the same item from a white base, to compare
        assert!(r.scratch_ex.is_some_and(|x| x > 0.0), "{r:?}");
    }

    /// A small xorshift generator: the test needs no crate and always runs the same.
    fn random(seed: &mut u64) -> f64 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        (*seed >> 11) as f64 / (1u64 << 53) as f64
    }

    #[test]
    fn the_solver_agrees_with_dice() {
        // slam (cost 1, 20%) or clean a miss (cost 2) and slam again: 1/p + 2 (1-p)/p = 13
        let s = |has, junk| State { has, blocked: 0, junk: [junk, 0], des: 0, ess: 0 };
        let act = |cost, out| Action { tool: 0, cost, p: None, out };
        let g = Graph {
            states: vec![s(0, 0), s(1, 0), s(0, 1)],
            acts: vec![vec![act(1.0, vec![(1, 0.2), (2, 0.8)]), act(50.0, vec![(1, 1.0)])], vec![], vec![act(2.0, vec![(0, 1.0)])]],
            white: vec![],
        };
        let r = g.best(1);
        assert!((r.v[0] - 13.0).abs() < 1e-6, "{:?}", r.v);
        let mut seed = 7;
        let mut spent = 0.0;
        for _ in 0..20_000 {
            let mut i = 0;
            while let Some(a) = r.policy[i] {
                let a = &g.acts[i][a];
                spent += a.cost;
                let x = random(&mut seed);
                let sum = |k: usize| a.out[..=k].iter().map(|o| o.1).sum::<f64>();
                i = a.out[(0..a.out.len()).find(|&k| x < sum(k)).unwrap_or(a.out.len() - 1)].0;
            }
        }
        assert!((spent / 20_000.0 - 13.0).abs() < 0.4, "{}", spent / 20_000.0);
    }

    #[test]
    fn a_better_tier_needs_the_old_one_gone_first() {
        let f = fx();
        let cx = f.cx();
        let item = parse(BOOTS).unwrap();
        let s = slots(&item, &cx).unwrap();
        // every other mod stays, the low lightning resistance becomes a better one: nothing can be slammed before it goes
        let low = index(&s, "Lightning");
        let keep: Vec<usize> = (0..6).filter(|i| *i != low).collect();
        let r = route(&item, &cx, &keep, &[wish(&s, "to Lightning Resistance", 4)], &[]).unwrap();
        assert!(!r.steps[0].title.starts_with("Exalted"), "{:?}", r.steps[0]);
        // the lowest tier wanted costs less than a high one
        let high = route(&item, &cx, &keep, &[wish(&s, "to Lightning Resistance", 2)], &[]).unwrap();
        assert!(high.total_ex > r.total_ex);
    }

    #[test]
    fn impossible_wishes_are_explained() {
        let f = fx();
        let cx = f.cx();
        let item = parse(BOOTS).unwrap();
        let s = slots(&item, &cx).unwrap();
        let cold = wish(&s, "to Cold Resistance", 4);
        // four suffixes
        assert!(route(&item, &cx, &[0, 1, 2, 3, 4, 5], std::slice::from_ref(&cold), &[]).unwrap_err().contains("suffix"));
        // the same family twice
        let keep = [index(&s, "Fire")];
        assert!(route(&item, &cx, &keep, &[wish(&s, "to Fire Resistance", 3)], &[]).unwrap_err().contains("same mod group"));
        assert!(route(&item, &cx, &keep, &[], &[]).is_err());
        let gone = parse(&format!("{BOOTS}--------\nCorrupted\n")).unwrap();
        assert!(route(&gone, &cx, &keep, &[cold], &[]).unwrap_err().contains("corrupted"));
    }

    #[test]
    fn skipped_currency_stays_out() {
        let f = fx();
        let cx = f.cx();
        let item = parse(BOOTS).unwrap();
        let s = slots(&item, &cx).unwrap();
        let keep = [index(&s, "Movement"), index(&s, "Fire")];
        let want = [wish(&s, "to Cold Resistance", 4)];
        let r = route(&item, &cx, &keep, &want, &[]).unwrap();
        let first = r.shopping[0].item.clone();
        let without = route(&item, &cx, &keep, &want, std::slice::from_ref(&first)).unwrap();
        assert!(without.shopping.iter().all(|x| x.item != first), "{first}: {:?}", without.shopping);
        assert!(without.total_ex >= r.total_ex - 1e-6);
    }

    #[test]
    fn a_fractured_mod_is_never_at_risk() {
        let f = fx();
        let cx = f.cx();
        let text = BOOTS.replace("+41% to Fire Resistance", "+41% to Fire Resistance (fractured)");
        let item = parse(&text).unwrap();
        let s = slots(&item, &cx).unwrap();
        assert!(s.mods[index(&s, "Fire")].fractured);
        let want = [wish(&s, "to Cold Resistance", 4)];
        // it stays even when the page doesn't list it as kept, and a white base can't replace the item
        let r = route(&item, &cx, &[], &want, &[]).unwrap();
        assert!(r.targets.iter().any(|x| x.contains("Fire")) && r.scratch_ex.is_none() && !r.start_over);
    }

    /// Prints routes and how long they take (PRICES: a price cache of the app): cargo test -p poe-core print_rework -- --ignored --nocapture
    #[test]
    #[ignore]
    fn print_rework() {
        let mut f = fx();
        if let Some(p) = std::env::var("PRICES").ok().and_then(|p| crate::prices::load_cache(std::path::Path::new(&p))) {
            f.p = p;
        }
        let cx = f.cx();
        let item = parse(BOOTS).unwrap();
        let s = slots(&item, &cx).unwrap();
        for m in &s.mods {
            println!("{:?}", m);
        }
        let ms = index(&s, "Movement");
        let fire = index(&s, "Fire");
        let cold = |x| wish(&s, "to Cold Resistance", x);
        let ess = s.wishes.iter().find(|w| w.kind == "essence").unwrap().tiers[0].id.clone();
        let des = s.wishes.iter().find(|w| w.kind == "desecrated" && w.affix == "suffix").unwrap().tiers[0].id.clone();
        for (name, keep, want) in [
            ("one suffix", (0..6).filter(|i| *i != index(&s, "Intelligence")).collect::<Vec<_>>(), vec![cold(2)]),
            ("three", vec![ms, fire], vec![cold(3), wish(&s, "to maximum Life", 3)]),
            ("four", vec![ms, fire], vec![cold(2), wish(&s, "to maximum Life", 2), wish(&s, "to Chaos Resistance", 3)]),
            ("desecrated", vec![ms, fire], vec![cold(3), des]),
            ("essence", vec![fire], vec![cold(3), ess]),
        ] {
            let at = std::time::Instant::now();
            let r = route(&item, &cx, &keep, &want, &[]);
            println!("\n=== {name} {:?}", at.elapsed());
            match r {
                Ok(r) => {
                    println!(
                        "total {:.0} scratch {:?} over {} ruin {:.4}\n{:?}",
                        r.total_ex, r.scratch_ex, r.start_over, r.ruin, r.targets
                    );
                    for s in &r.steps {
                        println!(
                            "- {} p={:.3} ex={:.0} | {} | miss: {:?}",
                            s.title,
                            s.p.unwrap(),
                            s.expected_ex.unwrap(),
                            s.detail,
                            s.on_miss
                        );
                    }
                    for s in &r.shopping {
                        println!("  {} x{}", s.item, s.qty);
                    }
                }
                Err(e) => println!("{e}"),
            }
        }
    }
}
