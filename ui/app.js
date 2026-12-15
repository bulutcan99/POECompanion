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
        ? `<span class="odds"><strong>${pct(s.odds.p)}</strong> <span class="muted">(${s.odds.hit}/${s.odds.of})</span></span>`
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
        ${r.source ? `<p class="meta">${T("source")}: ${esc(r.source)}</p>` : ""}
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
  const listMods = c ? implicits : it.mods;
  let html = `<div class="card">
    <div class="row"><div><div class="item-name ${it.rarity}">${esc(it.name)}</div>
    ${it.base_type !== it.name ? `<div class="sub">${esc(it.base_type)}</div>` : ""}</div>
    <button id="back" class="ghost">${T("back")}</button></div>
    <div class="chips">${chipHtml}</div>
    ${listMods.length ? `<ul class="mods">${listMods.map((m) => `<li>${basicTag(m)}<span>${esc(m.text)}</span></li>`).join("")}</ul>` : ""}
  </div>`;

  html += a.warnings.map((w) => `<div class="notice">${esc(w)}</div>`).join("");

  if (c) html += renderCraft(c, it);

  if (a.price || a.mechanic) {
    const m = a.mechanic;
    html += `<div class="card"><h2>${T("value")}</h2>
      ${a.price ? `<div class="row"><span class="big">${fmtEx(a.price.unit_ex)}</span><span class="muted">${esc(a.price.category)} · ${T("perUnit")}</span></div>` : ""}
      ${a.price?.stack_ex != null ? `<div class="row"><span>${T("stackTotal")}</span><strong>${fmtEx(a.price.stack_ex)}</strong></div>` : ""}
      ${m ? `<div class="row gap-top"><span>${esc(m.mechanic)}${m.tier ? ` · <strong>${esc(m.tier)}</strong>` : ""}</span><span class="vt ${m.value_tier}">${m.value_tier}</span></div>
        ${m.notes.map((n) => `<div class="meta">${esc(n)}</div>`).join("")}
        ${m.tier || m.notes.length ? unverified(m.verified) : ""}` : ""}
    </div>`;
  }

  if (a.recipes.length) html += `<div class="card"><h2>${T("conversions")}</h2>${renderRecipes(a.recipes)}</div>`;

  if (a.suggestions.length) {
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
for (const id of ["#s-hk-item", "#s-hk-mech"]) {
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
  if (lastStatus) renderStatus(lastStatus);
  if ($("#upd-btn")) renderUpdate(updStatus);
}

$("#ob-done").addEventListener("click", async () => {
  $("#onboarding").hidden = true;
  try {
    settings = await invoke("save_settings", { new: { ...settings, onboarded: true } });
  } catch (_) {}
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
