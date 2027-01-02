# Lot 3E: the pass in the real window. Implementation plan

> Executed inline (`superpowers:executing-plans`), task by task.

**Goal:** one command checks the real app, with the test identity, in ten minutes or less, stops as soon as someone touches the PC, and leaves nothing behind. Raphaël gets one document and one setup.

**Architecture:** `scripts/pass.ps1` runs blocks one after the other over the helpers that already exist (`harness.ps1`, `page.mjs`). A guard written in C# watches the PC on a thread of its own, in the same process, so a script that waits cannot delay it. Every process the pass starts belongs to a Windows job: stopping is closing the job's processes, never searching by name, and Windows closes them too if the script itself is killed.

**Spec:** the Chief's brief for lot 3E, not stored here.

## Global constraints

- This step runs no app, no setup, no uninstaller and opens no window. Only the guard's tests, the read-only refusals and a rehearsal in a browser without a window are run.
- Ten minutes or less. Order: update and hours, screens, counting, window, rest.
- Only names of the test identity (`Playprint Test`, `fr.playprint.desktop.test`) are ever written or deleted.
- Never: display settings, Windows theme, lock, sleep, clipboard, the content of the player's data.
- Invented titles only. At most ten requests, for AppIDs 49520 and 1055540.

## Decisions

| Subject | Decision |
| --- | --- |
| Knowing that someone is there | `GetLastInputInfo`: a time, never which key. The pass's own clicks move it too, so they all go through `Guard.Do`, which first checks that nobody else moved it, then notes the new time. Any other change is a person. |
| What stopping does | On the guard's thread: release every button and key it holds, hide then end the job's processes, give the foreground back. The script then finds the stop at its next step and tidies up. A silent setup has no window: it is left to finish, then uninstalled, rather than cut in the middle. |
| Script killed | The job ends its processes. The names of the test identity are enough to say that what remains is ours: `-Clean` removes it, and the pass refuses to start until then. A named lock, freed by Windows with the process, keeps two passes or cleanings apart. |
| Someone is playing | `examples/playing.rs` compares the open windows with the installed games found by the detection, and says one word: no name leaves it. Full screen windows are looked for on every screen. |
| The downloaded cover | Invented stores have no network. `PLAYPRINT_TEST_DOWNLOADS=49520,1055540` lets the test identity, with invented stores, ask for the pictures of these games only, ten requests at most. The limit is in Rust, tested. |
| Data | `examples/invented.rs` writes stores, pictures it draws itself and a database whose dates follow today. The update uses `lot-2b.db`, written by the 0.2.0 code. |
| First paint | The window's own pixels, frame after frame from its first appearance: their average brightness must stay on the side of the theme. |
| Old setups | 0.2.0 is built in a temporary copy of c1503af. |

## Review focus

1. Someone moves the mouse during a click or a drag of the pass: seen, and the button is released.
2. The stop comes while a setup runs: nothing installed remains.
3. The script window is closed in the middle: next start refuses and says to run `-Clean`, which works whatever the step.
4. Something of the test identity was already there: refused, untouched. Same while the installed Playprint runs: only the player quits it, so that any change of what it owns is a failure.
5. A folder to delete is a link, or its base path is empty: the link alone goes, or nothing.

## Tasks

### 1. A 0.2.0 database without any session
`tests/data/lot-2b-empty.db` and `lot-2b.db`, written by the code of c1503af. Test in `migration.rs`: `a_database_of_0_2_0_without_a_session_is_not_a_new_player`: `first_launch` none, active, not paused, a minute of a game counts 60 s. `lot-2b.db` opens with the same rows, names, ignored game and totals.

### 2. The few downloads of a validation
`src-tauri/src/covers.rs`: `struct Few { network, apps, left }` implements `Transport`. Tests: another AppID, the title search and the eleventh request are refused without reaching the network.

### 3. Invented data and "is someone playing"
`examples/invented.rs <folder>`: `playprint.db` and `magasins`. `examples/playing.rs`: `nobody`, `game`, `launcher` or `unknown`. Both run now.

### 4. The guard
`scripts/guard.cs`: `Guard` (`Start`, `Do`, `Check`, `Stop`), `Own` (job, foreground). `scripts/windows.cs`: `Win`, moved out of `harness.ps1`, every input through `Guard.Do`; `Sight` for full screens and the first paint. `scripts/pass/test.ps1`, part of `npm test`, with simulated inputs and real processes without a window: stop in less than 2 s while the script waits, own inputs do not stop, an input between two own ones does, silent setup spared, every refusal, state comparison, cleaning in invented places, every script parses.

### 5. The pass
`scripts/pass.ps1` (`-Block`, `-Check`, `-Clean`), `scripts/pass/place.ps1` (state of the player's installation, lock, cleaning), then one file per block: `update.ps1`, `screens.ps1`, `counting.ps1`, `window.ps1`, `idle.ps1`. The steps inside the page are in `scripts/pass/page.ps1`, so that `scripts/pass/rehearse.ps1` can run them on the preview page in a browser without a window.

### 6. Builds and documents
`docs/lot-3-verification.md` replaces 3a, 3c and 3d. README, AGENTS.md. Setups: 0.2.0 test, 0.3.0 test, 0.3.0 real, with path, size and SHA-256. `npm run check`.

## What stays for Raphaël

The snap layouts panel, the look of the notification icons, 150 %, his own covers, a real game, the real list "Démarrage" of Windows, a real restart.
