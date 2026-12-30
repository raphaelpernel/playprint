# playprint
A lightweight Windows app that automatically tracks your playtime across all launchers and standalone games, with personal stats and a shareable yearly recap. Local-first, no account required.

## Current state

Lot 2: finds the games and tracks them every day, still with a deliberately plain screen, in French. It can:

- find the games installed by Steam and Epic, World of Warcraft and Diablo IV, from their local files;
- add any other game from its open window or its `.exe`, whatever launcher or shortcut starts it;
- leave launchers, updaters and other helpers out, and ask which file is the game when it is not sure;
- count the time that game spends in the foreground, with Playprint's window closed;
- keep sessions in a local database and show totals and recent sessions;
- pause and resume, from the screen or the notification icon; a pause lasts until you resume, even after a restart;
- end the session when the PC is locked or goes to sleep, and recover after a crash with at most 15 s lost;
- correct the file of a game without losing its hours, or ignore a game and restore it later;
- show its real state in a notification icon, with Ouvrir, Mettre en pause / Reprendre and Quitter;
- copy a test image to the clipboard.

Nothing leaves the PC. There is no account, telemetry or log file, and unknown applications are never recorded. The stores' files are only read, at start and when you ask for it.

The engine that will show a cover for each game is built but not connected to the app yet. It takes the images already on the PC (yours, Steam's, Battle.net's), and will ask Steam for a missing one only if you allow downloading and have confirmed the game, sending the game's number or title and nothing else.

## Build it (Windows 11 x64)

Tools (only the C++ Build Tools and Node.js need administrator rights):

| Tool | Command |
| --- | --- |
| Node.js 22 or later | `winget install OpenJS.NodeJS.LTS` |
| Rust 1.101 or later (msvc) | `winget install Rustlang.Rustup` |
| Visual Studio 2022 Build Tools, C++ workload | `winget install Microsoft.VisualStudio.2022.BuildTools --override "--passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"` |
| WebView2 | already part of Windows 11 |

Then, from the repository root:

```sh
npm ci              # dependencies
npm run app:dev     # run in development, with its own data
npm run check       # typecheck, page build, lint and all tests
npm run app:build   # setup: target/release/bundle/nsis/Playprint_0.2.0_x64-setup.exe
```

The setup is not signed, so Windows SmartScreen may warn before running it.

## Data

Sessions live in `%LOCALAPPDATA%\fr.playprint.desktop\playprint.db`, outside the install folder. Uninstalling keeps them unless you tick the option that deletes them. Development and validation builds use separate folders (`.dev` and `.test`).

To update, quit Playprint and run the new setup. In its assistant, choose "Ne pas désinstaller".

When a new version changes the structure of the database, it first copies it next to the original as `playprint.v<old version>.bak`. An older Playprint refuses to open a database updated by a newer one.

## More

- [Lot 2: how a game is recognised, what was checked, for real or simulated, and what was not](docs/lot-2-validation.md)
- [Update and try lot 2 step by step, in French](docs/lot-2-verification.md)
- [Lot 1: what was checked on real Windows, and the known limits](docs/lot-1-validation.md)
- [Try lot 1 step by step, in French](docs/lot-1-verification.md)
