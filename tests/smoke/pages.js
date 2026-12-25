// CI smoke test, run inside the real app window (PC_SELFTEST, see src-tauri/src/selftest.rs).
// Opens every page (Home buttons too), analyses a sample item, builds a craft plan and reports JS errors back to the app.
(async () => {
  const errors = [];
  const checks = {};
  window.addEventListener("error", (e) => errors.push(`error: ${e.message} @ ${e.filename}:${e.lineno}`));
  window.addEventListener("unhandledrejection", (e) => errors.push(`rejection: ${e.reason}`));
  const T = window.__TAURI__;
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const until = async (fn, ms = 8000) => {
    const end = Date.now() + ms;
    while (Date.now() < end) {
      try {
        if (fn()) return true;
      } catch (_) {}
      await wait(100);
    }
    return false;
  };
  const step = async (name, fn) => {
    try {
      checks[name] = (await fn()) !== false;
      if (!checks[name]) errors.push(`check failed: ${name}`);
    } catch (e) {
      checks[name] = false;
      errors.push(`${name}: ${e && e.message ? e.message : e}`);
    }
  };
  const tab = (name) => document.querySelector(`[data-tab="${name}"]`).click();
  const seg = (attr, value) => document.querySelector(`.seg-btn[data-${attr}="${value}"]`).click();
  const shown = (name) => document.querySelector(`#tab-${name}`).classList.contains("active");

  await step("page loaded", () => until(() => document.querySelector(".tab") && typeof openTab === "function"));

  // the app starts on Home; every button there opens a page
  await step("home page", async () => {
    if (!shown("home")) return false;
    const pages = { worth: "item", waystone: "item", drop: "prices", convert: "prices", craft: "craft", money: "guide", level: "guide", endgame: "guide", vendor: "guide", ask: "assistant" };
    const buttons = [...document.querySelectorAll("[data-go]")];
    if (buttons.length !== Object.keys(pages).length) throw new Error(`${buttons.length} buttons`);
    for (const b of buttons) {
      tab("home");
      b.click();
      if (!(await until(() => shown(pages[b.dataset.go])))) throw new Error(`${b.dataset.go} doesn't open ${pages[b.dataset.go]}`);
    }
    return true;
  });

  await step("sample item", async () => {
    tab("item");
    document.querySelector("#item-sample").click();
    return until(() => document.querySelector("#item-result .verdict") && document.querySelectorAll("#item-result .step").length > 0);
  });

  await step("item analysis", async () => {
    tab("item");
    document.querySelector("#paste").value =
      "Item Class: Boots\nRarity: Rare\nGale Track\nDragonscale Boots\n--------\nItem Level: 82\n--------\n35% increased Movement Speed\n+40% to Fire Resistance\n+38% to Cold Resistance\n+12 to Dexterity\n";
    document.querySelector("#analyze-paste").click();
    return until(() => !document.querySelector("#item-result").hidden && document.querySelector("#item-result").textContent.length > 100);
  });

  await step("waystone check", async () => {
    document.querySelector("#paste").value =
      "Item Class: Waystones\nRarity: Rare\nGraven Intent\nWaystone (Tier 15)\n--------\nWaystone Tier: 15\n--------\nItem Level: 81\n--------\n-9% maximum Player Resistances\nArea has patches of Chilled Ground\nMonsters have 34% chance to Poison on Hit\n--------\nCan be used in a Map Device, allowing you to enter a Map. Waystones can only be used once.\n";
    document.querySelector("#analyze-paste").click();
    if (!(await until(() => document.querySelector(".ws-verdict.avoid") && document.querySelectorAll(".ws-mods li").length === 3))) return false;
    // an Energy Shield build: the poison mod turns deadly
    const es = document.querySelector("#ws-es");
    es.checked = true;
    es.dispatchEvent(new Event("change"));
    if (!(await until(() => document.querySelectorAll(".ws-mods .ws-d.deadly").length === 2))) return false;
    // the player's own mark wins, and a second press takes it away
    const mark = () => document.querySelector('.mark[data-mark="ok"][data-id="max_res"]');
    mark().click();
    if (!(await until(() => mark().getAttribute("aria-pressed") === "true" && document.querySelectorAll(".ws-mods .ws-d.deadly").length === 1))) throw new Error("mark not kept");
    mark().click();
    return until(() => mark().getAttribute("aria-pressed") === "false" && document.querySelectorAll(".ws-mods .ws-d.deadly").length === 2);
  });

  await step("waystone search builder", async () => {
    tab("home");
    document.querySelector('[data-go="waystone"]').click();
    if (!(await until(() => document.querySelectorAll("#ws-build .wsb-list li").length > 10))) return false;
    if (!/um pl/.test(document.querySelector("#wsb-out").textContent)) throw new Error("deadly modifier not avoided by default");
    const tier = document.querySelector("#wsb-tier");
    tier.value = "15";
    tier.dispatchEvent(new Event("change"));
    const text = document.querySelector("#wsb-out").textContent;
    localStorage.removeItem("pc.waystoneSearch");
    return /"tier: 1\[5-9\]"$/.test(text);
  });

  await step("compare with the worn item", async () => {
    const boots = (name, ms, fire) => `Item Class: Boots\nRarity: Rare\n${name}\nDragonscale Boots\n--------\nItem Level: 82\n--------\n${ms}% increased Movement Speed\n+${fire}% to Fire Resistance\n`;
    const analyze = (text) => {
      document.querySelector("#paste").value = text;
      document.querySelector("#analyze-paste").click();
    };
    tab("item");
    analyze(boots("Old Track", 10, 20));
    if (!(await until(() => document.querySelector("#wear-btn") && /Old Track/.test(document.querySelector("#item-result").textContent)))) return false;
    document.querySelector("#wear-btn").click();
    if (!(await until(() => document.querySelector("#item-result .notice.good")))) throw new Error("not saved as worn");
    analyze(boots("New Track", 30, 40));
    const ok = await until(() => document.querySelector(".compare.wear") && document.querySelectorAll(".cmp .up").length === 2);
    const gear = await T.core.invoke("gear_totals");
    await T.core.invoke("remove_worn", { class: "Boots", index: 0 });
    return ok && gear.resistances[0] === 20 && gear.missing.includes("Helmets");
  });

  await step("weapon DPS from a Turkish item", async () => {
    tab("item");
    document.querySelector("#paste").value = "Eşya Sınıfı: Yay\nNadirlik: Nadir\nKükürt Esinti\nÇift Kirişli Yay\n--------\nFiziksel Hasar: 24-43 (augmented)\nAteş Hasarı: 9-18 (fire)\nSaniye Başına Saldırı: 1,29 (augmented)\n--------\nEşya Seviyesi: 28\n--------\nİsabet oranına +75(61-84)\n";
    document.querySelector("#analyze-paste").click();
    return until(() => /61 DPS/.test(document.querySelector("#item-result .weapon")?.textContent) && /Dualstring Bow/.test(document.querySelector("#item-result").textContent));
  });

  await step("leveling: next thing to do", async () => {
    tab("guide");
    seg("guide", "leveling");
    if (!(await until(() => document.querySelector("#now-card .now-step")))) return false;
    document.querySelector('[data-act="2"]').click();
    const first = document.querySelector(".now-step").textContent;
    document.querySelector("[data-now-done]").click();
    const moved = document.querySelector(".now-step").textContent !== first;
    // the game log is off until the player turns it on
    const p = await T.core.invoke("game_progress");
    localStorage.removeItem("pc.checklist");
    localStorage.removeItem("pc.act");
    return moved && p.on === false && p.place === null;
  });

  await step("craft planner", async () => {
    tab("craft");
    seg("craft", "mods");
    return until(() => document.querySelector("#c-class").options.length > 5 && document.querySelector("#craft-result").textContent.length > 100);
  });

  await step("craft route and skipping a currency", async () => {
    seg("craft", "route");
    document.querySelector("#rc-text").value = "Item Class: Body Armour\nRarity: Rare\nTarget\nAustere Garb\n--------\nItem Level: 82\n--------\n+237 to maximum Life\n+55 to Spirit\n+25% to Chaos Resistance\n+33% to Cold Resistance\n+29 to Dexterity\n";
    document.querySelector("#rc-go").click();
    if (!(await until(() => document.querySelectorAll(".rc-ex").length > 0, 20000))) return false;
    if (document.querySelectorAll(".rs").length < 3 || document.querySelectorAll(".rs-trade").length < 3) throw new Error("starting items missing");
    const btn = [...document.querySelectorAll(".rc-ex")].find((b) => /^Ancient /.test(b.dataset.item)) ?? document.querySelector(".rc-ex");
    const name = btn.dataset.item;
    btn.click();
    // either the route goes around it, or it says no route works without it
    const ok = await until(
      () =>
        document.querySelector(".rc-unex") &&
        (![...document.querySelectorAll(".rc-ex")].some((b) => b.dataset.item === name) || /works without|olmadan kurulam/.test(document.querySelector("#recipe-result").textContent)),
      20000,
    );
    localStorage.removeItem("rcExclude");
    if (!ok) throw new Error("skip " + name + ": " + document.querySelector("#recipe-result").innerText.slice(0, 600));
    return ok;
  });

  await step("change the item I have", async () => {
    tab("craft");
    seg("craft", "rework");
    document.querySelector("#rw-text").value = "Item Class: Boots\nRarity: Rare\nGale Track\nSandsworn Sandals\n--------\nItem Level: 82\n--------\n30% increased Movement Speed\n+88 to maximum Mana\n+20 to maximum Energy Shield\n+41% to Fire Resistance\n+9 to Intelligence\n+10% to Lightning Resistance\n";
    document.querySelector("#rw-read").click();
    if (!(await until(() => document.querySelectorAll(".rw-choice").length === 6))) return false;
    // the Intelligence makes way for cold resistance
    const row = [...document.querySelectorAll(".rw-slot")].find((r) => /Intelligence/.test(r.querySelector(".rw-mod").textContent));
    const pick = row.querySelector(".rw-choice");
    pick.value = [...pick.options].find((o) => o.textContent === "+#% to Cold Resistance").value;
    pick.dispatchEvent(new Event("change", { bubbles: true }));
    if (document.querySelectorAll(".rw-tier").length !== 1) throw new Error("no tier choice");
    document.querySelector("#rw-go").click();
    // without prices (no network) the page says why there is no route
    const ok = await until(() => document.querySelector("#rw-result .step, #rw-result .notice"), 60000);
    const status = await T.core.invoke("price_status");
    if (ok && status.count > 0 && !document.querySelector("#rw-result .step")) throw new Error(document.querySelector("#rw-result").textContent.slice(0, 300));
    return ok;
  });

  await step("vendor search", async () => {
    tab("guide");
    document.querySelector(`.seg-btn[data-guide="leveling"]`).click();
    if (!(await until(() => document.querySelector("[data-vs=res_fire]")))) return false;
    const b = document.querySelector("[data-vs=res_fire]");
    b.checked = true;
    b.dispatchEvent(new Event("change", { bubbles: true }));
    const ok = /o fire r/.test(document.querySelector("#vs-out").textContent);
    localStorage.removeItem("pc.vendorSearch");
    return ok;
  });

  await step("guide tab", async () => {
    tab("guide");
    for (const t of ["farming", "endgame", "leveling", "loot"]) {
      document.querySelector(`.seg-btn[data-guide="${t}"]`).click();
      if (!(await until(() => document.querySelector(".seg-btn[data-guide].active").dataset.guide === t && document.querySelectorAll("#guide-body .card").length > 1))) return false;
    }
    return true;
  });

  await step("assistant tab (no key)", async () => {
    tab("assistant");
    return until(() => !document.querySelector("#ai-setup").hidden || !document.querySelector("#ai-chat").hidden);
  });

  await step("prices page", async () => {
    tab("prices");
    seg("prices", "rewards");
    if (!(await until(() => document.querySelector("#mech-select").options.length > 1))) return false;
    seg("prices", "convert");
    return until(() => !document.querySelector("#prices-convert").hidden && document.querySelector("#opps").children.length > 0);
  });

  await step("shortcut status", async () => (await T.core.invoke("hotkey_status")).length >= 2);

  await step("settings tab", async () => {
    tab("settings");
    return until(() => /\d+\.\d+\.\d+/.test(document.querySelector("#about-version").textContent));
  });

  await step("diagnostics", async () => /PoE Companion/.test(await T.core.invoke("diagnostics")));

  await wait(300);
  await T.event.emit("selftest-done", { ok: errors.length === 0, checks, errors });
})();
