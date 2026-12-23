# Architecture

```
┌────────────── src-tauri (poe-companion) ──────────────┐
│ main.rs     commands, global shortcuts, price refresh │
│ settings.rs settings file, shortcut parsing           │
│ updater.rs  GitHub Releases update check and install  │
│ applog.rs   log file, panic hook, diagnostics tail    │
│ selftest.rs CI smoke test (PC_SELFTEST)               │
└────────────────────────┬──────────────────────────────┘
                         │ uses
┌────────────────────────▼───── crates/poe-core ────────┐
│ parser.rs   item text → ParsedItem                    │
│ turkish.rs  Turkish client item text → English        │
│ gear.rs     resistance totals of the worn items       │
│ moddb.rs    bases, mods, tiers (data/moddb.json)      │
│ craft.rs    verdict, steps, odds, routes, planner     │
│ advisor.rs  combines it all into one Analysis         │
│ prices.rs   poe.ninja client and cache                │
│ data.rs     recipes, mechanics, user overrides        │
│ trade.rs    trade search links (data/trade_stats.json)│
└───────────────────────────────────────────────────────┘
ui/        plain HTML/CSS/JS, talks to Rust through Tauri commands and events
data/      JSON data built into the binary with include_str!
tools/     moddb generator, data update script, UI preview server
tests/     smoke test run inside the real app
```

- **poe-core has no Tauri dependency**, so all game logic builds and tests anywhere with `cargo test -p poe-core`.
- **Data is compiled in.** The app works offline apart from prices; `recipes.json`, `recipe_families.json` and `mechanics.json` can be overridden by files of the same name in the app's config folder.
- **UI ↔ Rust:** the UI calls commands (`analyze_text`, `plan_base`, `save_settings`, …) and listens to events (`analysis`, `prices-updated`, `update-status`, `open-tab`). The UI has no network access of its own (CSP `connect-src ipc:`); links go through `open_link`, which only opens an allowlist.
- **One action per key press:** the item shortcut reads the clipboard once, analyses it and shows the window. Nothing runs in the background except the price refresh and the update check. With act tracking on (off by default), the end of the game's log is read every 15 seconds while the leveling guide is open.
