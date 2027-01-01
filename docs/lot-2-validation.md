# Lot 2 · What was checked, and how

Part B (finding the games) comes first, then part A (reliable tracking).

# Part B · Finding the games

Run on 30 December 2026 on Windows 11 Pro 10.0.26300, with version 0.2.0 under the `.test` identity.

## How a game is recognised

At each observation, the program in front is looked up in this order. The first answer wins; without one, nothing counts.

1. **Files of ignored games:** never counted.
2. **Files the player chose,** by hand or as an answer. They win over everything below, even a launcher.
3. **Known files:** World of Warcraft (a client name such as `Wow.exe` or `WowClassic.exe`, directly in a `_flavour_` folder of the installation) and Diablo IV (`Diablo IV.exe`, directly in the installation folder). The folder comes from Battle.net's own list (`product.db`), or is the standard one under Program Files. Never by name alone.
4. **The file decided in the folder of a detected game.**

For step 4, the `.exe` files of the folder are listed at each detection (16 levels and 50 000 entries at most, links not followed). Then:

- **Never the game:** stores, launchers, updaters, installers, crash reporters, anti-cheat and helpers, by name; everything in a redistributable, installer or anti-cheat folder; everything in `X_Data` beside `X.exe` (Unity).
- **Tools** (server, editor, settings, benchmark, Java runtime...) give way to any other file.
- **A small starter gives way to the real game** when every other file is in a folder above it, and it is either the only `Binaries\Win*\...-Shipping.exe` (Unreal), or at least 10 times bigger with the same name or under a `bin`, `x64`, `win64`... folder.
- **One file left:** it is the game. **None, several, or a list cut short:** nothing counts and the screen asks. The answer is kept as a choice of the player.
- **Two detected games sharing the file:** nothing counts for either until the player chooses a file or ignores one of them.

A detected game joins the one the player had already associated in its folder: same record, name and hours. A file added by hand inside the folder of a detected game that has no chosen file answers for that game.

## On real Windows

**The store files of this PC,** read only (`cargo run --release -p playprint-core --example detect`), in about 0.2 s:

| Source | Found |
| --- | --- |
| Steam | the Steam library of this PC: most games decided without a question, the others to confirm |
| Battle.net | one supported Battle.net game found, decided without a question |

**Detection in the real build, with invented stores** (`scripts/validate-detection.ps1`, scenarios `stores` and `open`):

| Check | Observed |
| --- | --- |
| Two Steam libraries, Epic and World of Warcraft | all found, AppID kept, no time created |
| A launcher, a starter, a `Wow.exe` elsewhere | nothing counted |
| The real game, deeper in the folder | counts by itself |
| "Actualiser" during a game | same session goes on; nothing renamed, duplicated or un-ignored |
| Two plausible files | nothing counted until the answer, then the game counts |
| Epic, when the listed file is a launcher | listed first in the question, the confirmed file counts |
| A damaged Steam file | said on the screen, its game stays, Epic is not affected |
| An uninstalled game | keeps its history |
| "Ajouter un jeu ouvert" | open programs without Playprint or Windows; the chosen one counts, also after a restart; no trace of the others nor of a window title in the data files |

**Update from 0.1.0** (a script of that lot, since replaced by the block `update` of `npm run pass`), with real setups of a separate test identity:

| Check | Observed |
| --- | --- |
| App closed, silent setup | 4 games, 4 sessions and the total identical; one installation, now 0.2.0; copy made before the change |
| App closed, through the pages of the assistant | same |
| App running, silent setup | closed by the setup, then same |
| Uninstall | the data stays, or goes with the option that deletes it; nothing of the test identity left on the PC |
| The player's own Playprint | version, file and running process unchanged |

**Lot 1 scenario** (`scripts/validate-windows.ps1`): complete run, every check passed. 18.3 s played, 16.0 s counted while the window is hidden; 34.3 s and 32.0 s after the return to the game; the session is found again after a restart; nothing counted after Quitter; no trace of the other program or of a window title. The page draws the image at 1600 x 900. It was not copied during that run: the clipboard held a picture of the PC's owner, which the script does not replace.

**The image copy** is tested by `cargo test -p playprint` with the real Windows clipboard functions, on a clipboard separate from the player's: written by the app's own code, read back at 1600 x 900, every pixel equal.

**Pause, system, crash and games** (`scripts/validate-tracking.ps1`): on this version, `pause` (10 checks) and `games` (12 checks) passed. `system` and `crash` passed in part A only: their new runs were stopped or never started, because the PC was in use.

**At rest,** window hidden, real stores of this PC (`scripts/measure-idle.ps1`): over 10 minutes, 0.95 s of processor in all, 0.01 % of the PC (limit: 0.5 %); 183 MB of private memory in all, 6 MB for Playprint itself, the rest for the page. The final build, over 2 minutes: 0.33 s, 0.02 %, 181 MB.

## Simulated only

With invented libraries in temporary folders (`cargo test -p playprint-core`):

- **Steam:** two libraries, both formats of the library list, accents, tools and redistributables, a download in progress, install folders that are empty, `..` or absolute, damaged, empty and binary files, an unplugged drive.
- **Network locations,** for each store: `\\server\share`, forward slashes, `\\?\UNC\`, `\\.\`, a drive letter mapped to a share, and a local folder that is a link to a share. None is opened; the other games of the store are still found; `\\?\C:\` still works. The mapped drives are invented answers to the question asked to Windows; the links are real ones, in temporary folders. No server was contacted.
- **A known game whose folder moves to the network** keeps its record, hours and ignored state.
- **A detection that never ends:** counting, pause and the end of the session at Quitter go on, and 20 more "Actualiser" start nothing. Checked with the tracker and the code that starts detections, not with the window.
- **Epic:** simulated only, no real installation available. Extensions, engine, unfinished installation, missing or wrong fields.
- **World of Warcraft and Diablo IV:** every rule, with invented installations, including leftovers of an uninstalled game, which are not taken for the game. Not every supported game was tried with a real installation.
- **Joining:** associated then detected, ignored, uninstalled and back, moved by its store, ten refreshes during a session, two games in one folder, a detection that cannot be saved.
- **Data from lots 1 and 2A:** `lot-1.db` and `lot-2a.db`, each written by the code of its lot with fictional games, open with the same games, sessions, totals, pause and ignored games. The copy made first holds the same rows; without that copy, nothing changes.

## Not verified

- **`validate-tracking.ps1`, scenarios `system` and `crash`,** on this version. Their rules are covered by the tests with a simulated clock.
- **`stores` and `games` on the very last build.** Both passed completely just before it; since then the page only changed to show the file name before its folder in the list of open windows.
- **A real network drive.** None is connected to this PC.
- **A real game** found by the detection and played, on Steam, Epic or Battle.net. No game or launcher was started. For the owner.
- **The real setup:** `Playprint_0.2.0_x64-setup.exe` was built, and never run here.
- Whether the file in front of a game is always the one decided from its folder: only playing tells.

## Known limits

- **A game installed or updated while Playprint runs** is seen at the next start or with "Actualiser".
- **Games on the network are not looked for.** The store's line says so, and they can be added by hand. While a store has such a place, its uninstalled games are not marked as uninstalled, since they may be there.
- **If a local drive stops answering during a detection,** the screen says "Recherche en cours…" until it answers or Playprint restarts. Counting goes on.
- **Only one file is chosen per game.** For a game with two versions of its program, the second one can be added as another game.
- **Steam does not say what is a game** in the files read. Common tools are left out by a short list; the player can ignore the others.
- **A launcher with an ordinary name,** alone in its folder, would count. Ignoring the game or choosing its real file corrects it.
- **Two records with hours cannot be merged.**
- **In the setup's assistant,** "Désinstaller avant d'installer" is selected first. The data stays unless the player also ticks the box that deletes it. "Ne pas désinstaller" is simpler.
- **Store formats are not documented** and may change. The source then says that it cannot be read; the games already known go on counting.

# Part A · Reliable tracking

Run on 30 December 2026 on Windows 11 Pro 10.0.26300, with the optimized `.test` build and the test window. That build has its own identifier, hence its own data folder and its own single-instance lock: it ran beside an installed Playprint without touching it.

## On real Windows

`scripts/validate-tracking.ps1`, four scenarios of about a minute each:

| Check | Observed |
| --- | --- |
| Pause from the screen during a game | session ended at once, nothing counted afterwards |
| Reprendre, by a real click in the notification menu | another session, never joined to the first |
| Pause from the notification menu | screen and menu both show the pause |
| Quitter while paused, then reopen with the game in front | still paused, nothing counted |
| Forced kill of the process during a session | after 43.4 s played, one closed session of 30.0 s, totals equal to it; same after a second kill |
| "Modifier le fichier", through the Windows file picker | same game, name and hours; the new file counts, the old one no longer does |
| Choosing the file of another game | refused, with the name of that game |
| Ignorer during a session, then Ne plus ignorer | session ended, hours kept, game shown apart, then counted again; keyboard focus follows the row |
| A window whose process refuses to be opened | "Jeu non identifiable", nothing counted, no trace in the data files, the other game goes on in the same session |

`scripts/validate-windows.ps1`, the lot 1 scenario, never reached its end in part A. **Cause, found in part B:** the script itself. The icon sits behind the arrow of the taskbar, so the script opens Windows' overflow panel; when the process that owned the menu ends, Windows gives the foreground back to that panel, just after the script had focused the game. The script now waits for the foreground to settle. The app was not at fault. Results in part B.

## Simulated only

- **Lock and sleep on the real build:** the messages Windows sends (`WM_WTSSESSION_CHANGE`, `WM_POWERBROADCAST`) were sent by the script to the build's own hidden window. The session ends at the message, nothing is added, and another session starts afterwards. The PC was never locked nor put to sleep.
- **Missed unlock and missed resume on the real build** (scenario `system`): a lock or suspend message is sent and its counterpart never is. Windows itself then answers that the session is open. Counting starts again by itself, in another session, and a manual pause stays.
- **With a simulated clock** (`cargo test -p playprint-core`): lock and sleep from 4 s to 8 h, both overlapping, a late event, no event at all, a missed unlock, a missed resume, both missed, short bursts of activity during a sleep, no answer from Windows about the lock, a pause set before a lock or before a missed unlock, a pause that cannot be written at first, a pause that survives a kill, a refused program, every association rule, and all the lot 1 rules.
- **Data from lot 1:** `tests/data/lot-1.db`, written by the lot 1 code with fictional games, opens with the same games, sessions and totals. The copy made before the migration holds the same rows. If the copy cannot be made, the database is left as it was. No real player data was used.

## How it behaves

- While paused, locked or asleep, Playprint does not look at the foreground window at all.
- Events make it react at once, but it does not rely on them alone. Every 2 s it asks Windows whether the session is locked. After a suspend message, 30 s of regular activity prove that the PC is awake.
- While it is stopped for one of these reasons, the screen and the icon menu say "Suivi arrêté" and why.
- If Windows refuses to announce the events, Playprint asks again every 5 s. The first refusal is written to the standard error, with its error code only. There is still no log file.
- Changing the file or ignoring a game ends its running session. Choosing the same file again changes nothing.
- An ignored game keeps its hours, which stay in the history. Its file stays reserved: adding it again is refused with an explanation.
- "Jeu non identifiable" is the state at that moment. Opening Playprint changes the foreground, so the screen also keeps the time of the last refusal, until an association is added or corrected.

## Not verified

- **Real lock, real sleep and resume**, including PCs with modern standby. For the owner to check.
- **Updating the installed app** over real lot 1 data. Done in part B with a test identity and fictional data only.
- A real protected game, a second Windows account, remote desktop sessions, a screen reader.

## Known limits

- **After a missed resume,** up to about 30 s of play are not counted.
- **A missed unlock is found out only if Windows answers** the question about the lock. It did on this PC. Without an answer, the screen says that the tracking is stopped, until the unlock is announced.
- **Modern standby without a resume message:** if the PC kept a regular rhythm for 30 s while its screen is off, Playprint would believe it awake. Not tried.
- **Opening the notification menu takes the foreground,** so a game in progress may already read "suspendu" there. Its session goes on when the player comes back within 2 minutes.
- **After a crash or a Windows shutdown with a game open,** up to 15 s are lost, as in lot 1.
- **Going back to lot 1:** it refuses a database opened by this version. The copy `playprint.v1.bak` holds the state before the update.
