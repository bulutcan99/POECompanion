# Contributing

Thanks for helping. Bug reports, craft data fixes, translations and code are all welcome.

## Ground rules
These keep players within [GGG's third-party tool policy](https://www.pathofexile.com/developer/docs#policy) and aren't negotiable:
- Never read game memory or game files, and never send keys or mouse input to the game.
- One user action, one result: the clipboard is read once per shortcut press and nothing runs on its own in the game.
- No requests to the official trade API from the app. Trade searches open in the user's browser.
- Keep the disclaimer: "This product isn't affiliated with or endorsed by Grinding Gear Games in any way."
- No paid services or APIs; no telemetry.

## Getting set up
1. Install Rust (`winget install Rustlang.Rustup`) and Node.js. `rust-toolchain.toml` picks the right Rust version.
2. Run the app: `cargo run -p poe-companion`.
3. Run the checks: `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`.
4. Try UI changes without building: `node tools/ui-preview/serve.mjs` ([tools/ui-preview](tools/ui-preview/README.md)).

See [docs/development.md](docs/development.md) for the layout, the smoke test and releasing, and [docs/architecture.md](docs/architecture.md) for how the pieces fit.

## Craft data
Most fixes don't need Rust: the craft knowledge is plain JSON in `data/`.
- `data/archetypes.json`: what each slot is crafted for and which mod families matter.
- `data/routes.json`: step-by-step craft routes. Give each route a `source` (a guide, video or wiki page).
- `data/essences.json`: essence → mod mapping.

`cargo test` checks that every mod family named in these files exists in `data/moddb.json`.

## Pull requests
- Keep each PR to one change, with a short description of what and why.
- Add or update tests for parser and craft code (`crates/poe-core`).
- User-facing text goes in both languages: `ui/i18n.js` for the UI, `L { tr, en }` for text built in Rust.
- Add a line to `CHANGELOG.md` for anything users will notice.

## Reporting bugs
Open an issue with the app version (Settings → About), the item text if it's about an item, and **Copy diagnostics** from Settings → About.
