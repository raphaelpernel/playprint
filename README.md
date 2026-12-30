# playprint
A lightweight Windows app that automatically tracks your playtime across all launchers and standalone games, with personal stats and a shareable yearly recap. Local-first, no account required.

## Current state

Lot 1, a feasibility build with a deliberately plain screen, in French. It can:

- associate a game with its `.exe`, whatever launcher or shortcut starts it;
- count the time that game spends in the foreground, with Playprint's window closed;
- keep sessions in a local database and show totals and recent sessions;
- show its state in a notification icon, with Ouvrir and Quitter;
- copy a test image to the clipboard.

Nothing leaves the PC. There is no account, telemetry or log file, and unknown applications are never recorded.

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
npm run app:build   # setup: target/release/bundle/nsis/Playprint_0.1.0_x64-setup.exe
```

The setup is not signed, so Windows SmartScreen may warn before running it.

## Data

Sessions live in `%LOCALAPPDATA%\fr.playprint.desktop\playprint.db`, outside the install folder. Uninstalling keeps them unless you tick the option that deletes them. Development and validation builds use separate folders (`.dev` and `.test`).

## More

- [What was checked on real Windows, and the known limits](docs/lot-1-validation.md)
- [Try it step by step, in French](docs/lot-1-verification.md)
