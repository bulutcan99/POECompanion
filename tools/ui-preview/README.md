# UI preview

`serve.mjs` opens the real UI (`ui/`) in a browser with a mock backend, so you can try design changes without building Tauri.

```powershell
node tools/ui-preview/serve.mjs   # http://localhost:5174
```

The server builds the preview page from `ui/index.html` on each request (only the script and style paths change), so there is no copy to keep in sync. Add `?hotkey` to the URL to see the warning for a shortcut another program holds, `?compare` for a worn item to compare with, `?update` to see a found update and `?whatsnew` for the "What's new" card.

`fixture.js` is the real craft engine's output. To regenerate it:

```powershell
$env:FIXTURE_OUT = "$PWD/tools/ui-preview/fixture.js"; cargo test -p poe-core dump_ui_fixture -- --ignored
```

Optional: point `$env:PRICES` at the app's price cache (`prices-cache.json`) to use real prices.
