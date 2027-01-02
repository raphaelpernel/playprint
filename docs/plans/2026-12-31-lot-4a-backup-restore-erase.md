# Lot 4A: backup, restore and erase. Implementation plan

> Executed inline (`superpowers:executing-plans`), task by task.

**Goal:** the player saves everything in one file, brings it back here or on another PC, or erases everything, without ever losing or doubling an hour.

**Architecture:** a new core module, `vault`, owns the file format, the checks, the replacement and the erasure; it has no window and is tested with failures injected at each step. The shell only chooses the order between the tracker, the covers and Windows' startup list. The page adds two parts to Réglages.

**Tech stack:** as today. No new dependency.

**Spec:** the Chief's brief for lot 4A and the MVP brief (sections 1, 2, 5, 8, 10), not stored here.

## Global constraints

- A file is untrusted: no path or name in it is ever opened, and nothing outside Playprint's folder is written.
- The tracker is never held while a file is read or written; only for the final transaction.
- Startup entry: the replaceable `Entries` in tests. The app, the scripts and the setup are not run.
- Temporary folders and invented titles only. Colours from `tokens.css`, 4.5:1 in both themes, sentence case.
- Out: Rewind, share card, update check, automatic backup, merging, version number. Aperçu, Jeux and the game page are not touched.

## Decisions

| Subject | Decision |
| --- | --- |
| The file | `.playprint`: a mark, a format number, a date, a length and a checksum, then a database made by `VACUUM INTO` and the player's own pictures. The length and checksum tell a cut or damaged file before anything is read in it. |
| Saving while playing | `VACUUM INTO` from a second, read-only connection: one consistent moment, and the tracker is never held. Written beside the target as `.tmp`, under a name nobody had (created exclusively, and the only file removed on a failure), flushed, read back with the same checks as a restore, then renamed. |
| Checking | The file is first copied into `restore.tmp` in Playprint's folder, and only that copy is used until the end: what was shown is what is restored. Then: size, mark, format, length, checksum, database version, structure identical to the one our own migrations create (so no trigger or view), `integrity_check`, foreign keys, bounds of every value, pictures decoded. Migrated there, with its totals compared before and after, both with the running session closed at its last saved point: under 30 s it does not count, as after a crash. |
| Time in a file | A duration comes from the monotonic clock, its dates from the clock of Windows, which can be wrong or be set at any moment. Dates in the future, a small step back inside a segment and segments whose dates overlap or are the same are therefore real: they are accepted, and add nothing, since a total is a sum of durations. Refused, because the engine cannot write it: dates and a duration further apart than 5 s for each 2 s of play plus 15 s (`MAX_GAP_MS`, `OBSERVE_EVERY_MS`), a segment over 366 days, more than a hundred years in all, the segments of two sessions mixed. The same dates and duration twice are accepted: the clock can be set back by just what was played, and an invented hour is an accepted limit where refusing a real history is not. The rule is in `vault/check.rs`. |
| Pictures in a file | Decoded whole. A PNG is written again, which gives the same bytes. A JPEG keeps its bytes only if all that comes before the pixels is exactly what Playprint writes for that size and nothing hides between or after the pixels; otherwise it is written again. |
| Data that cannot be read | Opened again first, as at start: a file held for a moment is not lost. Only what is certainly broken is replaced: no database, damaged pages, a missing table or a value of the wrong kind. Held, refused, a disk error or a version that cannot be known: nothing is replaced, and the screen says so. It is looked at again just before the files move, since the first answer can be old. Then the same checks and the same comparison. The files are moved together to `unreadable/<date>`, never deleted. The new database is put there first as `ready.db`: its presence is the decision, so an error puts everything back and a crash is finished at the next start. The consent cannot be read, so the tracking stays off. The data of a newer Playprint is good: it is never offered to be replaced. |
| Replacing | One SQLite transaction in the live database: every row out, every row in. A crash or an error leaves the old data. No file of a readable database is swapped, so an old write-ahead log can never meet a new database. |
| Links | A junction in Playprint's folder is never entered to delete, nor to put a copy or files aside, at any level. A restore with `copies` as a link is refused, an erasure removes the link only. |
| Pictures | A picture of the player that is there and cannot be read stops the save and the restore, with the name of its game; what was written is compared with what was expected. A new folder `covers-<n>`, complete before the transaction. Its name is a preference written by the same transaction, so rows and pictures change together. Folders nobody names are removed after, or at the next start. |
| Time | The session is ended and saved first, or the restore is refused. The tracker is then held: it looks at nothing until the end, whatever the end is. |
| What stays of this PC | Consent to the tracking, first launch, pause, start with Windows. Everything else comes from the file. |
| Store titles | Restored as not installed, then this PC's stores are read again. A folder written in the file is never opened. |
| Safety copy | Same format, dated, in `copies` in Playprint's folder, one for each restore, never replaced: a second restore must not cover the copy of the first. The screen gives the path and a button that opens the same comparison. |
| Erasing | Windows' startup list first, then a mark on the disk, `erase.pending`. From there it only goes forward: files deleted, mark removed, new database. Found at start, the mark finishes the work before any data is opened. The mark goes before the new database exists, so it can never erase new hours. |
| What was asked before | A detection, a file or an image asked for one data is never applied to the data that replaced it: `Tracker::generation`. |
| Replacement is exclusive | Everything that writes goes through one gate (`src-tauri/src/gate.rs`), closed from before the safety copy until the new data is in place. The slow part of a work never holds it. See "Who writes". |
| One at a time | One lock in Rust for the three actions, and the page dims the others. |

## Who writes

Every write to the database, the pictures or Windows' startup list, and how it respects "replacement is exclusive". The gate waits for who is inside, then refuses what starts and holds what ends. The lock order is at the top of `gate.rs`.

| Write | From | How |
| --- | --- | --- |
| Rename, ignore, delete a session, nickname, theme, download permission, activation, steps and games of the first launch | commands | `Tracking::change`: refused while the gate is closed |
| End of the first launch, with the startup entry | command | inside the gate for both |
| Start with Windows | command | inside the gate: an erasure removes the entry with the gate closed |
| Add a game, change or choose its file | commands, after a slow drive | `with_same`: the drive is asked outside, then the gate, then the data must be the one of the choice |
| Player's picture | command, after a slow drive | `Gallery::keep`: the same, through `Tracking::same` |
| Take back a picture, delete all the pictures | commands | inside the gate, refused while it is closed |
| Games found by a detection | its own thread | `with_same`, for the data it was asked for |
| Downloaded or cached covers, and what is remembered about them | covers thread | `Covers::find` reads the caches and the network outside the gate and without any lock, and keeps what it finds in memory: no file, not even a temporary one. `Gallery::publish` then enters, and writes pictures, state and row only if the data is the same and nothing was stopped. The folder is prepared before a request in the same way. Too late, it is dropped and the questions are read again. The same if the question changed meanwhile: a game ignored, renamed, or without its only session. It is compared before each request and before anything is kept |
| Sessions, every 2 seconds | tracking thread | not in the gate, it must not wait. `Tracker::hold` ends the session before the safety copy and nothing is looked at until the end; an erasure and a recovery hold the tracker itself |
| Lock, sleep, quitting | Windows events, icon | the same: once held, the session is ended and there is nothing left to write |
| Pause | command, icon | not in the gate, the thread of the window must not wait. The pause belongs to this PC: a restore keeps it, and new data that is not activated ignores it |
| Opening the data again when it could not be read | `Whole::is_readable` | with the gate closed, with the change of pictures folder |
| Restore, recovery, erasure | `Whole` in `data.rs` | each needs the closed gate as an argument |
| Migrations, end of an interrupted erasure or recovery, `tidy` | start | before any other thread and before the page |
| Choice about updates | command | `Tracking::change` |
| Date of the last check | updates thread, after GitHub | `with_same`: only in the data that was there when GitHub was asked. It counts as the player's own check |
| Copies made before earlier updates, the program kept beside, and the mark | `data::settle_update` | at start, before the threads |
| Copy before an update, and the mark of the version being installed | `Whole::replace_app` | alone, gate open and tracking on, like a backup; removed if the setup is not authorized, else at the next start (`settle_update`) |
| Last hours before an update | `Whole::hand_over` | alone and with the closed gate, by `Tracker::hold` |
| Games hidden on the cards, choices of the cards | commands | `Tracking::change`: refused while the gate is closed |
| Backup | command | reads only, writes its own files |
| Image of a card | command | not in the gate: it only writes the file the player chose, outside the data folder, whole or not at all. An update takes its turn (`Images::still`) before it closes the gate, so that Playprint never ends in the middle of it |

`Tracking::with` only gives a tracker that cannot be changed: a new write has to choose one of the ways above.

## Review focus

1. Saving over a file of Playprint itself, or into its folder: refused, nothing changes.
2. A stale `covers` question answered after the restore: it must not put the picture of another game under a reused number.
3. A detection that started before an erasure: its result must not enter the new database.
4. Restoring A by mistake, then B: the copy of the original data still exists.
5. A database updated from lot 1 by real migrations must be accepted when it comes back, not only a new one.

## Tasks

### 1. Store and tracker
`store.rs`: `migrate(&mut Connection, usize)` taken out of `open`; `read_sessions(&Connection, ...)`; `Store::replace_with(&mut self, staged: &Path, covers: &str, between: &mut dyn FnMut() -> io::Result<()>)`; `covers_folder() -> String`; `TABLES`.
`tracker.rs`: `hold() -> Result<(), StoreError>`, `release()`, `replace_with(...)`, `generation() -> u64`; `folder_of` refuses a title that is not installed.
Tests: every table of the schema is in `TABLES`; while held, no look at the PC and no time; consent, pause and first launch stay; a refused write refuses `hold`.

### 2. Vault: file and checks
`vault/mod.rs` (`Vault`, `Summary { made_utc_ms, games, total_ms, sessions, last_utc_ms }`, `VaultError`), `vault/file.rs` (format), `vault/check.rs` (content), `vault/tests.rs`.
`save(covers, target, now)`, `inspect(source) -> Staged`.
Tests: the round trip keeps every row and picture; saving during a session; each step refused leaves the earlier file and no other; another file, cut at every part, each region damaged, newer format, newer database, too large; a trigger, a view, a wrong structure, absurd dates; `..` and network paths; each earlier database (`lot-1` to `lot-3c`) with the same totals.

### 3. Vault: restore
`covers`: `use_folder(PathBuf)`, `player_pictures`. `restore(held, covers, staged, now, switch) -> PathBuf`, `last_copy()`, `tidy(covers_folder)`.
Tests: at each step, an error then a copy of the disk as a crash would leave it, both all old or all new; the same file twice; back through the safety copy; a running session closed, nothing after.

### 4. Vault: erase
`mark_erasing()`, `erase(held, open)`, `finish_erasing()`.
Tests: nothing of ours left, foreign files kept; a crash at each step finishes at the next start; first launch and no look at the PC after; a file that resists.

### 5. Shell
`src-tauri/src/data.rs`: `save_data`, `inspect_backup`, `cancel_restore`, `restore_data`, `erase_data`, `safety_copy`. `covers.rs`: `Gallery::replace`. `detection.rs`: drop a result from before. `main.rs`: finish an erasure before opening. `capabilities/main.json`: `dialog:allow-save`.

### 6. Page and preview
`src/settings/Data.tsx`, `DataDialogs.tsx`, `dataText.ts` and its test, `settings.css`. Preview states `data*` in `states.ts`.
Check: 1280 x 800, 1024 x 680, 150 %, both themes, keyboard.

### 7. Documents
`docs/lot-4a-verification.md` in French, README, AGENTS.md. `git fetch`, merge `origin/dev` if it moved, `npm run check`.
