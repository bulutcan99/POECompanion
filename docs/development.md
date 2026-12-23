# Development

## Layout
```
Cargo.toml            workspace (src-tauri, crates/*); tools/moddb-gen is separate
crates/poe-core/      game logic, no Tauri: parser, mod DB, craft engine, prices, trade links
src-tauri/            the app: commands, shortcuts, settings, updater, log, smoke test
ui/                   HTML/CSS/JS (i18n.js has every UI string in Turkish and English)
data/                 JSON compiled into the binary
tests/smoke/          the smoke test run inside the real app (CI)
tools/moddb-gen/      builds data/moddb.json and data/trade_stats.json from RePoE
tools/ui-preview/     the UI in a browser with a mock backend
build/                installer artwork (make-installer-art.ps1)
build-installer.ps1   signed installer + latest.json into dist\
publish-release.ps1   publishes a draft release
```

## Build and test
Needs Rust (MSVC; `rust-toolchain.toml` pins the version), Node.js 20+ and WebView2.

```powershell
cargo run -p poe-companion                                 # the app (debug)
cargo test --workspace                                     # all tests
cargo clippy --workspace --all-targets -- -D warnings      # lint
cargo fmt --all                                            # format (rustfmt.toml)
node tools/ui-preview/serve.mjs                            # UI in a browser, http://localhost:5174
```

> **LNK1104 / path too long:** if the project sits in a long path, the linker fails. Move it or set `$env:CARGO_TARGET_DIR = "C:\t\poe"`.

## Smoke test
CI starts the real app with `PC_SELFTEST` set. The app skips shortcuts, price downloads and the update check, runs `tests/smoke/pages.js` in its window (analyse a sample item, open every tab, build a plan, call diagnostics) and writes `result.json`; `tests/smoke/check.js` fails the build on any error. Locally:

```powershell
cargo build -p poe-companion
$env:PC_SELFTEST = "$PWD\st\out"; $env:PC_USERDATA = "$PWD\st\ud"
.\target\debug\poe-companion.exe; node tests/smoke/check.js st/out
Remove-Item Env:PC_SELFTEST, Env:PC_USERDATA
```

`PC_USERDATA` points settings at a test folder so your own settings are left alone.

## Updating the data
| File | Content | How |
|---|---|---|
| `data/moddb.json` | Bases, mods, tiers (RePoE) | `tools/update-moddb.ps1 -Commit <sha> -Version <x.y.z>` |
| `data/trade_stats.json` | Trade stat ids | the same script |
| `data/archetypes.json` | Goals per slot (which mod families matter) | by hand |
| `data/essences.json` | Essence → mod | by hand |
| `data/routes.json` | Craft routes | by hand; give each a `source` |
| `data/recipes.json`, `recipe_families.json` | Currency conversions | by hand |
| `data/mechanics.json` | Mechanic reward tiers | by hand |
| `data/weights.json` | Mod spawn weights, shared mod groups and tag blocks (Craft of Exile) | `node tools/coe-weights/gen.mjs` |
| `data/bloodforged.json` | Bloodforged mods (Conquerors league) with their spawn tags, from the game files | `node tools/bloodforged/gen.mjs` |
| `data/desecrated.json` | Desecrated gear mods and their Lich (Abyss bones, Lich omens) | `node tools/desecrated/gen.mjs` |
| `data/item_text_tr.json` | Turkish item text of the game and its English counterpart (from Path of Assistant, MIT) | `node tools/turkish-text/gen.mjs <item_text_turkish.json>` |
| `data/catalysts.json` | Catalysts and the jewellery mod families their quality favours | `node tools/catalysts/gen.mjs` |

`cargo test` checks that every family named in `archetypes.json` and `essences.json` exists in `moddb.json`.

### Checking the craft engine against Craft of Exile
`tools/coe-check/run.mjs` builds random items on every base, asks our engine which mods an Exalted Orb (normal, Greater, Perfect) or a Transmute/Augment (Greater, Perfect) can add, and compares the weights with Craft of Exile's calculator in headless Chrome. It opens Craft of Exile once per base and blocks its ads.

```powershell
$env:COE_SCEN = "$PWD\scratch\scen.json"; cargo test -p poe-core dump_coe_scenarios -- --ignored
$env:COE_MAP = "$PWD\scratch\map.json"; node tools/coe-weights/gen.mjs
node tools/coe-check/run.mjs scratch/scen.json scratch/map.json scratch/out
```

To check the routes the Craft tab builds, dump one scenario per slam of each route instead (the item as the route has it right before the slam); the report then adds a **Route steps** table with the chance to hit the step's target families, ours next to Craft of Exile's:

```powershell
$env:RECIPE_DIR = "$PWD\scratch\items"; $env:COE_SCEN = "$PWD\scratch\scen.json"; cargo test -p poe-core dump_recipe_scenarios -- --ignored
```

`RECIPE_DIR` holds item texts (`.txt`, as copied in game). `scratch/out/report.md` lists every difference. Craft of Exile leaves the STR/DEX/INT armour bases out of its base list (the page can't open them) and stops drawing its mod table on a modifier with no mod groups; the harness works around both. Known Craft of Exile data error (marked `coeData`): its STR/DEX/INT gloves have Critical Damage Bonus where every other glove base, and the game, has Critical Hit Chance; `gen.mjs` takes that family's weight from another glove base. Known Craft of Exile quirk (marked `coeQuirk`): with Greater/Perfect currency on a low item level it drops a family whose only tier between the item level and the minimum level is cut, where its own code means to keep the highest tier.

## Releasing
1. Bump the version in `Cargo.toml` (`[workspace.package]`) and `src-tauri/tauri.conf.json`, and add a `## x.y.z (date)` section to `CHANGELOG.md` (a test fails without it).
2. Commit, then tag and push: `git tag v0.3.0; git push origin v0.3.0`.
3. The **Release** workflow checks the tag matches the version, runs the tests, builds the signed installer and opens a **draft** release with `PoECompanion-Setup-<ver>.exe`, its `.sig`, `latest.json`, the changelog section and the installer's SHA-256.
4. Check the draft, then publish it: `powershell -ExecutionPolicy Bypass -File publish-release.ps1 v0.3.0`. Installed apps see it within the hour. Tags with a `-` (`v0.4.0-beta.1`) become pre-releases, which installed apps don't pick up.

### The signing key
Updates are signed with a minisign key. The public key is in `src-tauri/tauri.conf.json`; the private key must be in the repository secret `TAURI_SIGNING_PRIVATE_KEY` for the release workflow, and in `%USERPROFILE%\.tauri\poe-companion.key` to build locally with `build-installer.ps1`. **Back it up**: without it, installed apps can't accept new versions. Never commit it (`.gitignore` blocks `*.key`).
