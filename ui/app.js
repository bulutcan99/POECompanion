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

// ---------------------------------------------------------------- tabs

function openTab(name) {
  document.querySelectorAll(".tab").forEach((b) => {
    const on = b.dataset.tab === name;
    b.classList.toggle("active", on);
    b.setAttribute("aria-selected", on);
  });
  document.querySelectorAll(".panel").forEach((p) => p.classList.toggle("active", p.id === `tab-${name}`));
  if (name === "mechanics") loadMechanics();
  if (name === "opps") loadOpps();
  if (name === "craft") loadCraft();
  if (name === "settings") loadSettingsForm();
  if (name === "guide") loadGuide();
  if (name === "assistant") loadAssistant();
}
document.querySelectorAll(".tab").forEach((b) => b.addEventListener("click", () => openTab(b.dataset.tab)));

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
  const active = document.querySelector(".tab.active").dataset.tab;
  if (active === "item") {
    if (lastAnalysis) reanalyze(lastAnalysis.craft?.archetype?.id);
  } else if (active !== "settings") openTab(active);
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

function renderSteps(steps) {
  if (!steps.length) return `<p class="muted">${T("noSteps")}</p>`;
  return steps
    .map((s, i) => {
      const odds = s.odds
        ? `<span class="odds" title="${esc(s.odds.weighted ? T("oddsWeightedTip") : T("oddsEqualTip"))}"><strong>${pct(s.odds.p)}</strong> <span class="muted">${s.odds.weighted ? T("oddsWeighted") : `(${s.odds.hit}/${s.odds.of})`}</span></span>`
        : "";
      const cost = s.uses.length
        ? `<div class="meta">${s.uses.map(esc).join(" + ")} · ${s.cost_ex == null ? T("missingPrice") : `<strong>${fmtEx(s.cost_ex)}</strong> ${T("perTry")}`}${s.expected_ex != null && s.odds && s.odds.p < 1 ? ` · ≈ ${fmtEx(s.expected_ex)} ${T("expected")}` : ""}</div>`
        : "";
      return `<div class="step${i === 0 ? " first" : ""}" data-bd-group="steps">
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

function renderCraft(c, it) {
  const v = c.verdict;
  const options = c.archetypes
    .map((a) => `<option value="${esc(a.id)}"${a.id === c.archetype?.id ? " selected" : ""}>${esc(a.name)}</option>`)
    .join("");
  let html = `<div class="card verdict ${v.kind}">
    <div class="row"><span class="verdict-title">${pill(`vk ${v.kind}`, T("verdictKind")[v.kind] ?? v.kind)} ${esc(v.title)}</span></div>
    <p>${esc(v.reason)}</p>
    <div class="row-actions">
      ${c.archetypes.length ? `<label class="inline"><span>${T("targetFor")}</span><select id="arch-select">${options}</select></label>` : ""}
      ${lastAnalysis?.trade_url ? `<button id="trade-btn">${T("searchTrade")} ↗</button>` : ""}
    </div>
    ${c.archetype_note ? `<p class="meta">${esc(c.archetype_note)}</p>` : ""}
  </div>`;

  if (c.mods.length) html += `<div class="card"><h2>${T("mods")}</h2>${renderModsTable(c)}</div>`;

  html += `<div class="card">${head(T("nextSteps"), T("nextStepsHint"))}${renderSteps(c.steps)}</div>`;

  if (c.missing.length && ["Magic", "Rare", "Normal"].includes(it.rarity)) {
    html += `<div class="card">${head(T("missing"), T("missingHint"))}<ul class="fam-list">${c.missing
      .slice(0, 12)
      .map(
        (f) =>
          `<li class="${f.side_open ? "" : "dim"}">${pill("side", T("side")[f.affix])} ${esc(f.best_text)} <span class="muted">T${f.best_tier}/${f.tiers}</span>${f.core ? " " + pill("rel core", T("rel").core) : ""}${f.side_open ? "" : ` <span class="muted">(${T("sideFull")})</span>`}</li>`
      )
      .join("")}</ul></div>`;
  }

  if (c.routes.length) html += `<div class="card">${head(T("routes"), T("routesHint"))}${renderRoutes(c.routes, false)}</div>`;
  return html;
}

function renderAnalysis(a) {
  lastAnalysis = a;
  const it = a.item;
  const s = a.summary;
  const c = a.craft;
  const chips = [];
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

  // a Waystone gets its own check instead of the gear verdict and craft steps
  if (w) html += renderWaystone(w);
  else if (c) html += renderCraft(c, it);

  if (a.price || a.mechanic) {
    const m = a.mechanic;
    html += `<div class="card"><h2>${T("value")}</h2>
      ${a.price ? `<div class="row"><span class="big">${fmtEx(a.price.unit_ex)}</span><span class="muted">${esc(a.price.category)} · ${a.price.listings != null ? T("listings")(a.price.listings) : T("perUnit")}</span></div>` : ""}
      ${a.price?.listings != null && (a.price.exact === false || a.price.listings < 5) ? `<div class="meta">${T(a.price.exact === false ? "uniqueInexact" : "uniqueThin")}</div>` : ""}
      ${a.price?.stack_ex != null ? `<div class="row"><span>${T("stackTotal")}</span><strong>${fmtEx(a.price.stack_ex)}</strong></div>` : ""}
      ${m ? `<div class="row gap-top"><span>${esc(m.mechanic)}${m.tier ? ` · <strong>${esc(m.tier)}</strong>` : ""}</span><span class="vt ${m.value_tier}">${m.value_tier}</span></div>
        ${m.notes.map((n) => `<div class="meta">${esc(n)}</div>`).join("")}
        ${m.tier || m.notes.length ? unverified(m.verified) : ""}` : ""}
    </div>`;
  }

  if (a.recipes.length) html += `<div class="card"><h2>${T("conversions")}</h2>${renderRecipes(a.recipes)}</div>`;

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
  $("#ws-copy")?.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(w.search);
      showToast(T("wsCopied"));
    } catch (e) {
      showToast(String(e));
    }
  });
}

/** A Waystone's modifiers with their danger, the run/avoid verdict and the stash search string. */
function renderWaystone(w) {
  const order = { deadly: 0, hard: 1, unknown: 2, annoying: 3, ok: 4 };
  const mods = [...w.mods].sort((x, y) => order[x.danger] - order[y.danger]);
  return `<div class="card ws ${w.verdict}">
    <div class="verdict-title"><span class="ws-verdict ${w.verdict}">${esc(T("wsVerdict")[w.verdict])}</span>${w.tier ? `<span class="chip">Tier ${w.tier}</span>` : ""}</div>
    <p>${esc(w.reason)}</p>
    <div class="ws-profile"><label class="check"><input type="checkbox" id="ws-es" ${settings.waystone_es ? "checked" : ""}> ${esc(T("wsEs"))}</label>
      <label class="check"><input type="checkbox" id="ws-uncapped" ${settings.waystone_uncapped ? "checked" : ""}> ${esc(T("wsUncapped"))}</label></div>
    ${mods.length ? `<ul class="mods ws-mods">${mods
      .map((m) => `<li><span class="ws-d ${m.danger}">${esc(T("wsDanger")[m.danger])}</span><span>${esc(m.text)}${m.raised ? ` <span class="pill warn">${esc(T("wsRaised"))}</span>` : ""}${m.why ? `<span class="meta">${esc(m.why)}</span>` : ""}</span></li>`)
      .join("")}</ul>` : w.verdict === "identify" ? "" : `<p class="muted">${esc(T("wsNoMods"))}</p>`}
    ${w.props.length ? `<div class="meta">${w.props.map(esc).join(" · ")}</div>` : ""}
    <div class="ws-search"><span class="muted small">${esc(T("wsSearch"))}</span> <code>${esc(w.search)}</code> <button id="ws-copy" class="ghost">${esc(T("copy"))}</button></div>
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

$("#analyze-paste").addEventListener("click", async () => {
  try {
    renderAnalysis(await invoke("analyze_text", { text: $("#paste").value, archetype: null }));
  } catch (e) {
    renderError(e);
  }
});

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
  return `<h3>${esc(T("rsTitle"))}</h3><p class="muted small">${esc(T("rsHint"))}</p>${back}${rows}`;
}

function renderRecipe(r) {
  const tier = (m) => (m.tier ? `<span class="tier ${m.tier === 1 ? "great" : m.tier <= 2 ? "good" : "ok"}">T${m.tier}<small>/${m.tiers}</small></span>` : "");
  const targets = r.targets
    .map((m, i) => {
      const can = m.kind !== "unknown" && m.kind !== "fractured";
      const box = can ? `<input type="checkbox" class="rc-need" data-i="${i}" ${m.kind === "optional" ? "" : "checked"} title="${esc(T("rcNeedTip"))}">` : "";
      return `<tr class="${m.kind === "optional" ? "muted" : ""}"><td>${box}</td><td class="side">${T("side")[m.affix] ?? "·"}</td><td>${esc(m.text)}</td><td class="num">${tier(m)}</td><td>${pill(m.kind === "unknown" ? "warn" : "", T("rcKind")[m.kind] ?? m.kind)}</td></tr>`;
    })
    .join("");
  const steps = r.steps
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
  const total = r.total_ex != null ? `<p class="lead">${esc(T("rcTotal")(fmtEx(r.total_ex), r.partial))}</p>` : "";
  const notes = r.notes.map((n) => `<li>${esc(n)}</li>`).join("");
  const shop = (r.shopping ?? [])
    .map((x) => {
      const out = x.item === r.base ? "" : `<button class="chip-btn rc-ex" data-item="${esc(x.item)}" title="${esc(T("rcExTip"))}">${esc(T("rcEx"))}</button>`;
      return `<tr><td class="num">${x.qty}×</td><td>${esc(x.item)}</td><td class="num muted">${x.unit_ex != null ? fmtEx(x.unit_ex) : x.item === r.base ? "" : T("missingPrice")}</td><td>${out}</td></tr>`;
    })
    .join("");
  const excl = [...rcExclude].map((n) => `<button class="chip-btn rc-unex" data-item="${esc(n)}" title="${esc(T("rcUnexTip"))}">${esc(n)} ×</button>`).join(" ");
  return `<h3>${esc(T("rcTargets"))} · ${esc(r.base)} · ilvl ${r.min_ilvl}+</h3>
    <p class="muted small">${esc(T("rcNeedHint"))}</p>
    <table class="modtable rc-targets"><tbody>${targets}</tbody></table>
    ${renderStarts(r.starts)}
    <h3>${esc(T("rcSteps"))}</h3>${steps}${total}
    ${r.trade_url ? `<p><button id="rc-trade">${esc(T("rcTrade"))} ↗</button> <span class="muted small">${esc(T("rcTradeHint"))}</span></p>` : ""}
    ${r.total_ex != null ? `<div class="rc-buy"><label>${esc(T("rcBuyLabel"))} <input id="rc-buy" type="number" min="0" step="any" placeholder="${esc(T("rcBuyPh"))}" value="${rcBuy.v ?? ""}"></label> <select id="rc-buy-unit"><option value="div"${rcBuy.unit === "div" ? " selected" : ""}>div</option><option value="ex"${rcBuy.unit === "ex" ? " selected" : ""}>ex</option></select><div id="rc-buy-out">${buyVsCraft(r)}</div></div>` : ""}
    ${shop ? `<h3>${esc(T("rcShop"))}</h3><table class="modtable"><tbody>${shop}</tbody></table><p class="muted small">${esc(T("rcShopNote"))}</p>` : ""}
    ${excl ? `<p class="rc-excl"><span class="muted small">${esc(T("rcExcluded"))}</span> ${excl}</p>` : ""}
    ${notes ? `<ul class="muted small">${notes}</ul>` : ""}`;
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
$("#rc-text").addEventListener("paste", (e) => {
  const img = [...(e.clipboardData?.items ?? [])].find((i) => i.type.startsWith("image/"));
  if (!img) return;
  e.preventDefault();
  const f = img.getAsFile();
  readImage(async () => invoke("ocr_image", { data: await fileToDataUrl(f) }));
});

// ---------------------------------------------------------------- craft planlayici

async function loadCraft() {
  if (!craftClasses.length) {
    craftClasses = await invoke("craft_classes");
    $("#c-class").innerHTML = craftClasses.map((c, i) => `<option value="${i}">${esc(c.class)}</option>`).join("");
    const boots = craftClasses.findIndex((c) => c.class === "Boots");
    if (boots >= 0) $("#c-class").value = boots;
    fillCraftClass();
  }
  renderPlan();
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
  if (p.routes.length) html += `<div class="card">${head(T("routes"), T("routesHint"))}${renderRoutes(p.routes, true)}</div>`;
  html += `<div class="card">${head(T("families"), T("familiesHint")(p.families.length))}`;
  for (const k of ["core", "want", "other"]) {
    if (!groups[k].length) continue;
    const body = `<table class="modtable"><tbody>${famRows(groups[k])}</tbody></table>`;
    html += k === "other"
      ? `<details class="fam-group"><summary>${T("relHeader")[k]} (${groups[k].length})</summary>${body}</details>`
      : `<h3>${T("relHeader")[k]} (${groups[k].length})</h3>${body}`;
  }
  html += `</div>`;
  $("#craft-result").innerHTML = html;
}

$("#c-class").addEventListener("change", () => {
  fillCraftClass();
  renderPlan();
});
for (const id of ["#c-arch", "#c-base", "#c-ilvl"]) $(id).addEventListener("change", renderPlan);

// ---------------------------------------------------------------- mekanikler

async function loadMechanics() {
  mechanics = await invoke("get_mechanics");
  const sel = $("#mech-select");
  const prev = sel.value;
  sel.innerHTML = mechanics.map((m) => `<option value="${m.id}">${esc(m.name)} (${m.items.length})</option>`).join("");
  if (prev && mechanics.some((m) => m.id === prev)) sel.value = prev;
  renderMechanic();
}

function renderMechanic() {
  const m = mechanics.find((x) => x.id === $("#mech-select").value);
  if (!m) return;
  const q = $("#mech-search").value.trim().toLowerCase();
  const byTier = $("#mech-sort").value === "tier";
  let items = m.items.filter((i) => !q || i.name.toLowerCase().includes(q));
  if (byTier) items = [...items].sort((a, b) => (a.rank ?? 999) - (b.rank ?? 999) || b.ex - a.ex);

  $("#mech-info").innerHTML = `<p class="muted">${esc(m.summary)} ${unverified(m.verified)}</p>
    ${m.items.length ? "" : `<p class="notice">${T("mechNoPrices")}</p>`}`;
  $("#mech-table tbody").innerHTML = items
    .map(
      (i) => `<tr>
      <td>${esc(i.name)}${i.notes.length ? `<div class="note">${i.notes.map(esc).join(" · ")}</div>` : ""}${(i.tier || i.notes.length) && !i.verified ? unverified(false) : ""}</td>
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
  if (document.querySelector("#tab-guide.active")) loadGuide();
}

$("#ob-done").addEventListener("click", async () => {
  $("#onboarding").hidden = true;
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
const srcLinks = (sources) =>
  sources?.length
    ? `<p class="src">${T("sourcesLabel")}: ${sources.map((s) => `<a href="#" data-url="${esc(s.url)}">${esc(s.title || s.url)}</a>`).join(" · ")}</p>`
    : "";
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
        .map((a) => `<details class="g-entry"><summary>${esc(a.act)}</summary>${a.must_do?.length ? `<h3>${T("mustDo")}</h3>${list(a.must_do)}` : ""}${a.bosses?.length ? `<h3>${T("bosses")}</h3><ul>${a.bosses.map((b) => `<li><strong>${esc(b.name)}</strong>: ${esc(L(b.tip))}</li>`).join("")}</ul>` : ""}${a.notes?.length ? list(a.notes) : ""}${srcLinks(a.sources)}</details>`)
        .join("")}</div>`
    : "";
  const gear = g.gear_checks?.length
    ? `<div class="card g-entry">${head(T("gearChecks"))}<ul class="plain">${g.gear_checks.map((c) => `<li><strong>${esc(L(c.when))}</strong>: ${esc(L(c.check))}${c.threshold ? ` <span class="pill">${esc(c.threshold)}</span>` : ""}</li>`).join("")}</ul></div>`
    : "";
  return vendorSearch(g.vendor_search) + acts + builds + tips(T("levelRules"), g.rules) + gear + mistakes(g.mistakes);
}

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
  document.querySelectorAll(".seg-btn").forEach((b) => b.classList.toggle("active", b.dataset.guide === topic));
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
}

function filterGuide() {
  const q = $("#guide-search").value.trim().toLowerCase();
  document.querySelectorAll("#guide-body .g-entry").forEach((el) => (el.hidden = q !== "" && !el.textContent.toLowerCase().includes(q)));
  // a card stays when one of its own entries matches
  if (q) document.querySelectorAll("#guide-body .card.g-entry").forEach((c) => { if (c.querySelector(".g-entry:not([hidden])")) c.hidden = false; });
  if (q) document.querySelectorAll("#guide-body details.g-entry:not([hidden])").forEach((d) => (d.open = true));
}

document.querySelectorAll(".seg-btn").forEach((b) => b.addEventListener("click", () => loadGuide(b.dataset.guide)));
$("#guide-search").addEventListener("input", filterGuide);
document.addEventListener("click", (e) => {
  const a = e.target.closest("a[data-url]");
  if (!a) return;
  e.preventDefault();
  invoke("open_link", { url: a.dataset.url }).catch(showToast);
});
$("#guide-body").addEventListener("click", async (e) => {
  if (!e.target.closest("#vs-copy")) return;
  try {
    await navigator.clipboard.writeText(vendorSearchText());
    showToast(T("wsCopied"));
  } catch (err) {
    showToast(String(err));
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
  loadGuide("endgame");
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
  if (s.has_key && !$("#ai-log").children.length) addBubble("ai", `<p>${esc(T("aiHello"))}</p>`);
  $("#ai-build").value = settings.assistant_build || "";
  $(".ai-build").open = !settings.assistant_build;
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
  for (const w of appInfo.warnings) $("#item-empty").insertAdjacentHTML("afterbegin", `<div class="notice">${esc(w)}</div>`);
  renderUpdate(await invoke("update_status"));
  await showWhatsNew();
})();
