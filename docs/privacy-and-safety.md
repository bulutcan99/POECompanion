# Privacy and safety

## Within GGG's rules
Grinding Gear Games allows third-party tools that don't automate the game and don't read its memory. PoE Companion:
- never reads game memory or network traffic, and never changes a game file;
- reads the end of the game's own log (`logs/Client.txt`) **only if you turn on** *Follow automatically* in Guide → Leveling, to see which act you are in. It is off by default, looked at only while that page is open, and nothing from it is saved or sent;
- never sends keys or mouse input to the game;
- reads the clipboard **once per shortcut press**, only text the game put there with `Ctrl+C`;
- never calls the official trade API: **Search similar on trade** opens the trade site in your browser, where you search yourself.

> This product isn't affiliated with or endorsed by Grinding Gear Games in any way.

## What it connects to
| Where | Why | When |
|---|---|---|
| `poe.ninja` | Currency and item prices, the league list | At start, then every 15 minutes, and when you press refresh |
| `github.com` (Releases) | Is there a new version? Download it when you click Update. | A few seconds after start, then every hour |
| `api.anthropic.com` | The optional AI assistant | Only when you have added your own API key **and** ask a question |

Nothing else. Screenshots you give *Target → route* are read by Windows' built-in OCR on your PC and are not stored or sent anywhere. No telemetry, no analytics, no account. Requests carry a generic user agent with the app version and nothing about you.

## What it keeps on your PC
| File | Where |
|---|---|
| Settings (`settings.json`) and optional data overrides | `%APPDATA%\dev.poecompanion.app` |
| The items you marked as worn (`worn.json`, the copied text) | `%APPDATA%\dev.poecompanion.app` |
| Price cache (`prices-cache.json`) | `%APPDATA%\dev.poecompanion.app` |
| Log (`poe-companion.log`, about 1 MB, errors and milestones; never item text) | `%LOCALAPPDATA%\dev.poecompanion.app\logs` |

**Copy diagnostics** (Settings → About) copies the app version, Windows version, price and data status and the last log lines, with your Windows user name replaced by `<user>`. It goes to your clipboard only; you decide whether to paste it into a bug report.

## Updates are signed
Every update is signed with the project's key. The app checks the signature against the public key built into it (`src-tauri/tauri.conf.json`) before installing; a download that doesn't match is refused.

## The AI assistant (optional)
The Assistant tab does nothing until you add your own Anthropic API key. Then, **only when you ask a question**, the app sends to Anthropic:
- your question and the earlier questions and answers of the same chat (up to the last 8 questions; **New chat** clears it);
- the build note you wrote on the Assistant tab, if any (it stays in `settings.json` on your computer otherwise);
- when the model asks for it: live prices of named items from the app's poe.ninja cache, the text and analysis of the item you last copied, the app's craft route for an item, and matching entries of the built-in guides.

The assistant shortcut (`Ctrl+Shift+X` by default) reads the clipboard once, like the item shortcut, and opens the Assistant tab with a question ready. Nothing is sent until you press **Ask**.

The model may search the web, limited to poe2wiki.net, poe2db.tw, poe.ninja, pathofexile.com, maxroll.gg, mobalytics.gg, poe-vault.com, reddit.com and youtube.com. The request goes from the app straight to `api.anthropic.com` with your key; it isn't sent anywhere else. Anthropic's own [privacy policy](https://www.anthropic.com/legal/privacy) applies to it, and the usage is billed to your Anthropic account.

The key is kept in **Windows Credential Manager** (entry `dev.poecompanion.app`), never in `settings.json` or the log. **Remove key** deletes it. The assistant only reads and answers; it can't act in the game.
