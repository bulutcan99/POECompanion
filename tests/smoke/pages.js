// CI smoke test, run inside the real app window (PC_SELFTEST, see src-tauri/src/selftest.rs).
// Opens every tab, analyses a sample item, builds a craft plan and reports JS errors back to the app.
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
  const tab = (name) => document.querySelector(`.tab[data-tab="${name}"]`).click();

  await step("page loaded", () => until(() => document.querySelector(".tab") && typeof openTab === "function"));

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
    return until(() => document.querySelectorAll(".ws-d.deadly").length === 2);
  });

  await step("craft planner", async () => {
    tab("craft");
    return until(() => document.querySelector("#c-class").options.length > 5 && document.querySelector("#craft-result").textContent.length > 100);
  });

  await step("craft route and skipping a currency", async () => {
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
      if (!(await until(() => document.querySelector(".seg-btn.active").dataset.guide === t && document.querySelectorAll("#guide-body .card").length > 1))) return false;
    }
    return true;
  });

  await step("assistant tab (no key)", async () => {
    tab("assistant");
    return until(() => !document.querySelector("#ai-setup").hidden || !document.querySelector("#ai-chat").hidden);
  });

  await step("mechanics tab", async () => {
    tab("mechanics");
    return until(() => document.querySelector("#mech-select").options.length > 0);
  });

  await step("opportunities tab", async () => {
    tab("opps");
    return until(() => document.querySelector("#opps").children.length > 0);
  });

  await step("settings tab", async () => {
    tab("settings");
    return until(() => /\d+\.\d+\.\d+/.test(document.querySelector("#about-version").textContent));
  });

  await step("diagnostics", async () => /PoE Companion/.test(await T.core.invoke("diagnostics")));

  await wait(300);
  await T.event.emit("selftest-done", { ok: errors.length === 0, checks, errors });
})();
