// Tarayici onizlemesi icin sahte Tauri backend'i. Veriler fixture.js'den (gercek motorun ciktisi).
(() => {
  const F = window.FIXTURE;
  // waystone::check output for a Tier 15 Waystone (Extra Fire, -max res, Chilled Ground, Poison)
  const WAYSTONE = {"tier":15,"props":["Revives Available: 2","Waystone Drop Chance: +85%","Monster Pack Size: +19%","Item Rarity: +31%"],"mods":[{"id":"extra_fire","text":"Monsters deal 22% of Damage as Extra Fire","danger":"hard","why":"Ekstra fire hasarı; fire resist'in %75 değilse tehlikeli."},{"id":"max_res","text":"-9% maximum Player Resistances","danger":"deadly","why":"Max resist'ini düşürür: %75'e capli olsan bile daha çok elemental hasar yersin."},{"id":"chilled","text":"Area has patches of Chilled Ground","danger":"annoying","why":"Yerdeki buz alanları seni yavaşlatır."},{"id":"poison","text":"Monsters have 34% chance to Poison on Hit","danger":"hard","why":"Poison Energy Shield'i bypass eder; ES build'leri için tehlikeli."}],"verdict":"avoid","reason":"1 ölümcül mod var: build'in bunu kaldırdığından emin değilsen açma, başka Waystone kullan.","search":"\"!um pl|ry rate of l|l hit c|no dam\""};
  let settings = { lang: "tr", league: "", league_mechanics: true, hotkey_item: "Ctrl+Shift+D", hotkey_mechanics: "Ctrl+Shift+A", hotkey_assistant: "Ctrl+Shift+X", always_on_top: true, onboarded: false };
  // made-up prices, only to see the Prices page
  const priced = (name, ex, value_tier, tier = null, notes = []) => ({ name, ex, value_tier, tier, rank: tier ? tier.charCodeAt(0) : null, notes, verified: true });
  const MECHANICS = [
    { id: "breach", name: "Breach", summary: "Breach splinters and catalysts.", verified: true, items: [priced("Breachstone", 38, "A", "A"), priced("Breach Splinter", 0.2, "D", "C", ["300 make a Breachstone"])] },
    { id: "ritual", name: "Ritual", summary: "Omens from Ritual altars.", verified: false, items: [priced("Omen of Whittling", 900, "S", "S"), priced("Omen of Sinistral Annulment", 120, "A", "A")] },
    { id: "currency", name: "Currency", summary: "Common currency.", verified: true, items: [priced("Divine Orb", 300, "S"), priced("Exalted Orb", 1, "C")] },
    { id: "empty", name: "Verisium", summary: "Nothing priced yet.", verified: true, items: [] },
  ];
  const OPPS = [
    { id: "breach", name: "Breachstone", how: "Combine 300 splinters.", note: "", verified: true, inputs: [{ item: "Breach Splinter", qty: 300, chance: 1, unit_ex: 0.1 }], outputs: [{ item: "Breachstone", qty: 1, chance: 1, unit_ex: 38 }], cost_ex: 30, value_ex: 38, profit_ex: 8, roi_pct: 26, crafts_from_stack: null },
  ];
  const listeners = {};
  let aiKey = location.search.includes("ai") ? "sk-ant-mock-1234" : "";
  let worn = [];
  const WAYSTONE_OPTIONS = [
    ["max_res", "maximum Player Resistances", "um pl", "deadly"],
    ["less_recovery", "less Recovery Rate of Life", "ry rate of l", "deadly"],
    ["extra_fire", "Damage as Extra Fire", "a fi", "hard"],
    ["poison", "chance to Poison on Hit", "poi", "hard"],
    ["chilled", "patches of Chilled Ground", "chilled", "annoying"],
  ].map(([id, label, search, danger]) => ({ id, label, search, danger }));
  const COMPARE = {
    worn_name: "Old Track",
    verdict: "wear",
    diffs: [
      { stat: "#% increased Movement Speed", worn: 15, new: 35, better: true },
      { stat: "+#% to Fire Resistance", worn: 20, new: 40, better: true },
      { stat: "+# to maximum Life", worn: 70, new: 62, better: false },
    ],
  };
  const lang = () => (settings.lang === "en" ? "en" : "tr");
  const handlers = {
    get_settings: () => settings,
    save_settings: ({ new: n }) => (settings = n),
    set_assistant_build: ({ build }) => (settings = { ...settings, assistant_build: build }),
    set_waystone_profile: ({ es, uncapped }) => (settings = { ...settings, waystone_es: es, waystone_uncapped: uncapped }),
    mark_waystone_mod: ({ id, mark }) => {
      const marks = { ...(settings.waystone_marks || {}) };
      mark ? (marks[id] = mark) : delete marks[id];
      return (settings = { ...settings, waystone_marks: marks });
    },
    waystone_options: () => WAYSTONE_OPTIONS,
    wear_last: () => (worn = [{ class: "Boots", index: 0, name: "Gale Track" }]),
    worn_items: () => worn,
    gear_totals: () => ({ resistances: [142, 95, 71, 17], missing: ["Gloves", "Rings"] }),
    remove_worn: () => (worn = []),
    set_game_log: ({ on }) => (settings = { ...settings, game_log: on }),
    game_progress: () => (settings.game_log ? { on: true, found: true, place: { area_level: 34, act: 3 } } : { on: false, found: false, place: null }),
    price_status: () => F.status,
    refresh_prices: () => F.status,
    data_info: () => ({ data_dir: "C:\\Users\\you\\AppData\\Roaming\\dev.poecompanion.app", log_path: "C:\\Users\\you\\AppData\\Local\\dev.poecompanion.app\\logs\\poe-companion.log", warnings: [], bases: 1844, version: "0.5.2", repo: "https://github.com/bulutcan99/POECompanion" }),
    // ?update shows a found update, ?whatsnew the card shown once after an update
    update_status: () => (location.search.includes("update") ? { state: "available", version: "0.3.1", percent: 0 } : { state: "latest", percent: 0 }),
    check_update: () => ({ state: "latest", percent: 0 }),
    install_update: () => Promise.reject("mock: no install in the preview"),
    whats_new: () => (location.search.includes("whatsnew") ? "- **Updates in the app:** one click downloads, checks and installs.\n- **Bug reports:** `Copy diagnostics` and **Report a bug**." : null),
    diagnostics: () => "PoE Companion 0.5.2 (preview)",
    open_log_dir: () => {},
    analyze_text: ({ text }) =>
      /Item Class: Waystones/.test(text || "")
        ? { ...F[`analysis_${lang()}`], item: { item_class: "Waystones", rarity: "Rare", name: "Graven Intent", base_type: "Waystone (Tier 15)", item_level: 81, mods: [], corrupted: false }, craft: null, suggestions: [], recipes: [], price: null, mechanic: null, trade_url: null, wearable: false, waystone: WAYSTONE }
        : { ...F[`analysis_${lang()}`], wearable: true, compare: location.search.includes("compare") ? COMPARE : null, swap: { before: [122, 95, 71, 17], after: [142, 80, 71, 17] }, weapon: { total: 217.5, physical: 180, elemental: 37.5, chaos: 0, at_quality_20: 253.5 } },
    reanalyze: () => F[`analysis_${lang()}`],
    craft_classes: () => F.classes,
    plan_base: () => F[`plan_${lang()}`],
    recipe_text: ({ fracture }) => ({
      ...F[`recipe_${lang()}`],
      trade_url: "https://www.pathofexile.com/trade2/search/poe2/Standard",
      starts: fracture
        ? [{ kind: "fractured", title: "Fractured Sandsworn Sandals", detail: "...", worth_ex: null, recommended: true, fracture: null, trade_url: "https://www.pathofexile.com/trade2/search/poe2/Standard" }]
        : [
            { kind: "magic", title: "Modu hazır magic Sandsworn Sandals", detail: "Üzerinde \"+38% to Fire Resistance\" olan magic base. Transmute adımını atlarsın; o modu kendin çıkarmak ortalama 342 beyaz base ister.", worth_ex: 376, recommended: true, fracture: null, trade_url: "https://www.pathofexile.com/trade2/search/poe2/Standard" },
            { kind: "fractured", title: "Fractured Sandsworn Sandals", detail: "\"+41% to Fire Resistance\" fractured olan base: rotanın en çok para yiyen modu baştan garanti olur.", worth_ex: 2812, recommended: false, fracture: "+41% to Fire Resistance", trade_url: "https://www.pathofexile.com/trade2/search/poe2/Standard" },
            { kind: "sockets", title: "2 soketli beyaz Sandsworn Sandals", detail: "Bu slot normalde en fazla 1 soket alır; 2 soketli base nadiren düşer.", worth_ex: null, recommended: false, fracture: null, trade_url: "https://www.pathofexile.com/trade2/search/poe2/Standard" },
            { kind: "white", title: "Düz beyaz Sandsworn Sandals", detail: "En ucuz başlangıç; aşağıdaki rota bununla hesaplandı.", worth_ex: null, recommended: false, fracture: null, trade_url: null },
          ],
    }),
    rework_slots: () => F[`rework_slots_${lang()}`],
    rework_route: () => ({ ...F[`rework_${lang()}`], trade_url: "https://www.pathofexile.com/trade2/search/poe2/Standard" }),
    ocr_clipboard: () => ({ text: F[`recipe_text_${lang()}`], found: true }),
    ocr_image: () => ({ text: F[`recipe_text_${lang()}`], found: true }),
    list_leagues: () => [F.status.league, "Standard", "Hardcore"],
    // ?hotkey shows the warning for shortcuts another program holds
    hotkey_status: () => [
      { id: "item", combo: settings.hotkey_item, ok: true },
      { id: "mechanics", combo: settings.hotkey_mechanics, ok: true },
      { id: "assistant", combo: settings.hotkey_assistant, ok: !location.search.includes("hotkey") },
    ],
    get_mechanics: () => MECHANICS,
    get_opportunities: () => OPPS,
    open_link: ({ url }) => console.log("open", url),
    hide_window: () => {},
    get_guide: ({ topic }) => fetch(`/data/guides/${topic}.json`).then((r) => r.json()),
    prices_for: ({ names }) => Object.fromEntries(names.filter((n) => /Orb|Splinter/.test(n)).map((n, i) => [n, 1 + i * 0.5])),
    assistant_key_status: () => (aiKey ? { has_key: true, hint: aiKey.slice(-4), model: "claude-opus-5-5" } : { has_key: false, hint: null, model: "claude-opus-5-5" }),
    assistant_set_key: ({ key }) => (key.startsWith("sk-ant-") ? ((aiKey = key), handlers.assistant_key_status()) : Promise.reject("Bu bir Anthropic API anahtarına benzemiyor (sk-ant-… ile başlar).")),
    assistant_clear_key: () => ((aiKey = ""), handlers.assistant_key_status()),
    assistant_reset: () => {},
    assistant_ask: ({ question }) =>
      new Promise((ok) => (setTimeout(() => window.__emit("assistant-progress", "guide_search"), 150), setTimeout(() => window.__emit("assistant-progress", "web: breach farm poe2 1.0"), 300), setTimeout(() => ok({ text: `**Kısa cevap:** mock yanıt — "${question}".

- Önce rezistanslarını 75% yap.
- Sonra Breach çalıştır.

1. Atlas ağacında Breach dalını al
2. Splinter topla`, sources: [{ title: "poe2wiki: Breach", url: "https://www.poe2wiki.net/wiki/Breach" }], used: ["guide_search", "web: breach farm poe2 1.0"], refused: false }), 1500))),
  };
  window.__emit = (name, payload) => (listeners[name] || []).forEach((cb) => cb({ payload }));
  window.__MOCK__ = {
    core: { invoke: async (cmd, args) => (handlers[cmd] ? handlers[cmd](args || {}) : Promise.reject(`mock: ${cmd}`)) },
    event: { listen: async (name, cb) => ((listeners[name] ||= []).push(cb), () => {}) },
  };
  // ?item ile acilirsa ornek item'i hemen goster
  if (location.search.includes("item")) {
    window.addEventListener("load", () => setTimeout(() => document.querySelector("#analyze-paste").click(), 50));
  }
})();
