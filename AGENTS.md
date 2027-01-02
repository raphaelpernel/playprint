# Playprint

A Windows desktop app that tracks a player's game time, including outside Steam, and turns it into personal stats and a shareable yearly recap. For the player and their friends. Current state: lot 3 (shell, light and dark themes, first launch, overview, games, page of a game, covers, settings) and lot 4 parts A (backup, restore, erase), B (updates inside the app), C (the shared card and its screen), D (the Rewind) and E (the look and the words of the installer).

## Stack

- Type: tool (desktop app for Windows 11 x64, French interface)
- Language / framework / engine: Tauri 2 (window, notification area, packaging), Rust (tracking engine), React + TypeScript (screens), SQLite (local data). Versions are pinned by `Cargo.lock` and `package-lock.json`.
- Package manager / runtime: npm with Node.js 22 or later, Rust 1.101 or later (`x86_64-pc-windows-msvc`).
- Main folders:
  - `crates/playprint-core`: tracking engine, store, totals, Windows observation, game covers (`covers/`), backup, restore and erase (`vault/`). No window, no Tauri.
  - `src-tauri`: desktop shell (tracking thread, window, notification icon, commands, setup configuration).
  - `src`: the React page. It only displays what Rust sends and has no timer. `shell` (menu, tracking card, window bar), `overview`, `games`, `game` (page of one), `first` (first launch), `settings`, `closing` (the question before hours are lost), `share` (share screen, empreinte, shared card, its PNG), `rewind` (the four views of a year), `ui` (dialog, menu, select, switch), `styles`, and `preview` (invented data, never built).
  - `crates/test-window`: harmless window that stands for a game in validations. Never shipped.
  - `src-tauri/installer`: what the setup adds to Tauri's template: steps (`hooks.nsh`), words (`French.nsh`), images.
  - `release`: signed setup, `latest.json` and its checks, and a real try of an update with the test identity (`docs/RELEASING.md`).
  - `scripts`: real Windows validations. `pass.ps1` is the main one, its blocks are in `pass/`.

## Commands

Install the tools listed in `docs/DEVELOPMENT.md`, then `npm ci`.

- Look at the screens: `npm run screens`, then http://localhost:1430/preview.html
- Run in development: `npm run app:dev` (own identifier and data folder)
- Everything below at once: `npm run check`
  - Typecheck: `npm run typecheck`
  - Page build: `npm run build` (needed once before any cargo command)
  - Lint: `npm run lint` (ESLint, rustfmt, Clippy with warnings denied)
  - Tests: `npm test` (Vitest, cargo, then the guard of the real window pass with simulated inputs)
- Core tests only, fastest loop: `cargo test -p playprint-core`
- Setup: `npm run app:build` gives `target/release/bundle/nsis/Playprint_<version>_x64-setup.exe`
- Setup of the test identity, which only a pass can install: `npm run app:setup:test`
- Signed setup of a release, only when the owner asks: `npm run app:release`, see `docs/RELEASING.md`. No other command needs the key.
- What the detection finds on this PC, counts only: `cargo run --release -p playprint-core --example detect`
- Which covers are on this PC, counts only, without any request: `cargo run --release -p playprint-core --example covers`
- Covers from the real network, on demand only, never part of `npm run check`: `cargo test -p playprint-core live_covers -- --ignored --nocapture`

## How to see the result

- **Screens: always the preview page,** in Orca's browser. It is the real page with invented data, so it disturbs nobody and never reads the player's data. Everything is in the address: `/preview.html?state=playing&theme=dark&screen=overview&period=week&bar=off`. The page of a game is `screen=game&game=2` (its place in the list of the state), and `file=slow`, `unreachable`, `missing` or `used` is what choosing a file gives. `screen=settings` is Réglages. The steps of the first launch are states (`welcome`, `welcomeGames`, `welcomeBackground`), as is `inactive`. Those of the updates start with `update`. `screen=share` is the share screen: its states start with `share`, and nothing is copied or saved there. `screen=rewind` is the Rewind: its states start with `rewind`, and `view=` is `year`, `podium`, `fact` or `print`. The question before closing is over any screen: its states start with `closing`, and `closingOverDialog` needs `screen=settings`. The states of "Tes données" start with `data` and need `screen=settings`: the page presses the buttons by itself. States are listed in `src/preview/states.ts`: add one there with every new state of a screen. `screen=card` is the shared card alone: `card=` is a case of `src/preview/cards.ts`, `width=1600`, `400` or `both`, `view=motion` animates the empreinte and says what a frame costs, `view=rewind` says what a frame of the Rewind costs in four sizes (under 8 ms), `view=file` makes the real PNG and lists its chunks. `bar=off` hides the selector, for captures. Check both themes at 1280 x 800, 1024 x 680 and 2560 x 1080.
- The real window is only needed for what a browser cannot show (first paint, setups, counting): `npm run pass`. The edges, snap layouts and notification icon are for the owner's hand: `docs/lot-3-verification.md`, and the short list of `docs/lot-4b-verification.md`.
- By hand: `npm run app:dev`, or the optimized `target/release/playprint-test.exe` from `npm run app:build:test`. Never start `target/release/playprint.exe` or the setup to test: they use the player's real data folder.
- **The pass in the real window: `npm run pass`,** about 9 minutes, or some blocks with `npm run pass -- -Block update,screens,counting,idle`. Only on the owner's go, given for a moment away from the PC: an idle PC is not a go. It needs `npm run app:setup:test`, `npm run pass:tools` and the test setups of 0.1.0 and 0.2.0 in `.validation/setups` (built from 088b122 and c1503af, see the header of `pass.ps1`). It refuses to start while the installed Playprint runs (the owner quits it, the pass never does), when someone seems to play or used the PC in the last two minutes, and stops by itself when someone comes back (`scripts/guard.cs`), even while it was still looking at the PC. One at a time: they share a lock. A page that stops answering is reported after 20 seconds, with the state of the app in `blocage-<time>` (`scripts/pass/evidence.ps1`).
  - Before: `npm run pass -- -Check` lists everything that is against a start and writes nothing.
  - To stop it: move the mouse, or close its terminal. Windows then ends every program it started.
  - After a pass that was killed: `npm run pass -- -Clean`, in the workspace it was started from. It removes the folders of its passes, captures included, and what they made elsewhere. It names what it leaves because nothing proves that a pass made it: that is for the owner to look at.
  - Each pass has its own new folder in `.validation/pass`, with its report, its captures and all it makes, except the data folder and two registry keys of the test identity. It only starts if those names are free, and removes them at its end. Nothing else is deleted before `-Clean`.
  - `-- -Block covers` asks Steam for two pictures: the only block that uses the Internet, never part of the default pass.
  - **An update from the app itself: `npm run update:try`,** only started by the owner, in front of the screen: they click, the script never does (`scripts/pass/try.ps1`). Three things: offered, refused during a game, then the real one. The owner says what they see, the script only states what it reads for certain, and the end is "Réussi", "Raté" or "Pas concluant" (`Get-Verdict`): a moment that was missed, an error of the script or a stop is never "Raté", which needs the proof that the update was tried and did wrong. An N always prevents "Réussi". Same folder, marks and cleaning as a pass. Ctrl+C, a game, a full screen and the installed Playprint stop it at any moment: `scripts/pass/desk.cs`, on the thread of the guard. It needs `npm run update:build` (test setups 9.0.0 and 9.1.0, from this very commit, nothing modified: any later commit asks for new ones) and `npm run pass:tools`, port 1431 free and a terminal that is not an administrator's. The app alone gives the setup its options (`/WAITED=` and the others): a script never does.
  - **The pages of the installer: `npm run setup:pages`,** only started by the owner, who clicks (`scripts/pass/pages.ps1`): an installation, one over an older version, an uninstallation, with the two setups of `update:build`. It knows a page by its controls, keeps a picture of that window alone, and leaves only the pictures and the report. The guards, stops and cleaning of the try. What it could not see for certain is "PAS VU" (`Add-Unseen`), never a failure nor a success. A doubt about the folder is a "NOTE" with both values, and never stops it: the setup refuses another folder by itself. Only what protects something, or a part without which the next one has nothing to show, ends it. Its one message to a window unticks "Ouvrir" on the last page.
  - **What the script reads of a real page: `npm run pages:probe`** (`scripts/pass/test-real.ps1`, 30 seconds). It may run at any time: the pages are Tauri's own script with sections that write nothing (`release/pages.mjs`), on a Windows desktop that nobody sees and that is never switched to (`scripts/pass/hidden.cs`). Run it after a change of `pages.ps1`, of the installer or of Tauri, after any build of the test setups. `-- -Keep <folder>` keeps the pictures, `-- -Record` writes `real-pages.json`, which `test-pages.ps1` simulates. It opens no message: Windows plays a sound with each. Its programs name no key of this PC, whatever they include, but the three that NSIS itself reads: `buildPages` looks at what was compiled and refuses any other.
  - A test setup refuses by itself, before any write, any folder but the one of its pass: `REFUSE_OUTSIDE_PASS` in `hooks.nsh` wants `PLAYPRINT_TEST_FOLDER`, set by `Reset-Test` and handed on by the app to its update, an ordinary folder that is already there, and the whole mark beside. Its uninstaller does nothing when a setup starts it (`REFUSE_INSIDE_SETUP`): it would take the mark of the key. Started by hand, it does nothing. Never in the real setup: `release/look.mjs` and `words.test.mjs` check it. Never clean a folder that the owner typed.
  - What a pass makes outside of its folder goes through `Add-Place` and `Clear-Made` (`scripts/pass/place.ps1`), which put and read its mark. Never delete a place by its name, never change the attributes of a file.
  - A program or a window is only captured, focused or stopped through `Own` (`Own.Named`, `Own.Holds`): one that is not of this pass stops it.
  - Every program and setup starts through `Start-Own`: nothing starts after a stop.
  - No window from outside of the pass is ever brought forward: `Own.Bring` is the only place that does it, and asks whose it is. Windows gives the foreground back by itself.
  - No block writes a startup entry or a shortcut: a setup is started with `/NS`, and the entry is only compared.
  - What `-Check` can reach may not write: `scripts/pass/test.ps1` follows the calls. All these tests: `npm run test:pass`, in invented folders and keys. None may take the foreground, even with a protection removed.
  - The pass never moves the mouse nor presses a key: any input is a person, and stops it. Every wait goes through `Guard.Rest`. Only the two older validations below use the real mouse (`scripts/tray.ps1`).
  - The steps inside the page are rehearsed without the app, in a browser without a window: `npm run pass:rehearse`. Run it after a change of a selector used in `scripts/pass`.
- Older, longer validations, one subject each. Validation on real Windows (takes the foreground, mouse and clipboard for about a minute): `npm run app:build:test`, `cargo build --release -p playprint-test-window`, then `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/validate-windows.ps1`. Screenshots go to `.validation/`. Never start one of these scripts while the owner is playing, even after minutes without input: check that no game is running first.
- Same, for pause, lock, sleep, crash and associations: `scripts/validate-tracking.ps1 -Scenario pause`, then `system`, `crash` and `games`, one at a time. Lock and sleep are messages sent to the test build's own hidden window: report them as simulated. Shared helpers are in `scripts/harness.ps1`. `Initialize-Test` refuses to start when a folder that the script makes, then removes, is already there.
- Same, for the detection, with invented stores: `scripts/validate-detection.ps1 -Scenario stores`, then `open`. The scripts start the test build with `PLAYPRINT_TEST_STORES`, a folder of invented stores: only the `.test` identity reads it. With it, nothing is asked of the network, except the pictures of the AppIDs in `PLAYPRINT_TEST_DOWNLOADS`, ten requests at most. Without it, the test build finds no store and no cover, however it is opened, unless a developer sets `PLAYPRINT_TEST_REAL=1`. Its startup entry is always kept in memory, never written in Windows. All this is `src-tauri/src/reach.rs`.
- Setup: `scripts/validate-setup.ps1`, launched the same way. It refuses to run where Playprint is installed or has data.
- Use at rest: `scripts/measure-idle.ps1`, launched the same way (10 minutes).

## Definition of done

- `npm run check` passes.
- Runtime review needed when: anything a user sees changes, or the tracking engine changes.
- Coder quick check is enough when: docs only.

## Branches and commits

- Integration branch: `dev`. Release branch: `main`, updated only on the owner's explicit go, each time.
- Task branches: start from `dev`, one branch per task.
- Merge style: merge commits, no squash or rebase on shared branches.
- Commit messages: English, short, imperative; no mention of Claude, Anthropic, Codex or Co-Authored-By.

## Project rules

### Privacy and safety

- Local data only: no account, server, telemetry or remote collection. The app works offline once installed.
- Two kinds of network requests are allowed, and no other: covers and updates. The updates are asked of this repository's releases on GitHub (`src-tauri/src/update/`), always the same address, with nothing about the player, their games or their version. By itself only when `update_check` is `1` (absent means that the player was not told yet), and never before the tracking was activated once or "Vérifier maintenant" got an answer. Nothing is downloaded or installed without a click.
- The signing key: only its public half is in the repository. Never print, copy or commit the private one or its password. A local or insecure address stays in `tauri.test.conf.json`, whose public key is never the real one.
- A setup that leaves this PC holds no path of it: `npm run app:release` refuses it, and any other one goes through `npm run setup:check -- <setup>`.
- The other requests fetch a cover from Steam (`covers/online.rs`), and only when downloading is allowed (a preference, on by default) and the player has confirmed that game: kept in the first launch, file chosen by hand, or a session that counts. A detected game is not confirmed, an ignored one no longer is. The question is read again before each request and before a result is kept (`Gallery::look`); a command that can take a permission away or change a title also calls `covers::permission_changed`. The engine itself defaults both to no (`Consent`): the shell gives them. Only Steam's public image and title search addresses, over HTTPS, redirections kept on Steam's hosts. A request carries the AppID or the game's title and nothing else: no cookie, identifier or account. Never for an unknown application. No key, no other service. Automated tests use a fake network.
- Game images are never committed: tests make their own.
- The app publishes nothing, to Discord or anywhere else. The player shares images themselves.
- Nothing is observed before the player activates the tracking: `tick` in `tracker.rs` returns before any look. Not activated is never shown as a pause.
- Never write a startup entry in a test or a script: `startup.rs` has a replaceable `Entries`. Windows' own "off" is never overridden.
- No injection into games, no driver, no memory reading, no screen capture, no keyboard or mouse input collection. Never bypass game protection.
- Never store or log unknown applications or window titles. The list of open windows is read on demand, for the screen only.
- Store files are read only, at start and on demand. Never list a whole drive. Every path found in them goes through `Place::of` (`sources/place.rs`) before anything touches the disk: a network location is never opened. Under a store's cache, links are not followed.
- Test fixtures use invented game libraries, never a copy of a real one.
- A shared card carries no file path, Windows identifier or precise connection time.
- An image is copied or saved only on a click, never by a test: the clipboard is behind `Board` (`src-tauri/src/clipboard.rs`). One that is being made when the card changes is dropped, in the page (`share/maker.ts`) and in Rust (`Images`): what was just hidden must not leave. Look at the cancellation again after every wait, right before a write. The page says that nothing left only when Rust confirmed it.
- An image that is being saved is a `Draft` (`vault/draft.rs`): nobody else can open it, and Windows deletes it if Playprint is killed, except right before the renaming or on a disk that cannot mark it. The last look at the cancellation is after that mark is cleared. Clean up through the open file, never by its name. One save writes at a time (`Images`). A file is replaced only if the player agreed to that very name.
- `cover:` pictures can be read by the page of the app only: `may_read` in `src-tauri/src/covers.rs`. Never answer `*`.
- This repository is public: never commit secrets, personal data or paths from a developer's machine.

### Architecture

- The tracking engine is independent of the window (tracking continues while it is hidden) and is testable with a simulated clock and simulated observations. No critical loop runs in the web page.
- One single calculation feeds every total: overview, Rewind and export. It is `report_between` in `report.rs`; `stats.rs` cuts it into the figures of a period. `src/preview/history.ts` only imitates its shape.
- What is shared comes from `share.rs`: hidden games leave before any addition, then `period_stats` and `report_between` do the sums. The rule of the shares is `shares` in `stats.rs`, over the whole ranking, for Aperçu too: never above 100 % together, equal times equal. The date it takes is `Store::tracking_since_without` the hidden games. `src/preview/figures.ts` only imitates it.
- The figures of an open card are one reading kept by the tracker (`open_card`): they only move when the player asks. Each opening has a number, and figures are asked for that opening. Games are hidden for every card in the column `games.hidden`, the other choices are preferences (`CardChoice`). A write that fails keeps the choice on the screen and says so.
- The card is drawn on a canvas by `drawCard.ts`, for the screen and for the file. Its words are in `share/words.ts`, its colours are the roles `--card-*`, its cases in `src/preview/cards.ts`: `drawing.test.ts` checks margins, overlaps and crossing lines on every one of them, so a new case is a new test.
- How the lines of the empreinte are shared between games is `share/lines.ts`, where they go is `share/shape.ts`. Both only depend on the figures: no randomness, no date. At the middle of a zone, its size and colour come from its own hours only: what is smoothed is between two middles.
- The Rewind reads all its years once, at one instant (`rewind` in `tracker.rs`): nothing moves while it plays. It counts the games hidden from the cards, as Aperçu does, and its last view says so.
- While the Rewind fills the window (`onPlaying`), the strip of the updates is not there and says nothing: it is found again on leaving, and takes no click at first, since its buttons come right under those of the Rewind.
- What moves in the Rewind goes through `Run` (`rewind/run.ts`): from 0 to 1 once, over at once in a hidden window or with reduced motion, and nothing is asked of the screen afterwards. Everything there is drawn by `paintScene` in `rewind/scene.ts`, which gives up some sharpness only while it moves. On the last view it is out of sight: `Scene.leave`, then nothing is computed nor painted until it is back. A year after today (the clock went back) is not in it: the page says so with `totalMs`.
- Colours only come from the roles in `src/styles/tokens.css`, light and dark on the same line. `src/contrast.test.ts` checks every pair: add a pair there with every new use.
- Values that exist twice must change together: `--canvas` and `src-tauri/src/window.rs`; the size of the window buttons in `shell.css` and `src-tauri/src/snap.rs`.
- What is written on a picture is on a solid colour or on a veil of `tokens.css` (`--veil-*`), computed against white and black in `src/contrast.test.ts`.
- Covers are cropped from their top edge, so that a printed title is whole or out of sight. Only `Cover.tsx` shows a picture, and it falls back to the initials.
- Alt alone never reaches Windows (`src-tauri/src/alt.rs`): it would open a window menu that is not there, and the page would stop answering until the next key.
- Digits of one width (`tabular-nums`) only where they change or stand in columns, listed in `base.css`, and said again after a `font:` shorthand, which resets them. Inter then also widens the hyphen.
- The timer comes from Rust (`session-time`, each second, only while the window is seen) and is what stopping now would save (`live_at`). The page never counts.
- Icons come from Appica, imported one by one in `src/icons.tsx`: filled for what is selected or running, outline elsewhere.

### Data and reporting

- Test and demo data stay isolated from the real database. The sample files `semaine.json` and `annee.json` overlap: use one at a time, never add them together.
- Task reports separate what was validated on real Windows from what was only simulated.

### Owner's files

- `design/` and `elyx.json` are the owner's design files. Never commit them without asking the owner.

### Owner's decisions

- The installer stays unsigned: no paid code signing.
- MIT licence (`LICENSE`), signed "Zettael": the author and copyright holder is written that way, never with a real name.
- What is compiled in keeps its licence. `public/licences/Third-party-notices.txt` was written from the packages' own licence files: a new or updated shipped dependency needs its notice there, and `release/notices.test.mjs` fails until it is listed.

## Docs

- Product reference: the Playprint MVP brief (`Playprint-MVP.md`, in French). It is not stored in this repository.
- Specs go in `docs/specs`, plans in `docs/plans`.
- `README.md` is the page of players: in French, with "tu", in plain words, no lot nor developer's term. Change it when something that they see changes; what it says of the network says the same as `src/settings/leaves.ts`. Technical detail goes to `docs/DEVELOPMENT.md`, which also says how to take the pictures of `docs/images` again.
- Counting rules live in `crates/playprint-core/src/engine.rs`, the 30 s rule in `report.rs`. Reasons not to observe (pause, lock, sleep) live in `tracker.rs`.
- Which file stands for which game is decided in `rules.rs` only, ignored games first. The readers in `sources/` only say what is installed, each on its own.
- A program of Steam, Battle.net or Epic Games stands for no game, whoever chose it: `LAUNCHER_PROGRAMS` in `rules.rs` is the only list, read by program and never by title. `Rules::find` answers nothing for it (no time, never in the way of an update), `GameFile::check` refuses it, the open windows leave it out. An earlier entry keeps its hours (`GameState::Launcher`). A generic file name also needs the launcher's own folder, so that a game is never taken for one. So `launcher_of` is asked with every spelling of a program (`keys_for`): a link or a short path may hide that folder. For a file the player chose, the answer comes from the keys kept when it was chosen (`Rules::launchers`), for counting, update and screens alike, without asking the disk.
- `src-tauri/src/covers.rs` owns the covers engine on a thread of its own, never the tracking one: `Covers::fetch` may wait for the network. The page gets pictures from `cover:` addresses (`<game>-<cover or wide>-<version>`), never a path. The rules are at the top of `covers/mod.rs`.
- A file the player chooses is checked in `chosen.rs`, outside the tracking thread, with a time limit. `add_game` and `change_file` only take a checked `GameFile`.
- The first launch and the consent are rows of `preferences`, written only when a database is created: without them, Playprint was already in use and tracks as before. `Store::keep_games` and `finish_first_launch` record a step whole or not at all.
- `src-tauri/src/startup.rs` opens Playprint with Windows (`--hidden`). `installer/hooks.nsh` keeps the entry through an update; the uninstaller removes it.
- What Réglages says about the network is `src/settings/leaves.ts`, compared with the code by its test: change them together.
- The behaviour of the screens is tested in `src/app.test.tsx`: the real `App` in `jsdom`, over a mocked Rust. What a browser must lay out or paint is checked in the preview.
- The history of a game is `history.rs`. Deleting a session is `Store::delete_session`, one transaction, never the running one.
- What the database refuses waits in the memory of the tracker, and nowhere else: the plan of lot 5 says why there is no file for it. Rules to keep:
  - Hours and pause are written in one transaction (`Store::apply_with_pause`), and what was written never goes back to what waits. `Tracker::leave` tries the end on a copy: a refused "Quitter" changes nothing.
  - Every way to close goes through `src-tauri/src/closing.rs`, except the update, which `hold` refuses while something waits. Each button that closes tries again. Only `quit_anyway` loses hours, for the question on the screen only (`number`), and no more than what the page showed, to the second. Whether the player still wants it is read and decided with the tracker in hand (`try_once`), under the lock that `keep_open` takes: never look at it before. In the page, a new question takes the focus back to the safe button: only a fresh press accepts.
  - `closing::end`, for the end of the Windows session or a setup, never shows anything and never lasts more than 3 s, whatever is held: Windows gives 5.
  - Whatever copies the data, or drops a tracker, looks at `waiting_ms` first: a backup, a restore or a recovery that would miss hours is refused and says so. Only an erasure takes them.
  - The player never reads SQLite's own words: `reason` in `store.rs`.
- A detected title and its game record are linked in `store.rs` (`apply_titles`): a refresh never renames, duplicates, resets or un-ignores a game.
- Backup, restore and erase are `vault/` (the file in `file.rs`, its checks in `check.rs`), driven by `src-tauri/src/data.rs`, which lets one of them run at a time. Rules to keep:
  - A backup is untrusted: only our own copy of it is read, and nothing changes before every check has passed. No path in it is ever opened or written.
  - A restore is one transaction in the live database (`replace_with` in `store.rs`), the pictures being ready before in a new folder named by the preference `covers_folder`. What stays of this PC is `OF_THIS_PC`. It never activates the tracking.
  - What a real backup can hold is what `engine.rs` can write, whatever the clock of Windows does: see the comment of `WRONG_TIME` in `check.rs`, and change it with `MAX_GAP_MS` or `OBSERVE_EVERY_MS`. Never refuse a date for being in the future, or two segments for overlapping or being the same.
  - Data that cannot be read is moved to `unreadable/<date>`, never deleted. `ready.db` there means that the change is decided, and `Vault::open` finishes it at start: always open the data through it.
  - Only data that is certainly broken is moved (`is_broken`): never on a lock, a refusal, a disk error or an unknown version, and it is looked at again just before.
  - A link in the data folder is never entered to delete or to write a copy: go through `listed` and `own_folder`.
  - A player's picture that cannot be read is an error (`player_picture`), never left out: the original is deleted after a restore.
  - A replacement is exclusive: whatever writes goes through the gate (`src-tauri/src/gate.rs`, lock order at its top). `Tracking::change` for what starts now, `same` or `with_same` for what waited for a drive, a cache or a server, which always stays outside: it may never answer. `Covers::find` holds nothing and writes nothing, `publish` enters. `follow` is for the tracker's own work only. Add each new write to "Who writes" in the plan of lot 4A.
  - An erasure writes `erase.pending` first, then only goes forward. It is finished at start, before any data is opened.
  - A new table goes in `TABLES` of `store.rs`, else a restore would leave it out. A new file or folder of the data folder must be known by the erasure.
- The installer is Tauri's template, never a copy of it: images and words in `tauri.conf.json`, steps in `hooks.nsh`. Rules to keep:
  - What we rely on inside the template is listed in `release/template.mjs`, whose test fails when a new Tauri changes it: read `docs/RELEASING.md` before changing that list. Every other part of it has its print in `release/template-known.mjs`.
  - Before the first page, `RefuseFolderOfOthers` refuses first, then chooses the words and the images, which only go to the temporary folder of the setup.
  - "Installer par-dessus" is only checked for an older version. "Effacer" never is.
  - A new sentence goes in `French.nsh`, says "tu", and has its box in `release/words.test.mjs`. No `SetFont`: with Segoe UI the box that erases touches the folder.
  - The images are drawn by `node release/images.mjs`: never edit them by hand.
  - After "Annuler" on an update, the button that takes its place is held for 0.7 s (`src/ui/useHeldAfter.ts`).
- Updates are `src-tauri/src/update/`: `mod.rs` decides (no Tauri, no network), `github.rs` asks, downloads and verifies, `shell.rs` links them to the app. The plan of lot 4B has the decisions. Rules to keep:
  - Never announced by Windows, never during a game: `Tracker::running_game` also knows a game left behind other windows. `Tracker::open_game` looks at all the programs, only for a click and right before the setup starts: never by itself.
  - The setup is started from `held.rs`, never by its path once let go. `latest.json` is asked by `github.rs`, which limits its size.
  - `replace_app` in `data.rs` is the only way to install: the data copied while the tracking goes on, then, gate closed and for a moment only, same data, no game, session ended, no game again. Coming back from it means that nothing changed. An image counts from the moment Rust receives it (`Images::ask`) until its answer: it ends before (`Images::still`), or the update is refused: anything new that writes outside the data folder needs the same. Never hold the tracking while waiting for the setup, a copy or a write that can be done outside: after two seconds, `Running::authorize` refuses.
  - The setup is started without this start's arguments: `--hidden` would hide the window.
  - Playprint closes only once it authorized a setup that is ready (`held.rs`, `ASK_PLAYPRINT` in the hooks). Taking `decision` is the only point of decision, for both sides: never add another one. Before it, the setup writes nothing and refuses with an exit code of `github.rs`, not even a folder: our section stays before Tauri's. Dropping `Running` ends it with all that it started. After it, the setup waits for the end of Playprint before it writes, and a failure opens Playprint again. `END_LIMIT` stays far below `CLOSING_MS`.
  - A failed installation is only said when the setup said it (`--not-installed`). The mark alone is a leftover: `settle_update` puts it away quietly.
  - What waited for GitHub is for the data it began with: `Host::data` before the wait, `with_same` after. A new way to replace the data calls `Updates::forget` with the gate closed.
  - A list of programs that Windows does not give (`CannotTell`) is never "no game".
  - The two identities never share a folder: `REFUSE_FOLDER_OF_OTHERS` in the hooks. `release/installer.test.mjs` compiles these steps with Tauri's NSIS and runs them on invented folders, never a setup.
  - `installer/hooks.nsh` keeps the old program until the new one has started, opens it again after a failure, and never runs a program that may be broken. `release/hooks.test.mjs` runs its steps on an invented disk: teach it each new instruction.
  - `update_check`, `update_checked` and `update_installing` belong to this PC: a restore keeps them.
- Database changes: add an entry to `MIGRATIONS` in `store.rs`, never edit a released one. `tests/data/lot-1.db`, `lot-2a.db`, `lot-2b.db`, `lot-2b-empty.db` and `lot-3c.db` were created by the code of those lots, and the folder `0.3.0/` by the code of the installed 0.3.0 (`tests/from_0_3_0.rs`): never regenerate them.
