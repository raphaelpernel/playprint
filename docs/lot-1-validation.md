# Lot 1 · What was checked, and how

Run on 30 December 2026 on Windows 11 Pro 10.0.26300, Ryzen 7 5800X (16 logical processors), WebView2 159, standard rights, 125 % display scale.

## On real Windows

`scripts/validate-windows.ps1`, optimized build, with a harmless test window started through a Windows shortcut:

| Check | Observed |
| --- | --- |
| Association through the Windows file picker | done |
| Cross | window hidden, process still running |
| Count with the window hidden | 18.2 s played, 16.0 s counted |
| Focus on another program with the same file name in another folder | count suspended, nothing counted for the other program |
| Back to the game within 2 minutes | same session, 34.3 s played, 34.0 s counted |
| Second launch | existing window shown, one process |
| Quitter, by a real right click on the icon and a real click in the menu | process ended, nothing counted afterwards although the game stayed in front |
| Restart | session found again, closed, 40 s |
| Database contents | no trace of the other program or of a window title |
| Test image read back from the clipboard | image, 1600 × 900 |

A run is only valid if nobody uses the PC meanwhile: the script stops as inconclusive when something else takes the foreground. The counted time trails by up to one observation (2 s), as the page shows the last one made.

`scripts/validate-setup.ps1`, unattended installation of the real setup (2.4 MB, 7 MB installed): no elevation, installed for the current user, started from the Start menu, data outside the install folder, uninstalled, database unchanged after the uninstall, PC left clean.

`scripts/measure-idle.ps1`, 10 minutes, window hidden, no game:

| Measure | Figure | Target |
| --- | --- | --- |
| Processor, Playprint and WebView2 together | 0.88 s in 600 s, 0.009 % of the whole machine | under 0.5 % |
| of which Playprint itself | 0.03 s | |
| Private memory, 7 processes | 167 MB | none set |
| of which Playprint itself | 6 MB | |

Almost all the memory is WebView2, kept alive while the window is hidden. Disk activity and the effect on a game's frame times were not measured.

Also run by hand: a database from a newer version puts the app in the error state and its file is left unchanged.

## Simulated only

With a simulated clock and simulated observations (`cargo test -p playprint-core`): the 2-minute limit, game exit and relaunch, sleep and freezes, change of the Windows clock, forced kill, unwritable database, sessions under 30 s, New Year's night, and the brief's two samples, each alone in a temporary database.

## Rights requested

- Standard user rights only, for the app and for its setup.
- On other processes, `PROCESS_QUERY_LIMITED_INFORMATION` only: executable path, start time, whether it still runs. No injection, driver, memory reading, screen capture or input collection. Window titles are never read.
- The page itself may only listen to the app, open the file picker and call the app's three commands.

## Build commands

Every npm, cargo and script command in the README and AGENTS.md was run on this PC. Among the tool installs, Rust was installed with the official `rustup-init.exe`, per user; Node.js, the C++ Build Tools and WebView2 were already there. The `winget` package names were looked up but those install commands were not run.

## Known limits

- **Not tried:** real games, protected games, games run as administrator, exclusive full screen, real sleep and lock, a PC without WebView2, a separate standard Windows account, the assistant's pages clicked by hand, pasting in Discord.
- **Protected games:** if Windows refuses the path, the time is not counted and the screen says so. Nothing tries to get around it.
- **Launchers:** if the associated `.exe` only starts another one, the other one must be associated.
- **Microsoft Store apps:** many show their window through a Windows host process, so they may not be recognized.
- **Unsigned setup:** SmartScreen may warn or block it. This is the owner's decision.
- **WebView2:** included in Windows 11. If it is missing, the setup downloads it from Microsoft. WebView2 is a Microsoft component with its own update traffic; Playprint itself sends nothing.
- **Observation every 2 s:** each start or stop can be off by up to 2 s. A visit elsewhere shorter than that can go unnoticed.
- **After a crash, a forced kill or a Windows shutdown with a game open,** up to 15 s are lost.
- **An association cannot be corrected or removed yet.**
- **Uninstalling** leaves a small registry key (`HKCU\Software\Playprint`) with the install folder, used by the setup for a reinstall.
