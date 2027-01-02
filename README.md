# playprint
A lightweight Windows app that automatically tracks your playtime across all launchers and standalone games, with personal stats and a shareable yearly recap. Local-first, no account required.

## Current state

Lot 4, parts A, B, C and D: finds the games, tracks them every day, tells the year in a Rewind, turns a period into an image to share, and shows an overview, the games, the page of each one and the settings, in French, in a light and a dark theme. It can:

- explain on a new installation what it looks at and keeps, in three short steps, and measure nothing before "Activer le suivi"; the app can be explored without it;
- open with Windows if you ask for it, hidden near the clock;
- keep every choice in one screen: nickname, tracking, start with Windows, theme, covers, ignored games;

- show the play time of the last 7 days, of the month or of a year: total, sessions, games, chart by day or month, three most played games;
- play the Rewind of a year, at any time of the year: its hours, its games, one true anecdote, and the empreinte that draws itself month by month, up to the card to share;
- turn that period into an image to paste in Discord or to save as a PNG, after choosing the games to hide, the covers and the nickname; Playprint sends nothing itself;
- show what it is doing, and pause or resume, from every screen but the Rewind, which fills the window; the notification icon always can;
- show the games with their covers, to search, sort and filter; the played ones apart from those only found on the PC;
- show the page of a game: total, session in progress, and every finished session with its start, its end, the time counted and why;
- save all your data in one file, restore it, or erase everything, from the settings;
- tell you, inside its window, that a new version exists, then download and install it when you say so;
- delete a session that should not count, which updates every figure at once; rename a game or change its picture;
- find the games installed by Steam and Epic, World of Warcraft and Diablo IV, from their local files;
- add any other game from its open window or its `.exe`, whatever launcher or shortcut starts it;
- leave launchers, updaters and other helpers out, and ask which file is the game when it is not sure;
- never take Steam, Battle.net or the Epic Games Launcher for a game: they cannot be added as one, and one that an earlier version accepted no longer counts (its hours stay);
- count the time that game spends in the foreground, with Playprint's window closed;
- keep sessions in a local database;
- pause and resume, from the screen or the notification icon; a pause lasts until you resume, even after a restart;
- end the session when the PC is locked or goes to sleep, and recover after a crash with at most 15 s lost;
- correct the file of a game without losing its hours, or ignore a game and restore it later;
- show its real state in a notification icon, with Ouvrir, Mettre en pause / Reprendre and Quitter.

Your play time never leaves the PC. There is no account, telemetry or log file, and unknown applications are never recorded. The stores' files are only read, at start and when you ask for it.

### Covers

The covers come from the images already on the PC: yours, then Steam's and Battle.net's. When one is missing, Playprint asks Steam for it. **This download is on by default.** The switch to turn it off is in the first launch, before any request, and in Réglages. Turning it off also drops the requests that were waiting. Réglages can delete the pictures Playprint kept, yours included.

A request leaves only for a game you confirmed: you kept it in the first launch, you added it, you chose its file, or you played it. A game that was only found on the PC never causes one: it shows a local image or its initials. The request goes to Steam's public addresses, over HTTPS, with the game's Steam number or its title and nothing else: no account, identifier, play time or file name. Ignored games ask for nothing. Without a connection, the app works the same, with initials where a cover is missing.

### Updates

Playprint asks GitHub whether a new version exists, shortly after it starts, then once a day. **This is on by default for a new installation**: the switch is in the last step of the first launch and in Réglages. If you already used Playprint, it tells you once and asks nothing by itself before you answer. Nor does it before you activated the tracking or used "Vérifier maintenant", which always works. When you ask for an update, Playprint looks once at the programs that are open, to be sure that none of your games is: it keeps nothing of them. A launcher left open never holds an update back.

The request is the same for everyone and says nothing about you or your games, not even your version. A new version is only announced inside the window, never during a game. Nothing is downloaded or installed without a click. Playprint only takes a higher version, from this repository's releases, signed with our key. It ends the session, copies your data, closes, installs and opens again. Whatever fails, the version you have goes on.

These covers and updates are the only network requests.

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
npm run app:build   # setup: target/release/bundle/nsis/Playprint_0.4.1_x64-setup.exe
npm run app:release # signed setup and latest.json: see docs/RELEASING.md
```

The setup is not signed, so Windows SmartScreen may warn before running it.

To look at the screens, open <http://localhost:1430/preview.html> while `npm run screens` runs. It never reads the player's data and is not part of the built app. The shared card alone, in all its cases: <http://localhost:1430/preview.html?screen=card>. The Rewind: <http://localhost:1430/preview.html?screen=rewind&state=rewindUsual>.

## Data

Sessions live in `%LOCALAPPDATA%\fr.playprint.desktop\playprint.db`, outside the install folder. Uninstalling keeps them unless you tick the option that deletes them. Development and validation builds use separate folders (`.dev` and `.test`).

When the database refuses to be written (another program holds it, the disk is full), Playprint keeps the hours in memory and keeps trying. Meanwhile, Quitter says how much time would be lost and lets you keep Playprint open, and no backup, restore or update is made without those hours. Nobody can be asked when Windows closes, when a setup closes Playprint, or when it is killed: the hours that waited are then lost.

From 0.3.0 or earlier, update by hand once: quit Playprint and run the new setup. In its assistant, choose "Installer par-dessus".

When a new version changes the structure of the database, it first copies it next to the original as `playprint.v<old version>.bak`. An older Playprint refuses to open a database updated by a newer one.

### Save, restore, erase

In Réglages, "Tes données":

- **Sauvegarder** writes one `.playprint` file where you choose: games, rules, ignored games, sessions, settings, nickname, choices of the shared card and the pictures you chose. Downloaded covers are left out. The file is not encrypted and may hold folder names of your PC: keep it for yourself, it is not an image to share.
- **Restaurer** checks the whole file first, compares it with what is there, then **replaces** everything, without merging. It is all or nothing, even if the PC stops in the middle. Before that, your current data is saved in `copies`, inside Playprint's data folder, and the screen says where. Tracking, pause and start with Windows stay as they are on this PC. A file from a newer Playprint is refused.
- If the database cannot be read any more, the screen that says so offers "Choisir une sauvegarde", with the same checks. The unreadable files are moved to `unreadable`, inside Playprint's data folder, and the tracking waits for you to activate it again. Data that another program holds is not replaced: try again later.
- **Effacer mes données** removes the database, its copies, the unreadable files kept aside, the pictures, the settings and the start with Windows, then goes back to the first launch. An erasure that was cut short finishes at the next start. The files you saved elsewhere are left alone.

"Ouvrir Playprint au démarrage de Windows" adds one line to the startup list of your Windows account, without administrator rights. An update keeps it, the uninstaller removes it. If you turn Playprint off in Windows' own settings, it stays off.

## More

- [Release a version](docs/RELEASING.md)
- [Update from 0.3.0 to 0.4.0, then the last tries of lot 4, in French](docs/lot-4-verification.md)
- [Try an update step by step, in French](docs/lot-4b-verification.md)
- [Try saving, restoring and erasing step by step, in French](docs/lot-4a-verification.md)
- [Update from 0.1.0 and try lots 2 and 3 step by step, in French](docs/lot-3-verification.md)
- [Lot 2: how a game is recognised, what was checked, for real or simulated, and what was not](docs/lot-2-validation.md)
- [Lot 1: what was checked on real Windows, and the known limits](docs/lot-1-validation.md)
- [Try lot 1 step by step, in French](docs/lot-1-verification.md)

## Licence

Playprint is under the [MIT licence](LICENSE). Third-party parts (fonts, icons, adapted code) keep their own licences, in [`public/licences`](public/licences): the fonts [Inter](https://github.com/rsms/inter) and [Space Grotesk](https://github.com/floriankarsten/space-grotesk) (SIL Open Font License 1.1), [Appica Icons](https://www.npmjs.com/package/@appica/icons-react) (MIT), [Tauri's updater](https://github.com/tauri-apps/plugins-workspace/tree/v2/plugins/updater) (MIT or Apache-2.0), and everything else compiled into the app in [`Third-party-notices.txt`](public/licences/Third-party-notices.txt). The app gives these texts too, in Réglages, "Voir les licences". Names and images of games belong to their owners and are not in this repository.
