# PoE Companion

[![CI](https://github.com/bulutcan99/POECompanion/actions/workflows/ci.yml/badge.svg)](https://github.com/bulutcan99/POECompanion/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/bulutcan99/POECompanion?include_prereleases)](https://github.com/bulutcan99/POECompanion/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Platform: Windows](https://img.shields.io/badge/platform-Windows%2010%2F11-lightgrey)

A free, open-source (MIT) **crafting advisor and price overlay for Path of Exile 2**. Copy an item in game, press a shortcut, and it tells you whether to sell it or craft it, what the best next step is, what that step costs and how likely it is to hit.

<p>
  <img src="docs/images/item-analysis.jpg" alt="Item analysis: verdict, mod tiers and rolls, next craft steps with odds" height="420">
  <img src="docs/images/craft-planner.jpg" alt="Craft planner: slot, goal, base and item level with step-by-step routes" height="420">
</p>

**English and Turkish** are built in: **Settings → Language**. [Türkçe README](README.tr.md)

## Why
Price-check overlays show what an item is worth and list its mods. A new player's real question is different: *"What should I do with this item **now**?"* PoE Companion answers that for the item in your hand:

| | |
|---|---|
| **One-line verdict** | SELL / CRAFT / TRY / VENDOR, with the reason. |
| **Mod table** | Each mod's tier (T2/8), where its roll sits in the range, and whether it fits your goal. Works with a plain `Ctrl+C` copy. |
| **Next steps** | Ranked by cost and odds: omen exalts, Abyss bones (desecrate), perfect essences, Whittling (it works out which mod goes), side-omen annuls, Reforging, Fracturing. Each step shows live prices and the expected cost per hit. |
| **Craft routes** | Cheap-to-expensive routes per slot from community guides, each with its source, and the step your item is on. |
| **Target → route** | Paste a screenshot (or the text) of an item you want: it lists the base and item level to buy, then which orbs, omens, essences and bones to use in order, with each step's chance and the expected cost. The screenshot is read by Windows' own OCR, on your computer. |
| **Your item → what you want** | Paste a rare you have, even a full one, choose which mods stay and what should replace the others: the cheapest route on average, with the risk of losing a good mod counted in, next to the cost of starting from a white base. |
| **Craft planner** | Pick a slot, goal, base and item level: see which mods can roll and up to which tier. |
| **Unique prices** | poe.ninja's price for the unique you copied, matched by base (e.g. Runemastered) and corruption, with its listing count. |
| **Trade search** | Opens the official trade site with your item's good mods filled in. |
| **Prices** | Reward tiers of league mechanics with their value, and live profit on currency conversions. |
| **Guide** | What experienced players know, in four parts: making currency, an endgame roadmap you tick off, leveling and beginner builds, and loot (what to pick up, what makes a rare valuable). Sourced, for PoE2 1.0. Leveling also builds a vendor search text: tick movement speed, resistances or +skill levels and paste it into the vendor window. |
| **Compare with what you wear** | Save the item you wear with one click; the next one you copy for that slot gets *Wear it / Your call / Keep yours* and the stats you gain and lose. Your saved gear's resistances are added up and checked against 75% after your act's penalty. |
| **Leveling, one thing at a time** | The next thing to do in your act in large type, ticked off as you go. It can follow your act from the game's log if you turn that on. |
| **Waystone check** | Copy a Waystone: each modifier is marked deadly / hard / annoying / fine with the reason, the map gets a one-line verdict ("2 deadly mods", "Run it"), you can mark modifiers deadly or fine yourself (fitted to an ES build or uncapped resistances if you tick them), plus a stash search that highlights Waystones without deadly modifiers. |
| **AI assistant** (optional) | Ask a PoE coach anything; it searches PoE sites, checks live prices and your last item, builds craft routes with the app's own engine, knows your build if you describe it, and cites sources. In game: `Ctrl+C` over an item, then `Ctrl+Shift+X`. Runs on your own Anthropic API key. |

## Get it
1. Download `PoECompanion-Setup-<version>.exe` from [Releases](https://github.com/bulutcan99/POECompanion/releases).
2. Run it. It installs for your Windows user, no admin rights needed. The installer isn't code-signed yet, so Windows SmartScreen may warn you: **More info → Run anyway**. Each release lists the installer's SHA-256 if you want to check the download.
3. Play in **Windowed Fullscreen** with the game client in English or Turkish. Hover an item, press `Ctrl+C` (`Ctrl+Alt+C` also copies prefix/suffix info), then `Ctrl+Shift+D`.

Updates are one click: the app checks GitHub Releases, tells you when a new version is out, and when you click **Update** it downloads it, checks its signature, installs it and reopens.

## Safe by design
- It follows [GGG's third-party tool policy](https://www.pathofexile.com/developer/docs#policy): it never reads game memory and never sends keys or mouse input to the game. One shortcut press reads the clipboard once. The game's log file is read only if you turn on act tracking.
- It goes online only for prices from [poe.ninja](https://poe.ninja/poe2) and update checks on GitHub Releases, plus the optional AI assistant, which talks to Anthropic only with your own key and only when you ask. No telemetry, no account.
- It never calls the trade API; trade searches open in your own browser.
- Screenshots for *Target → route* are read by Windows' built-in OCR on your computer; the image is not uploaded.

> This product isn't affiliated with or endorsed by Grinding Gear Games in any way.

More: [Privacy and safety](docs/privacy-and-safety.md).

## Honest limits
- **Odds rest on community weights.** PoE2's game files have no mod spawn weights. The odds use the weights [Craft of Exile](https://www.craftofexile.com/weightings) publishes, which the community measured with recombinators (and estimated from trade listings for bases that can't be recombined). Bases without known weights (including swords, axes, claws, daggers, flails and STR/DEX/INT armour) fall back to counting mod families ("3/12"). They are good estimates, not game data. Bases without known weights fall back to counting mod families ("3/12").
- Routes and some essence values come from community guides and are labelled `community`, `derived from rules` or `unverified` in the app.
- League mechanics (Reforging, Bloodvial) can be turned off in Settings.

## Documentation
- [Getting started](docs/getting-started.md): install, shortcuts, settings, updates
- [Craft advisor](docs/craft-advisor.md): how verdicts, steps, odds and routes are worked out
- [Privacy and safety](docs/privacy-and-safety.md)
- [FAQ and troubleshooting](docs/faq.md)
- [Development](docs/development.md): building, testing, data updates, releasing
- [Architecture](docs/architecture.md)

## Contributing
Bug reports, craft data fixes, translations and pull requests are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md) and the [code of conduct](CODE_OF_CONDUCT.md). In the app, **Settings → About → Report a bug** opens an issue. Security issues: [SECURITY.md](SECURITY.md). Changes: [CHANGELOG.md](CHANGELOG.md).

## License and credits
MIT. Mod data from [RePoE](https://github.com/repoe-fork/poe2), prices from [poe.ninja](https://poe.ninja/poe2), craft knowledge from [poe2wiki.net](https://www.poe2wiki.net) and community guides (each route names its source). Built with [Tauri](https://tauri.app). Details: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Path of Exile is a trademark of Grinding Gear Games.
