# Lot 2A · What was checked, and how

Run on 30 December 2026 on Windows 11 Pro 10.0.26300, with the optimized `.test` build and the test window. That build has its own identifier, hence its own data folder and its own single-instance lock: it ran beside an installed Playprint without touching it.

## On real Windows

`scripts/validate-tracking.ps1`, three scenarios of about a minute each:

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

`scripts/validate-windows.ps1`, the lot 1 scenario, was run again five times and **never reached its end**: the PC was in use and another window took the foreground each time, at a different step. Seen to pass before the interruptions: association through the file picker, hidden window, count while hidden (18.3 s played, 16.0 s counted), suspension, same file name elsewhere, same session on return (34.4 s played, 32.0 s counted), single instance, Quitter. Not reached: its checks after the restart and the image copy.

## Simulated only

- **Lock and sleep on the real build:** the messages Windows sends (`WM_WTSSESSION_CHANGE`, `WM_POWERBROADCAST`) were sent by the script to the build's own hidden window. The session ends at the message, nothing is added, and another session starts afterwards. The PC was never locked nor put to sleep.
- **With a simulated clock** (`cargo test -p playprint-core`): lock and sleep from 4 s to 8 h, both overlapping, a late event, no event at all, a pause set before a lock, a pause that cannot be written at first, a pause that survives a kill, a refused program, every association rule, and all the lot 1 rules.
- **Data from lot 1:** `tests/data/lot-1.db`, written by the lot 1 code with fictional games, opens with the same games, sessions and totals. The copy made before the migration holds the same rows. If the copy cannot be made, the database is left as it was. No real player data was used.

## How it behaves

- While paused, locked or asleep, Playprint does not look at the foreground window at all.
- Changing the file or ignoring a game ends its running session. Choosing the same file again changes nothing.
- An ignored game keeps its hours, which stay in the history. Its file stays reserved: adding it again is refused with an explanation.
- "Jeu non identifiable" is the state at that moment. Opening Playprint changes the foreground, so the screen also keeps the time of the last refusal, until an association is added or corrected.

## Not verified

- **Real lock, real sleep and resume**, including PCs with modern standby. For the owner to check.
- **Updating the installed app** over real lot 1 data.
- **The end of the lot 1 scenario** on this build (see above), including the test image, whose code did not change.
- Processor and memory use at rest: not measured again.
- A real protected game, a second Windows account, remote desktop sessions, a screen reader.

## Known limits

- **Ending an unlocked state relies on Windows:** if Windows never announced the unlock or the resume, counting would wait until Playprint is restarted. This was not observed.
- **Opening the notification menu takes the foreground,** so a game in progress may already read "suspendu" there. Its session goes on when the player comes back within 2 minutes.
- **After a crash or a Windows shutdown with a game open,** up to 15 s are lost, as in lot 1.
- **Going back to lot 1:** it refuses a database opened by this version. The copy `playprint.v1.bak` holds the state before the update.
