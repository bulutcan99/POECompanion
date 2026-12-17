// Tarayici onizlemesi icin sahte Tauri backend'i. Veriler fixture.js'den (gercek motorun ciktisi).
(() => {
  const F = window.FIXTURE;
  let settings = { lang: "tr", league: "", league_mechanics: true, hotkey_item: "Ctrl+Shift+D", hotkey_mechanics: "Ctrl+Shift+A", hotkey_assistant: "Ctrl+Shift+X", always_on_top: true, onboarded: false };
  const listeners = {};
  let aiKey = location.search.includes("ai") ? "sk-ant-mock-1234" : "";
  const lang = () => (settings.lang === "en" ? "en" : "tr");
  const handlers = {
    get_settings: () => settings,
    save_settings: ({ new: n }) => (settings = n),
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
    analyze_text: () => F[`analysis_${lang()}`],
    reanalyze: () => F[`analysis_${lang()}`],
    craft_classes: () => F.classes,
    plan_base: () => F[`plan_${lang()}`],
    recipe_text: () => ({ ...F[`recipe_${lang()}`], trade_url: "https://www.pathofexile.com/trade2/search/poe2/Standard" }),
    ocr_clipboard: () => ({ text: F[`recipe_text_${lang()}`], found: true }),
    ocr_image: () => ({ text: F[`recipe_text_${lang()}`], found: true }),
    list_leagues: () => [F.status.league, "Standard", "Hardcore"],
    get_mechanics: () => [],
    get_opportunities: () => [],
    open_link: ({ url }) => console.log("open", url),
    hide_window: () => {},
    get_guide: ({ topic }) => fetch(`/data/guides/${topic}.json`).then((r) => r.json()),
    prices_for: ({ names }) => Object.fromEntries(names.filter((n) => /Orb|Splinter/.test(n)).map((n, i) => [n, 1 + i * 0.5])),
    assistant_key_status: () => (aiKey ? { has_key: true, hint: aiKey.slice(-4), model: "claude-opus-5-5" } : { has_key: false, hint: null, model: "claude-opus-5-5" }),
    assistant_set_key: ({ key }) => (key.startsWith("sk-ant-") ? ((aiKey = key), handlers.assistant_key_status()) : Promise.reject("Bu bir Anthropic API anahtarına benzemiyor (sk-ant-… ile başlar).")),
    assistant_clear_key: () => ((aiKey = ""), handlers.assistant_key_status()),
    assistant_reset: () => {},
    assistant_ask: ({ question }) =>
      new Promise((ok) => setTimeout(() => ok({ text: `**Kısa cevap:** mock yanıt — "${question}".

- Önce rezistanslarını 75% yap.
- Sonra Breach çalıştır.

1. Atlas ağacında Breach dalını al
2. Splinter topla`, sources: [{ title: "poe2wiki: Breach", url: "https://www.poe2wiki.net/wiki/Breach" }], used: ["guide_search", "web: breach farm poe2 1.0"], refused: false }), 600)),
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
