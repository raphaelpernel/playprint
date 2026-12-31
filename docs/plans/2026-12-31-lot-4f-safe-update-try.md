# Lot 4F: a safe real try of the update. Implementation plan

> Executed inline (`superpowers:executing-plans`), task by task.

**Goal:** the update from the app can be tried for real, with the test identity, without any effect on the installed Playprint and without leaving anything behind, even killed in the middle.

**Architecture:** the pass stays what it is (`docs/plans/2026-12-31-lot-3e-real-window-pass.md`). What changes: each pass lives in a new folder of its own and deletes almost nothing; the few places that must be elsewhere carry its mark; processes and windows are recognised by the job and their path; the guard watches from the first look to the foreground given back; the setups are tied to a commit and a digest.

**Spec:** the Chief's brief for lot 4F, corrected by the first review (less machinery, not more), not stored here.

## What this protects against

Accidents: a crash, a kill, someone who comes back, something left by an earlier pass, a second pass, another program that happens to be there.

Not a program that works against us between two instructions. No defence is written for: a place replaced by a junction or a twin between a check and the next line, a process number given again within milliseconds, another program that takes our port in the middle of a pass.

## Global constraints

- Nothing is run for real in this step: no app, no setup, no script of `scripts/` except `scripts/pass/test.ps1`, which is part of `npm run check` and opens no window.
- Neither `src-tauri/src`, `src/` nor `installer/hooks.nsh` change.
- No earlier protection is weaker. Invented names only.
- The block `inapp` refuses to start until it is adapted to the new handover of 4B.

## Decisions

| Subject | Decision |
| --- | --- |
| Folder of a pass | `.validation/pass/<date>-<8 random digits>`, new each time. Everything that can live there does: report, captures, invented stores, `TEMP`, the profile of WebView (`WEBVIEW2_USER_DATA_FOLDER`), and the installed test program (`/D=`). Nothing in it is emptied nor used again: a second installation gets another folder. |
| Outside of it | Three places, where Windows or the app decides: the data folder of the test identity, its uninstall entry and its setup memory. Made only if every name of the test identity is free, otherwise the pass refuses to start and names what is there. |
| Mark | A small text in each place: which pass, which place, compared to the letter. The mark of the folder of the pass is its journal. A place that has another mark, or none, is not ours: it stays and is named. One that cannot be read is not absent: the journal stays, and `-Clean` can be run again. |
| Deleting | The normal end removes the three places, one by one, and nothing else. `-Clean` alone removes the folders of the passes of this workspace, captures included, once their three places are settled. The mark goes last. Links are not entered and no attribute is changed: a file may have another name elsewhere. |
| Shortcuts | None: every setup is started with `/NS`, and an update makes none. |
| Startup entry | Never written, by any block. The block `update` starts the program with `--hidden` itself. |
| Network | The default pass is offline. `webviewInstallMode: skip` in the test configuration, refusal without WebView, `NO_PROXY` for this PC, inherited `PLAYPRINT_*`, `WEBVIEW2_*` and proxy variables cleared, a proxy that does not exist for the page. The two covers asked of Steam are the block `covers`, never by default. The page that is driven must be the one of the app, on 127.0.0.1, without a redirection. |
| Processes and windows | Each click, capture, focus and stop first asks whose the window or the program is: in the job and at an expected path, or the pass stops without pressing. No key is sent any more, and the step on the notification icon is gone: that window belongs to Windows. |
| Someone who comes back | The watch begins before the first look. Windows dates an input while it is sent: a later date, even during a gesture of ours, is somebody's. Every program and setup starts through `Guard.Run`, which refuses after a stop. |
| Something held | A click is one call. Only a drag holds the button: a stop releases it, a kill of the script in the middle of one cannot, and the button then stays down for Windows until the next real click. |
| Setups | `essai.json`: the commit and the SHA-256 of each file, the generated scripts `9.0.0.nsi` and `9.1.0.nsi` included. Checked before the start and right before the installation. |
| `-Check` | Lists every reason, a damaged journal included, and creates nothing. Refused together with `-Clean`. |

## What remains

- An input in the same tick of Windows' clock (16 ms) as one of our clicks cannot be told from it: that person is seen at their next move.
- Killed between a place and its mark, the pass leaves an empty folder or key without a mark: named, never removed.
- `-Clean` only knows this workspace. A place made from another one is named, and is cleaned from there.

## Review focus

1. Killed between two steps: `-Clean` removes what is marked and names the rest.
2. Someone moves the mouse while the PC is being looked at, or during one of our clicks: nothing starts afterwards.
3. Another program with the name of the test version: stops the pass, and still runs afterwards.
4. A file that is open or a mark that cannot be read: the journal stays, and `-Clean` works later.

## Tasks

Each one: test first in the named file, seen failing, then the code, then a commit.

### 1. Guard and processes
`scripts/guard.cs`: `Guard.Start(IDesk, int)`, `Guard.Run(Func<object>)`, `Guard.Halt(string)`, `Own.Places`, `Own.Named(string) : int[]`, `Own.Holds(IntPtr) : bool`. `scripts/windows.cs`: `Focus`, `Picture` and every press ask `Own.Holds`. Tests in `scripts/pass/test.ps1` with harmless programs without a window. None may disturb anyone even if a protection is missing: that `Focus` asks first is read, not tried.

### 2. Marks and cleaning
`scripts/pass/place.ps1`: `New-Pass`, `Add-Place`, `Get-State`, `Clear-Made`, `Get-Taken`, `Get-Damaged`, `Invoke-Clean`. Tests in `scripts/pass/test-places.ps1` on invented folders and keys: every state a kill can leave, real children killed at any moment, each other mark, names that look alike, a file kept open, a mark that cannot be read, a hard link, a junction.

### 3. The pass and its blocks
`scripts/pass.ps1`, `harness.ps1`, `setup.ps1`, `pass/*.ps1`: order of the start, `Get-Obstacles`, environment, folder of the pass, no startup entry, `/NS`. Tests: environment, every reason listed, `-Check` cannot reach a write, no script writes a startup entry.

### 4. Setups
`src-tauri/tauri.test.conf.json` (`skip`), `release/try-setups.mjs` (`sealTry(folder, commit)`, `scriptProblems(text, version)`) used by `release/try.mjs`, read by `Get-SourceRefusal`. Tests in `release/try.test.mjs` and `test.ps1`: another commit, a changed file, a missing file, a script that would download WebView.

### 5. Documents
`AGENTS.md`, `docs/RELEASING.md`: run, stop, clean. Full `npm run check`.

### 6. After the merge of 4B, on the Chief's word
Merge `dev`, adapt the block to the new handover, remove its refusal, build the setups from the final commit.
