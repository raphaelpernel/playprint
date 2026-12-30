# Lot 1 Feasibility Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Prove on real Windows that Playprint counts the foreground time of an associated `.exe` with its window hidden, keeps it, and stops on Quit; plus a first guided installer and a first image copy.

**Architecture:** A cargo workspace. `playprint-core` holds everything that can be tested without a window: a pure engine (observations in, database changes out), the SQLite store, the single totals calculation and the Windows observer behind a trait. `src-tauri` is a thin shell: one tracking thread, window, notification icon, commands. The React page only displays snapshots, and is notified by Rust; it has no timer.

**Tech Stack:** Tauri 2.13, Rust 1.101 (msvc), React 19, TypeScript, Vite, SQLite (rusqlite, bundled), `windows`, `arboard`, chrono; npm.

**Spec:** the Playprint MVP brief (`Playprint-MVP.md`, not stored here), sections 2, 3, 4, 8 and 9 (lot 1).

## Global Constraints

- French interface text, plain screen. No theme, onboarding, manual pause, launcher detection, auto-start, signing or auto-update.
- Observation every 2 s; retained after 2 consecutive observations; return window 2 min (inclusive); save every 15 s; sessions under 30 s excluded once closed.
- No log file. Unknown paths live only in memory for the duration of one tick. No window-title API is ever called.
- Minimal process right: `PROCESS_QUERY_LIMITED_INFORMATION`.
- Data in `%LOCALAPPDATA%\<identifier>`; install in `%LOCALAPPDATA%\Playprint`. Identifiers: `fr.playprint.desktop` (real), `.dev` (development), `.test` (optimized validation build). Each identifier has its own data and its own single-instance lock.
- Public repository: no secret, personal data or machine path. `design/` and `elyx.json` untouched.
- Commits: English, short, imperative, no attribution line.

## Choices the brief leaves open

- Durations are stored in whole milliseconds, finer than the required seconds, so per-segment truncation loses nothing.
- A loop gap above 5 s, or a wall clock that moves more than 5 s apart from the monotonic one, is treated as a focus loss at the last good observation. The missing time is never added, and the ordinary 2-minute rule decides whether the session continues.
- "Process still open" is checked with process id + creation time, so a reused id is not mistaken for the game.
- If the game relaunches itself (old process gone, new one with the same path), that is a game exit: new session.
- Screen totals include the running segment not saved yet, through the same totals function.

## Review Focus

1. The exe is reached through another spelling (case, `/`, `\\?\`, 8.3 short name, junction): it must still count. Task 1.
2. The database cannot be written for a while (disk full, locked): tracking goes on, state shows an error, nothing is lost once it works again. Task 4.
3. The database cannot be opened, or comes from a newer version: the app says so and never overwrites it. Tasks 3 and 5.
4. The Windows clock is changed during a game: neither negative nor huge durations. Task 2.
5. The first return observation is inside the 2 minutes and the confirming one just outside: same session. Task 2.

---

### Task 1: Workspace, paths and Windows observer

**Files:** `Cargo.toml`, `.gitignore`, `crates/playprint-core/{Cargo.toml,src/lib.rs,src/path.rs,src/observe.rs,src/windows.rs}`

**Interfaces (produces):**
- `path::normalize(&str) -> String` (key: lower case, `\`, no `\\?\` prefix, `.`/`..` resolved); `path::keys_for(&Path) -> io::Result<Vec<String>>` (chosen spelling + canonical one, without duplicates)
- `Moment { mono_ms: u64, utc_ms: i64 }`, `trait Clock { fn now(&self) -> Moment }`, `SystemClock`
- `ProcessId { pid: u32, created: u64 }`, `enum Foreground { None, Denied, Process { id: ProcessId, path: String } }`
- `trait Observer { fn foreground(&mut self) -> Foreground; fn is_running(&mut self, id: ProcessId) -> bool }`, `windows::WindowsObserver`

- [ ] Tests first: `normalize` treats `C:/Games/A/Game.exe`, `\\?\c:\games\a\GAME.EXE` and `C:\Games\B\..\A\game.exe` as equal; `C:\Games\AB\game.exe` and `D:\Games\A\game.exe` differ; UNC prefix kept; non-ASCII case folded.
- [ ] Real Windows tests: `is_running` true for a live child, false after it is killed, false for the same pid with another creation time; the path read for the test process equals `current_exe` after `normalize`; 500 observations leave the process handle count stable.
- [ ] Implement; handles owned by a guard that closes them on drop.
- [ ] `cargo test -p playprint-core` passes; commit.

### Task 2: Engine

**Files:** `crates/playprint-core/src/engine.rs`, tests in the same file

**Interfaces:**
- Consumes: `Moment`, `ProcessId`
- Produces: `GameId = i64`; `Seen { game: GameId, process: ProcessId }`; `enum Change { Open { game }, StartSegment { start_utc_ms }, Extend { end_utc_ms, duration_ms }, Close }`; `Engine::tick(&mut self, now: Moment, seen: Option<Seen>, is_running: impl FnMut(ProcessId) -> bool) -> Vec<Change>`; `Engine::stop(&mut self, now) -> Vec<Change>`; `Engine::state() -> EngineState { Idle, Suspended { game }, InGame { game } }`; `Engine::live() -> Option<Live { end_utc_ms, duration_ms }>`

- [ ] Tests first, driven by a simulated clock at 2 s per tick: one observation creates nothing; two count from the first; A 20 min / other 1 min / A 10 min = 1 800 s, 1 session, 2 segments; last 10 min on B = 1 800 s, 2 sessions; return at 120 s joins and at 122 s does not; first return observation at 120 s confirmed at 122 s joins; process gone while suspended closes at the focus loss; exit in the foreground closes; relaunch with a new process opens a new session; second live process of the same game continues; stop closes up to now; stop after a freeze closes at the last observation; `Extend` at most 15 s apart; 1 h gap adds nothing and closes; 30 s gap adds nothing and joins; clock moved ±1 h adds nothing; alternating A/B every tick never counts either.
- [ ] Implement, run, commit.

### Task 3: Store and totals

**Files:** `crates/playprint-core/src/{store.rs,report.rs}`, `crates/playprint-core/tests/samples.rs`, `crates/playprint-core/tests/data/{semaine,annee}.json`

**Interfaces:**
- `Store::open(&Path) -> Result<Store, StoreError>` (creates, migrates through `PRAGMA user_version`, then closes any session left open); `add_game(name, path, keys, now_utc_ms) -> Result<GameId, StoreError>`; `games() -> Vec<Game { id, name, path }>`; `rules() -> HashMap<String, GameId>`; `apply(&mut self, &[Change])` in one transaction; `sessions() -> Vec<SessionRecord { id, game, closed, segments: Vec<Segment { start_utc_ms, end_utc_ms, duration_ms }> }>`
- `StoreError::{AlreadyAssociated(String), NewerDatabase, Sqlite(..), Io(..)}`
- `report::report<Tz: TimeZone>(&[SessionRecord], &Tz) -> Report { total_ms, sessions, by_game, by_day, by_month, busiest_day, longest_session_ms }`; `SessionRecord::is_counted()` is the only place that knows the 30 s rule
- Tables `games`, `rules` (unique path key), `sessions` (at most one open, by partial unique index), `segments`.

- [ ] Tests first: reopening keeps data and version; an open session is closed at its last saved point after an unclean drop; a failing change in a batch leaves nothing from the batch; `NewerDatabase` leaves the file byte-identical; duplicate association names the existing game; 29.999 s excluded and 30 s counted once closed, open one counted; segment across local midnight split between days and years with one session.
- [ ] `samples.rs`: each file alone in its own temporary database, every `expected` field compared (Europe/Paris), and `expected_without_wow`.
- [ ] Implement, run, commit.

### Task 4: Tracker

**Files:** `crates/playprint-core/src/tracker.rs`

**Interfaces:**
- `Tracker::new(store, Box<dyn Clock>, Box<dyn Observer>)`; `tick()`; `stop()` (idempotent, later ticks do nothing); `add_game(name, path)`; `status() -> Status`; `overview() -> Overview` (serializable, camelCase)
- `Status { Waiting { suspended: Option<String> }, InGame { game, session_ms }, Error { message } }`

- [ ] Tests first with a fake clock and observer: same file name in another folder does not count; an unknown path never appears in the bytes of any database file; a write failure gives `Error`, then a later success stores the whole time; `Denied` counts nothing and leaves only a time in memory; drop without `stop` then reopen loses at most 15 s; `overview` total includes the unsaved seconds.
- [ ] Implement, run, commit.

### Task 5: Desktop shell and plain screen

**Files:** `package.json`, `index.html`, `vite.config.ts`, `tsconfig.json`, `eslint.config.js`, `src/{main.tsx,App.tsx,api.ts,format.ts,format.test.ts,testImage.ts,styles.css}`, `src-tauri/{Cargo.toml,build.rs,tauri.conf.json,tauri.dev.conf.json,tauri.test.conf.json,capabilities/main.json,icons/*,src/main.rs,src/shell.rs}`

- Commands: `overview`, `add_game(name, path)`, `copy_test_image` (raw PNG body, 1600 × 900). Event `overview-changed`, sent only while the window is shown.
- Tracking thread owns the 2 s rhythm, releases the tracker lock before touching the notification icon.
- Close button hides; second launch and left click show; menu = state line (disabled), Ouvrir, Quitter. Quitter stops the tracker, then exits.
- If the store cannot open: the window opens in the error state, nothing is written.
- NSIS `currentUser`, French only.

- [ ] `format.test.ts` first (durations floor for display: 59 s, 2 min 05 s, 1 h 05 min).
- [ ] Implement; `npm run check` (typecheck, lint, clippy with warnings denied, all tests) passes; commit.

### Task 6: Real Windows validation

**Files:** `crates/test-window/*` (harmless window, never bundled), `scripts/validate-windows.ps1`, `docs/lot-1-validation.md`

- [ ] Optimized `.test` build driven for real: association, count while hidden, suspension, restart, second launch, Quit, image read back from the clipboard, screenshots.
- [ ] Setup: not elevated, install, start, uninstall, data kept, cleanup.
- [ ] 10 minutes hidden at rest: CPU share of the whole machine and memory of the app plus its WebView2 processes.
- [ ] Record figures, rights and limits; commit.

### Task 7: Documentation

**Files:** `README.md`, `AGENTS.md`, `docs/lot-1-verification.md`

- [ ] Every command documented has been run. AGENTS.md records two owner decisions: installer unsigned with no paid signing; license and open source decided before the first shared version. Commit.

## Risks

- Foreground change from a script is restricted by Windows: the validation may need a synthetic key press; keep it short.
- The notification menu may resist automation: report exactly what was driven.
- Discord paste, protected and elevated games cannot be proven here.
