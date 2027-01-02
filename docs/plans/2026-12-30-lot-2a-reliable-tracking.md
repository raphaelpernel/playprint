# Lot 2A Reliable Tracking Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make the count trustworthy every day: manual pause, lock and sleep, proven crash recovery, and associations that can be corrected or ignored.

**Architecture:** The pure engine keeps its rules; one entry point ends a session now, and pause, lock, sleep, ignore and file change all use it. The tracker holds the reasons not to observe (paused, locked, asleep) and never looks at the foreground while one applies. Windows events come from a hidden window in the core and reach the tracker as a plain `SystemEvent`, which tests send directly. Rule lookup moves to its own module, where lot 2B adds its sources.

**Tech Stack:** unchanged (Tauri 2, Rust, React, SQLite). New `windows` crate features only, no new dependency.

**Spec:** the Playprint MVP brief (`Playprint-MVP.md`, not stored here), sections 3, 4, 8 and 10, and the lot 2A task brief.

## Global Constraints

- Lot 1 rules stay: 2 s rhythm, two observations, 2 min return window, save every 15 s, 30 s minimum.
- Unknown or refused programs are never stored, logged or shown. No network, no elevation, no log file.
- French interface text, usable with the keyboard, no state told by colour alone. Plain screen.
- The installed app and its data (`fr.playprint.desktop`) are never touched. Real checks use the `.test` build only: own identifier, hence own data folder, own WebView2 profile and own single-instance lock; own process name `playprint-test`. Events are sent to that process's own hidden window, never broadcast.
- Not built: detection, catalogues, launcher exclusions, open-window picker, session deletion, auto-start.
- Commits: English, short, imperative, no attribution line.

## Choices the brief leaves open

- A pause is kept in the database, so it survives Quit and a crash. If writing it fails, the pause still applies at once, the error is shown and the write is tried again.
- While paused, locked or asleep the foreground is not read at all.
- Changing the file, or ignoring, ends the running session of that game at once. Choosing the same file again changes nothing.
- Hours of an ignored game still belong to the history and its totals. Its file stays reserved: adding it again is refused and the message says the game is ignored.
- "Jeu non identifiable" is the live state (icon and screen). Because looking at Playprint changes the foreground, the screen also keeps a dated notice with the hint, until an association is added or corrected.
- Before a schema change, a consistent copy is written next to the database as `playprint.v<old version>.bak`. If the copy fails, the migration does not start.

## Review Focus

1. The write of a pause fails (database locked): counting still stops, and the pause is saved later. Task 3.
2. Suspend and lock overlap (suspend, resume, still locked, unlock): counting restarts only once both are over. Task 3.
3. A suspend message delivered only after the resume: the end is the last observation, not now. Task 3.
4. A previous migration attempt left a backup or half a backup: the next start replaces it and succeeds. Task 1.
5. The game seen once through its old file just before the change: that observation must not start a session. Task 2.

---

### Task 1: Versioned schema, backup, lot 1 fixture

**Files:** Create `crates/playprint-core/tests/data/lot-1.db`, `crates/playprint-core/tests/migration.rs`. Modify `store.rs`, `.gitattributes` (`*.db binary`).

**Interfaces (produces):** `Game.ignored: bool`; `Store::rules() -> Rules`; `Store::change_file(id, path, keys) -> Result<bool, StoreError>` (true if the keys changed); `Store::set_ignored(id, bool)`; `Store::paused() -> Result<bool>`; `Store::set_paused(bool)`; `StoreError::{AlreadyAssociatedIgnored(String), UnknownGame, Backup(String)}`.

- [ ] Before touching `store.rs`, generate `lot-1.db` with the unmodified lot 1 code: fictional games and paths, closed sessions, one under 30 s, one split in two segments, one left open.
- [ ] Failing tests: the fixture opens with the same games, paths, sessions, segments and totals; it still counts new changes; the backup exists, has version 1 and the same rows; a leftover backup or `.tmp` does not block; a backup that cannot be written leaves the database at version 1 and untouched; a new database makes no backup.
- [ ] Migration 2: `games.ignored INTEGER NOT NULL DEFAULT 0 CHECK (ignored IN (0, 1))` and `preferences (key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT`. Backup by `VACUUM INTO` a `.tmp`, flushed, then renamed.
- [ ] `cargo test -p playprint-core`; commit.

### Task 2: Rules, correct a file, ignore a game

**Files:** Create `rules.rs`. Modify `engine.rs`, `store.rs`, `tracker.rs`, `lib.rs`.

**Interfaces:** `Rules { ignored: HashSet<String>, exact: HashMap<String, GameId> }` with `find(&self, key: &str) -> Option<GameId>`, ignored first, room for later sources after; `Engine::forget(&mut self, game: GameId, now: Moment) -> Vec<Change>` ends that game's session and drops its unconfirmed observation; `Tracker::change_file(game, &Path) -> Result<(), GameError>`; `Tracker::set_ignored(game, bool) -> Result<(), GameError>` (`GameError` replaces `AddGameError`); `GameRow.ignored`.

- [ ] Failing tests: an ignored key wins when the same key is also exact; hours, name and id kept after a file change, new file counts and old does not; a file of another game is refused with its name and nothing changes; same file keeps the session running; an observation through the old file does not count; ignoring ends the running session, nothing counts, restore counts a new session; other games unaffected; `forget` leaves another game's session alone.
- [ ] Implement, test, commit.

### Task 3: Pause, lock, sleep, refused program

**Files:** Modify `observe.rs`, `tracker.rs`.

**Interfaces:** `enum SystemEvent { Locked, Unlocked, Suspending, Resumed }`; `Tracker::on_system_event(SystemEvent)`; `Tracker::set_paused(bool)`; `Tracker::is_paused() -> bool`; `Status::{Paused, Unidentified}`; `Overview.paused: bool`.

- [ ] Failing tests with the simulated clock: pause ends the session at once, nothing counts, resume opens a new session, never joined, even within 2 min; pause survives stop and an unclean restart; pause with a locked database; lock with ticks going on for 8 h while the game still looks in front; sleep without ticks; both overlapping; late suspend; missed events (gap rule); pause before lock still active after; events after `stop` do nothing; refused program gives `Unidentified`, no trace in the files, other games still count; the notice goes once an association is corrected.
- [ ] Implement, test, commit.

### Task 4: Windows events

**Files:** Create `windows_events.rs`. Modify `lib.rs`, `Cargo.toml`.

**Interfaces:** `windows_events::listen(sink: impl Fn(SystemEvent) + 'static) -> windows::core::Result<()>`, blocks its thread; window class `PlayprintSystemEvents`; `fn event_of(message: u32, wparam: usize) -> Option<SystemEvent>`.

A hidden top-level window, because message-only windows receive no broadcast. `WTSRegisterSessionNotification` (this session only, retried by a 5 s timer if Windows is not ready) and `RegisterSuspendResumeNotification` for modern standby. The sink runs inside the message, so the session is saved before Windows goes to sleep. Repeated messages are harmless.

- [ ] Failing tests: the mapping; a real hidden window in the test process receives the messages the test sends to it and the sink sees them in order.
- [ ] Implement, test, commit.

### Task 5: Shell and screen

**Files:** Modify `src-tauri/src/{main,commands,tracking,tray,window}.rs`, `src/{App.tsx,api.ts,styles.css}`. Create `src/Games.tsx`, `src/status.ts`, `src/status.test.ts`.

**Interfaces:** commands `set_paused(paused)`, `change_file(game, path)`, `set_ignored(game, ignored)`; `Tracking::refresh()` wakes the display thread, the only one that updates the icon and the page, both from the same tracker state.

- [ ] Menu: state line, Ouvrir, Mettre en pause / Reprendre, Quitter. The pause entry is disabled when the data could not be opened.
- [ ] Screen: pause button beside the state, "Modifier le fichier" and "Ignorer" per game, "Jeux ignorés" apart with "Ne plus ignorer", messages announced, focus kept after a row moves.
- [ ] `npm run check`; commit.

### Task 6: Real Windows validation

**Files:** Create `scripts/harness.ps1` (helpers moved from `validate-windows.ps1`), `scripts/validate-tracking.ps1`. Modify `scripts/validate-windows.ps1`, `crates/test-window/src/main.rs` (`--refuse`: the window's own process denies being identified).

- [ ] Real, `.test` build: pause from the screen and from the real menu, pause kept across Quit and reopening, forced kill during a session, file change, ignore and restore, refused program. Simulated on the real window: lock and suspend messages. About a minute per run; screenshots to `.orca-shots/`.
- [ ] Re-run `validate-windows.ps1`; commit.

### Task 7: Documentation

- [ ] `docs/lot-2-validation.md`: real, simulated, not verified. `README.md`, `AGENTS.md` where the change touches them. Commit.

### Task 8: Recover from a missed event (review, round 1)

**Defect:** a lock or suspend message whose counterpart never comes stops the tracking for good, while the state still reads "En attente".

**Means:** events make the reaction immediate; the state itself is checked at every tick, even while paused.

- **Lock:** `Observer::session_locked() -> Option<bool>` asks Windows (`WTSQuerySessionInformationW`, `WTSSessionInfoEx`). Locked: stop, and if no event had said so, end the session at the last observation, so no locked time is added. Unlocked while we believe it locked: recover after two answers in a row, because the answer may trail the event. No answer: keep what the events said.
- **Sleep:** Windows has no such question. A PC that sleeps does not keep a 2 s rhythm, so 30 s of ticks without an abnormal gap prove it is awake. A gap starts the 30 s again: on modern standby the loop may run in short bursts. This also covers a suspend that was announced and then cancelled.
- **Coming back** only clears the reason: two new observations are still needed, and a manual pause is not touched.
- **Registrations:** both are retried every 5 s until they succeed, and the window itself every 30 s. The first failure of each is written to the standard error with its Windows error code only; there is still no log file. Meanwhile the check above covers locks, and the gap rule covers sleep.
- **States:** `Status::{Locked, Asleep}`, shown on the screen and in the icon menu. A pause and an error come first.

**Files:** `observe.rs`, `engine.rs` (`stop_at_last_observation`), `tracker.rs`, `windows.rs`, `windows_events.rs`, `src-tauri/src/{tracking,tray}.rs`, `src/{api,status}.ts`, `scripts/validate-tracking.ps1` (scenario `system`), docs.

- [ ] Tests first: missed unlock, missed resume, both missed, no event at all (failed registration), a lock of 8 h with every event, a pause before a missed unlock, no answer from Windows, an answer that trails the event, a gap during the 30 s, retry of each registration.
- [ ] `npm run check` as one command; scenario `system` on real Windows; commit.

## Risks

- Real lock and sleep cannot be tried here: only messages sent to our own window. Listed as not verified for the owner.
- The player may use the PC during a run: runs stay short and stop as inconclusive when the foreground changes.
- `VACUUM INTO` does not promise to flush its file: the copy is flushed before it is renamed.
