# Lot 3D: first launch and Réglages. Implementation plan

> Executed inline (`superpowers:executing-plans`), task by task.

**Goal:** a friend agrees to the tracking before anything is measured, then finds every choice in one calm screen. Someone who already uses Playprint sees no difference in what is counted.

**Architecture:** the consent lives in the tracker, not in the page: until it is active, `tick` returns before any observation. The first launch is a row of `preferences` written only when the database is created, so its absence means "already a player". Startup with Windows is one small module of the shell behind a replaceable list. The page draws and sends choices.

**Spec:** the Chief's brief for lot 3D and the MVP brief (sections 1, 2, 3, 5, 7), not stored here.

## Global constraints

- Nothing observed before "Activer le suivi". Nothing downloaded before the games step is passed.
- An earlier database keeps its tracking exactly as it was, paused or not.
- No startup entry of this PC is read or written by a test. The app, the scripts and the setup are not run.
- Text at 4.5:1 in both themes, computed. Solid colours, sentence case, 150 to 220 ms, reduced motion.
- Out: Rewind, sharing, backup, restore, erasing data, update check, profile picture. Not shown, not even disabled.
- Invented titles only.

## Decisions

| Subject | Decision |
| --- | --- |
| Who is new | A database that does not exist yet. All its migrations and `first_launch = welcome`, `tracking = 0` go in one transaction: a crash cannot leave a new database that looks like an old one. A missing `tracking` row means active; any value but `1` means not active. |
| Where "Activer le suivi" is | At the end of the third step, once everything has been explained. The first step says so. Nothing is recorded by leaving in the middle except the step itself and what the player validated with "Continuer". |
| Skipping | "Explorer sans activer" on every step. Games already unticked stay left out; nothing is confirmed, so nothing is downloaded for them. |
| Finding the games | The stores' files are read when the welcome step is left, not before. |
| Confirmed by the first launch | Migration 4: column `games.confirmed`. Only games that were on the screen are confirmed. A game found later is not. |
| Pictures | A switch in the games step, on by default like the preference, recorded with the step. A player can say no before the first request, not only after. |
| Not active | A status of its own (`inactive`), its own words, icon and tray icon. The pause control is absent then, and pausing does nothing. |
| Startup entry | `HKCU\...\Run`, value named after the product (`Playprint`, `Playprint Test`, `Playprint Dev`), command `"<exe>" --hidden`. On means: this exact command is there and Windows has not turned it off (`StartupApproved\Run`). Playprint never overrides what the player chose in Windows: it says where to change it. |
| Uninstall | The Tauri template already removes the `Run` value. A hook also removes the approval, and keeps the entry when the setup runs the old uninstaller by itself during an update ("Désinstaller avant d'installer"). |
| Turning the download off | The permission is written, then the current requests are cancelled. The worker takes its cancel token before it reads the permission, so no order of events sends a request after a no. |
| Nickname | 30 visible characters at most (graphemes, 200 code points), trimmed, no control characters. Empty means none. |

## Review focus

1. The creation of the database stops in the middle: the next start still asks.
2. A game found while the player reads the games step: never confirmed without having been shown.
3. The download turned off while a request waits: no other one leaves, and turning it on again is not punished by a retry delay.
4. Startup refused, or turned off in Windows: the switch shows off and says why; the first launch can still be finished.
5. A nickname in Arabic, a family emoji, only spaces, 5 000 characters pasted.

## Tasks

### 1. Data of the current version, before any change
Create `tests/data/lot-3c.db` with the code of b7c3ae7: invented games, one detected and played, one only detected, one ignored, dark theme, download off.

### 2. Store and tracker
`store.rs`: migration 4, one transaction for a new database, `Step { Welcome, Games, Background }`, `GamesChoice { kept, left_out, pictures }`, `first_launch()`, `is_active()`, `activate()`, `set_step(step)`, `keep_games(&choice)`, `finish_first_launch(activate, Option<&choice>)`, `nickname()`, `set_nickname(Option<&str>)`, `Game.confirmed`.
`tracker.rs`: same actions, `Status::Inactive`, `Overview { tracking, first_launch, nickname }`, `cover_games` (nobody is confirmed before the games step is passed), `set_paused` without effect while inactive.
Tests: no call to the observer before activation, whatever happens (ticks, events, pause, games added); restart at each step; a creation stopped halfway; a game that was not shown; the three earlier databases open without first launch, active, with the same pause, and count at once; copies `v1`, `v2`, `v3`.

### 3. Covers
`src-tauri/src/covers.rs`: a cancel token per permission, `halt`, `delete_all`; the loop separated from the window so that a test can run it. `winhttp.rs`: one more check before sending.
Tests: with five games waiting and one request blocked, turning off leaves one request in all; on again asks at once; deletion while a cover arrives leaves neither file nor row; the player's own picture goes too.

### 4. Startup and shell
New `src-tauri/src/startup.rs`: `trait Entries`, `Startup { state, set, set_with }`, `State { On, Off, Blocked }`, the registry behind `Entries`. New `src-tauri/installer/hooks.nsh`. `main.rs`, `window.rs`: `--hidden` neither shows nor focuses, a second hidden launch shows nothing. `tray.rs`: icon and words of `inactive`. `commands.rs`: `first_launch_step`, `first_launch_games`, `finish_first_launch`, `activate`, `settings`, `startup`, `set_startup`, `set_nickname`, `delete_covers`.
Tests: every state with an invented list, a refused write, a write Windows ignores, a stale path, the three identities; the real registry code on a private hive in a temporary file, which Windows does not list. The hook is compiled alone, never run.

### 5. Page
`ui/Switch`, `shell/Profile`, `settings/` (screen, nickname, licences, deletion), `welcome/` (frame, three steps, list of games), `Activate`. Words that promise a count follow the state of the tracking.
Tests: nickname length and initial, words of every status, what leaves the PC, contrast pairs.

### 6. Preview
States: `welcome`, `welcomeGames`, `welcomeBackground`, `welcomeNoStore`, `welcome60`, `inactive`, `startupRefused`, `startupBlocked`, `longNickname`; `screen=settings`. Captures at 1280 x 800, 1024 x 680, 2560 x 1080 and 150 %, both themes. Keyboard path.

### 7. Version and documents
0.3.0 in `Cargo.toml`, `package.json` and both locks. `scripts/harness.ps1` passes the first launch (not run). README, AGENTS.md, `docs/lot-3d-verification.md`. `npm run check`, no preview in `dist`.

## What only a real window can prove

The entry in Windows' own list, a start hidden with the session, the switch after a change in Windows' settings, the uninstaller and an update by the setup, the new tray icon, the first paint of the first launch.
