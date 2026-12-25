# Getting started

## Install
1. Download `PoECompanion-Setup-<version>.exe` from [Releases](https://github.com/bulutcan99/POECompanion/releases) and run it.
2. The installer asks for a language and installs for your Windows user only (no admin rights). If WebView2 is missing (rare on Windows 10/11), it downloads it.
3. SmartScreen may warn about an unknown publisher, because the installer isn't code-signed yet: **More info → Run anyway**. Each release lists the installer's SHA-256 (`Get-FileHash .\PoECompanion-Setup-*.exe`).

## In game
- Play in **Windowed Fullscreen** or **Windowed** so the overlay can sit on top. The game client must be in **English** or **Turkish**. Turkish item text is turned into English with the game's own wording; a line the app doesn't know stays as copied.
- Hover an item and press `Ctrl+C`. `Ctrl+Alt+C` (advanced copy) also copies which mods are prefixes and suffixes, so results are more exact.
- Press `Ctrl+Shift+D`: the window comes up with the analysis. `Ctrl+Shift+A` opens the Prices page. `Ctrl+Shift+X` opens the AI assistant with the copied item and a question ready (with your own API key). `Esc` hides the window.
- Press **I'm wearing this** on the gear you wear. Later items for the same slot are compared with it, and the Item page adds up your resistances.
- A copied **Waystone** gets a map check instead: which modifiers are deadly for you and whether to run it. Mark a modifier *Deadly* or *Fine* yourself and it is remembered. The Waystone page also builds a stash search from the modifiers and tier you pick.
- No game open? Paste the item text into the box on the Item page and press **Analyze**, or press **Try a sample item**.

## The pages
| Page | What it does |
|---|---|
| **Home** | Asks what you want to do and opens the right page. Warns when a shortcut doesn't work because another program holds it. |
| **Item** | The verdict and best next steps for the last copied item; the mod table, missing mods and craft routes open on a click. Change the **Goal** to re-run it for another build. **Search similar on trade** opens the trade site. For a Waystone: each modifier's danger, AVOID / CAREFUL / RUN IT and a stash search string. |
| **Craft** | *Which mods can roll?*: pick a slot, goal, base and item level to see what can roll and the routes to make it. *Make the item I want*: paste a finished item (Ctrl+V anywhere on the page) for its route and for what to start from (a magic, fractured, extra-socket or plain white base, each with a trade search); in the shopping list, *skip* a currency you don't have and the route goes another way. *Change the item I have*: paste a rare (`Ctrl+Alt+C` in game, so prefixes and suffixes are certain), choose which mods stay and what you want instead of the others, and get the cheapest route from there. |
| **Prices** | What currency and the rewards of league mechanics are worth, with one search over all of them, and currency conversions sorted by profit. |
| **Settings** (⚙ in the top bar) | Language, league, shortcuts, league mechanics, always on top, and About (version, updates, bug report, diagnostics). |

## Settings
- **Language:** a fresh install starts in Turkish when Windows is set to Turkish and in English otherwise.
- **League:** *Auto* follows the current challenge league on poe.ninja. Pick Standard or another league if you play there.
- **Shortcuts:** click a field and press the new combination. If another app already uses it, the old one stays and the app says so.
- **League mechanics:** turn off to hide Reforging and Bloodvial suggestions.

## Updates
A few seconds after it starts, and then every hour, the app checks GitHub Releases. When a new version is out, a button shows in the top bar and in **Settings → About**. One click downloads it, checks its signature against the key built into the app, installs it and reopens. After an update, a **What's new** card shows the changes once.

## Uninstall
Windows Settings → Apps → PoE Companion → Uninstall. Your settings and logs live in `%APPDATA%\dev.poecompanion.app` and `%LOCALAPPDATA%\dev.poecompanion.app`; tick *Delete the application data* in the uninstaller to remove them too.
