# Third-party notices

PoE Companion is MIT-licensed (see [LICENSE](LICENSE)). It uses data and software from these projects:

## Data

| Source | Used for | Terms |
|---|---|---|
| [RePoE (poe2)](https://github.com/repoe-fork/poe2) | Bases, mods, tiers and mod families in `data/moddb.json` | Data exported from the game's files; the export tool is MIT. Game data belongs to Grinding Gear Games. |
| [pathofexile.com trade stats](https://www.pathofexile.com/api/trade2/data/stats) | Stat ids in `data/trade_stats.json`, used only to build trade search links | Public GGG endpoint, downloaded when the data is updated, not by the app. |
| [poe.ninja](https://poe.ninja/poe2) | Currency and item prices | Free community API, fetched at run time and cached on your PC. |
| [poe2wiki.net](https://www.poe2wiki.net) and community guides | Craft routes and essence values (each route names its source) | Wiki text is [CC BY-NC-SA 3.0](https://www.poe2wiki.net/wiki/Path_of_Exile_2_Wiki:Copyrights); the app keeps facts and short summaries, not wiki text. |

Path of Exile, item names and mod texts belong to Grinding Gear Games. This product isn't affiliated with or endorsed by Grinding Gear Games in any way.

## Software

- [Tauri](https://tauri.app) and its plugins: MIT / Apache-2.0
- The Rust crates listed in `Cargo.lock` (mostly MIT / Apache-2.0). To list each crate's license: `cargo install cargo-license`, then `cargo license`.
