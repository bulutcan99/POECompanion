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

`cargo test` checks that every family named in `archetypes.json` and `essences.json` exists in `moddb.json`.

## Releasing
1. Bump the version in `Cargo.toml` (`[workspace.package]`) and `src-tauri/tauri.conf.json`, and add a `## x.y.z (date)` section to `CHANGELOG.md` (a test fails without it).
2. Commit, then tag and push: `git tag v0.3.0; git push origin v0.3.0`.
3. The **Release** workflow checks the tag matches the version, runs the tests, builds the signed installer and opens a **draft** release with `PoECompanion-Setup-<ver>.exe`, its `.sig`, `latest.json`, the changelog section and the installer's SHA-256.
4. Check the draft, then publish it: `powershell -ExecutionPolicy Bypass -File publish-release.ps1 v0.3.0`. Installed apps see it within the hour. Tags with a `-` (`v0.4.0-beta.1`) become pre-releases, which installed apps don't pick up.

### The signing key
Updates are signed with a minisign key. The public key is in `src-tauri/tauri.conf.json`; the private key must be in the repository secret `TAURI_SIGNING_PRIVATE_KEY` for the release workflow, and in `%USERPROFILE%\.tauri\poe-companion.key` to build locally with `build-installer.ps1`. **Back it up**: without it, installed apps can't accept new versions. Never commit it (`.gitignore` blocks `*.key`).
