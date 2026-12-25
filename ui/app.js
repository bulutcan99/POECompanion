// Tauri disinda (tarayici onizlemesi) window.__MOCK__ kullanilir.
const TAURI = window.__TAURI__ ?? window.__MOCK__;
const invoke = TAURI.core.invoke;
const listen = TAURI.event.listen;

const $ = (s) => document.querySelector(s);
const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));

let divineInEx = 0;
let mechanics = [];
let settings = null;
let lastAnalysis = null;
let craftClasses = [];
// the question the empty Item page asks ("item" or "waystone"), and whether the shown result is the built-in sample
let itemKind = "item";
let sampleShown = false;

// ---------------------------------------------------------------- format

function fmtEx(v) {
  if (v == null || Number.isNaN(v)) return "—";
  if (divineInEx > 0 && Math.abs(v) >= divineInEx) return `${(v / divineInEx).toFixed(2)} div`;
  if (Math.abs(v) >= 10) return `${v.toFixed(0)} ex`;
  if (Math.abs(v) >= 1) return `${v.toFixed(1)} ex`;
  return `${v.toFixed(2)} ex`;
}
const pct = (p) => (p >= 0.995 ? "100%" : p < 0.01 && p > 0 ? "<1%" : `${Math.round(p * 100)}%`);
const unverified = (v) => (v ? "" : `<span class="pill warn" title="${esc(T("unverifiedTip"))}">${esc(T("unverified"))}</span>`);
const head = (title, hint) => `<h2>${esc(title)}${hint ? ` <span class="hint" tabindex="0" role="note" title="${esc(hint)}" aria-label="${esc(hint)}">ⓘ</span>` : ""}</h2>`;
const pill = (cls, text, title) => `<span class="pill ${cls}"${title ? ` title="${esc(title)}"` : ""}>${esc(text)}</span>`;

// Sections that open on a click. What the player opened stays open when the page is redrawn.
const openMore = new Set();
const more = (id, title, body, note = "") =>
  body ? `<details class="more" data-more="${id}"${openMore.has(id) ? " open" : ""}><summary><span class="title">${esc(title)}</span> <span class="muted small">${esc(note)}</span></summary><div class="more-body">${body}</div></details>` : "";
document.addEventListener(
  "toggle",
  (e) => {
    const id = e.target.dataset?.more;
    if (id) e.target.open ? openMore.add(id) : openMore.delete(id);
  },
  true,
);

// ---------------------------------------------------------------- pages

let currentTab = "home";
const PAGE_LOAD = {
  home: () => loadHome(),
  prices: () => loadPrices(),
  craft: () => loadCraft(),
  settings: () => loadSettingsForm(),
  guide: () => loadGuide(),
  assistant: () => loadAssistant(),
};

/** Opens a page; resolves when its content is loaded. "mechanics" (the shortcut) and "opps" are views of Prices. */
async function openTab(name) {
  if (name === "mechanics" || name === "opps") {
    pricesView = name === "opps" ? "convert" : "rewards";
    name = "prices";
  }
  const changed = name !== currentTab;
  currentTab = name;
  document.querySelectorAll("[data-tab]").forEach((b) => {
    const on = b.dataset.tab === name;
    b.classList.toggle("active", on);
    if (b.getAttribute("role") === "tab") b.setAttribute("aria-selected", on);
  });
  document.querySelectorAll(".panel").forEach((p) => p.classList.toggle("active", p.id === `tab-${name}`));
  if (changed) $("main").scrollTop = 0;
  await PAGE_LOAD[name]?.();
}
document.querySelectorAll("[data-tab]").forEach((b) =>
  b.addEventListener("click", () => {
    if (b.dataset.tab === "item") setItemKind("item");
    openTab(b.dataset.tab);
  }),
);
$("#brand").addEventListener("click", () => openTab("home"));

/** Marks the chosen button of a two-way (or more) switch, e.g. setSeg("craft", "mods"). */
const setSeg = (attr, value) =>
  document.querySelectorAll(`[data-${attr}]`).forEach((b) => {
    b.classList.toggle("active", b.dataset[attr] === value);
    b.setAttribute("aria-pressed", b.dataset[attr] === value);
  });

// ---------------------------------------------------------------- home

function openItemPage(kind) {
  setItemKind(kind);
  resetItem();
  return openTab("item");
}
function openGuide(topic) {
  guideTopic = topic;
  $("#guide-search").value = "";
  return openTab("guide");
}
const GO = {
  worth: () => openItemPage("item"),
  waystone: () => openItemPage("waystone"),
  drop: async () => {
    $("#mech-search").value = "";
    await openTab("mechanics");
    $("#mech-select").value = ALL_PRICES;
    renderMechanic();
    $("#mech-search").focus();
  },
  convert: () => openTab("opps"),
  craft: () => {
    craftView = "route";
    return openTab("craft");
  },
  money: () => openGuide("farming"),
  level: () => openGuide("leveling"),
  endgame: () => openGuide("endgame"),
  vendor: async () => {
    await openGuide("leveling");
    $("#guide-body .vs")?.scrollIntoView({ block: "start" });
  },
  ask: async () => {
    await openTab("assistant");
    ($("#ai-chat").hidden ? $("#ai-key") : $("#ai-q")).focus();
  },
};
$("#tab-home").addEventListener("click", (e) => {
  const go = e.target.closest("[data-go]");
  if (go) GO[go.dataset.go]().catch((err) => showToast(String(err)));
});

// shortcuts another program holds: they do nothing in game, so Home says so
let badHotkeys = [];
const HK_INPUT = { item: "#s-hk-item", mechanics: "#s-hk-mech", assistant: "#s-hk-ai" };
async function loadHome() {
  badHotkeys = (await invoke("hotkey_status").catch(() => [])).filter((h) => !h.ok);
  $("#hk-warn").hidden = !badHotkeys.length;
  $("#hk-warn-text").textContent = badHotkeys.length ? T("hkWarn")(badHotkeys.map((h) => `${h.combo} (${T("hkName")[h.id]})`).join(", ")) : "";
}
$("#hk-warn-btn").addEventListener("click", async () => {
  const input = HK_INPUT[badHotkeys[0]?.id];
  await openTab("settings");
  if (!input) return;
  $(input).scrollIntoView({ block: "center" });
  $(input).focus();
});

// ---------------------------------------------------------------- status

let lastStatus = null;
function renderStatus(st) {
  lastStatus = st;
  divineInEx = st.divine_in_ex || divineInEx;
  const el = $("#status");
  if (st.error && !st.count) {
    el.textContent = `${T("priceError")}: ${st.error}`;
    el.className = "status err";
    return;
  }
  if (!st.count) {
    el.textContent = T("loadingPrices");
    el.className = "status";
    return;
  }
  const t = new Date(st.updated_unix * 1000).toLocaleTimeString(LANG === "tr" ? "tr-TR" : "en-GB", { hour: "2-digit", minute: "2-digit" });
  el.textContent = `${st.league} · ${st.count} ${T("prices")} · 1 div = ${Math.round(st.divine_in_ex)} ex · ${t}${st.error ? ` (${T("lastFailed")})` : ""}`;
  el.className = st.error ? "status err" : "status";
}

$("#refresh").addEventListener("click", async () => {
  $("#status").textContent = T("refreshing");
  renderStatus(await invoke("refresh_prices"));
  refreshActive();
});
$("#hide").addEventListener("click", () => invoke("hide_window"));
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && !capturing) invoke("hide_window");
});

function refreshActive() {
  if (currentTab === "item") {
    if (lastAnalysis) reanalyze(lastAnalysis.craft?.archetype?.id);
  } else if (currentTab !== "settings") openTab(currentTab);
}

// ---------------------------------------------------------------- item

function basicTag(m) {
  if (m.source === "Implicit") return `<span class="tag">impl</span>`;
  if (m.source === "Rune") return `<span class="tag">rune</span>`;
  if (m.source === "Enchant") return `<span class="tag">ench</span>`;
  const side = m.affix === "Prefix" ? "P" : m.affix === "Suffix" ? "S" : "·";
  return `<span class="tag">${side}${m.tier ? `T${m.tier}` : ""}</span>`;
}

function renderRecipes(list) {
  return list
    .map((r) => {
      const p = r.profit_ex;
      const pc = p == null ? "" : p >= 0 ? "profit-pos" : "profit-neg";
      const ins = r.inputs.map((l) => `${l.qty}× ${esc(l.item)} <span class="muted">(${fmtEx(l.unit_ex)})</span>`).join(" + ");
      const outs = r.outputs.map((l) => `${l.qty}× ${esc(l.item)}${l.chance < 1 ? ` %${(l.chance * 100).toFixed(0)}` : ""} <span class="muted">(${fmtEx(l.unit_ex)})</span>`).join(" + ");
      return `<div class="sugg">
        <div class="row"><span class="title">${esc(r.name)}</span><span class="${pc}">${p == null ? T("missingPrice") : (p >= 0 ? "+" : "") + fmtEx(p)}</span></div>
        <div class="meta">${ins} → ${outs}</div>
        <div class="meta">${T("cost")} ${fmtEx(r.cost_ex)} · ${T("worth")} ${fmtEx(r.value_ex)}${r.roi_pct != null ? ` · ROI %${r.roi_pct.toFixed(0)}` : ""}${r.crafts_from_stack != null ? ` · ${T("fromStack")} ${r.crafts_from_stack} ${T("times")}` : ""}</div>
        ${r.how ? `<div class="meta">${esc(r.how)}</div>` : ""}
        ${r.note ? `<div class="meta">${esc(r.note)}</div>` : ""}
        ${unverified(r.verified)}
      </div>`;
    })
    .join("");
}

function tierBadge(info, grade) {
  if (!info) return `<span class="tier none" title="${esc(T("unknownMod"))}">?</span>`;
  return `<span class="tier ${grade ?? ""}" title="${esc(T("tierTip")(info.tier, info.tiers, info.best_tier_at_ilvl))}">T${info.tier}<small>/${info.tiers}</small></span>`;
}

function rollBar(p) {
  if (p == null) return "";
  const v = Math.max(0, Math.min(100, p));
  return `<span class="roll" title="${esc(T("rollTip"))}"><span class="roll-fill" style="width:${v}%"></span></span><span class="roll-num">${Math.round(v)}%</span>`;
}

function renderModsTable(c) {
  const rows = c.mods
    .map((m) => {
      const side = m.affix ? T("side")[m.affix] : "·";
      const rel = T("rel")[m.relevance];
      const src = m.source !== "Explicit" ? pill("src", m.source.toLowerCase()) : "";
      return `<tr class="rel-${m.relevance}">
        <td class="side" title="${esc(m.affix ? T("sideLong")[m.affix] : "")}">${side}</td>
        <td>${esc(m.text)} ${rel ? pill(`rel ${m.relevance}`, rel) : ""} ${src}</td>
        <td class="num">${tierBadge(m.info, m.grade)}</td>
        <td class="rollcell">${rollBar(m.info?.roll_pct)}</td>
      </tr>`;
    })
    .join("");
  return `<table class="modtable"><thead><tr><th></th><th>${T("colMod")}</th><th class="num">${T("colTier")}</th><th>${T("colRoll")}</th></tr></thead><tbody>${rows}</tbody></table>`;
}

// the best steps are shown, the rest open on a click
const TOP_STEPS = 3;
function renderSteps(steps) {
  if (!steps.length) return `<p class="muted">${T("noSteps")}</p>`;
  const rest = steps.slice(TOP_STEPS);
  return stepCards(steps.slice(0, TOP_STEPS), true) + more("steps", T("moreSteps")(rest.length), rest.length ? stepCards(rest, false) : "");
}

function stepCards(steps, best) {
  return steps
    .map((s, i) => {
      const odds = s.odds
        ? `<span class="odds" title="${esc(s.odds.weighted ? T("oddsWeightedTip") : T("oddsEqualTip"))}"><strong>${pct(s.odds.p)}</strong> <span class="muted">${s.odds.weighted ? T("oddsWeighted") : `(${s.odds.hit}/${s.odds.of})`}</span></span>`
        : "";
      const cost = s.uses.length
        ? `<div class="meta">${s.uses.map(esc).join(" + ")} · ${s.cost_ex == null ? T("missingPrice") : `<strong>${fmtEx(s.cost_ex)}</strong> ${T("perTry")}`}${s.expected_ex != null && s.odds && s.odds.p < 1 ? ` · ≈ ${fmtEx(s.expected_ex)} ${T("expected")}` : ""}</div>`
        : "";
      return `<div class="step${best && i === 0 ? " first" : ""}" data-bd-group="steps">
        <div class="row"><span class="title">${esc(s.title)}</span><span class="row-end">${odds}${pill(`risk ${s.risk}`, T("risk")[s.risk])}</span></div>
        <div class="detail">${esc(s.detail)}</div>
        ${cost}
        ${s.warn ? `<div class="warn">${esc(s.warn)}</div>` : ""}
      </div>`;
    })
    .join("");
}

function renderRoutes(routes, open) {
  if (!routes.length) return "";
  return routes
    .map((r, i) => {
      const tags = [pill(`budget ${r.budget}`, T("budget")[r.budget]), pill(`rstatus ${r.status}`, T("status")[r.status])];
      if (r.league) tags.push(pill("league", T("league")));
      if (r.ilvl_ok === false) tags.push(pill("bad", T("needIlvl")(r.min_ilvl)));
      const steps = r.steps
        .map(
          (s) => `<li class="${s.done ? "done" : ""}${s.current ? " current" : ""}">
          <div class="row"><span>${s.current ? pill("now", T("now")) + " " : ""}${esc(s.text)}</span>${s.cost_ex != null ? `<span class="num">${fmtEx(s.cost_ex)}</span>` : ""}</div>
          ${s.uses.length ? `<div class="meta">${s.uses.map(esc).join(", ")}${s.tries ? ` · ~${s.tries} ${T("tries")}` : ""}</div>` : ""}
          ${s.warn ? `<div class="warn">${esc(s.warn)}</div>` : ""}
        </li>`
        )
        .join("");
      return `<details class="route" data-bd-group="routes"${open && i === 0 ? " open" : ""}>
        <summary><span class="title">${esc(r.name)}</span><span class="row-end">${r.total_ex ? `<span class="muted">${T(r.steps.some((s) => s.done) ? "total" : "totalAll")}</span> <strong>${fmtEx(r.total_ex)}</strong>` : ""}</span></summary>
        <div class="chips">${tags.join("")}</div>
        <p class="meta">${esc(r.base)}</p>
        <ol class="route-steps">${steps}</ol>
        ${r.source ? `<p class="meta">${T("source")}: ${srcRef(r.source)}</p>` : ""}
      </details>`;
    })
    .join("");
}

/** The decision first: verdict, value, the best steps. Everything else opens on a click. */
function renderCraft(c, it, value) {
  const v = c.verdict;
  const options = c.archetypes
    .map((a) => `<option value="${esc(a.id)}"${a.id === c.archetype?.id ? " selected" : ""}>${esc(a.name)}</option>`)
    .join("");
  let html = `<div class="card verdict ${v.kind}">
    <div class="headline vk ${v.kind}">${esc(T("verdictKind")[v.kind] ?? v.kind)}</div>
    <div class="verdict-title">${esc(v.title)}</div>
    <p>${esc(v.reason)}</p>
    <div class="row-actions">
      ${c.archetypes.length ? `<label class="inline"><span>${T("targetFor")}</span><select id="arch-select">${options}</select></label>` : ""}
      ${lastAnalysis?.trade_url ? `<button id="trade-btn">${T("searchTrade")} ↗</button>` : ""}
    </div>
    ${c.archetype_note ? `<p class="meta">${esc(c.archetype_note)}</p>` : ""}
  </div>`;

  html += value;
  html += `<div class="card">${head(T("nextSteps"), T("nextStepsHint"))}${renderSteps(c.steps)}</div>`;

  if (c.mods.length) html += more("mods", T("mods"), renderModsTable(c), String(c.mods.length));

  if (c.missing.length && ["Magic", "Rare", "Normal"].includes(it.rarity)) {
    const shown = c.missing.slice(0, 12);
    html += more("missing", T("missing"), `<p class="muted small">${T("missingHint")}</p><ul class="fam-list">${shown
      .map(
        (f) =>
          `<li class="${f.side_open ? "" : "dim"}">${pill("side", T("side")[f.affix])} ${esc(f.best_text)} <span class="muted">T${f.best_tier}/${f.tiers}</span>${f.core ? " " + pill("rel core", T("rel").core) : ""}${f.side_open ? "" : ` <span class="muted">(${T("sideFull")})</span>`}</li>`
      )
      .join("")}</ul>`, String(shown.length));
  }

  if (c.routes.length) html += more("routes", T("routes"), `<p class="muted small">${T("routesHint")}</p>${renderRoutes(c.routes, false)}`, String(c.routes.length));
  return html;
}

function renderAnalysis(a) {
  lastAnalysis = a;
  const it = a.item;
  const s = a.summary;
  const c = a.craft;
  const chips = [];
  if (sampleShown) chips.push(T("sampleChip"));
  chips.push(esc(it.item_class));
  if (it.item_level) chips.push(`ilvl ${it.item_level}`);
  if (it.quality) chips.push(`Q ${it.quality}%`);
  if (it.stack_size) chips.push(`${T("stack")} ${it.stack_size}`);
  if (c) {
    if (c.max_per_side) chips.push(`${c.prefixes}P / ${c.suffixes}S`);
    const open = c.max_per_side ? 2 * c.max_per_side - c.prefixes - c.suffixes : 0;
    if (open > 0) chips.push(`${open} ${T("openSlots")}`);
    if (c.crafted) chips.push(T("craftedMod"));
    if (c.desecrated) chips.push(T("desecratedMod"));
    if (c.fractured) chips.push(T("fracturedMod"));
  } else if (s.prefixes != null) {
    chips.push(`${s.prefixes}P / ${s.suffixes}S`);
  }
  const chipHtml = chips.map((x) => `<span class="chip">${x}</span>`).join("") + (it.corrupted ? `<span class="chip bad">${T("corrupted")}</span>` : "");

  const implicits = it.mods.filter((m) => ["Implicit", "Rune", "Enchant"].includes(m.source));
  const w = a.waystone;
  const listMods = w ? [] : c ? implicits : it.mods;
  let html = `<div class="card">
    <div class="row"><div><div class="item-name ${it.rarity}">${esc(it.name)}</div>
    ${it.base_type !== it.name ? `<div class="sub">${esc(it.base_type)}</div>` : ""}
    <a class="small" href="#" data-url="${esc(dbLink(it))}" title="${T("dbLinkTip")}">poe2db ↗</a></div>
    <button id="back" class="ghost">${T("back")}</button></div>
    <div class="chips">${chipHtml}</div>
    ${listMods.length ? `<ul class="mods">${listMods.map((m) => `<li>${basicTag(m)}<span>${esc(m.text)}</span></li>`).join("")}</ul>` : ""}
  </div>`;

  html += a.warnings.map((w) => `<div class="notice">${esc(w)}</div>`).join("");
  html += renderWeapon(a.weapon) + renderCompare(a);

  let value = "";
  if (a.price || a.mechanic) {
    const m = a.mechanic;
    value = `<div class="card"><h2>${T("value")}</h2>
      ${a.price ? `<div class="row"><span class="big">${fmtEx(a.price.unit_ex)}</span><span class="muted">${esc(a.price.category)} · ${a.price.listings != null ? T("listings")(a.price.listings) : T("perUnit")}</span></div>` : ""}
      ${a.price?.listings != null && (a.price.exact === false || a.price.listings < 5) ? `<div class="meta">${T(a.price.exact === false ? "uniqueInexact" : "uniqueThin")}</div>` : ""}
      ${a.price?.stack_ex != null ? `<div class="row"><span>${T("stackTotal")}</span><strong>${fmtEx(a.price.stack_ex)}</strong></div>` : ""}
      ${m ? `<div class="row gap-top"><span>${esc(m.mechanic)}${m.tier ? ` · <strong>${esc(m.tier)}</strong>` : ""}</span><span class="vt ${m.value_tier}">${m.value_tier}</span></div>
        ${m.notes.map((n) => `<div class="meta">${esc(n)}</div>`).join("")}
        ${m.tier || m.notes.length ? unverified(m.verified) : ""}` : ""}
    </div>`;
  }

  // a Waystone gets its own check instead of the gear verdict and craft steps
  if (w) html += renderWaystone(w) + value;
  else if (c) html += renderCraft(c, it, value);
  else html += value;

  if (a.recipes.length) html += c ? more("conversions", T("conversions"), renderRecipes(a.recipes), String(a.recipes.length)) : `<div class="card"><h2>${T("conversions")}</h2>${renderRecipes(a.recipes)}</div>`;

  if (a.suggestions.length && !w) {
    html += `<div class="card"><h2>${T("oldSuggestions")}</h2>${a.suggestions
      .map(
        (g) => `<div class="step">
        <div class="row"><span class="title">${esc(g.title)}</span>${pill(`risk ${g.risk}`, T("risk")[g.risk])}</div>
        <div class="detail">${esc(g.detail)}</div>
        ${g.uses.length ? `<div class="meta">${g.uses.map(esc).join(" + ")} · ${fmtEx(g.cost_ex)}</div>` : ""}
      </div>`
      )
      .join("")}</div>`;
  }

  const box = $("#item-result");
  box.innerHTML = html;
  box.hidden = false;
  $("#item-empty").hidden = true;
  $("#back").addEventListener("click", resetItem);
  $("#arch-select")?.addEventListener("change", (e) => reanalyze(e.target.value));
  $("#trade-btn")?.addEventListener("click", () => invoke("open_link", { url: lastAnalysis.trade_url }).catch(showToast));
  for (const id of ["#ws-es", "#ws-uncapped"]) {
    $(id)?.addEventListener("change", async () => {
      try {
        settings = await invoke("set_waystone_profile", { es: $("#ws-es").checked, uncapped: $("#ws-uncapped").checked });
        reanalyze();
      } catch (e) {
        showToast(String(e));
      }
    });
  }
  $("#ws-copy")?.addEventListener("click", () => copySearch(w.search));
  $("#wear-btn")?.addEventListener("click", async () => {
    try {
      await invoke("wear_last");
      showToast(T("wearSaved"));
      loadWorn();
      reanalyze(lastAnalysis?.craft?.archetype?.id);
    } catch (e) {
      showToast(String(e));
    }
  });
  box.querySelectorAll("[data-mark]").forEach((b) =>
    b.addEventListener("click", async () => {
      try {
        // a second press on the same mark takes it away
        settings = await invoke("mark_waystone_mod", { id: b.dataset.id, mark: b.getAttribute("aria-pressed") === "true" ? "" : b.dataset.mark });
        reanalyze();
      } catch (e) {
        showToast(String(e));
      }
    }),
  );
}

async function copySearch(text) {
  try {
    await navigator.clipboard.writeText(text);
    showToast(T("wsCopied"));
  } catch (e) {
    showToast(String(e));
  }
}

/** "+#% to Fire Resistance" 20 -> 40 becomes "Fire Resistance  20% → 40%". */
function statRow(d) {
  const unit = /^\+?#%/.test(d.stat) ? "%" : "";
  const name = d.stat.replace(/^\+?#%? (to |increased )?/, "").replace(/^Adds # to # /, "");
  const num = (v) => `${Number(v.toFixed(1))}${unit}`;
  return `<li class="${d.better ? "up" : "down"}"><span class="arrow" aria-label="${esc(T(d.better ? "cmpUp" : "cmpDown"))}">${d.better ? "↑" : "↓"}</span><span>${esc(name)}</span><span class="cmp-num">${num(d.worn)} → <strong>${num(d.new)}</strong></span></li>`;
}

/** A weapon's own DPS, by damage type. */
function renderWeapon(w) {
  if (!w) return "";
  const n = (v) => Math.round(v);
  const parts = [["dpsPhys", w.physical], ["dpsElem", w.elemental], ["dpsChaos", w.chaos]].filter(([, v]) => v > 0);
  const extra = [
    parts.length > 1 ? parts.map(([k, v]) => `${T(k)} ${n(v)}`).join(" · ") : `${T(parts[0][0])}`,
    w.at_quality_20 ? T("dpsQ20")(n(w.at_quality_20)) : "",
  ].filter(Boolean);
  return `<div class="card weapon"><div class="headline">${n(w.total)} DPS</div><div class="meta">${extra.map(esc).join("<br>")}</div><p class="meta">${esc(T("dpsNote"))}</p></div>`;
}

// resistances of the worn gear: the penalty depends on where the player is
const RES = ["Fire", "Cold", "Lightning", "Chaos"];
const RES_CAP = 75;
const gearStage = () => localStorage.getItem("pc.gearStage") || localStorage.getItem("pc.act") || "map";
/** Chaos resistance has no penalty. */
const afterPenalty = (sum, i) => (i === 3 ? sum : sum - (gearStage() === "map" ? 60 : (Number(gearStage()) - 1) * 10));
const resPct = (v) => `${Math.round(v)}%`;
const stageName = (s) => (s === "map" ? T("gearMap") : `Act ${s}`);

function renderGear(t) {
  const rows = RES.map((r, i) => {
    const v = afterPenalty(t.resistances[i], i);
    const left = RES_CAP - Math.round(v);
    const state = i === 3 ? "" : left <= 0 ? "ok" : v < 30 ? "low" : "";
    return `<li class="${state}"><span>${r}</span><strong>${resPct(v)}</strong><span class="muted small">${i === 3 ? "" : esc(left > 0 ? T("gearShort")(left) : T("gearCapped"))}</span></li>`;
  }).join("");
  const stages = ["1", "2", "3", "4", "5", "6", "map"];
  return `<div class="card gear">${head(T("gearTitle"))}
    <label class="inline"><span>${esc(T("gearStage"))}</span><select id="gear-stage">${stages.map((s) => `<option value="${s}"${s === gearStage() ? " selected" : ""}>${esc(stageName(s))}</option>`).join("")}</select></label>
    <ul class="res">${rows}</ul>
    ${t.missing.length ? `<p class="meta">${esc(T("gearMissing")(t.missing.join(", ")))}</p>` : ""}
    <p class="meta">${esc(T("gearNote"))}</p></div>`;
}

/** "Fire 62% → 75%" for the resistances the swap changes. */
function renderSwap(s) {
  if (!s) return "";
  const rows = RES.map((r, i) => [r, afterPenalty(s.before[i], i), afterPenalty(s.after[i], i)]).filter(([, b, a]) => Math.round(b) !== Math.round(a));
  return `<h3>${esc(T("swapTitle")(stageName(gearStage())))}</h3><ul class="cmp">${rows
    .map(([r, b, a]) => `<li class="${a > b ? "up" : "down"}"><span class="arrow" aria-label="${esc(T(a > b ? "cmpUp" : "cmpDown"))}">${a > b ? "↑" : "↓"}</span><span>${r}</span><span class="cmp-num">${resPct(b)} → <strong>${resPct(a)}</strong></span></li>`)
    .join("")}</ul>`;
}

/** The copied item against the one saved as worn in that slot; without one, how to save it. */
function renderCompare(a) {
  if (!a.wearable || sampleShown) return "";
  const wear = `<button id="wear-btn">${esc(T("wearThis"))}</button>`;
  const c = a.compare;
  if (!c) return `<div class="card wear-hint"><span class="muted">${esc(T("wearHint"))}</span>${wear}</div>`;
  if (c.verdict === "same") return `<div class="notice good">${esc(T("cmpSame"))}</div>`;
  const TOP = 6;
  const rows = (l) => `<ul class="cmp">${l.map(statRow).join("")}</ul>`;
  // the biggest changes of both directions stay in sight
  const ups = c.diffs.filter((d) => d.better);
  const downs = c.diffs.filter((d) => !d.better);
  const nDown = Math.min(downs.length, Math.max(TOP / 2, TOP - ups.length));
  const top = [...ups.slice(0, TOP - nDown), ...downs.slice(0, nDown)];
  const rest = [...ups.slice(TOP - nDown), ...downs.slice(nDown)];
  return `<div class="card compare ${c.verdict}">
    <div class="headline">${esc(T("cmpVerdict")[c.verdict])}</div>
    <div class="meta">${esc(T("cmpWith")(c.worn_name))}</div>
    ${top.length ? rows(top) : `<p>${esc(T("cmpEqual"))}</p>`}
    ${rest.length ? more("cmp-rest", T("cmpRest"), rows(rest), String(rest.length)) : ""}
    ${renderSwap(a.swap)}
    <p class="meta">${esc(T("cmpNote"))}</p>
    <div class="row-actions">${wear}</div>
  </div>`;
}

/** The worn items, on the empty Item page. */
async function loadWorn() {
  const list = await invoke("worn_items").catch(() => []);
  const totals = list.length ? await invoke("gear_totals").catch(() => null) : null;
  $("#worn-box").innerHTML = list.length
    ? (totals ? renderGear(totals) : "") + more("worn", T("wornTitle"), `<ul class="worn">${list
        .map((w) => `<li><span class="muted">${esc(w.class)}</span> <span>${esc(w.name)}</span><button class="ghost" data-unwear="${w.index}" data-class="${esc(w.class)}">${esc(T("wornRemove"))}</button></li>`)
        .join("")}</ul>`, String(list.length))
    : "";
}
$("#worn-box").addEventListener("change", (e) => {
  if (e.target.id !== "gear-stage") return;
  localStorage.setItem("pc.gearStage", e.target.value);
  loadWorn();
});
$("#worn-box").addEventListener("click", async (e) => {
  const b = e.target.closest("[data-unwear]");
  if (!b) return;
  await invoke("remove_worn", { class: b.dataset.class, index: Number(b.dataset.unwear) }).catch((err) => showToast(String(err)));
  loadWorn();
});

// ---------------------------------------------------------------- Waystone search builder

let wsOptions = [];
// what the player picked; before the first pick, the modifiers the app calls deadly are avoided
let wsPick = JSON.parse(localStorage.getItem("pc.waystoneSearch") || "null");

const SEARCH_MAX = 250; // the game's search boxes take this many characters

/** "tier: 1[5-9]" for 15 and up; the game's search understands regular expressions. */
function tierSearch(min) {
  if (!(min > 1)) return "";
  if (min >= 10) return `"tier: 1[${min - 10}-9]"`;
  return `"tier: ([${min}-9]|1\\d)"`;
}

function waystoneSearch(pick) {
  const text = (ids) => wsOptions.filter((o) => ids.includes(o.id)).map((o) => o.search).join("|");
  const avoid = text(pick.avoid);
  const want = text(pick.want);
  return [avoid && `"!${avoid}"`, want && `"${want}"`, tierSearch(pick.tier)].filter(Boolean).join(" ");
}

async function loadWaystoneSearch() {
  const box = $("#ws-build");
  box.hidden = itemKind !== "waystone";
  if (box.hidden) return;
  wsOptions = await invoke("waystone_options").catch(() => []);
  drawWaystoneSearch();
}

function drawWaystoneSearch() {
  const pick = wsPick ?? { avoid: wsOptions.filter((o) => o.danger === "deadly").map((o) => o.id), want: [], tier: 1 };
  const order = { deadly: 0, hard: 1, annoying: 2, ok: 3 };
  const btn = (o, kind) => `<button class="mark ${kind}" data-ws-pick="${kind}" data-id="${esc(o.id)}" aria-pressed="${pick[kind].includes(o.id)}">${esc(T(kind === "avoid" ? "wsbAvoid" : "wsbWant"))}</button>`;
  const text = waystoneSearch(pick);
  const over = text.length > SEARCH_MAX;
  $("#ws-build").innerHTML = more(
    "ws-build",
    T("wsbTitle"),
    `<p class="muted">${esc(T("wsbIntro"))}</p>
    <div class="ws-search"><code id="wsb-out">${esc(text) || "—"}</code><button id="wsb-copy" class="primary" ${text && !over ? "" : "disabled"}>${esc(T("copy"))}</button></div>
    <p class="meta ${over ? "err" : ""}">${text.length} / ${SEARCH_MAX}${over ? ` · ${esc(T("wsbLong"))}` : ""}</p>
    <label class="inline"><span>${esc(T("wsbTier"))}</span><select id="wsb-tier">${Array.from({ length: 16 }, (_, i) => `<option value="${i + 1}"${pick.tier === i + 1 ? " selected" : ""}>${i ? `${i + 1}+` : esc(T("wsbAny"))}</option>`).join("")}</select></label>
    <ul class="wsb-list">${[...wsOptions]
      .sort((a, b) => order[a.danger] - order[b.danger])
      .map((o) => `<li><span>${esc(o.label)} <span class="ws-d ${o.danger}">${esc(T("wsDanger")[o.danger])}</span></span><span class="marks">${btn(o, "avoid")}${btn(o, "want")}</span></li>`)
      .join("")}</ul>`,
  );
  $("#wsb-copy")?.addEventListener("click", () => copySearch(text));
  const save = (next) => {
    wsPick = next;
    localStorage.setItem("pc.waystoneSearch", JSON.stringify(next));
    drawWaystoneSearch();
  };
  $("#wsb-tier")?.addEventListener("change", (e) => save({ ...pick, tier: Number(e.target.value) }));
  document.querySelectorAll("[data-ws-pick]").forEach((b) =>
    b.addEventListener("click", () => {
      const { wsPick: kind, id } = b.dataset;
      const on = pick[kind].includes(id);
      const next = { ...pick, avoid: pick.avoid.filter((x) => x !== id), want: pick.want.filter((x) => x !== id) };
      if (!on) next[kind].push(id);
      save(next);
      document.querySelector(`[data-ws-pick="${kind}"][data-id="${id}"]`)?.focus();
    }),
  );
}

/** A Waystone's modifiers with their danger, the run/avoid verdict and the stash search string. */
function renderWaystone(w) {
  const order = { deadly: 0, hard: 1, unknown: 2, annoying: 3, ok: 4 };
  const mods = [...w.mods].sort((x, y) => order[x.danger] - order[y.danger]);
  const count = w.mods.filter((m) => m.danger === (w.verdict === "avoid" ? "deadly" : "hard")).length;
  const mark = (m, kind, label) => `<button class="mark ${kind}" data-mark="${kind}" data-id="${esc(m.id)}" aria-pressed="${m.marked && m.danger === kind}">${esc(T(label))}</button>`;
  return `<div class="card ws ${w.verdict}">
    <div class="headline ws-verdict ${w.verdict}">${esc(T("wsHeadline")[w.verdict](count))}</div>
    <p>${esc(w.reason)}</p>
    <div class="ws-profile"><label class="check"><input type="checkbox" id="ws-es" ${settings.waystone_es ? "checked" : ""}> ${esc(T("wsEs"))}</label>
      <label class="check"><input type="checkbox" id="ws-uncapped" ${settings.waystone_uncapped ? "checked" : ""}> ${esc(T("wsUncapped"))}</label></div>
    ${mods.length ? `<ul class="mods ws-mods">${mods
      .map((m) => `<li><span class="ws-d ${m.danger}">${esc(T("wsDanger")[m.danger])}</span><span class="ws-text">${esc(m.text)}${m.raised ? ` <span class="pill warn">${esc(T("wsRaised"))}</span>` : ""}${m.why ? `<span class="meta">${esc(m.why)}</span>` : ""}</span>${m.id ? `<span class="marks">${mark(m, "deadly", "wsMarkDeadly")}${mark(m, "ok", "wsMarkOk")}</span>` : ""}</li>`)
      .join("")}</ul><p class="meta">${esc(T("wsMarkHint"))}</p>` : w.verdict === "identify" ? "" : `<p class="muted">${esc(T("wsNoMods"))}</p>`}
    ${w.props.length ? `<div class="meta">${w.props.map(esc).join(" · ")}</div>` : ""}
    ${w.search ? `<div class="ws-search"><span class="muted small">${esc(T("wsSearch"))}</span> <code>${esc(w.search)}</code> <button id="ws-copy" class="ghost">${esc(T("copy"))}</button></div>` : ""}
  </div>`;
}

async function reanalyze(archetype) {
  try {
    const keep = $("main").scrollTop;
    renderAnalysis(await invoke("reanalyze", { archetype: archetype ?? null }));
    $("main").scrollTop = keep;
  } catch (e) {
    renderError(e);
  }
}

function renderError(msg) {
  $("#item-result").innerHTML = `<div class="card"><div class="notice">${esc(msg)}</div><button id="back">${T("back")}</button></div>`;
  $("#item-result").hidden = false;
  $("#item-empty").hidden = true;
  $("#back").addEventListener("click", resetItem);
}

function resetItem() {
  lastAnalysis = null;
  $("#item-result").hidden = true;
  $("#item-empty").hidden = false;
}

async function analyzeText(text, sample = false) {
  sampleShown = sample;
  try {
    renderAnalysis(await invoke("analyze_text", { text, archetype: null }));
  } catch (e) {
    renderError(e);
  }
}
$("#analyze-paste").addEventListener("click", () => analyzeText($("#paste").value));

// to try the page without the game: the text the game itself would copy
const SAMPLES = {
  item: "Item Class: Boots\nRarity: Rare\nGale Track\nDragonscale Boots\n--------\nItem Level: 82\n--------\n35% increased Movement Speed\n+40% to Fire Resistance\n+38% to Cold Resistance\n+12 to Dexterity\n",
  waystone:
    "Item Class: Waystones\nRarity: Rare\nGraven Intent\nWaystone (Tier 15)\n--------\nWaystone Tier: 15\n--------\nItem Level: 81\n--------\n-9% maximum Player Resistances\nArea has patches of Chilled Ground\nMonsters have 34% chance to Poison on Hit\n--------\nCan be used in a Map Device, allowing you to enter a Map. Waystones can only be used once.\n",
};
$("#item-sample").addEventListener("click", () => analyzeText(SAMPLES[itemKind], true));

/** The empty Item page answers one of two questions: is this item worth anything, or should I run this Waystone. */
function setItemKind(kind) {
  itemKind = kind;
  $("#item-title").textContent = T("itemTitle")[kind];
  $("#item-intro").textContent = T("itemIntro")[kind];
  $("#item-sample").textContent = T("itemSample")[kind];
  loadWaystoneSearch();
  loadWorn();
}

function showToast(msg) {
  const t = document.createElement("div");
  t.className = "toast";
  t.textContent = msg;
  document.body.appendChild(t);
  setTimeout(() => t.remove(), 4000);
}

// ---------------------------------------------------------------- hedef item -> craft rotasi

// target mods the user marked "take what lands" (left out of the route)
let rcOptional = new Set();
// currencies the player won't use; kept across items (what you own doesn't change per item)
let rcExclude = new Set(JSON.parse(localStorage.getItem("rcExclude") || "[]"));
const saveExclude = () => localStorage.setItem("rcExclude", JSON.stringify([...rcExclude]));

// the target mod the starting base has fractured (null: the route starts from a white base)
let rcFracture = null;

/** What to start from: each with the most it is worth and its trade search. */
function renderStarts(list) {
  if (!list?.length) return "";
  const rows = list
    .map((s, i) => {
      const worth = s.worth_ex != null ? `<div class="meta">${esc(T("rsWorth")(fmtEx(s.worth_ex)))}</div>` : "";
      const link = s.trade_url ? `<button class="rs-trade" data-i="${i}">${esc(T("rsTrade"))} ↗</button>` : `<span class="muted small">${esc(T("rsNoTrade"))}</span>`;
      const use = s.fracture ? `<button class="ghost rs-use" data-i="${i}">${esc(T("rsUse"))}</button>` : "";
      return `<div class="step rs${s.recommended ? " first" : ""}">
        <div class="row"><span class="title">${esc(s.title)}</span>${s.recommended ? `<span class="row-end">${pill("budget low", T("rsBest"))}</span>` : ""}</div>
        <div class="detail">${esc(s.detail)}</div>${worth}
        <div class="row-actions">${link}${use}</div>
      </div>`;
    })
    .join("");
  const back = rcFracture ? `<p><button class="chip-btn rs-back">${esc(T("rsBack"))}</button></p>` : "";
  return more("starts", T("rsTitle"), `<p class="muted small">${esc(T("rsHint"))}</p>${back}${rows}`, list.find((s) => s.recommended)?.title ?? "");
}

/** The numbered steps of a route. */
const routeSteps = (steps) =>
  steps
    .map((s, i) => {
      const odds = s.p != null ? `<span class="odds"><strong>${pct(s.p)}</strong>${s.tries && s.p < 1 ? ` <span class="muted">${T("rcTries")(Math.ceil(s.tries))}</span>` : ""}</span>` : "";
      const cost = s.uses.length
        ? `<div class="meta">${s.uses.map(esc).join(" + ")} · ${s.cost_ex == null ? T("missingPrice") : `<strong>${fmtEx(s.cost_ex)}</strong> ${T("perTry")}`}${s.expected_ex != null && s.p != null && s.p < 1 ? ` · ≈ ${fmtEx(s.expected_ex)} ${T("expected")}` : ""}</div>`
        : "";
      return `<div class="step${i === 0 ? " first" : ""}">
        <div class="row"><span class="title">${i + 1}. ${esc(s.title)}</span><span class="row-end">${odds}</span></div>
        <div class="detail">${esc(s.detail)}</div>
        ${cost}
        ${s.on_miss ? `<div class="warn">${esc(T("rcMiss"))}: ${esc(s.on_miss)}</div>` : ""}
      </div>`;
    })
    .join("");

function renderRecipe(r) {
  const tier = (m) => (m.tier ? `<span class="tier ${m.tier === 1 ? "great" : m.tier <= 2 ? "good" : "ok"}">T${m.tier}<small>/${m.tiers}</small></span>` : "");
  const targets = r.targets
    .map((m, i) => {
      const can = m.kind !== "unknown" && m.kind !== "fractured";
      const box = can ? `<input type="checkbox" class="rc-need" data-i="${i}" ${m.kind === "optional" ? "" : "checked"} title="${esc(T("rcNeedTip"))}">` : "";
      return `<tr class="${m.kind === "optional" ? "muted" : ""}"><td>${box}</td><td class="side">${T("side")[m.affix] ?? "·"}</td><td>${esc(m.text)}</td><td class="num">${tier(m)}</td><td>${pill(m.kind === "unknown" ? "warn" : "", T("rcKind")[m.kind] ?? m.kind)}</td></tr>`;
    })
    .join("");
  const steps = routeSteps(r.steps);
  const total = r.total_ex != null ? `<p class="lead">${esc(T("rcTotal")(fmtEx(r.total_ex), r.partial))}</p>` : "";
  // lines the engine couldn't read are named above the route; its own note says the same, so it is left out
  const unknown = r.targets.filter((m) => m.kind === "unknown").map((m) => m.text);
  const warn = unknown.length ? `<div class="notice">${esc(T("rcUnknown")(unknown.map((u) => `"${u}"`).join(", ")))}</div>` : "";
  const noteList = r.notes.filter((n) => !unknown.length || !n.endsWith(unknown.join(" · ")));
  const notes = noteList.map((n) => `<li>${esc(n)}</li>`).join("");
  const shop = (r.shopping ?? [])
    .map((x) => {
      const out = x.item === r.base ? "" : `<button class="chip-btn rc-ex" data-item="${esc(x.item)}" title="${esc(T("rcExTip"))}">${esc(T("rcEx"))}</button>`;
      return `<tr><td class="num">${x.qty}×</td><td>${esc(x.item)}</td><td class="num muted">${x.unit_ex != null ? fmtEx(x.unit_ex) : x.item === r.base ? "" : T("missingPrice")}</td><td>${out}</td></tr>`;
    })
    .join("");
  const excl = [...rcExclude].map((n) => `<button class="chip-btn rc-unex" data-item="${esc(n)}" title="${esc(T("rcUnexTip"))}">${esc(n)} ×</button>`).join(" ");
  return `${warn}<h3>${esc(T("rcTargets"))} · ${esc(r.base)} · ilvl ${r.min_ilvl}+</h3>
    <p class="muted small">${esc(T("rcNeedHint"))}</p>
    <table class="modtable rc-targets"><tbody>${targets}</tbody></table>
    ${renderStarts(r.starts)}
    <h3>${esc(T("rcSteps"))}</h3>${steps}${total}
    ${r.trade_url ? `<p><button id="rc-trade">${esc(T("rcTrade"))} ↗</button> <span class="muted small">${esc(T("rcTradeHint"))}</span></p>` : ""}
    ${r.total_ex != null ? `<div class="rc-buy"><label>${esc(T("rcBuyLabel"))} <input id="rc-buy" type="number" min="0" step="any" placeholder="${esc(T("rcBuyPh"))}" value="${rcBuy.v ?? ""}"></label> <select id="rc-buy-unit"><option value="div"${rcBuy.unit === "div" ? " selected" : ""}>div</option><option value="ex"${rcBuy.unit === "ex" ? " selected" : ""}>ex</option></select><div id="rc-buy-out">${buyVsCraft(r)}</div></div>` : ""}
    ${excl ? `<p class="rc-excl"><span class="muted small">${esc(T("rcExcluded"))}</span> ${excl}</p>` : ""}
    ${more("shop", T("rcShop"), shop ? `<table class="modtable"><tbody>${shop}</tbody></table><p class="muted small">${esc(T("rcShopNote"))}</p>` : "", T("rcShopHint"))}
    ${more("notes", T("rcNotes"), notes ? `<ul class="muted small">${notes}</ul>` : "", String(noteList.length))}`;
}

let rcLast = null;
// the price the user saw for the finished item on trade (kept while the same item is rebuilt)
let rcBuy = { v: null, unit: "div" };

/** Buying the finished item against the route's expected (average) cost. */
function buyVsCraft(r) {
  const v = Number(rcBuy.v);
  if (!rcBuy.v || !(v > 0) || r.total_ex == null) return "";
  if (rcBuy.unit === "div" && !(divineInEx > 0)) return "";
  const buy = rcBuy.unit === "div" ? v * divineInEx : v;
  const craft = r.total_ex;
  const d = Math.abs(buy - craft);
  const verdict = d <= 0.1 * Math.max(buy, craft) ? T("rcBuyEven") : buy < craft ? T("rcBuyCheaper")(fmtEx(d)) : T("rcCraftCheaper")(fmtEx(d));
  return `<p class="lead">${esc(T("rcBuyVs")(fmtEx(buy), fmtEx(craft)))} <strong>${esc(verdict)}</strong></p>
    <p class="muted small">${esc(T("rcBuyNote"))}${r.partial ? " " + esc(T("rcBuyPartial")) : ""}</p>`;
}

async function buildRecipe(keep = false) {
  const text = $("#rc-text").value.trim();
  if (!text) return;
  if (!keep) {
    rcOptional = new Set();
    rcFracture = null;
    rcBuy = { v: null, unit: rcBuy.unit };
  }
  try {
    rcLast = await invoke("recipe_text", { text, optional: [...rcOptional], exclude: [...rcExclude], fracture: rcFracture });
    $("#recipe-result").innerHTML = renderRecipe(rcLast);
  } catch (e) {
    $("#recipe-result").innerHTML = `<div class="notice">${esc(e)}</div>`;
  }
}

async function readImage(call) {
  $("#rc-status").textContent = T("rcReading");
  try {
    const o = await call();
    $("#rc-text").value = o.text;
    $("#rc-status").textContent = o.found ? T("rcRead") : T("rcNoBase");
    if (o.found) await buildRecipe();
  } catch (e) {
    $("#rc-status").textContent = "";
    showToast(e);
  }
}

const fileToDataUrl = (f) =>
  new Promise((ok, fail) => {
    const r = new FileReader();
    r.onload = () => ok(r.result);
    r.onerror = () => fail(r.error);
    r.readAsDataURL(f);
  });

$("#rc-go").addEventListener("click", () => buildRecipe());
$("#recipe-result").addEventListener("click", (e) => {
  const start = rcLast?.starts?.[e.target.closest(".rs-trade, .rs-use")?.dataset.i];
  if (start && e.target.closest(".rs-trade")) return void invoke("open_link", { url: start.trade_url }).catch(showToast);
  if (start || e.target.closest(".rs-back")) {
    rcFracture = start ? start.fracture : null;
    return void buildRecipe(true);
  }
  const ex = e.target.closest(".rc-ex, .rc-unex");
  if (ex) {
    if (ex.classList.contains("rc-ex")) rcExclude.add(ex.dataset.item);
    else rcExclude.delete(ex.dataset.item);
    saveExclude();
    buildRecipe(true);
    return;
  }
  if (e.target.closest("#rc-trade") && rcLast?.trade_url) invoke("open_link", { url: rcLast.trade_url }).catch(showToast);
});
$("#recipe-result").addEventListener("input", (e) => {
  if (!e.target.closest("#rc-buy, #rc-buy-unit") || !rcLast) return;
  rcBuy = { v: $("#rc-buy").value, unit: $("#rc-buy-unit").value };
  $("#rc-buy-out").innerHTML = buyVsCraft(rcLast);
});
$("#recipe-result").addEventListener("change", (e) => {
  const box = e.target.closest(".rc-need");
  if (!box || !rcLast) return;
  const m = rcLast.targets[Number(box.dataset.i)];
  if (!m) return;
  if (box.checked) rcOptional.delete(m.text);
  else rcOptional.add(m.text);
  buildRecipe(true);
});
$("#rc-clip").addEventListener("click", () => readImage(() => invoke("ocr_clipboard")));
$("#rc-file-btn").addEventListener("click", () => $("#rc-file").click());
$("#rc-file").addEventListener("change", (e) => {
  const f = e.target.files?.[0];
  if (f) readImage(async () => invoke("ocr_image", { data: await fileToDataUrl(f) }));
  e.target.value = "";
});
// Ctrl+V anywhere on the Craft page: a screenshot is read, item text goes straight to the route
document.addEventListener("paste", (e) => {
  if (currentTab !== "craft") return;
  const img = [...(e.clipboardData?.items ?? [])].find((i) => i.type.startsWith("image/"));
  if (img) {
    e.preventDefault();
    const f = img.getAsFile();
    if (craftView === "rework") {
      fileToDataUrl(f)
        .then((data) => invoke("ocr_image", { data }))
        .then((o) => readRework(o.text))
        .catch(showToast);
      return;
    }
    setCraftView("route");
    readImage(async () => invoke("ocr_image", { data: await fileToDataUrl(f) }));
    return;
  }
  if (e.target.closest?.("input, textarea")) return;
  const text = e.clipboardData?.getData("text/plain") ?? "";
  if (!text.trim()) return;
  e.preventDefault();
  if (craftView === "rework") return void readRework(text);
  setCraftView("route");
  $("#rc-text").value = text;
  buildRecipe();
});

// ---------------------------------------------------------------- eldeki item -> istenen hale rota

// the item read, and per slot what the player chose: "keep", "any" or a wish (index) with its tier (index)
let rw = null;
let rwLast = null;
// counts requests: an answer that comes after a newer one is dropped
let rwRun = 0;

/** A mod text without its numbers: "+(36-40)% to Cold Resistance" -> "+#% to Cold Resistance". */
const modShape = (text) => text.replace(/\n/g, " / ").replace(/\(?\d[\d.]*(?:[-–—]\d[\d.]*)?\)?/g, "#");

async function readRework(text) {
  if (text != null) $("#rw-text").value = text;
  const raw = $("#rw-text").value.trim();
  if (!raw) return;
  rwRun++;
  rwLast = null;
  $("#rw-result").innerHTML = "";
  try {
    const s = await invoke("rework_slots", { text: raw });
    const slots = [];
    for (const [affix, max] of [["prefix", s.max_prefix], ["suffix", s.max_suffix]]) {
      const own = s.mods.map((m, i) => ({ ...m, i })).filter((m) => m.affix === affix);
      for (let k = 0; k < Math.max(max, own.length); k++) slots.push({ affix, mod: own[k] ?? null, pick: own[k] ? "keep" : "any", tier: 0 });
    }
    rw = { ...s, text: raw, slots };
    renderReworkSlots();
  } catch (e) {
    rw = null;
    $("#rw-slots").innerHTML = `<div class="notice">${esc(e)}</div>`;
  }
}

function renderReworkSlots() {
  const rows = rw.slots
    .map((s, n) => {
      const head = `${n === 0 || rw.slots[n - 1].affix !== s.affix ? `<h3>${esc(T("rwSide")[s.affix])}</h3>` : ""}`;
      const name = s.mod ? esc(s.mod.text) : `<span class="muted">${esc(T("rwEmpty"))}</span>`;
      const tier = s.mod?.tier ? ` <span class="tier ok">T${s.mod.tier}<small>/${s.mod.tiers}</small></span>` : "";
      if (s.mod?.fractured) return `${head}<div class="rw-slot"><div class="rw-mod">${name}${tier}</div><div>${pill("", "fractured")}</div></div>`;
      const opt = (v, label) => `<option value="${v}"${String(s.pick) === String(v) ? " selected" : ""}>${esc(label)}</option>`;
      const group = (kind) => {
        const list = rw.wishes.map((w, i) => [w, i]).filter(([w]) => w.affix === s.affix && w.kind === kind);
        const label = ([w, i]) => opt(i, kind === "essence" ? `${modShape(w.tiers[0].text)} (${w.via})` : modShape(w.tiers[0].text));
        return list.length ? `<optgroup label="${esc(T("rwKind")[kind])}">${list.map(label).join("")}</optgroup>` : "";
      };
      const wish = rw.wishes[s.pick];
      const tiers =
        wish?.tiers.length > 1
          ? `<select class="rw-tier" data-n="${n}" aria-label="${esc(T("rwTier"))}">${wish.tiers.map((x, i) => `<option value="${i}"${i === s.tier ? " selected" : ""}>${esc(T("rwTierOpt")(x.tier, x.text.replace(/\n/g, " / ")))}</option>`).join("")}</select>`
          : "";
      return `${head}<div class="rw-slot${s.mod && s.pick !== "keep" ? " gone" : ""}">
        <div class="rw-mod">${name}${tier}</div>
        <div class="rw-pick"><select class="rw-choice" data-n="${n}" aria-label="${esc(T("rwChoice"))}">
          ${s.mod ? opt("keep", T("rwKeep")) : ""}${opt("any", s.mod ? T("rwAny") : T("rwAnyEmpty"))}${group("normal")}${group("essence")}${group("desecrated")}
        </select>${tiers}</div>
      </div>`;
    })
    .join("");
  $("#rw-slots").innerHTML = `<p class="muted small">${esc(rw.base)} · ilvl ${rw.ilvl}. ${esc(T("rwSlotsHint"))}</p>${rows}<button id="rw-go" class="primary">${esc(T("rwGo"))}</button>`;
}

function renderRework(r) {
  const cheaper = r.scratch_ex != null && r.start_over;
  const scratch = r.scratch_ex != null ? `<div class="${cheaper ? "notice" : "muted small"}">${esc((cheaper ? T("rwScratchCheaper") : T("rwScratch"))(fmtEx(r.scratch_ex)))}</div>` : "";
  const ruin = r.ruin >= 0.001 ? `<div class="notice">${esc(T("rwRuin")(pct(r.ruin)))}</div>` : "";
  const shop = r.shopping
    .map(
      (x) =>
        `<tr><td class="num">~${x.qty}×</td><td>${esc(x.item)}</td><td class="num muted">${x.unit_ex != null ? fmtEx(x.unit_ex) : ""}</td><td><button class="chip-btn rc-ex" data-item="${esc(x.item)}" title="${esc(T("rcExTip"))}">${esc(T("rcEx"))}</button></td></tr>`,
    )
    .join("");
  return `<h3>${esc(T("rwRoute"))}</h3><p class="lead">${esc(T("rcTotal")(fmtEx(r.total_ex), false))}</p>${scratch}${ruin}
    ${routeSteps(r.steps)}
    <p class="muted small">${esc(T("rwAgain"))}</p>
    ${r.trade_url ? `<p><button id="rw-trade">${esc(T("rcTrade"))} ↗</button> <span class="muted small">${esc(T("rcTradeHint"))}</span></p>` : ""}
    ${more("rwshop", T("rcShop"), `<table class="modtable"><tbody>${shop}</tbody></table><p class="muted small">${esc(T("rwShopNote"))}</p>`, T("rcShopHint"))}
    ${more("rwnotes", T("rcNotes"), `<ul class="muted small">${r.notes.map((n) => `<li>${esc(n)}</li>`).join("")}</ul>`, String(r.notes.length))}`;
}

async function buildRework() {
  if (!rw) return;
  const run = ++rwRun;
  const keep = rw.slots.filter((s) => s.mod && s.pick === "keep").map((s) => s.mod.i);
  const want = rw.slots.filter((s) => rw.wishes[s.pick]).map((s) => rw.wishes[s.pick].tiers[s.tier].id);
  $("#rw-result").innerHTML = `<p class="muted">${esc(T("rwBusy"))}</p>`;
  let html;
  try {
    const r = await invoke("rework_route", { text: rw.text, keep, want, exclude: [...rcExclude] });
    if (run !== rwRun) return;
    rwLast = r;
    html = renderRework(r);
  } catch (e) {
    if (run !== rwRun) return;
    rwLast = null;
    html = `<div class="notice">${esc(e)}</div>`;
  }
  // shown with an error too: skipping a currency can be what leaves no route
  const excl = [...rcExclude].map((n) => `<button class="chip-btn rc-unex" data-item="${esc(n)}" title="${esc(T("rcUnexTip"))}">${esc(n)} ×</button>`).join(" ");
  $("#rw-result").innerHTML = html + (excl ? `<p class="rc-excl"><span class="muted small">${esc(T("rcExcluded"))}</span> ${excl}</p>` : "");
}

$("#rw-read").addEventListener("click", () => readRework());
$("#rw-slots").addEventListener("click", (e) => {
  if (e.target.closest("#rw-go")) buildRework();
});
$("#rw-slots").addEventListener("change", (e) => {
  const s = rw?.slots[e.target.dataset.n];
  if (!s) return;
  if (e.target.classList.contains("rw-tier")) s.tier = Number(e.target.value);
  else {
    s.pick = e.target.value;
    // the third tier: good, without the price of the very best
    s.tier = Math.min(2, (rw.wishes[s.pick]?.tiers.length ?? 1) - 1);
  }
  // the route shown was for the old choice
  rwRun++;
  $("#rw-result").innerHTML = "";
  const n = e.target.dataset.n;
  const cls = e.target.classList.contains("rw-tier") ? ".rw-tier" : ".rw-choice";
  renderReworkSlots();
  $(`${cls}[data-n="${n}"]`)?.focus();
});
$("#rw-result").addEventListener("click", (e) => {
  const ex = e.target.closest(".rc-ex, .rc-unex");
  if (ex) {
    if (ex.classList.contains("rc-ex")) rcExclude.add(ex.dataset.item);
    else rcExclude.delete(ex.dataset.item);
    saveExclude();
    return void buildRework();
  }
  if (e.target.closest("#rw-trade") && rwLast?.trade_url) invoke("open_link", { url: rwLast.trade_url }).catch(showToast);
});

// ---------------------------------------------------------------- craft planlayici

// "route": make the item I want; "rework": change the item I have; "mods": what can roll on a base
let craftView = "route";
function setCraftView(view) {
  craftView = view;
  setSeg("craft", view);
  $("#recipe-card").hidden = view !== "route";
  $("#rework-card").hidden = view !== "rework";
  $("#planner").hidden = view !== "mods";
}
document.querySelectorAll("[data-craft]").forEach((b) =>
  b.addEventListener("click", () => {
    craftView = b.dataset.craft;
    loadCraft();
  }),
);

async function loadCraft() {
  setCraftView(craftView);
  if (craftView !== "mods") return;
  if (!craftClasses.length) {
    craftClasses = await invoke("craft_classes");
    $("#c-class").innerHTML = craftClasses.map((c, i) => `<option value="${i}">${esc(c.class)}</option>`).join("");
    const boots = craftClasses.findIndex((c) => c.class === "Boots");
    if (boots >= 0) $("#c-class").value = boots;
    fillCraftClass();
  }
  await renderPlan();
}

function fillCraftClass() {
  const c = craftClasses[$("#c-class").value];
  if (!c) return;
  $("#c-arch").innerHTML = c.archetypes.map((a) => `<option value="${esc(a.id)}">${esc(a.name)}</option>`).join("");
  // Yuksek seviye base'ler once
  const bases = [...c.bases].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
  $("#c-base").innerHTML = bases.map(([n, l]) => `<option value="${esc(n)}">${esc(n)} (${T("dropLevel")} ${l})</option>`).join("");
}

async function renderPlan() {
  const base = $("#c-base").value;
  if (!base) {
    $("#craft-result").innerHTML = `<p class="muted">${T("noBase")}</p>`;
    return;
  }
  const ilvl = Math.max(1, Math.min(100, parseInt($("#c-ilvl").value, 10) || 82));
  let p;
  try {
    p = await invoke("plan_base", { base, ilvl, archetype: $("#c-arch").value || null });
  } catch (e) {
    $("#craft-result").innerHTML = `<div class="notice">${esc(e)}</div>`;
    return;
  }
  const groups = { core: [], want: [], other: [] };
  for (const f of p.families) groups[f.relevance].push(f);
  const famRows = (list) =>
    list
      .map(
        (f) => `<tr>
        <td class="side" title="${esc(T("sideLong")[f.affix])}">${T("side")[f.affix] ?? "·"}</td>
        <td>${esc(f.best_text)}</td>
        <td class="num"><span class="tier ${f.best_tier === 1 ? "great" : f.best_tier <= 2 ? "good" : "ok"}">T${f.best_tier}<small>/${f.tiers}</small></span></td>
        <td class="num muted">${f.best_tier > 1 ? esc(T("topAt")(f.top_ilvl)) : ""}</td>
      </tr>`
      )
      .join("");
  let html = "";
  if (p.archetype_note) html += `<div class="notice">${esc(p.archetype_note)}</div>`;
  // the page answers "which mods can roll", so they come before the routes
  html += `<div class="card">${head(T("families"), T("familiesHint")(p.families.length))}`;
  for (const k of ["core", "want", "other"]) {
    if (!groups[k].length) continue;
    const body = `<table class="modtable"><tbody>${famRows(groups[k])}</tbody></table>`;
    html += k === "other"
      ? `<details class="fam-group"><summary>${T("relHeader")[k]} (${groups[k].length})</summary>${body}</details>`
      : `<h3>${T("relHeader")[k]} (${groups[k].length})</h3>${body}`;
  }
  html += `</div>`;
  if (p.routes.length) html += more("plan-routes", T("routes"), `<p class="muted small">${T("routesHint")}</p>${renderRoutes(p.routes, true)}`, String(p.routes.length));
  $("#craft-result").innerHTML = html;
}

$("#c-class").addEventListener("change", () => {
  fillCraftClass();
  renderPlan();
});
for (const id of ["#c-arch", "#c-base", "#c-ilvl"]) $(id).addEventListener("change", renderPlan);

// ---------------------------------------------------------------- fiyatlar

// "rewards": what a drop is worth; "convert": profitable conversions
let pricesView = "rewards";
async function loadPrices() {
  setSeg("prices", pricesView);
  $("#prices-rewards").hidden = pricesView !== "rewards";
  $("#prices-convert").hidden = pricesView !== "convert";
  await (pricesView === "rewards" ? loadMechanics() : loadOpps());
}
document.querySelectorAll("[data-prices]").forEach((b) =>
  b.addEventListener("click", () => {
    pricesView = b.dataset.prices;
    loadPrices();
  }),
);

// every category in one list, so a drop can be searched without knowing where it belongs
const ALL_PRICES = "all";
const MAX_ROWS = 200;
function allPrices() {
  const seen = new Map();
  for (const m of mechanics) for (const i of m.items) if (!seen.has(i.name)) seen.set(i.name, { ...i, group: m.name });
  return { summary: T("allPricesHint"), verified: true, items: [...seen.values()].sort((a, b) => b.ex - a.ex) };
}

async function loadMechanics() {
  mechanics = await invoke("get_mechanics");
  const sel = $("#mech-select");
  const prev = sel.value;
  sel.innerHTML = `<option value="${ALL_PRICES}">${esc(T("allPrices"))}</option>` + mechanics.map((m) => `<option value="${m.id}">${esc(m.name)} (${m.items.length})</option>`).join("");
  if (prev && mechanics.some((m) => m.id === prev)) sel.value = prev;
  renderMechanic();
}

function renderMechanic() {
  const all = $("#mech-select").value === ALL_PRICES;
  const m = all ? allPrices() : mechanics.find((x) => x.id === $("#mech-select").value);
  if (!m) return;
  // tiers of different mechanics don't compare
  $("#mech-sort").hidden = all;
  const q = $("#mech-search").value.trim().toLowerCase();
  const byTier = !all && $("#mech-sort").value === "tier";
  let items = m.items.filter((i) => !q || i.name.toLowerCase().includes(q));
  if (byTier) items = [...items].sort((a, b) => (a.rank ?? 999) - (b.rank ?? 999) || b.ex - a.ex);

  $("#mech-info").innerHTML = `<p class="muted">${esc(m.summary)} ${unverified(m.verified)}</p>
    ${m.items.length ? "" : `<p class="notice">${T("mechNoPrices")}</p>`}`;
  $("#mech-table").hidden = !items.length;
  $("#mech-more").textContent = !m.items.length ? "" : !items.length ? T("noPriceMatch") : items.length > MAX_ROWS ? T("firstRows")(MAX_ROWS, items.length) : "";
  $("#mech-table tbody").innerHTML = items
    .slice(0, MAX_ROWS)
    .map(
      (i) => `<tr>
      <td>${esc(i.name)}${i.group ? ` <span class="muted small">${esc(i.group)}</span>` : ""}${i.notes.length ? `<div class="note">${i.notes.map(esc).join(" · ")}</div>` : ""}${(i.tier || i.notes.length) && !i.verified ? unverified(false) : ""}</td>
      <td>${esc(i.tier ?? "")}</td>
      <td class="num">${fmtEx(i.ex)}</td>
      <td class="num"><span class="vt ${i.value_tier}">${i.value_tier}</span></td>
    </tr>`
    )
    .join("");
}
$("#mech-select").addEventListener("change", renderMechanic);
$("#mech-search").addEventListener("input", renderMechanic);
$("#mech-sort").addEventListener("change", renderMechanic);

// ---------------------------------------------------------------- firsatlar

async function loadOpps() {
  const list = await invoke("get_opportunities");
  $("#opps").innerHTML = list.length ? renderRecipes(list) : `<p class="muted">${T("noRecipes")}</p>`;
}

// ---------------------------------------------------------------- ayarlar

let capturing = null;
function comboFromEvent(e) {
  const k = e.key;
  if (["Control", "Shift", "Alt", "Meta"].includes(k)) return null;
  const parts = [];
  if (e.ctrlKey) parts.push("Ctrl");
  if (e.altKey) parts.push("Alt");
  if (e.shiftKey) parts.push("Shift");
  if (e.metaKey) parts.push("Win");
  if (!parts.length) return null; // tek tus oyunla cakisir
  let key = e.code.startsWith("Key") ? e.code.slice(3) : e.code.startsWith("Digit") ? e.code.slice(5) : e.code;
  parts.push(key);
  return parts.join("+");
}
for (const id of ["#s-hk-item", "#s-hk-mech", "#s-hk-ai"]) {
  const el = $(id);
  el.addEventListener("focus", () => {
    capturing = el;
    el.dataset.prev = el.value;
    el.value = T("hkPress");
  });
  el.addEventListener("blur", () => {
    if (el.value === T("hkPress")) el.value = el.dataset.prev;
    capturing = null;
  });
  el.addEventListener("keydown", (e) => {
    e.preventDefault();
    if (e.key === "Escape") {
      el.value = el.dataset.prev;
      el.blur();
      return;
    }
    const c = comboFromEvent(e);
    if (c) {
      el.value = c;
      el.dataset.prev = c;
      el.blur();
    }
  });
}

async function loadSettingsForm() {
  const s = settings;
  $("#s-lang").value = s.lang;
  $("#s-hk-item").value = s.hotkey_item;
  $("#s-hk-mech").value = s.hotkey_mechanics;
  $("#s-hk-ai").value = s.hotkey_assistant;
  $("#s-league-mech").checked = s.league_mechanics;
  $("#s-top").checked = s.always_on_top;
  $("#s-msg").textContent = "";
  const sel = $("#s-league");
  if (sel.options.length <= 1) {
    try {
      const leagues = await invoke("list_leagues");
      sel.insertAdjacentHTML("beforeend", leagues.map((l) => `<option value="${esc(l)}">${esc(l)}</option>`).join(""));
    } catch (_) {
      /* cevrimdisi: yalnizca Otomatik */
    }
  }
  if (s.league && ![...sel.options].some((o) => o.value === s.league)) sel.insertAdjacentHTML("beforeend", `<option value="${esc(s.league)}">${esc(s.league)}</option>`);
  sel.value = s.league;
  const info = await invoke("data_info");
  $("#about-version").textContent = `${T("version")} ${info.version} · ${info.bases} ${T("bases")}`;
  $("#about-paths").textContent = [info.data_dir && `${T("dataFolder")}: ${info.data_dir}`, info.log_path && `${T("logFile")}: ${info.log_path}`].filter(Boolean).join("\n");
}

$("#s-save").addEventListener("click", async () => {
  const next = {
    ...settings,
    lang: $("#s-lang").value,
    league: $("#s-league").value,
    hotkey_item: $("#s-hk-item").value,
    hotkey_mechanics: $("#s-hk-mech").value,
    hotkey_assistant: $("#s-hk-ai").value,
    league_mechanics: $("#s-league-mech").checked,
    always_on_top: $("#s-top").checked,
  };
  const msg = $("#s-msg");
  msg.className = "muted";
  try {
    settings = await invoke("save_settings", { new: next });
    applySettings();
    msg.textContent = T("saved");
    craftClasses = [];
  } catch (e) {
    msg.textContent = String(e);
    msg.className = "err";
  }
});

function applySettings() {
  LANG = settings.lang === "en" ? "en" : "tr";
  applyI18n();
  document.querySelectorAll(".hk-item").forEach((el) => (el.textContent = settings.hotkey_item));
  document.querySelectorAll(".hk-ai").forEach((el) => (el.textContent = settings.hotkey_assistant));
  if (lastStatus) renderStatus(lastStatus);
  if ($("#upd-btn")) renderUpdate(updStatus);
  setItemKind(itemKind);
  $("#home-tip").hidden = !settings.onboarded;
  if (currentTab === "guide") loadGuide();
}

$("#ob-done").addEventListener("click", async () => {
  $("#onboarding").hidden = true;
  $("#home-tip").hidden = false;
  try {
    settings = await invoke("save_settings", { new: { ...settings, onboarded: true } });
  } catch (_) {}
});

// ---------------------------------------------------------------- guides

const L = (o) => (o == null ? "" : typeof o === "string" ? o : o[LANG] ?? o.en ?? o.tr ?? "");
const guides = {};
let guideTopic = "farming";
const done = new Set(JSON.parse(localStorage.getItem("pc.checklist") || "[]"));

// poe2db page of the item: uniques by name, everything else by base type
function dbLink(it) {
  const name = it.rarity === "Unique" ? it.name : it.base_type || it.name;
  return "https://poe2db.tw/us/" + encodeURIComponent(name.replace(/ /g, "_"));
}
// a source that is a URL becomes a link opened in the browser (its host as the text)
function srcRef(src) {
  if (!/^https?:\/\//.test(src)) return esc(src);
  let host = src;
  try {
    host = new URL(src).hostname.replace(/^www\./, "");
  } catch {}
  return `<a href="#" data-url="${esc(src)}">${esc(host)} ↗</a>`;
}
// one source is a line; more of them open on a click
const srcLinks = (sources) => {
  if (!sources?.length) return "";
  const links = sources.map((s) => `<a href="#" data-url="${esc(s.url)}">${esc(s.title || s.url)}</a>`);
  return links.length === 1
    ? `<p class="src">${T("sourcesLabel")}: ${links[0]}</p>`
    : `<details class="src"><summary>${T("sourcesN")(links.length)}</summary><ul>${links.map((l) => `<li>${l}</li>`).join("")}</ul></details>`;
};
const conf = (c) => (c && c !== "high" ? pill(c === "low" ? "warn" : "", T("conf")[c] ?? c, T("confTip")) : "");
const list = (arr, tag = "ul") => (arr?.length ? `<${tag}>${arr.map((x) => `<li>${esc(L(x))}</li>`).join("")}</${tag}>` : "");
const tips = (title, arr) =>
  arr?.length
    ? `<div class="card g-entry">${head(title)}${arr.map((t) => `<details><summary>${esc(L(t.title))}</summary><p>${esc(L(t.detail))}</p>${srcLinks(t.sources)}</details>`).join("")}</div>`
    : "";
const mistakes = (arr) => (arr?.length ? `<div class="card g-entry">${head(T("mistakes"))}${list(arr)}</div>` : "");

async function priceTags(names) {
  if (!names?.length) return "";
  const p = await invoke("prices_for", { names }).catch(() => ({}));
  const known = names.filter((n) => p[n] != null);
  return known.length ? `<p class="chips">${known.map((n) => `<span class="chip">${esc(n)} · ${fmtEx(p[n])}</span>`).join("")}</p>` : "";
}

async function renderFarming(g) {
  const cards = await Promise.all(
    (g.strategies ?? []).map(async (s) => `
      <div class="card g-entry">
        <h2>${esc(L(s.name))} ${pill(s.level === "starter" ? "budget low" : s.level === "advanced" ? "warn" : "", T("level")[s.level] ?? s.level)} ${conf(s.confidence)}</h2>
        <p>${esc(L(s.why))}</p>
        <p class="muted small">${T("investment")}: ${esc(L(s.investment))}${s.income ? ` · ${T("income")}: ${esc(L(s.income))}` : ""}</p>
        ${await priceTags(s.price_keys)}
        <details><summary>${T("howTo")}</summary>
          ${s.requires?.length ? `<h3>${T("requires")}</h3>${list(s.requires)}` : ""}
          <h3>${T("steps")}</h3>${list(s.steps, "ol")}
          ${s.pitfalls?.length ? `<h3>${T("pitfalls")}</h3>${list(s.pitfalls)}` : ""}
        </details>
        ${srcLinks(s.sources)}
      </div>`),
  );
  return cards.join("") + tips(T("habits"), g.habits);
}

function renderEndgame(g) {
  const items = g.checklist ?? [];
  const n = items.filter((c) => done.has(c.id)).length;
  const stages = [...new Set(items.map((c) => c.stage))];
  const check = stages
    .map(
      (st) => `<h3>${esc(T("stage")[st] ?? st)}</h3>` +
        items
          .filter((c) => c.stage === st)
          .map(
            (c) => `<details class="g-entry check-item"><summary><label class="check"><input type="checkbox" data-check="${esc(c.id)}" ${done.has(c.id) ? "checked" : ""}/> <span>${esc(L(c.title))}</span></label> ${conf(c.confidence)}</summary>
              <p>${esc(L(c.detail))}</p>${c.ready_when ? `<p class="muted small">${T("readyWhen")}: ${esc(L(c.ready_when))}</p>` : ""}${srcLinks(c.sources)}</details>`,
          )
          .join(""),
    )
    .join("");
  const mods = g.map_mods_to_avoid?.length
    ? `<div class="card g-entry">${head(T("modsAvoid"), T("modsAvoidTip"))}<ul class="plain">${g.map_mods_to_avoid
        .map((m) => `<li>${pill(m.danger === "deadly" ? "bad" : m.danger === "hard" ? "warn" : "", T("danger")[m.danger] ?? m.danger)} <strong>${esc(m.mod)}</strong> <span class="muted">${esc(L(m.why))}</span></li>`)
        .join("")}</ul></div>`
    : "";
  const ready = g.readiness?.length
    ? `<div class="card g-entry">${head(T("readiness"))}${g.readiness.map((r) => `<h3>${esc(T("stage")[r.stage] ?? r.stage)}</h3>${list(r.targets)}${srcLinks(r.sources)}`).join("")}</div>`
    : "";
  const bosses = g.bosses?.length
    ? `<div class="card g-entry">${head(T("bosses"))}${g.bosses
        .map((b) => `<details><summary>${esc(b.name)}</summary><p>${esc(L(b.how_to_reach))}</p>${b.fragments?.length ? `<p class="chips">${b.fragments.map((f) => `<span class="chip">${esc(f)}</span>`).join("")}</p>` : ""}${list(b.tips)}${srcLinks(b.sources)}</details>`)
        .join("")}</div>`
    : "";
  return `<div class="card">${head(T("checklist"), T("checklistTip"))}<div class="progress"><div style="width:${items.length ? Math.round((n / items.length) * 100) : 0}%"></div></div><p class="muted small">${n} / ${items.length}</p>${check}</div>` +
    ready + tips(T("atlasTips"), g.atlas_tips) + mods + bosses + mistakes(g.mistakes);
}

function renderLeveling(g) {
  const builds = g.builds?.length
    ? `<div class="card g-entry">${head(T("builds"), T("buildsTip"))}${g.builds
        .map((b) => `<details class="g-entry"><summary><strong>${esc(b.name)}</strong> <span class="muted">${esc(b.ascendancy || b.class)} · ${esc(b.main_skill)}</span> ${pill(`budget ${b.budget}`, T("budget")[b.budget] ?? b.budget)} ${conf(b.confidence)}</summary>
          <p>${esc(L(b.why))}</p><p class="muted small">${esc(L(b.playstyle))}</p>${b.guide?.url ? `<p><a href="#" data-url="${esc(b.guide.url)}">${esc(b.guide.title || T("openGuide"))} ↗</a></p>` : ""}${srcLinks(b.sources)}</details>`)
        .join("")}</div>`
    : "";
  const acts = g.acts?.length
    ? `<div class="card g-entry">${head(T("acts"))}${g.acts
        .map((a) => `<details class="g-entry"><summary>${esc(a.act)}</summary>${a.must_do?.length ? `<h3>${T("mustDo")}</h3>${actChecks(a)}` : ""}${a.bosses?.length ? `<h3>${T("bosses")}</h3><ul>${a.bosses.map((b) => `<li><strong>${esc(b.name)}</strong>: ${esc(L(b.tip))}</li>`).join("")}</ul>` : ""}${a.notes?.length ? list(a.notes) : ""}${srcLinks(a.sources)}</details>`)
        .join("")}</div>`
    : "";
  const gear = g.gear_checks?.length
    ? `<div class="card g-entry">${head(T("gearChecks"))}<ul class="plain">${g.gear_checks.map((c) => `<li><strong>${esc(L(c.when))}</strong>: ${esc(L(c.check))}${c.threshold ? ` <span class="pill">${esc(c.threshold)}</span>` : ""}</li>`).join("")}</ul></div>`
    : "";
  return `<div id="now-card" class="card now g-entry">${nowCard(g)}</div>` + vendorSearch(g.vendor_search) + acts + builds + tips(T("levelRules"), g.rules) + gear + mistakes(g.mistakes);
}

// leveling: the act the player is in and the one thing to do next
let nowAct = Number(localStorage.getItem("pc.act")) || 1;
let progress = null;
const actCheckId = (a, m) => `lv:${a.act}:${m.en.slice(0, 40)}`;
const actChecks = (a) =>
  `<ul class="plain">${a.must_do.map((m) => `<li><label class="check check-item"><input type="checkbox" data-check="${esc(actCheckId(a, m))}" ${done.has(actCheckId(a, m)) ? "checked" : ""}> <span>${esc(L(m))}</span></label></li>`).join("")}</ul>`;

function nowCard(g) {
  const acts = (g.acts ?? []).filter((a) => /^Act \d$/.test(a.act));
  const a = acts.find((x) => x.act === `Act ${nowAct}`) ?? acts[0];
  if (!a) return "";
  const left = a.must_do.filter((m) => !done.has(actCheckId(a, m)));
  const next = left[0];
  const place = progress?.place;
  const log = !progress?.on
    ? `<div class="wear-hint"><span class="muted small">${esc(T("logOffer"))}</span><button id="log-on">${esc(T("logOn"))}</button></div>`
    : `<p class="meta">${esc(!progress.found ? T("logMissing") : place ? T("logZone")(place.area_level) : T("logWaiting"))} <button id="log-off" class="link">${esc(T("logOff"))}</button></p>`;
  return `<div class="acts" role="group" aria-label="${esc(T("acts"))}">${acts
      .map((x) => `<button data-act="${x.act.slice(4)}" aria-pressed="${x === a}" aria-label="${esc(x.act)}">${x.act.slice(4)}</button>`)
      .join("")}</div>
    <div class="meta">${esc(a.act)} · ${esc(T("nowLeft")(left.length, a.must_do.length))}</div>
    <h2>${esc(T(next ? "nowTitle" : "nowDone"))}</h2>
    ${next ? `<p class="now-step">${esc(L(next))}</p><button class="primary" data-now-done="${esc(actCheckId(a, next))}">${esc(T("nowTick"))}</button>` : ""}
    ${log}`;
}

const drawNow = () => {
  const el = $("#now-card");
  if (el && guides.leveling) el.innerHTML = nowCard(guides.leveling);
};
function setAct(n) {
  nowAct = n;
  localStorage.setItem("pc.act", String(n));
}
/** Reads where the player is (only when turned on); a new area moves the act, a picked act stays until then. */
async function loadProgress() {
  const before = JSON.stringify(progress);
  const p = await invoke("game_progress").catch(() => null);
  if (!p || JSON.stringify(p) === before) return;
  if (p.place?.act && p.place.act !== progress?.place?.act) setAct(p.place.act);
  progress = p;
  drawNow();
}
setInterval(() => {
  if (settings?.game_log && currentTab === "guide" && guideTopic === "leveling" && !document.hidden) loadProgress();
}, 15000);

// vendor search: the stats the player ticked, kept between visits
let vsPicked = new Set(JSON.parse(localStorage.getItem("pc.vendorSearch") || '["ms"]'));
let vsOpts = [];

function vendorSearchText() {
  const parts = vsOpts.filter((o) => vsPicked.has(o.id)).map((o) => o.search);
  return parts.length ? `"${parts.join("|")}"` : "";
}

function vendorSearch(opts) {
  if (!opts?.length) return "";
  vsOpts = opts;
  const groups = [...new Set(opts.map((o) => o.group))];
  const boxes = groups
    .map((gr) => `<div class="vs-group"><span class="muted small">${esc(T("vsGroup")[gr] ?? gr)}</span>${opts
      .filter((o) => o.group === gr)
      .map((o) => `<label class="check"><input type="checkbox" data-vs="${esc(o.id)}" ${vsPicked.has(o.id) ? "checked" : ""}> ${esc(L(o.label))}</label>`)
      .join("")}</div>`)
    .join("");
  return `<div class="card g-entry vs">${head(T("vsTitle"), T("vsTip"))}<div class="vs-groups">${boxes}</div>
    <div class="ws-search"><code id="vs-out">${esc(vendorSearchText())}</code> <button id="vs-copy" class="ghost">${esc(T("copy"))}</button></div>
    <p class="muted small">${esc(T("vsNote"))}</p></div>`;
}

async function renderLoot(g) {
  const filters = g.filters?.length
    ? `<div class="card g-entry">${head(T("filters"))}${g.filters
        .map((f) => `<h3>${esc(f.name)}</h3><p>${esc(L(f.how))}</p>${f.strictness?.length ? `<ul>${f.strictness.map((s) => `<li>${esc(L(s.stage))}: <strong>${esc(s.level)}</strong></li>`).join("")}</ul>` : ""}${f.url ? `<p><a href="#" data-url="${esc(f.url)}">${esc(f.url)} ↗</a></p>` : ""}${srcLinks(f.sources)}`)
        .join("")}</div>`
    : "";
  const pick = g.always_pickup?.length
    ? `<div class="card g-entry">${head(T("alwaysPickup"))}${await priceTags(g.always_pickup.map((p) => p.name))}<ul class="plain">${g.always_pickup.map((p) => `<li><strong>${esc(p.name)}</strong> <span class="muted">${esc(L(p.why))}</span></li>`).join("")}</ul></div>`
    : "";
  const bases = g.bases?.length
    ? `<div class="card g-entry">${head(T("basesKeep"))}<ul class="plain">${g.bases.map((b) => `<li><strong>${esc(b.base)}</strong>${b.ilvl ? ` <span class="pill">ilvl ${esc(b.ilvl)}</span>` : ""} ${conf(b.confidence)} <span class="muted">${esc(L(b.why))}</span></li>`).join("")}</ul></div>`
    : "";
  const rares = g.rare_rules?.length
    ? `<div class="card g-entry">${head(T("rareRules"), T("rareRulesTip"))}${g.rare_rules.map((r) => `<details class="g-entry"><summary>${esc(r.slot)}</summary><p>${esc(L(r.rule))}</p>${list(r.valuable_mods)}${srcLinks(r.sources)}</details>`).join("")}</div>`
    : "";
  const uniques = g.uniques?.length
    ? `<div class="card g-entry">${head(T("uniques"))}<ul class="plain">${g.uniques.map((u) => `<li><strong>${esc(u.name)}</strong> ${pill(u.category === "usually-vendor" ? "" : u.category === "chase" ? "warn" : "budget low", T("uniqueCat")[u.category] ?? u.category)} <span class="muted">${esc(L(u.note))}</span></li>`).join("")}</ul></div>`
    : "";
  return filters + pick + rares + bases + uniques + tips(T("vendorTips"), g.vendor) + mistakes(g.mistakes);
}

async function loadGuide(topic = guideTopic) {
  guideTopic = topic;
  setSeg("guide", topic);
  guides[topic] ??= await invoke("get_guide", { topic });
  if (guideTopic !== topic) return;
  const g = guides[topic];
  const body = $("#guide-body");
  if (!g) return (body.innerHTML = `<p class="muted">—</p>`);
  const html = topic === "farming" ? await renderFarming(g) : topic === "endgame" ? renderEndgame(g) : topic === "leveling" ? renderLeveling(g) : await renderLoot(g);
  // another topic was picked while this one loaded
  if (guideTopic !== topic) return;
  body.innerHTML = `<p class="muted small">${T("guideMeta")(g.patch ?? "1.0", g.researched ?? "")}</p>` + html;
  filterGuide();
  if (topic === "leveling") loadProgress();
}

function filterGuide() {
  const q = $("#guide-search").value.trim().toLowerCase();
  document.querySelectorAll("#guide-body .g-entry").forEach((el) => (el.hidden = q !== "" && !el.textContent.toLowerCase().includes(q)));
  // a card stays when one of its own entries matches
  if (q) document.querySelectorAll("#guide-body .card.g-entry").forEach((c) => { if (c.querySelector(".g-entry:not([hidden])")) c.hidden = false; });
  if (q) document.querySelectorAll("#guide-body details.g-entry:not([hidden])").forEach((d) => (d.open = true));
}

document.querySelectorAll("[data-guide]").forEach((b) => b.addEventListener("click", () => loadGuide(b.dataset.guide)));
$("#guide-search").addEventListener("input", filterGuide);
document.addEventListener("click", (e) => {
  const a = e.target.closest("a[data-url]");
  if (!a) return;
  e.preventDefault();
  invoke("open_link", { url: a.dataset.url }).catch(showToast);
});
$("#guide-body").addEventListener("click", async (e) => {
  const b = e.target.closest("button");
  if (!b) return;
  if (b.id === "vs-copy") return copySearch(vendorSearchText());
  if (b.dataset.act) {
    setAct(Number(b.dataset.act));
    drawNow();
  } else if (b.dataset.nowDone) {
    const id = b.dataset.nowDone;
    done.add(id);
    localStorage.setItem("pc.checklist", JSON.stringify([...done]));
    const box = document.querySelector(`[data-check="${CSS.escape(id)}"]`);
    if (box) box.checked = true;
    drawNow();
  } else if (b.id === "log-on" || b.id === "log-off") {
    try {
      settings = await invoke("set_game_log", { on: b.id === "log-on" });
      await loadProgress();
    } catch (err) {
      showToast(String(err));
    }
  }
});
$("#guide-body").addEventListener("change", (e) => {
  const vs = e.target.dataset?.vs;
  if (vs) {
    e.target.checked ? vsPicked.add(vs) : vsPicked.delete(vs);
    localStorage.setItem("pc.vendorSearch", JSON.stringify([...vsPicked]));
    $("#vs-out").textContent = vendorSearchText();
    return;
  }
  const id = e.target.dataset?.check;
  if (!id) return;
  e.target.checked ? done.add(id) : done.delete(id);
  localStorage.setItem("pc.checklist", JSON.stringify([...done]));
  // the leveling list keeps its opened act; only the "next" card changes
  if (guideTopic === "leveling") drawNow();
  else loadGuide("endgame");
});

// ---------------------------------------------------------------- AI assistant

// Markdown subset for answers: headings, lists, bold, code, links. Text is escaped first.
function mdHtml(md) {
  const inline = (s) =>
    esc(s)
      .replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>")
      .replace(/`(.+?)`/g, "<code>$1</code>")
      .replace(/\[([^\]]+)\]\((https:\/\/[^)\s]+)\)/g, '<a href="#" data-url="$2">$1</a>');
  const out = [];
  let open = null;
  const close = () => open && (out.push(`</${open}>`), (open = null));
  for (const line of md.split("\n")) {
    const ul = line.match(/^\s*[-*]\s+(.*)$/);
    const ol = line.match(/^\s*\d+[.)]\s+(.*)$/);
    const h = line.match(/^#{1,4}\s+(.*)$/);
    if (ul || ol) {
      const tag = ul ? "ul" : "ol";
      if (open !== tag) (close(), out.push(`<${tag}>`), (open = tag));
      out.push(`<li>${inline((ul || ol)[1])}</li>`);
      continue;
    }
    close();
    if (h) out.push(`<h3>${inline(h[1])}</h3>`);
    else if (line.trim()) out.push(`<p>${inline(line)}</p>`);
  }
  close();
  return out.join("");
}

let aiBusy = false;
// what the assistant has done so far in the current question (shown while it works)
let aiSteps = [];
const aiStepLabel = (u) => (u.startsWith("web: ") ? `🔎 ${u.slice(5)}` : T("aiTool")[u] ?? u);

async function loadAssistant() {
  const s = await invoke("assistant_key_status");
  $("#ai-setup").hidden = s.has_key;
  $("#ai-chat").hidden = !s.has_key;
  $("#ai-meta").textContent = s.has_key ? T("aiMeta")(s.model, s.hint) : "";
  $("#ai-chips").innerHTML = T("aiChips").map((c) => `<button class="chip-btn">${esc(c)}</button>`).join("");
  $("#ai-build").value = settings.assistant_build || "";
}

function addBubble(who, html) {
  const d = document.createElement("div");
  d.className = `bubble ${who}`;
  d.innerHTML = html;
  $("#ai-log").appendChild(d);
  d.scrollIntoView({ block: "end", behavior: "smooth" });
  return d;
}

async function askAi(q) {
  q = q.trim();
  if (!q || aiBusy) return;
  aiBusy = true;
  $("#ai-send").disabled = true;
  addBubble("me", `<p>${esc(q)}</p>`);
  $("#ai-q").value = "";
  const wait = addBubble("ai pending", `<p class="muted">${esc(T("aiThinking"))}</p><p class="muted small ai-steps"></p>`);
  aiSteps = [];
  try {
    const a = await invoke("assistant_ask", { question: q });
    const used = [...new Set(a.used)].map(aiStepLabel);
    wait.className = "bubble ai";
    wait.innerHTML =
      (a.refused ? `<div class="notice">${esc(T("aiRefused"))}</div>` : "") +
      mdHtml(a.text) +
      (a.sources.length ? `<p class="src">${T("sourcesLabel")}: ${a.sources.map((s) => `<a href="#" data-url="${esc(s.url)}">${esc(s.title)}</a>`).join(" · ")}</p>` : "") +
      (used.length ? `<p class="muted small">${esc(T("aiUsed"))}: ${used.map(esc).join(" · ")}</p>` : "");
  } catch (e) {
    wait.className = "bubble ai";
    wait.innerHTML = `<div class="notice">${esc(String(e))}</div>`;
  } finally {
    aiBusy = false;
    $("#ai-send").disabled = false;
  }
}

$("#ai-send").addEventListener("click", () => askAi($("#ai-q").value));
$("#ai-build-save").addEventListener("click", async () => {
  try {
    settings = await invoke("set_assistant_build", { build: $("#ai-build").value });
    $("#ai-build-msg").textContent = T("saved");
  } catch (e) {
    $("#ai-build-msg").textContent = String(e);
  }
});
$("#ai-q").addEventListener("keydown", (e) => {
  if (e.key === "Enter" && !e.shiftKey) (e.preventDefault(), askAi($("#ai-q").value));
});
$("#ai-chips").addEventListener("click", (e) => e.target.classList.contains("chip-btn") && askAi(e.target.textContent));
$("#ai-new").addEventListener("click", async () => {
  await invoke("assistant_reset");
  $("#ai-log").innerHTML = "";
  loadAssistant();
});
$("#ai-key-save").addEventListener("click", async () => {
  try {
    await invoke("assistant_set_key", { key: $("#ai-key").value });
    $("#ai-key").value = "";
    $("#ai-key-msg").textContent = "";
    loadAssistant();
  } catch (e) {
    $("#ai-key-msg").textContent = String(e);
  }
});
$("#ai-key-get").addEventListener("click", () => invoke("open_link", { url: "https://console.anthropic.com/settings/keys" }).catch(showToast));
$("#ai-key-remove").addEventListener("click", async () => {
  await invoke("assistant_clear_key");
  loadAssistant();
});

// ---------------------------------------------------------------- updates, support, what's new

let updStatus = { state: "idle" };
let appInfo = null;

function renderUpdate(s) {
  updStatus = s;
  const states = T("updState");
  const pillBtn = $("#upd-pill");
  pillBtn.hidden = s.state !== "available";
  if (s.state === "available") pillBtn.textContent = T("updAvail")(s.version);
  const btn = $("#upd-btn");
  btn.disabled = s.state === "checking" || s.state === "downloading" || s.state === "disabled";
  btn.className = s.state === "available" ? "primary" : "";
  btn.textContent = s.state === "available" ? T("updNow")(s.version) : T("updCheck");
  let msg = states[s.state] ?? "";
  if (s.state === "downloading" && s.percent) msg += ` ${s.percent}%`;
  if (s.state === "error" && s.error) msg += `: ${s.error}`;
  $("#upd-msg").textContent = msg;
}

$("#upd-btn").addEventListener("click", async () => {
  try {
    if (updStatus.state === "available") await invoke("install_update");
    else renderUpdate(await invoke("check_update"));
  } catch (e) {
    showToast(String(e));
  }
});
$("#upd-pill").addEventListener("click", () => openTab("settings"));

$("#bug-btn").addEventListener("click", () => {
  const v = encodeURIComponent(appInfo?.version ?? "");
  invoke("open_link", { url: `${appInfo?.repo}/issues/new?template=bug_report.yml&version=${v}` }).catch(showToast);
});
$("#src-btn").addEventListener("click", () => invoke("open_link", { url: appInfo?.repo }).catch(showToast));
$("#logdir-btn").addEventListener("click", () => invoke("open_log_dir").catch(showToast));
$("#diag-btn").addEventListener("click", async () => {
  try {
    await navigator.clipboard.writeText(await invoke("diagnostics"));
    showToast(T("diagCopied"));
  } catch (e) {
    showToast(String(e));
  }
});

// A changelog section as HTML: "- " lines become a list; **bold** and `code` are kept. Text is escaped first.
function changelogHtml(md) {
  const inline = (s) => esc(s).replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>").replace(/`(.+?)`/g, "<code>$1</code>");
  const out = [];
  let list = false;
  for (const line of md.split("\n")) {
    const li = line.match(/^\s*-\s+(.*)$/);
    if (li && !list) (out.push("<ul>"), (list = true));
    if (!li && list) (out.push("</ul>"), (list = false));
    if (li) out.push(`<li>${inline(li[1])}</li>`);
    else if (line.trim()) out.push(`<p>${inline(line)}</p>`);
  }
  if (list) out.push("</ul>");
  return out.join("");
}

async function showWhatsNew() {
  const notes = await invoke("whats_new");
  if (!notes) return;
  $("#whatsnew-title").textContent = T("whatsNew")(appInfo.version);
  $("#whatsnew-body").innerHTML = changelogHtml(notes);
  $("#whatsnew").hidden = false;
}
$("#whatsnew-done").addEventListener("click", () => ($("#whatsnew").hidden = true));

// ---------------------------------------------------------------- olaylar

listen("analysis", (e) => {
  sampleShown = false;
  openTab("item");
  if (e.payload.error) renderError(e.payload.error);
  else renderAnalysis(e.payload.analysis);
});
listen("open-tab", (e) => openTab(e.payload));
listen("assistant-progress", (e) => {
  const el = document.querySelector(".bubble.pending .ai-steps");
  if (!el || aiSteps.includes(e.payload)) return;
  aiSteps.push(e.payload);
  el.textContent = aiSteps.map(aiStepLabel).join(" · ");
});
// the assistant shortcut: payload is the copied item's base, or null when the clipboard held no item
listen("assistant-open", async (e) => {
  openTab("assistant");
  await loadAssistant();
  const q = $("#ai-q");
  if (e.payload && !aiBusy) {
    q.value = T("aiItemAsk")(e.payload);
    q.select();
  }
  q.focus();
});
listen("update-status", (e) => renderUpdate(e.payload));
listen("prices-updated", (e) => {
  renderStatus(e.payload);
  refreshActive();
});

(async () => {
  settings = await invoke("get_settings");
  applySettings();
  $("#onboarding").hidden = !!settings.onboarded;
  renderStatus(await invoke("price_status"));
  appInfo = await invoke("data_info");
  for (const w of appInfo.warnings) $("#home-notices").insertAdjacentHTML("beforeend", `<div class="notice">${esc(w)}</div>`);
  await loadHome();
  renderUpdate(await invoke("update_status"));
  await showWhatsNew();
})();
