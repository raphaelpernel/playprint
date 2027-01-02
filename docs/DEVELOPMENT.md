# Playprint for developers

The [README](../README.md) is for players. What one needs to build Playprint, and how it behaves underneath, is here. The rules of the project are in [AGENTS.md](../AGENTS.md).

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
npm run screens     # every screen and state in a browser, with invented data
npm run check       # typecheck, page build, lint and all tests
npm run app:build   # setup: target/release/bundle/nsis/Playprint_<version>_x64-setup.exe
npm run app:release # signed setup and latest.json: see RELEASING.md
```

The setup is not signed, so Windows SmartScreen may warn before running it.

## Screens in a browser

While `npm run screens` runs, open <http://localhost:1430/preview.html>. It never reads the player's data and is not part of the built app. The shared card alone, in all its cases: <http://localhost:1430/preview.html?screen=card>. The Rewind: <http://localhost:1430/preview.html?screen=rewind&state=rewindUsual>.

The pictures of the README are in [`images`](images), taken from the state `readme`, where no game has a picture:

- `overview-light.webp` and `overview-dark.webp`: `?state=readme&screen=overview&period=year&bar=off&theme=light` (or `dark`), at 1280 x 800 with a device scale of 2, then saved 1920 pixels wide.
- `card.png`: the card of `?state=readme&screen=share&period=year&bar=off&theme=dark`, its canvas as it is.

## How it behaves

- On a new installation, three steps explain what is looked at and kept. Nothing is measured before "Activer le suivi"; the app can be explored without it.
- It finds the games installed by Steam and Epic Games, World of Warcraft and Diablo IV, from their local files, which are only read, at start and when asked.
- Any other game is added from its open window or its `.exe`, whatever launcher or shortcut starts it. Launchers, updaters and other helpers are left out, and Playprint asks which file is the game when it is not sure. Steam, Battle.net and the Epic Games Launcher are never a game: they cannot be added, and one that an earlier version accepted no longer counts (its hours stay).
- It looks at the program in the foreground every 2 seconds, with its window closed too. A session under 30 seconds counts in no total.
- Sessions are kept in a local database. A session ends when the PC is locked or goes to sleep. After a crash, at most 15 s are lost.
- A pause lasts until the player resumes, even after a restart.
- A game's file can be corrected without losing its hours. A game can be ignored, then restored.
- The notification icon shows the real state, with Ouvrir, Mettre en pause / Reprendre and Quitter.
- There is no account, telemetry or log file, and unknown applications are never recorded.

## Covers and updates

These are the only network requests of the installed app. The setup may also download WebView2 from Microsoft if it is missing.

**Covers** come from the images already on the PC: the player's, then Steam's and Battle.net's. When one is missing, Playprint asks Steam's public addresses for it, over HTTPS, with the game's Steam number or its title and nothing else. The download is on by default; its switch is in the first launch, before any request, and in Réglages. Turning it off also drops the requests that were waiting. A request leaves only for a game the player confirmed (kept in the first launch, added, given a file, or played) and while the window is seen. Ignored games ask for nothing. Réglages can delete the pictures Playprint kept, the player's included.

**Updates** are asked of this repository's releases on GitHub, shortly after the start, then once a day. This is on by default for a new installation; the switch is in the last step of the first launch and in Réglages. Someone who already used Playprint is told once and is asked nothing by itself before they answer, nor before the tracking was activated or "Vérifier maintenant" used. The request says nothing about the player, their games or their version. A new version is only announced inside the window, never during a game. Nothing is downloaded or installed without a click. Only a higher version, signed with our key, is taken. When asked to install, Playprint looks once at the open programs to be sure that no game is (a launcher left open never holds it back), ends the session, copies the data, closes, installs and opens again. Whatever fails, the installed version goes on.

From 0.3.0 or earlier, update by hand once: quit Playprint and run the new setup. In its assistant, choose "Installer par-dessus".

## Data

Sessions live in `%LOCALAPPDATA%\fr.playprint.desktop\playprint.db`, outside the install folder. Uninstalling keeps them unless the box that deletes them is ticked. Development and validation builds use separate folders (`.dev` and `.test`).

When the database refuses to be written (another program holds it, the disk is full), Playprint keeps the hours in memory and keeps trying. Meanwhile, Quitter says how much time would be lost and lets Playprint stay open, and no backup, restore or update is made without those hours. Nobody can be asked when Windows closes, when a setup closes Playprint, or when it is killed: the hours that waited are then lost.

When a new version changes the structure of the database, it first copies it next to the original as `playprint.v<old version>.bak`. An older Playprint refuses to open a database updated by a newer one.

### Save, restore, erase

In Réglages, "Tes données" and "Tout effacer":

- **Sauvegarder** writes one `.playprint` file where the player chooses: games, rules, ignored games, sessions, settings, nickname, choices of the shared card and the pictures they chose. Downloaded covers are left out. The file is not encrypted and may hold folder names of the PC.
- **Choisir une sauvegarde** (restore) checks the whole file first, compares it with what is there, then **replaces** everything, without merging. It is all or nothing, even if the PC stops in the middle. Before that, the current data is saved in `copies`, inside Playprint's data folder, and the screen says where. Tracking, pause and start with Windows stay as they are on this PC. A file from a newer Playprint is refused.
- If the database cannot be read any more, the screen that says so offers "Choisir une sauvegarde", with the same checks. The unreadable files are moved to `unreadable`, inside Playprint's data folder, and the tracking waits to be activated again. Data that another program holds is not replaced.
- **Effacer mes données** removes the database, its copies, the unreadable files kept aside, the pictures, the settings and the start with Windows, then goes back to the first launch. An erasure that was cut short finishes at the next start. Files saved elsewhere are left alone.

"Ouvrir Playprint au démarrage de Windows" adds one line to the startup list of the Windows account, without administrator rights. An update keeps it, the uninstaller removes it. Turned off in Windows' own settings, it stays off.

## Further documents

- [Release a version](RELEASING.md)
- [Update from 0.3.0 to 0.4.0, then the last tries of lot 4, in French](lot-4-verification.md)
- [Try an update step by step, in French](lot-4b-verification.md)
- [Try saving, restoring and erasing step by step, in French](lot-4a-verification.md)
- [Update from 0.1.0 and try lots 2 and 3 step by step, in French](lot-3-verification.md)
- [Lot 2: how a game is recognised, what was checked, for real or simulated, and what was not](lot-2-validation.md)
- [Lot 1: what was checked on real Windows, and the known limits](lot-1-validation.md)
- [Try lot 1 step by step, in French](lot-1-verification.md)

## Licences

Playprint is under the [MIT licence](../LICENSE). Third-party parts (fonts, icons, adapted code) keep their own licences, in [`public/licences`](../public/licences): the fonts [Inter](https://github.com/rsms/inter) and [Space Grotesk](https://github.com/floriankarsten/space-grotesk) (SIL Open Font License 1.1), [Appica Icons](https://www.npmjs.com/package/@appica/icons-react) (MIT), [Tauri's updater](https://github.com/tauri-apps/plugins-workspace/tree/v2/plugins/updater) (MIT or Apache-2.0), and everything else compiled into the app in [`Third-party-notices.txt`](../public/licences/Third-party-notices.txt). The app gives these texts too, in Réglages, "Voir les licences".
