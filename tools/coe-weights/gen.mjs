// Builds data/weights.json: spawn weights for our mod database from Craft of Exile's PoE2 data.
// PoE2's game files carry no mod weights; Craft of Exile publishes weights measured by Krakenbul and the
// Prohibited Library (recombinator experiments) and, for bases that can't be recombined, estimated from trade
// listings. See https://www.craftofexile.com/weightings.
//
//   node tools/coe-weights/gen.mjs [poec_data.json]
//
// Without an argument it downloads the current file. Each of our mods (moddb.json: family + affix + item level)
// is matched to a Craft of Exile modifier of the same family and affix and the tier with the same item level, on
// the Craft of Exile base that our base group's items belong to.
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { applyOverrides, betaWeights, BETA_NOTE } from "./beta.mjs";

const root = fileURLToPath(new URL("../..", import.meta.url));
const URL_DATA = "https://www.craftofexile.com/json/poe2/main/poec_data.json";

const raw = process.argv[2]
  ? readFileSync(process.argv[2], "utf8")
  : await fetch(URL_DATA, { headers: { "user-agent": "poe-companion (+https://github.com/bulutcan99/POECompanion)" } }).then((r) => {
      if (!r.ok) throw new Error(`download failed: ${r.status}`);
      return r.text();
    });
const coe = JSON.parse(raw.slice(raw.indexOf("{")));
const db = JSON.parse(readFileSync(root + "data/moddb.json", "utf8"));

// Craft of Exile base of every item name
const baseOfItem = new Map(coe.bitems.seq.map((i) => [i.name_bitem, i.id_base]));
const baseName = new Map(coe.bases.seq.map((b) => [b.id_base, b.name_base]));

// modifiers by family + affix
const byFamily = new Map();
for (const m of coe.modifiers.seq) {
  if (m.id_mgroup !== "1") continue; // base (non-desecrated, non-essence) mods only
  for (const fam of JSON.parse(m.modgroups || "[]")) {
    const k = `${fam}|${m.affix}`;
    (byFamily.get(k) ?? byFamily.set(k, []).get(k)).push(m);
  }
}

// modifiers available on a base, by affix and text shape (fallback when the family names differ)
const onBase = (base, affix, want) =>
  coe.modifiers.seq.filter((m) => m.id_mgroup === "1" && m.affix === affix && coe.tiers[m.id_modifier]?.[base] && shape(m.name_modifier) === want);

// text shape for telling apart several modifiers in one family: numbers become #
var shape = (s) => s.toLowerCase().replace(/\(?[\d.]+(-[\d.]+)?\)?/g, "#").replace(/[^a-z#]+/g, " ").trim();

const groups = {};
// for tools/coe-check: group -> our mod id -> [Craft of Exile modifier ids (same text and weight; each item excludes all but one), tier item level], group -> Craft of Exile base id
const map = { mods: {}, bases: {}, items: Object.fromEntries(coe.bitems.seq.map((i) => [i.name_bitem, i.id_bitem])) };
const stats = { groups: 0, mods: 0, matched: 0, noBase: [] };
const itemsOfGroup = {};
for (const [name, b] of Object.entries(db.bases)) (itemsOfGroup[b.group] ??= []).push(name);

// the Craft of Exile base most of each group's items belong to
const coeBaseOf = {};
for (const gi of Object.keys(db.groups)) {
  const votes = {};
  for (const n of itemsOfGroup[gi] ?? []) {
    const id = baseOfItem.get(n);
    if (id) votes[id] = (votes[id] ?? 0) + 1;
  }
  coeBaseOf[gi] = Object.entries(votes).sort((a, b) => b[1] - a[1])[0]?.[0];
}
// Craft of Exile bases of the other groups of the same item class: where Craft of Exile's base lacks a family our
// game data has (its hidden STR/DEX/INT gloves have Critical Damage Bonus instead of the Critical Hit Chance every
// other glove base has), the family's weight comes from them
const siblingsOf = (gi) => [...new Set(Object.keys(db.groups).filter((o) => o !== gi && db.groups[o].class === db.groups[gi].class).map((o) => coeBaseOf[o]).filter(Boolean))];
map.coeOnly = {};
stats.borrowed = [];
stats.placeholder = [];

for (const [gi, g] of Object.entries(db.groups)) {
  const coeBase = coeBaseOf[gi];
  if (!coeBase) {
    stats.noBase.push(`${gi} ${g.class}`);
    continue;
  }
  stats.groups++;
  const out = {};
  // Craft of Exile's mod groups per family: an item can't have two mods that share one (e.g. the chill, freeze
  // and shock duration suffixes share "ReducedAilmentDuration"), even where our family names differ.
  const modgroups = {};
  // Craft of Exile modifiers of each family, for its tag blocks
  const aidsOfFam = {};
  const borrowed = {};
  for (const affix of ["prefix", "suffix"]) {
    for (const [family, ids] of Object.entries(g.mods[affix] ?? {})) {
      const cands = (byFamily.get(`${family}|${affix}`) ?? []).filter((m) => coe.tiers[m.id_modifier]?.[coeBase]);
      for (const id of ids) {
        const mod = db.mods[id];
        if (!mod) continue;
        stats.mods++;
        let pick = cands.length ? cands : onBase(coeBase, affix, shape(mod.text));
        let tierBase = coeBase;
        if (!pick.length) {
          for (const sb of siblingsOf(gi)) {
            let c = (byFamily.get(`${family}|${affix}`) ?? []).filter((m) => coe.tiers[m.id_modifier]?.[sb]);
            if (!c.length) c = onBase(sb, affix, shape(mod.text));
            if (c.length) {
              pick = c;
              tierBase = sb;
              borrowed[family] = baseName.get(sb);
              break;
            }
          }
        }
        if (pick.length > 1) {
          const want = shape(mod.text);
          const exact = pick.filter((m) => shape(m.name_modifier) === want);
          if (exact.length) pick = exact;
        }
        const tiers = pick.flatMap((m) => coe.tiers[m.id_modifier][tierBase].map((t) => ({ ...t, aid: m.id_modifier }))).filter((t) => Number(t.ilvl) === mod.ilvl);
        if (tiers.length === 1 || (tiers.length > 1 && tiers.every((t) => t.weighting === tiers[0].weighting))) {
          out[id] = Number(tiers[0].weighting);
          stats.matched++;
          if (tierBase !== coeBase) continue; // not on Craft of Exile's page for this base
          for (const t of tiers) (aidsOfFam[family] ??= new Set()).add(t.aid);
          const mg = (modgroups[family] ??= new Set());
          for (const t of tiers) for (const g of JSON.parse(coe.modifiers.seq.find((m) => m.id_modifier === t.aid).modgroups || "[]")) mg.add(g);
          (map.mods[gi] ??= {})[id] = [[...new Set(tiers.map((t) => Number(t.aid)))], mod.ilvl];
        }
      }
    }
  }
  map.bases[gi] = Number(coeBase);
  // base mods Craft of Exile has on this base and on no other base of the class (its data errors, see siblingsOf)
  if (Object.keys(borrowed).length) {
    stats.borrowed.push(`${gi} ${Object.keys(borrowed).join(", ")}`);
    map.coeOnly[gi] = coe.modifiers.seq
      .filter((m) => m.id_mgroup === "1" && coe.tiers[m.id_modifier]?.[coeBase] && !siblingsOf(gi).some((sb) => coe.tiers[m.id_modifier]?.[sb]))
      .map((m) => m.id_modifier);
  }
  // only families whose groups differ from their own name need listing
  const mgOut = {};
  for (const [fam, set] of Object.entries(modgroups)) if (set.size !== 1 || !set.has(fam)) mgOut[fam] = [...set].sort();
  // Tag blocks: a mod with "tgb" tags blocks every other mod carrying one of those tags ("mtypes"), unless that mod
  // is exempt ("ntgb"). E.g. on caster weapons a fire damage line blocks the cold, lightning and chaos ones.
  const mod = (aid) => coe.modifiers.seq[coe.modifiers.ind[aid]];
  const tagsOf = (aid) => (mod(aid).mtypes || "").split("|").filter(Boolean);
  const blocks = {};
  for (const [fam, aids] of Object.entries(aidsOfFam)) {
    const tg = new Set([...aids].flatMap((a) => JSON.parse(mod(a).tgb || "[]").map(String)));
    if (!tg.size) continue;
    const hit = Object.entries(aidsOfFam)
      .filter(([g, other]) => g !== fam && [...other].some((a) => mod(a).ntgb !== "1" && tagsOf(a).some((t) => tg.has(t))))
      .map(([g]) => g)
      .sort();
    if (hit.length) blocks[fam] = hit;
  }
  // Craft of Exile has no measured weights for some bases (one- and two-handed swords and axes, claws, daggers,
  // flails, its hidden STR/DEX/INT armour): every tier is 1, the same placeholder PoE2's game files give every mod.
  // Summed per family those would count tiers, which is worse than counting families: such groups take Craft of
  // Exile beta's PoE2 1.0 class weights (beta.mjs), else none (the advisor then shows plain family counts); they keep
  // their mod groups and tag blocks.
  const own = Object.entries(out).filter(([id]) => !borrowed[db.mods[id]?.family]);
  const placeholder = own.length > 0 && own.every(([, w]) => w === 1);
  let beta = null;
  if (placeholder) {
    stats.placeholder.push(`${gi} ${g.class}`);
    for (const k of Object.keys(out)) delete out[k];
    beta = betaWeights(db, gi);
    if (beta) Object.assign(out, beta.weights);
  }
  groups[gi] = { coe_base: baseName.get(coeBase) ?? `${g.class} (Craft of Exile base ${coeBase}, hidden on its site)`, weights: out, modgroups: mgOut, blocks };
  if (beta) groups[gi].beta = beta.cls;
  if (Object.keys(borrowed).length && !placeholder) groups[gi].borrowed = borrowed;
  if (placeholder) groups[gi].placeholder = true;
}

console.log("1.0 changes from the beta:", applyOverrides(db, groups).join(", "));

const result = {
  _comment:
    "Mod spawn weights per moddb group, from Craft of Exile (https://www.craftofexile.com/weightings): measured by Krakenbul and the Prohibited Library Discord with recombinators, estimated from trade listings for bases that can't be recombined. Estimates, not game data. Generated by tools/coe-weights/gen.mjs; don't edit by hand. " + BETA_NOTE,
  source: URL_DATA,
  generated: new Date().toISOString().slice(0, 10),
  groups,
};
writeFileSync(root + "data/weights.json", JSON.stringify(result));
if (process.env.COE_MAP) writeFileSync(process.env.COE_MAP, JSON.stringify(map));
console.log(`groups ${stats.groups}/${Object.keys(db.groups).length}, mods matched ${stats.matched}/${stats.mods} (${((100 * stats.matched) / stats.mods).toFixed(1)}%)`);
if (stats.placeholder.length) console.log("no measured weights (placeholder 1s), from the beta where it has them:", stats.placeholder.join(", "));
if (stats.borrowed.length) console.log("weights from another base of the class:", stats.borrowed.join("; "));
if (stats.noBase.length) console.log("no Craft of Exile base:", stats.noBase.join(", "));
