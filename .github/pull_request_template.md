## What and why

## Checklist
- [ ] `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` pass
- [ ] New user-facing text is in `ui/i18n.js` in both Turkish and English (or in both `L { tr, en }` fields in Rust)
- [ ] Craft data changes name their source (`source` in `data/routes.json`, or the PR description)
- [ ] Stays within GGG's third-party tool policy: no game memory or file reading, no input automation, one action per key press
- [ ] `CHANGELOG.md` has a line for user-visible changes
