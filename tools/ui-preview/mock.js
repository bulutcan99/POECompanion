// Tarayici onizlemesi icin sahte Tauri backend'i. Veriler fixture.js'den (gercek motorun ciktisi).
(() => {
  const F = window.FIXTURE;
  let settings = { lang: "tr", league: "", league_mechanics: true, hotkey_item: "Ctrl+Shift+D", hotkey_mechanics: "Ctrl+Shift+A", always_on_top: true, onboarded: false };
  const listeners = {};
  const lang = () => (settings.lang === "en" ? "en" : "tr");
  const handlers = {
    get_settings: () => settings,
    save_settings: ({ new: n }) => (settings = n),
    price_status: () => F.status,
    refresh_prices: () => F.status,
    data_info: () => ({ data_dir: "C:\\Users\\you\\AppData\\Roaming\\dev.exilerehber.app", log_path: "C:\\Users\\you\\AppData\\Local\\dev.exilerehber.app\\logs\\exile-rehber.log", warnings: [], bases: 1844, version: "0.2.0" }),
    analyze_text: () => F[`analysis_${lang()}`],
    reanalyze: () => F[`analysis_${lang()}`],
    craft_classes: () => F.classes,
    plan_base: () => F[`plan_${lang()}`],
    list_leagues: () => [F.status.league, "Standard", "Hardcore"],
    get_mechanics: () => [],
    get_opportunities: () => [],
    open_link: ({ url }) => console.log("open", url),
    hide_window: () => {},
  };
  window.__MOCK__ = {
    core: { invoke: async (cmd, args) => (handlers[cmd] ? handlers[cmd](args || {}) : Promise.reject(`mock: ${cmd}`)) },
    event: { listen: async (name, cb) => ((listeners[name] ||= []).push(cb), () => {}) },
  };
  // ?item ile acilirsa ornek item'i hemen goster
  if (location.search.includes("item")) {
    window.addEventListener("load", () => setTimeout(() => document.querySelector("#analyze-paste").click(), 50));
  }
})();
