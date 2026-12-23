# FAQ and troubleshooting

**Can I get banned for this?**
PoE Companion stays within GGG's third-party tool policy: it doesn't read game memory and doesn't send input to the game; one key press reads the clipboard once. It reads the game's log file only if you turn on act tracking. Tools that work this way have been used for years. Still, only GGG decides what is allowed.

**Windows SmartScreen blocks the installer.**
The installer isn't code-signed yet. Click **More info → Run anyway**. You can check the download against the SHA-256 on the release page.

**Pressing the shortcut does nothing.**
- Another app may use the same combination (Discord, the game's own bindings, another overlay). Pick another in Settings; if registering fails, the app tells you.
- The game must be in Windowed or Windowed Fullscreen for the window to show over it.

**"Not an item" / nothing recognised.**
The game client must be in English or Turkish. Copy with `Ctrl+C` while hovering the item (`Ctrl+Alt+C` gives more detail). Unique, currency and gem items get less advice than rares and magic items: uniques get poe.ninja's price for their base and corruption, with the listing count.

**Prices say "error" or look old.**
poe.ninja may be down or blocked on your network. The app keeps using the last prices it saved and retries every 15 minutes; press ⟳ to retry now. Check the league in Settings.

**The odds look too high or too low.**
They use mod spawn weights from [Craft of Exile](https://www.craftofexile.com/weightings), measured by the community; see [Craft advisor](craft-advisor.md#5-next-steps-and-odds). They're good estimates, not game data. For the few bases without known weights the app shows a family count such as `3/12` instead.

**How do I report a bug?**
Settings → About → **Report a bug** opens a GitHub issue form with your version filled in. **Copy diagnostics** and paste it into the form; add the item text if it's about an item.

**Where are my settings and logs?**
Settings → About shows both paths. **Open log folder** opens the log folder.
