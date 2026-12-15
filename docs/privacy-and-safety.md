# Privacy and safety

## Within GGG's rules
Grinding Gear Games allows third-party tools that don't automate the game and don't read its memory. PoE Companion:
- never reads game memory, game files or network traffic;
- never sends keys or mouse input to the game;
- reads the clipboard **once per shortcut press**, only text the game put there with `Ctrl+C`;
- never calls the official trade API: **Search similar on trade** opens the trade site in your browser, where you search yourself.

> This product isn't affiliated with or endorsed by Grinding Gear Games in any way.

## What it connects to
| Where | Why | When |
|---|---|---|
| `poe.ninja` | Currency and item prices, the league list | At start, then every 15 minutes, and when you press refresh |
| `github.com` (Releases) | Is there a new version? Download it when you click Update. | A few seconds after start, then every hour |

Nothing else. No telemetry, no analytics, no account. Requests carry a generic user agent with the app version and nothing about you.

## What it keeps on your PC
| File | Where |
|---|---|
| Settings (`settings.json`) and optional data overrides | `%APPDATA%\dev.poecompanion.app` |
| Price cache (`prices-cache.json`) | `%APPDATA%\dev.poecompanion.app` |
| Log (`poe-companion.log`, about 1 MB, errors and milestones; never item text) | `%LOCALAPPDATA%\dev.poecompanion.app\logs` |

**Copy diagnostics** (Settings → About) copies the app version, Windows version, price and data status and the last log lines, with your Windows user name replaced by `<user>`. It goes to your clipboard only; you decide whether to paste it into a bug report.

## Updates are signed
Every update is signed with the project's key. The app checks the signature against the public key built into it (`src-tauri/tauri.conf.json`) before installing; a download that doesn't match is refused.
