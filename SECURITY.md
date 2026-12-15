# Security policy

## Supported versions
Only the latest release gets fixes. The app updates itself, so most users are on it.

## Reporting a vulnerability
Please don't open a public issue. Use GitHub's **private vulnerability reporting** (Security tab → "Report a vulnerability") with steps to reproduce. You'll get an answer as soon as possible.

Things we especially care about:
- the update channel (updates are signed; the public key is in `src-tauri/tauri.conf.json`);
- the `open_link` command, which may only open the trade site, poe.ninja, the wiki and this repository;
- anything that could make the app read game memory or files, send input to the game, or send personal data.
