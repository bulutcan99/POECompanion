// Weights for the groups Craft of Exile's main data leaves at the placeholder 1 (one- and two-handed swords and
// axes, claws, daggers, flails, the STR/DEX/INT armour bases), from its beta's PoE2 1.0 class weights
// (beta-1.0.0.1.json). gen.mjs uses betaWeights for such groups; run on its own, this fills them in
// data/weights.json without downloading anything:
//
//   node tools/coe-weights/beta.mjs
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../..", import.meta.url));
const beta = JSON.parse(readFileSync(root + "tools/coe-weights/beta-1.0.0.1.json", "utf8"));

export const BETA_NOTE =
  "Groups marked placeholder (Craft of Exile's main data has only the placeholder 1 there) and beta take the class weights of Craft of Exile beta's PoE2 1.0.0.1 data, and groups marked beta_overrides its 1.0 changes (tools/coe-weights/beta-1.0.0.1.json).";

// the beta's class for a group: weapon classes by name, armour by class and STR/DEX/INT tag
const PLURAL = { "Body Armour": "Body Armours", Helmet: "Helmets", Gloves: "Gloves", Boots: "Boots" };
export function betaClass(db, gi) {
  const base = Object.values(db.bases).find((b) => String(b.group) === String(gi));
  if (!base) return null;
  const name = PLURAL[base.class] && base.tags.includes("str_dex_int_armour") ? `${PLURAL[base.class]} (STR/DEX/INT)` : `${base.class}s`;
  return beta.classes[name] ? name : null;
}

// our mod id -> weight for the group's prefixes and suffixes; null when the beta lacks the class or any of them
export function betaWeights(db, gi) {
  const cls = betaClass(db, gi);
  if (!cls) return null;
  const w = beta.classes[cls];
  const out = {};
  for (const affix of ["prefix", "suffix"]) {
    for (const ids of Object.values(db.groups[gi].mods[affix] ?? {})) {
      for (const id of ids) {
        if (!(id in w)) return null;
        out[id] = w[id];
      }
    }
  }
  return { cls, weights: out };
}

// PoE2 1.0's changes in groups the main data has weights for: our mod id -> weight, by group; checked that every
// mod is in the group with a weight already
export function applyOverrides(db, groups) {
  const done = [];
  for (const [baseName, w] of Object.entries(beta.overrides ?? {})) {
    if (baseName.startsWith("_")) continue;
    const gi = db.bases[baseName]?.group;
    const g = groups[gi];
    if (!g) throw new Error(`override base ${baseName} has no group`);
    for (const [id, v] of Object.entries(w)) {
      if (!(id in g.weights)) throw new Error(`override ${id} is not weighted in group ${gi}`);
      g.weights[id] = v;
    }
    g.beta_overrides = Object.keys(w).length;
    done.push(`${gi} ${baseName} (${Object.keys(w).length})`);
  }
  return done;
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const db = JSON.parse(readFileSync(root + "data/moddb.json", "utf8"));
  const file = root + "data/weights.json";
  const w = JSON.parse(readFileSync(file, "utf8"));
  const filled = [];
  for (const [gi, g] of Object.entries(w.groups)) {
    if (!g.placeholder) continue;
    const b = betaWeights(db, gi);
    if (!b) continue;
    g.weights = b.weights;
    g.beta = b.cls;
    filled.push(`${gi} ${b.cls}`);
  }
  const over = applyOverrides(db, w.groups);
  console.log(`1.0 changes from the beta: ${over.join(", ")}`);
  if (!w._comment.includes(BETA_NOTE)) w._comment += " " + BETA_NOTE;
  writeFileSync(file, JSON.stringify(w));
  console.log(`filled from Craft of Exile beta ${beta.version}: ${filled.join(", ") || "none"}`);
}
