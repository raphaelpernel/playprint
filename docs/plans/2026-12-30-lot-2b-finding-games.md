# Lot 2B Finding the Games Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Playprint finds the player's games by itself (Steam, Epic, World of Warcraft, Diablo IV), adds any other from an open window, never counts a launcher, and updates an existing installation without losing an hour.

**Architecture:** Each source is a pure reader: a folder in, a list of installed titles and one plain message out. `rules.rs` alone decides which file of a title is the game. The store keeps the link between a title and a game record, so hours, names and ignored games survive every refresh. Detection runs on its own thread and only takes the tracker's lock to hand over the result.

**Tech Stack:** unchanged. `serde_json` becomes a normal dependency of the core (Epic manifests); two more `windows` features (registry, DWM).

**Spec:** the Playprint MVP brief (`Playprint-MVP.md`, not stored here), sections 2, 3, 4, 8 and 10, and the lot 2B task brief.

## Global Constraints

- Every lot 1 and 2A counting rule stays. Detection never creates a minute or a session.
- Files are read only, at start and on "Actualiser". Only store files and the folders of installed games are read, never a drive.
- Nothing about unknown programs or windows not chosen is stored or logged. No network.
- French texts, keyboard, no state by colour alone, plain screen.
- The installed app, its data and its setup are never touched. Real checks use the `.test` identity, which gets its own publisher too, since the setup's registry key is `Software\<publisher>\<product>`.
- Fixtures are invented libraries. Commits: English, short, imperative, no attribution line.

## Which file is the game: the exact rule

Order at each observation (`Rules::find`): files of ignored games, files the player chose, known executables (Battle.net), files decided in a game's folder. Anything else counts nothing.

A title whose file the player chose uses that file only. Otherwise, at each refresh, the `.exe` files of its folder are listed (16 levels, 50 000 entries at most, links not followed), then:

1. **Never a game:** stores, launchers, updaters, installers, crash reporters, anti-cheat, helpers, by file name; anything in a redistributable, installer or anti-cheat folder; anything inside `X_Data` when `X.exe` is beside it (Unity).
2. **Tools** (server, editor, settings, benchmark, Java runtime...) are dropped only if another file remains.
3. **Starter and real game:** one file wins over the others when all of them sit in folders above it and either
   - it is the only `...\Binaries\Win*\...-Shipping.exe` (Unreal), or
   - each of them is at least 10 times smaller, and it has the same name or lies under a binary folder (`bin`, `x64`, `win64`...).
4. **Exactly one file left:** it is the game. None, several, or a listing cut short: nothing counts and the app asks.
5. **Two titles:** if the file found also lies in the folder of another detected title that is not ignored, nothing counts and the app asks.

The answer is stored like a manual association, so it wins from then on.

World of Warcraft: `Wow*.exe` client names, directly in a `_flavour_` folder, itself directly in the installation folder. Diablo IV: `Diablo IV.exe` directly in the installation folder. The folder comes from Battle.net's own `product.db`, or is the standard one under Program Files. The registry is not trusted: other clients write there.

## Choices the brief leaves open

- **One record.** A detected title joins the game whose chosen file lies in its folder, and keeps that game's name. If several do: the one with the decided file, else the one with the same name, else the oldest.
- **Adding by hand inside a detected folder** answers for that title (same record, the name typed is used) if it has no chosen file yet. Otherwise it is a separate game. If the title is ignored, it is refused, as in lot 2A.
- **A game moved by its store** keeps the player's answer when the same file exists in the new folder.
- **Uninstalled:** the record, its hours and its name stay. It is only marked so when its source was read completely, so a damaged manifest or an unplugged drive never does it.
- **Epic's listed file** is a hint shown first in the question, not a proof: it may open a second launcher.
- **Window titles** are shown in the open-window list, because `game.exe` alone tells nothing. They are read on demand only, and only the name the player confirms is stored.

## Review Focus

1. A Steam entry with an empty or `..` install folder: must be refused, or the whole library becomes one game. Task 2.
2. A small game with a big helper deeper in its folder (Unity server, .NET tools): the helper must not be taken for the game. Task 4.
3. A store file being rewritten, or a library on an unplugged drive: known games must stay and keep counting. Tasks 2 and 5.
4. Two records for one game after ignore, refresh, restart, in any order. Task 5.
5. A refresh during a game: the running session must go on. Task 6.

---

### Task 1: Lot 2A fixture and version

**Files:** Create `tests/data/lot-2a.db` (written by the code of commit 4cbc7ac, invented games: an ignored one, a pause, an open session). Modify `Cargo.toml`, `package.json`, locks (0.2.0), `tests/migration.rs`, `src-tauri/tauri.test.conf.json` (publisher), `package.json` script `app:setup:test`.

- [ ] Run the existing tests; commit.

### Task 2: Sources

**Files:** Create `sources/mod.rs`, `sources/vdf.rs`, `sources/steam.rs`, `sources/epic.rs`, `sources/battle_net.rs`, `sources/folder.rs`.

**Interfaces (produces):**
- `enum SourceId { Steam, Epic, BattleNet }` with `key()` and `name()`
- `struct Title { id: String, name: String, folder: PathBuf, hint: Option<String>, files: Files }`, `enum Files { Folder(Listing), Known(Vec<String>) }` (relative paths)
- `struct Exe { path: String, size: u64 }`, `struct Listing { files: Vec<Exe>, complete: bool }`, `folder::list(&Path) -> Listing`
- `struct Scan { source: SourceId, titles: Vec<Title>, complete: bool, state: SourceState }`, `enum SourceState { Ready, Missing, Partial, Failed }`
- `struct Places { steam: Option<PathBuf>, epic: PathBuf, battle_net: PathBuf, program_files: Vec<PathBuf> }`, `Places::of_this_pc()`, `Places::under(&Path)` (invented stores, test identity only), `scan_all(&Places) -> Vec<Scan>`

- [ ] Failing tests with invented libraries in a temporary folder: two drives; old and new `libraryfolders.vdf`; accents; redistributables, Proton, runtimes and dedicated servers left out while a game called "Proton Pulse" stays; still downloading; install folder empty, `..`, absolute or absent; truncated, empty, binary and huge files; a library that is not there; Epic with DLC, incomplete install, byte order mark, missing fields, wrong types; WoW flavours, a `Wow.exe` elsewhere, a launcher only, a damaged `product.db`; one failing source leaves the others intact.
- [ ] Implement; commit.

### Task 3: Migration 3

**Files:** Modify `store.rs`, `tests/migration.rs`.

`titles (source, source_id, game_id, name, folder, installed, PRIMARY KEY (source, source_id))` and `title_files (source, source_id, path_key)`; `games.path` may be empty for a title without an answer.

- [ ] Failing tests: lot 1 and lot 2A fixtures keep games, sessions, totals, pause and ignored games; copies `playprint.v1.bak` and `playprint.v2.bak` hold the old rows; a failed copy changes nothing.
- [ ] Implement; commit.

### Task 4: The decision

**Files:** Modify `rules.rs`, `path.rs` (`is_inside(key, folder) -> bool`).

**Interfaces:** `decide(&Listing) -> Vec<String>` (one file: the game; several: the question, most likely first; none); `is_helper(file: &str) -> bool`; `Rules::build(&[Claim]) -> (Rules, HashSet<GameId>)` where the set holds games with two titles in conflict.

- [ ] Failing tests: the order; each step of the rule above with its counter-example; names that must stay possible games ("Crash Bandicoot", "Patch Quest"); `Game` against `Game 2`; nested and shared folders; ignoring one of two conflicting titles frees the other.
- [ ] Implement; commit.

### Task 5: Joining titles and games

**Files:** Modify `store.rs`, `tracker.rs`.

**Interfaces:** `Store::apply_scan(&Scan, now) -> Result<(), StoreError>` in one transaction; `Detected::from_scan(&Scan)` (reads the disk, no lock) then `Tracker::apply_detection(Vec<Detected>)`; `Tracker::add_game(name, path) -> Result<Added, GameError>` (`Added { name, joined: bool }`); `Tracker::files_of(game) -> folder to list`; `GameRow { source, state: Ready | Confirm | Shared | Uninstalled, folder, app_id }`.

- [ ] Failing tests: Review Focus 3 and 4; a game chosen in lot 1 then detected keeps id, name, hours; ten refreshes change nothing; ignored stays ignored; uninstalled and back; moved with its answer; add by hand in every case above; a scan alone creates no session; launcher in front of a detected game counts nothing.
- [ ] Implement; commit.

### Task 6: Open windows and shell

**Files:** Create `windows_list.rs`, `src-tauri/src/detection.rs`. Modify `commands.rs`, `main.rs`, `tracking.rs`.

**Interfaces:** `windows_list::open_windows() -> OpenWindows { windows: Vec<OpenWindow { title, path, helper }>, refused: usize }`; commands `refresh_games`, `game_files(game)`, `open_windows`.

- [ ] Tests: Playprint, Windows' own programs, hidden and tool windows are left out; handles closed. A refresh during a session keeps it open.
- [ ] Implement; commit.

### Task 7: Screen

**Files:** Create `src/AddOpenGame.tsx`, `src/Sources.tsx`, `src/ChooseFile.tsx`, `src/gameText.ts` + test. Modify `Games.tsx`, `App.tsx`, `AddGame.tsx`, `api.ts`, `styles.css`.

- [ ] "Actualiser" with the state of each source in words; games to confirm first, with their question; source and state of each game; list of open windows with name and confirmation. `npm run check`; commit.

### Task 8: `validate-windows.ps1`

- [ ] Find what takes the foreground after Quitter (log the owner over time) before changing anything; fix; one complete run; commit.

### Task 9: Real validations

**Files:** Create `scripts/validate-detection.ps1` (invented stores), a validation of the update (test setups only, since replaced by `npm run pass`), `crates/playprint-core/examples/detect.rs` (counts only, no names).

- [ ] Real store files of this PC, counts only. Invented stores with the real build. Update 0.1.0 (lot 1 code, test identity) to 0.2.0, closed then running, uninstall, nothing left. Idle use over ten minutes. Real setup built, never run; commit.

### Task 10: Documents

- [ ] `docs/lot-2-validation.md`, `docs/lot-2-verification.md` (French, about 15 minutes), `README.md`, `AGENTS.md`; `npm run check`; commit.

## Risks

- Store formats are not documented and can change: unknown formats give a message, never a guess.
- Not every supported store and game is available for a real check: invented files stand for the others.
- The player may use the PC: foreground runs stay short and stop as inconclusive.
