# Lot 4F: a safe real try of the update. Implementation plan

> Executed inline (`superpowers:executing-plans`), task by task.

**Goal:** the update from the app can be tried for real, with the test identity, without any effect on the installed Playprint and without leaving anything behind, even killed in the middle.

**The update itself is tried by the owner, in front of the screen** (decided after the first review): `npm run update:try` prepares, guides and compares, and never clicks. It uses the folder, the marks and the cleaning below.

**Architecture:** the pass stays what it is (`docs/plans/2026-12-31-lot-3e-real-window-pass.md`). What changes: each pass lives in a new folder of its own and deletes almost nothing; the few places that must be elsewhere carry its mark; processes and windows are recognised by the job and their path; the guard watches from the first look until our programs are closed; the setups are tied to a commit and a digest.

**Spec:** the Chief's brief for lot 4F, corrected by the first review (less machinery, not more), not stored here.

## What this protects against

Accidents: a crash, a kill, someone who comes back, something left by an earlier pass, a second pass, another program that happens to be there.

Not a program that works against us between two instructions. No defence is written for: a place replaced by a junction or a twin between a check and the next line, a process number given again within milliseconds, another program that takes our port in the middle of a pass.

## Global constraints

- Nothing is run for real in this step: no app, no setup, no script of `scripts/` except `scripts/pass/test.ps1`, which is part of `npm run check` and opens no window.
- Neither `src/` nor `installer/hooks.nsh` change. In `src-tauri/src`, only what the test identity may reach (`reach.rs`), since the second review: nothing changes for the real build.
- No earlier protection is weaker. Invented names only.
- The options of the handover to the setup (`/WAITED=`, `/DECISION=`, `/ENDING=`) are given by the app alone, never by a script.

## Decisions

| Subject | Decision |
| --- | --- |
| Folder of a pass | `.validation/pass/<date>-<8 random digits>`, new each time. Everything that can live there does: report, captures, invented stores, `TEMP`, the profile of WebView (`WEBVIEW2_USER_DATA_FOLDER`), and the installed test program (`/D=`). Nothing in it is emptied nor used again: a second installation gets another folder. |
| Outside of it | Three places, where Windows or the app decides: the data folder of the test identity, its uninstall entry and its setup memory. Made only if every name of the test identity is free, otherwise the pass refuses to start and names what is there. |
| Mark | A small text in each place: which pass, which place, compared to the letter. The mark of the folder of the pass is its journal. A place that has another mark, or none, is not ours: it stays and is named. One that cannot be read is not absent: the journal stays, and `-Clean` can be run again. |
| Deleting | The normal end removes the three places, one by one, and nothing else. `-Clean` alone removes the folders of the passes of this workspace, captures included, once their three places are settled. The mark goes last. Links are not entered and no attribute is changed: a file may have another name elsewhere. |
| Shortcuts | None: every setup is started with `/NS`, and an update makes none. |
| Startup entry | Never written, by any block. The block `update` starts the program with `--hidden` itself. In the test identity the setting of the app is kept in memory: a click during the try leaves nothing in Windows. |
| Foreground | Only a window of the pass is brought forward. Nothing is given back by hand: Windows does it. |
| Network | The default pass is offline. `webviewInstallMode: skip` in the test configuration, refusal without WebView, `NO_PROXY` for this PC, inherited `PLAYPRINT_*`, `WEBVIEW2_*` and proxy variables cleared, a proxy that does not exist for the page. The two covers asked of Steam are the block `covers`, never by default. The page that is driven must be the one of the app, on 127.0.0.1, without a redirection. |
| Processes and windows | Each capture, focus and stop first asks whose the window or the program is: in the job and at an expected path, or the pass stops. |
| Clicks and keys | None: the block `window` is gone, and its gestures are a short list for the owner in `docs/lot-4b-verification.md`. The older `validate-windows.ps1` and `validate-tracking.ps1` keep the real mouse for the notification icon, in `scripts/tray.ps1`, which the pass never loads. |
| Someone who comes back | The watch begins before the first look. The pass sends no input, so any input is a person. Every program and setup starts through `Guard.Run`, which refuses after a stop. |
| The try | `pass.ps1 -Try`: the same obstacles, folder and end. Three steps: offered, refused during a game, the real update. Each is said, awaited in the state of the app, then confirmed by the owner with Enter or N. |
| Who stops it | `TryDesk` instead of the watch of the mouse, on the same thread: Ctrl+C, read as a key so that everything is tidied up, a game, a full screen, the installed Playprint, or no answer for four seconds. Looked at before the folder is made, before each start and during each wait. The terminal gets its setting back in a `finally`. |
| Who judges | The owner says what they see. The script states what it reads for certain, and each line says which. "Raté": one of them contradicts what was expected, with the proof that the update was tried at that step (our server was asked, or the app refused), and the try ends there. N without that proof is "Pas concluant". "Pas concluant": the script could not see, broke, or was stopped. After the update only the end counts: the old program is gone, one Playprint Test runs, in 9.1.0, and every session of the history is the same. |
| Forged file, setup that dies | Left to the tests of the app (`update/github/tests.rs`, `update/held/tests.rs`): no server nor program is made for them any more. |
| Setups | `essai.json`: the commit and the SHA-256 of each file, the generated scripts `9.0.0.nsi` and `9.1.0.nsi` included. Checked before the start and right before the installation. |
| `-Check` | Lists every reason, a damaged journal included, and creates nothing. Refused together with `-Clean`. |

## What remains

- The try is only simulated: an invented app, player and server (`scripts/pass/test-try.ps1`). A download that is cut, slow or absent stays with `npm run update:serve`.
- Killed between a place and its mark, the pass leaves an empty folder or key without a mark: named, never removed.
- `-Clean` only knows this workspace. A place made from another one is named, and is cleaned from there.

## Review focus

1. Killed between two steps: `-Clean` removes what is marked and names the rest.
2. Someone moves the mouse while the PC is being looked at: nothing starts afterwards.
3. Another program with the name of the test version: stops the pass, and still runs afterwards.
4. A file that is open or a mark that cannot be read: the journal stays, and `-Clean` works later.

## Tasks

Each one: test first in the named file, seen failing, then the code, then a commit.

### 1. Guard and processes
`scripts/guard.cs`: `Guard.Start(IDesk, int)`, `Guard.Run(Func<object>)`, `Guard.Halt(string)`, `Own.Places`, `Own.Named(string) : int[]`, `Own.Holds(IntPtr) : bool`. `scripts/windows.cs`: `Focus`, `Picture` ask `Own.Holds`. Tests in `scripts/pass/test.ps1` with harmless programs without a window. None may disturb anyone even if a protection is missing: that `Focus` asks first is read, not tried.

### 2. Marks and cleaning
`scripts/pass/place.ps1`: `New-Pass`, `Add-Place`, `Get-State`, `Clear-Made`, `Get-Taken`, `Get-Damaged`, `Invoke-Clean`. Tests in `scripts/pass/test-places.ps1` on invented folders and keys: every state a kill can leave, real children killed at any moment, each other mark, names that look alike, a file kept open, a mark that cannot be read, a hard link, a junction.

### 3. The pass and its blocks
`scripts/pass.ps1`, `harness.ps1`, `setup.ps1`, `pass/*.ps1`: order of the start, `Get-Obstacles`, environment, folder of the pass, no startup entry, `/NS`. Tests: environment, every reason listed, `-Check` cannot reach a write, no script writes a startup entry.

### 4. Setups
`src-tauri/tauri.test.conf.json` (`skip`), `release/try-setups.mjs` (`sealTry(folder, commit)`, `scriptProblems(text, version)`) used by `release/try.mjs`, read by `Get-SourceRefusal`. Tests in `release/try.test.mjs` and `test.ps1`: another commit, a changed file, a missing file, a script that would download WebView.

### 5. Documents
`AGENTS.md`, `docs/RELEASING.md`: run, stop, clean. Full `npm run check`.

### 6. The try with the owner
`scripts/pass/try.ps1`, `npm run update:try`, over the handover of 4B now in `dev`. Tests in `scripts/pass/test-try.ps1`: from the first line to the last with an invented app, player and server, a stop at each point of the course, each answer of the player, each fact that contradicts the update, what could not be seen, and nothing that clicks. The setups are built from the last commit: any later one asks for new ones.
