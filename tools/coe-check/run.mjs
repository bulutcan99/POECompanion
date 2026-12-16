// Compares our craft engine's mod pools with Craft of Exile's calculator, scenario by scenario.
//
//   COE_SCEN=scen.json cargo test -p poe-core dump_coe_scenarios -- --ignored   (our side)
//   COE_MAP=map.json node tools/coe-weights/gen.mjs poec_data.json             (our mod id -> CoE modifier id)
//   node tools/coe-check/run.mjs scen.json map.json out-dir [chrome.exe]
//   COE_REUSE=1 node tools/coe-check/run.mjs ...   (compare again from out-dir/results.json, no Chrome)
//
// It opens Craft of Exile once per base in headless Chrome (ads blocked), then for every scenario of that base sets
// the item level, the mods on the item and Greater/Perfect currency in the page and reads the pool that its calculator
// builds. Writes out-dir/results.json (raw) and out-dir/report.md (differences).
import { spawn } from "node:child_process";
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";

const [scenPath, mapPath, outDir, chromePath = "C:/Program Files/Google/Chrome/Application/chrome.exe"] = process.argv.slice(2);
const root = fileURLToPath(new URL("../..", import.meta.url));
const scen = JSON.parse(readFileSync(scenPath, "utf8"));
const map = JSON.parse(readFileSync(mapPath, "utf8"));
const db = JSON.parse(readFileSync(root + "data/moddb.json", "utf8"));
const weights = JSON.parse(readFileSync(root + "data/weights.json", "utf8"));
mkdirSync(outDir, { recursive: true });
const only = process.env.COE_ONLY ? new Set(process.env.COE_ONLY.split(",").map(Number)) : null;

// COE_REUSE=1: read out-dir/results.json from an earlier run and only redo the comparison (no Chrome)
const reuse = process.env.COE_REUSE === "1";
let results = reuse ? JSON.parse(readFileSync(`${outDir}/results.json`, "utf8")) : [];
if (!reuse) {
// ---------------------------------------------------------------- Chrome over CDP
const port = 9333;
const chrome = spawn(chromePath, [`--headless=new`, `--remote-debugging-port=${port}`, `--user-data-dir=${outDir}/profile`, "--no-first-run", "about:blank"], { stdio: "ignore" });
process.on("exit", () => chrome.kill());
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let target;
for (let i = 0; i < 50 && !target; i++) {
  await sleep(200);
  target = await fetch(`http://127.0.0.1:${port}/json/list`).then((r) => r.json()).then((l) => l.find((t) => t.type === "page")).catch(() => null);
}
const ws = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((r) => ws.addEventListener("open", r));
let seq = 0;
const pending = new Map();
ws.addEventListener("message", (e) => {
  const m = JSON.parse(e.data);
  if (m.id && pending.has(m.id)) {
    pending.get(m.id)(m);
    pending.delete(m.id);
  }
});
const send = (method, params = {}) =>
  new Promise((res, rej) => {
    const id = ++seq;
    pending.set(id, (m) => (m.error ? rej(new Error(`${method}: ${m.error.message}`)) : res(m.result)));
    ws.send(JSON.stringify({ id, method, params }));
  });
const evaluate = async (expression) => {
  const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true, timeout: 120000 });
  if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
  return r.result.value;
};
await send("Network.enable");
await send("Network.setBlockedURLs", {
  urls: ["*nitropay*", "*doubleclick*", "*googletagmanager*", "*amazon-adsystem*", "*scorecardresearch*", "*id5-sync*", "*hadronid*", "*btloader*", "*crwdcntrl*", "*fastclick*", "*scalibur*", "*privacymanager*", "*cloudflareinsights*"],
});
await send("Page.enable");

// ---------------------------------------------------------------- run
const ADV = { 0: "x", 35: "ge", 50: "pe", 44: "gt", 70: "pt" };
const byGroup = new Map();
for (const s of scen) if (!only || only.has(s.group)) (byGroup.get(s.group) ?? byGroup.set(s.group, []).get(s.group)).push(s);

// Craft of Exile has mod data for the STR/DEX/INT armour bases but leaves them out of its base list, so its page
// can't open them: open the DEX/INT base of the same slot and add the missing base under its own id
const HIDDEN = { 51: [50, "Body Armour"], 230: [57, "Helmet"], 231: [38, "Gloves"], 232: [44, "Boots"] };

for (const [group, list] of byGroup) {
  const b = map.bases[group];
  const bi = map.items[list[0].base];
  if (!b || !bi) {
    results.push(...list.map((s) => ({ id: s.id, error: "no Craft of Exile base/item" })));
    continue;
  }
  const host = HIDDEN[b];
  const url = `https://www.craftofexile.com/?game=poe2&b=${host ? host[0] : b}${host ? "" : `&bi=${bi}`}&m=exalted&lv=82&ob=both&v=d&a=x&l=a&lg=21&bp=y&as=1&hb=0&bld={}&im={}&ggt=|&ccp={}&gvc={"limit":88}&gns={}`;
  await send("Page.navigate", { url });
  let ready = false;
  for (let i = 0; i < 120 && !ready; i++) {
    await sleep(500);
    // Craft of Exile's page stops drawing the table on a modifier with no modgroups ("+# Maximum Impales", id 7112):
    // give it an empty list and draw again
    ready = await evaluate(
      `(() => { if (typeof poec_refreshAffixes !== 'function' || typeof poecd === 'undefined') return false;
        if (!document.querySelector('#poecAffixes .agroup.compute1 .affix.main')) {
          let fixed = false;
          for (const m of poecd.modifiers.seq) if (m.modgroups == null) { m.modgroups = []; fixed = true; }
          if (fixed) try { poec_refreshAffixes(); } catch (e) {}
        }
        return !!document.querySelector('#poecAffixes .agroup.compute1 .affix.main'); })()`,
    ).catch(() => false);
  }
  if (ready && host) {
    ready = await evaluate(`(() => {
      const B = poecd.bases, src = B.seq.find((x) => x.id_base == '${host[0]}');
      B.seq.push({ ...src, id_base: '${b}', name_base: '${host[1]} (STR/DEX/INT)' });
      B.ind['${b}'] = B.seq.length - 1;
      poec_cBase = '${b}'; poec_nBase.b = '${b}'; poec_refreshAffixes();
      return !!document.querySelector('#poecAffixes .agroup.compute1 .affix.main'); })()`).catch(() => false);
  }
  if (!ready) {
    results.push(...list.map((s) => ({ id: s.id, error: "page did not load" })));
    continue;
  }
  const jobs = list.map((s) => {
    const bld = {};
    const missing = [];
    const cands = [];
    for (const id of s.present) {
      const m = map.mods[s.group]?.[id];
      if (m) cands.push([m[0], String(m[1])]);
      else missing.push(id);
    }
    return { id: s.id, ilvl: String(s.ilvl), adv: ADV[s.min] ?? "x", cands, missing };
  });
  const got = await evaluate(`(() => {
    const jobs = ${JSON.stringify(jobs)};
    return jobs.map((j) => {
      // of the candidate modifiers (same text and weight), the one this item has
      const has = (a) => !!document.querySelector('#poecAffixes .agroup.compute1 .affix.main.maid' + a);
      poec_cBuild = {}; poec_cAdvMet = null; poec_cILvl = "100"; poec_refreshAffixes();
      const bld = {};
      for (const [aids, lvl] of j.cands) { const a = aids.find(has) ?? aids[0]; bld[a] = lvl; }
      poec_cILvl = j.ilvl; poec_cAdvMet = j.adv === "x" ? null : j.adv; poec_cBuild = bld; poec_refreshAffixes();
      const rows = [...document.querySelectorAll('#poecAffixes .agroup.compute1.at_prefix .affix.main, #poecAffixes .agroup.compute1.at_suffix .affix.main')];
      const pool = {}, onItem = [];
      for (const e of rows) {
        const aid = e.getAttribute('aid'), side = e.getAttribute('atype');
        if (e.classList.contains('bld')) { onItem.push(aid); continue; }
        if (e.classList.contains('bld_block')) continue;
        const w = Number(e.querySelector('.weight')?.getAttribute('aval') ?? 0);
        if (w > 0) (pool[side] ??= {})[aid] = w;
      }
      return { id: j.id, pool, onItem, missing: j.missing, base: poec_cBase, item: poec_nBase.i };
    });
  })()`);
  results.push(...got);
  process.stdout.write(`group ${group} (${list[0].base}): ${got.length} scenarios\n`);
  await sleep(1000);
}
writeFileSync(`${outDir}/results.json`, JSON.stringify(results));
ws.close();
chrome.kill();
}

// ---------------------------------------------------------------- compare
const aidsOf = (group, side, family) => new Set((db.groups[group].mods[side]?.[family] ?? []).flatMap((id) => map.mods[group]?.[id]?.[0] ?? []).map(String));
const issues = { weight: [], weOnly: [], coeOnly: [], notOnItem: [], error: [], coeQuirk: [], coeData: [], v1: [] };
// Craft of Exile data errors found by tools/coe-weights/gen.mjs: a family Craft of Exile's base lacks (its weight
// comes from another base of the class) and a mod only this Craft of Exile base has
const borrowedFam = (group, family) => !!weights.groups[group]?.borrowed?.[family];
let maxPct = 0;
// families whose weights PoE2 1.0 changed (taken from Craft of Exile's beta, tools/coe-weights/beta-1.0.0.1.json):
// the main site still has the old ones, so only the pool is compared there
const beta = JSON.parse(readFileSync(root + "tools/coe-weights/beta-1.0.0.1.json", "utf8"));
const changed = new Set();
for (const [baseName, w] of Object.entries(beta.overrides ?? {})) {
  if (baseName.startsWith("_")) continue;
  for (const id of Object.keys(w)) changed.add(`${db.bases[baseName].group} ${db.mods[id].affix} ${db.mods[id].family}`);
}
const pctDiffs = [];
const recipeRows = [];
for (const r of results) {
  const s = scen[r.id];
  if (r.error) {
    issues.error.push(`${s.base}: ${r.error}`);
    continue;
  }
  if (r.onItem.length !== s.present.length - r.missing.length) issues.notOnItem.push(`#${s.id} ${s.base}: CoE took ${r.onItem.length} of ${s.present.length} mods`);
  const ours = {}, theirs = {};
  let oursTotal = 0, theirsTotal = 0;
  for (const side of ["prefix", "suffix"]) {
    const full = s.present.filter((id) => db.mods[id]?.affix === side).length >= (s.max ?? 3);
    if (full) continue; // a full side takes no new mod; CoE's table doesn't model that, the game does
    if (s.only && s.only !== side) continue; // a side omen (Sinistral/Dextral) on the step: only that side rolls
    const pool = { ...(r.pool[side] ?? {}) };
    for (let [family, w] of Object.entries(s.want[side])) {
      const aids = aidsOf(s.group, side, family);
      let cw = 0;
      for (const a of aids) if (pool[a] != null) (cw += pool[a]), delete pool[a];
      const key = `${side} ${family}`;
      // Craft of Exile bug: with Greater/Perfect currency a family with no tier at the minimum level should keep its
      // highest available tier, but a tier above the item level and below the minimum also counts as cut and drops it.
      const lv = db.groups[s.group].mods[side][family].map((id) => db.mods[id].ilvl);
      const quirk = cw === 0 && s.min > 0 && !lv.some((l) => l >= s.min && l <= s.ilvl) && lv.some((l) => l > s.ilvl && l < s.min);
      if (quirk) {
        issues.coeQuirk.push(`#${s.id} ${s.base} ilvl ${s.ilvl} min ${s.min}: ${key}`);
        cw = w ?? 0;
      }
      // groups without measured weights: Craft of Exile shows a placeholder 1 per tier, we show none; compare the pool
      // only (before the shares are counted, so the placeholders don't read as a difference)
      if (weights.groups[s.group]?.placeholder && cw > 0) w = cw;
      if (changed.has(`${s.group} ${side} ${family}`) && cw > 0 && cw !== w) {
        issues.v1.push(`#${s.id} ${s.base}: ${key} ours (1.0) ${w}, Craft of Exile's main site ${cw}`);
        w = cw;
      }
      ours[key] = w ?? 0;
      theirs[key] = cw;
      oursTotal += w ?? 0;
      theirsTotal += cw;
      if (cw === 0 && borrowedFam(s.group, family)) {
        issues.coeData.push(`#${s.id} ${s.base}: ${key} missing on Craft of Exile's base (weight from ${weights.groups[s.group].borrowed[family]})`);
        oursTotal -= w ?? 0;
        delete ours[key];
        continue;
      }
      if (cw === 0) issues.weOnly.push(`#${s.id} ${s.base} ilvl ${s.ilvl} min ${s.min}: ${key} (ours ${w})`);
      else if (cw !== w) issues.weight.push(`#${s.id} ${s.base} ilvl ${s.ilvl} min ${s.min}: ${key} ours ${w} CoE ${cw}`);
    }
    for (const [aid, w] of Object.entries(pool)) {
      if (map.coeOnly?.[s.group]?.includes(aid)) {
        issues.coeData.push(`#${s.id} ${s.base}: ${side} CoE modifier ${aid} only on this Craft of Exile base`);
        continue;
      }
      issues.coeOnly.push(`#${s.id} ${s.base} ilvl ${s.ilvl} min ${s.min}: ${side} CoE modifier ${aid} (w ${w}) not in our pool; on item: ${s.present.join(", ")}`);
      theirs[`${side} coe:${aid}`] = w;
      theirsTotal += w;
    }
  }
  // biggest difference in the chance an exalt hits a given family
  let worst = 0, worstKey = "";
  for (const k of new Set([...Object.keys(ours), ...Object.keys(theirs)])) {
    const d = Math.abs((ours[k] ?? 0) / (oursTotal || 1) - (theirs[k] ?? 0) / (theirsTotal || 1));
    if (d > worst) (worst = d), (worstKey = k);
  }
  pctDiffs.push({ id: s.id, worst, worstKey });
  // a route step (dump_recipe_scenarios): the chance the slam brings one of the target families it aims for
  if (s.recipe) {
    const share = (m, tot) => s.recipe.targets.reduce((x, t) => x + (m[`${t.side} ${t.family}`] ?? 0), 0) / (tot || 1);
    recipeRows.push({ id: s.id, ...s.recipe, ours: share(ours, oursTotal), coe: share(theirs, theirsTotal) });
  }
  maxPct = Math.max(maxPct, worst);
}
pctDiffs.sort((a, b) => b.worst - a.worst);
const n = results.length;
const ok = pctDiffs.filter((d) => d.worst < 0.001).length;
const lines = [
  `# Craft of Exile comparison`,
  ``,
  `${n} scenarios, ${ok} identical (every family's exalt chance within 0.1 %), worst difference ${(100 * maxPct).toFixed(2)} points.`,
  ``,
  `## Worst scenarios`,
  ...pctDiffs.slice(0, 25).map((d) => `- #${d.id} ${scen[d.id].base} ilvl ${scen[d.id].ilvl} min ${scen[d.id].min}: ${(100 * d.worst).toFixed(2)} points on ${d.worstKey}`),
];
if (recipeRows.length) {
  const worst = Math.max(...recipeRows.map((r) => Math.abs(r.ours - r.coe)));
  lines.push(
    "",
    "## Route steps",
    "",
    `${recipeRows.length} slams from routes; worst difference in the chance to hit a target family ${(100 * worst).toFixed(2)} points. "route p" is the route's own chance (target tier or better); the other two count any tier of the family.`,
    "",
    "| # | item | step | route p | ours (family) | CoE (family) | diff |",
    "|---|---|---|---|---|---|---|",
    ...recipeRows.map(
      (r) =>
        `| ${r.id} | ${r.item} | ${r.step} | ${r.p == null ? "" : (100 * r.p).toFixed(1) + " %"} | ${(100 * r.ours).toFixed(2)} % | ${(100 * r.coe).toFixed(2)} % | ${(100 * (r.ours - r.coe)).toFixed(2)} |`,
    ),
  );
}
for (const [k, v] of Object.entries(issues)) {
  lines.push("", `## ${k} (${v.length})`, ...v.slice(0, 200).map((x) => `- ${x}`));
}
writeFileSync(`${outDir}/report.md`, lines.join("\n"));
console.log(lines.slice(0, 3).join("\n"));
for (const [k, v] of Object.entries(issues)) console.log(`${k}: ${v.length}`);
process.exit(0);
