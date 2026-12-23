// Builds data/item_text_tr.json: the game's Turkish item text and its English counterpart.
//   node tools/turkish-text/gen.mjs <path to item_text_turkish.json>
// The input comes from Path of Assistant (MIT, https://github.com/ariftahab/path-of-assistant,
// backend/data/item_text_turkish.json), which exports it from the game files.
import fs from "node:fs";

const src = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
const low = (s) => s.trim().toLowerCase();
// the client shows many lines in English; those need no entry
const translated = ([tr, en]) => low(tr) !== low(en);
const table = (o) => Object.fromEntries(Object.entries(o).filter(translated));

// one Turkish line for two different stats ("more" and "less" maximum Life): not translated rather than guessed
const meanings = new Map();
for (const [tr, en] of src.stats) meanings.set(low(tr), (meanings.get(low(tr)) ?? new Set()).add(low(en)));

const seen = new Set();
const stats = src.stats
  .filter(([tr, en]) => translated([tr, en]) && meanings.get(low(tr)).size === 1 && !/\n/.test(tr + en))
  // "{0:+d}" and "{0}" differ only in the sign, which is copied with the number
  .map((p) => p.map((s) => s.replace(/\{(\d*)(:[^}]*)?\}/g, (_, n) => `{${n || 0}}`).replace(/\s+/g, " ").trim()))
  .filter(([tr]) => !seen.has(low(tr)) && seen.add(low(tr)));

const out = {
  source: "Path of Assistant (MIT), exported from the PoE2 game files",
  stats,
  classes: table(src.item_classes),
  bases: table(src.base_types),
  names: table(src.words),
  labels: table(src.labels),
};
fs.writeFileSync(new URL("../../data/item_text_tr.json", import.meta.url), JSON.stringify(out) + "\n");
console.log(`${stats.length} stats, ${Object.keys(out.bases).length} bases`);
