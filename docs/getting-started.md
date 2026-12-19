# Getting started

## Install
1. Download `PoECompanion-Setup-<version>.exe` from [Releases](https://github.com/bulutcan99/POECompanion/releases) and run it.
2. The installer asks for a language and installs for your Windows user only (no admin rights). If WebView2 is missing (rare on Windows 10/11), it downloads it.
3. SmartScreen may warn about an unknown publisher, because the installer isn't code-signed yet: **More info → Run anyway**. Each release lists the installer's SHA-256 (`Get-FileHash .\PoECompanion-Setup-*.exe`).

## In game
- Play in **Windowed Fullscreen** or **Windowed** so the overlay can sit on top. The game client must be in **English**: item text is read in English.
- Hover an item and press `Ctrl+C`. `Ctrl+Alt+C` (advanced copy) also copies which mods are prefixes and suffixes, so results are more exact.
- Press `Ctrl+Shift+D`: the window comes up with the analysis. `Ctrl+Shift+A` opens the Mechanics tab. `Ctrl+Shift+X` opens the AI assistant with the copied item and a question ready (with your own API key). `Esc` hides the window.
- A copied **Waystone** gets a map check instead: which modifiers are deadly for you and whether to run it.
- No game open? Paste the item text into the box on the Item tab and press **Analyse**.

## The tabs
| Tab | What it does |
|---|---|
| **Item** | The verdict, mod table, next steps, missing mods and craft routes for the last copied item. Change the **Goal** to re-run it for another build. **Search similar on trade** opens the trade site. For a Waystone: each modifier's danger, AVOID / CAREFUL / RUN IT and a stash search string. |
| **Craft** | Planner: pick a slot, goal, base and item level to see what can roll and the routes to make it. Paste a finished item for its route and for what to start from (a magic, fractured, extra-socket or plain white base, each with a trade search); in the shopping list, *skip* a currency you don't have and the route goes another way. |
| **Mechanics** | Reward tiers of league mechanics with their current value. |
| **Profits** | Currency conversions sorted by profit at current prices. |
| **Settings** | Language, league, shortcuts, league mechanics, always on top, and About (version, updates, bug report, diagnostics). |

## Settings
- **Language:** a fresh install starts in Turkish when Windows is set to Turkish and in English otherwise.
- **League:** *Auto* follows the current challenge league on poe.ninja. Pick Standard or another league if you play there.
- **Shortcuts:** click a field and press the new combination. If another app already uses it, the old one stays and the app says so.
- **League mechanics:** turn off to hide Reforging and Bloodvial suggestions.

## Updates
A few seconds after it starts, and then every hour, the app checks GitHub Releases. When a new version is out, a button shows in the top bar and in **Settings → About**. One click downloads it, checks its signature against the key built into the app, installs it and reopens. After an update, a **What's new** card shows the changes once.

## Uninstall
Windows Settings → Apps → PoE Companion → Uninstall. Your settings and logs live in `%APPDATA%\dev.poecompanion.app` and `%LOCALAPPDATA%\dev.poecompanion.app`; tick *Delete the application data* in the uninstaller to remove them too.
