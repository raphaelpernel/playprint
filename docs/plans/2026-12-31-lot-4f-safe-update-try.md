# Lot 4F: a safe real try of the update. Implementation plan

> Executed inline (`superpowers:executing-plans`), task by task.

**Goal:** the update from the app can be tried for real, with the test identity, without any effect on the installed Playprint and without leaving anything behind, even killed in the middle.

**Architecture:** the pass stays what it is (`docs/plans/2026-12-31-lot-3e-real-window-pass.md`). What changes: a place exists only once it carries the mark of this pass, and is only deleted with that mark; processes are recognised by the job and their path; the guard starts from the input read first; the setups are tied to a commit and a digest.

**Spec:** the Chief's brief for lot 4F and the review of round 3, not stored here.

## Global constraints

- Nothing is run for real in this step: no app, no setup, no script of `scripts/` except `scripts/pass/test.ps1`, which is part of `npm run check` and opens no window.
- Neither `src-tauri/src`, `src/` nor `installer/hooks.nsh` change.
- No earlier protection is weaker. Invented names only.
- The block `inapp` refuses to start until it is adapted to the new handover of 4B.

## Decisions

| Subject | Decision |
| --- | --- |
| Number of a pass | 32 random hexadecimal digits. The journal is the first thing written: an empty file `%LOCALAPPDATA%\Playprint Test.passage.<number>`, whose name is already whole, then its content (its own path and the work folder). One fixed place, so that `-Clean` works from any workspace. |
| Creating a place | Made beside, as `<place>.<number>`, with its mark (number and exact path) inside, then renamed. Windows renames in one step and refuses a name that is taken: a place never exists without its mark, and one that appears meanwhile is kept. Same for the two registry keys, with `RegRenameKey`. |
| Deleting a place | Only if neither it nor a folder above is a link, and its mark holds this number and this exact path. It is renamed first, then deleted with the mark last: a second kill still leaves something recognisable. An `<place>.<number>` is ours if it holds that mark, or nothing at all. |
| Conflict | Anything else of these names stays as it is, at the normal end and with `-Clean`, and is named. |
| Shortcuts | None: every setup is started with `/NS`, and an update makes none. One of that name is never ours. |
| Startup entry | Never written, by any block. The block `update` starts the program with `--hidden` itself. `inapp` compares an entry that is off. One of that name is never ours. |
| Work | One folder `travail`, marked, for the invented stores and every temporary file: `TEMP` leads there during the whole pass. Each pass has its own dated folder for the report and the captures, so no earlier one has to be deleted. |
| Network | `webviewInstallMode: skip` in the test configuration, refusal without WebView. `NO_PROXY` for this PC, inherited `PLAYPRINT_*`, `WEBVIEW2_*` and proxy variables cleared. The page itself gets a proxy that does not exist. The invented stores are set for the whole pass, never only for one start. |
| Processes | `Own.Named(name, paths)`: every program of that name must belong to the job and be at one of these paths, otherwise `Guard.Halt` stops the pass. The windows that are focused or captured are checked in `Win` itself. |
| Someone who comes back | `Guard.Start(desk, seconds, since)`: `since` is the input read before the first check. There is no other form. |
| Setups | `essai.json`: the commit and the SHA-256 of each file, the generated scripts `9.0.0.nsi` and `9.1.0.nsi` included. Checked before the start and right before the installation. |
| `-Check` | Lists every reason, creates no folder, and asks git without its lock. A test follows every function it can reach and refuses a command that writes. |

## Review focus

1. Killed between two steps of a creation or a deletion: `-Clean` finds and removes all of it.
2. A place that appears while the pass prepares: kept, and nothing of ours is written in it.
3. Someone moves the mouse while the PC is being looked at: refused before the first write.
4. Another program with the name of the test version: stops the pass, and still runs afterwards.
5. A deletion refused because a file is open: the place stays whole with its mark, is listed, and `-Clean` works later.

## Tasks

Each one: test first in the named file, seen failing, then the code, then a commit.

### 1. Guard and processes
`scripts/guard.cs`: `Guard.Start(IDesk, int, uint since)`, `Guard.Halt(string)`, `Own.Active`, `Own.Named(string, string[]) : int[]` (a path that ends with `\` is a folder), `Own.Holds(IntPtr) : bool`; `Own.Close` ends only what is still in the job. `scripts/windows.cs`: `Focus` and `Picture` ask `Own.Holds`. Tests in `scripts/pass/test.ps1` with harmless programs without a window: return before the start, stranger by job, stranger by path, own program accepted, stranger alive after the stop.

### 2. Marks, journal, cleaning
New `scripts/pass/mark.ps1`: `New-Pass`, `Get-Passes`, `Add-Place`, `Test-Mine`, `Get-Mine`, `Clear-Mine`, `Close-Pass`. `scripts/pass/place.ps1`: `Get-Left`, `Get-SpotRefusal`, `Invoke-Clean` over them. Tests on invented folders and keys: every state a kill can leave, a real child killed at any moment, each conflict (no mark, other number, other path, junction, junction above, shortcut, startup line), a file kept open.

### 3. The pass and its blocks
`scripts/pass.ps1`, `harness.ps1`, `setup.ps1`, `pass/*.ps1`: order of the start, `Get-Obstacles`, environment, work folder, dated report, no startup entry, `/NS`. Tests: environment, every reason listed, `-Check` cannot reach a write, no script writes a startup entry.

### 4. Setups
`src-tauri/tauri.test.conf.json` (`skip`), `release/try-setups.mjs` (`sealTry(folder, commit)`, `scriptProblems(text, version)`) used by `release/try.mjs`, read by `Get-SourceRefusal`. Tests in `release/try.test.mjs` and `test.ps1`: another commit, a changed file, a missing file, a script that would download WebView.

### 5. Documents
`AGENTS.md`, `docs/RELEASING.md`: run, stop, clean. Full `npm run check`.

### 6. After the merge of 4B, on the Chief's word
Merge `dev`, adapt the block to the new handover, remove its refusal, build the setups from the final commit.
