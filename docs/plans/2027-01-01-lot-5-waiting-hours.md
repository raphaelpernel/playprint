# Hours that wait are never lost in silence when Playprint closes

**Goal:** when the database refuses a write (held by another program, full disk), closing Playprint loses no hour without saying so.

**Architecture:** the core keeps what the database refused in one small file beside it, tied to the exact state of the database it completes, and takes it back once at the next start. `src-tauri/src/closing.rs` owns the way out: a few tries, then a question on the page if nothing could be kept. Every other way to close goes through the same two calls of the tracker.

**Tech:** Rust (rusqlite, serde_json, already there), React. No new dependency, no change of the schema.

**Spec:** the brief of item #277, its criteria are repeated where they are met.

## Every way to close

"Waiting" is what the database refused: since the first refusal, which may be hours.

| How Playprint closes | 0.4.0, with waiting changes | After this lot |
| --- | --- | --- |
| "Quitter" near the clock | One try (250 ms), then `app.exit(0)` whatever the answer. **Lost, nothing said.** | Tries for 3 s, away from the thread of the window, the session and the tracking going on. Written: closes. Else kept in the file: closes, nothing is lost. Neither: stays open and asks. |
| Its own update | `Tracker::hold` refuses, so does `mark` before it: never closes. But the words are SQLite's, and a copy of all the data may be made for nothing. | The same refusal, before the copy, in the player's words. "Réessayer" tries again. |
| End of the Windows session | tao receives `WM_ENDSESSION`, the app gets `RunEvent::Exit`: one try, then the end. **Lost, nothing said.** | One try, then the file at once. Only if both fail, again for 3 s: Windows gives 5. Never a window. |
| A setup started by hand, "OK" to close Playprint | Tauri's template calls `RmShutdown`: the same `WM_ENDSESSION`, so the same. **Lost.** | The same as the end of the Windows session. |
| A setup that Playprint started | This is the update. | The update. |
| Restore | `hold` refuses: nothing changes. | The same. The file only exists with waiting changes, so there is none when the data is replaced. |
| Restore over data that is broken | The tracker is stopped, its changes are **lost**. | In the file, which moves with the unreadable files: never deleted, never put in the new data. |
| Erase | Everything goes, which is what was asked. | The same, the file too. |
| Killed by force, a crash, a power cut | **Everything that waited is lost.** | Out of reach of a question or a last try. The file is also written during the refusal, every 15 s: at most the last 15 s are lost, as without any refusal. If the file is refused too (full disk), all that waited is lost. |

## The file

`playprint.db-waiting`, in the folder of the data, only while something waits. Under 1 kB for an evening. It holds game numbers and times: no name, no path.

**Exactly once.** It carries the `Mark` of the database it completes: the last numbers given to a session and to a segment, the open session, the last segment (start, end, duration), and the pause. `Store::open` applies it only if the mark is the same, in the transaction that also closes the open session. Any of these changes moves the mark, since the list always ends by closing its session: applied once, the file can no longer match, even if it could not be deleted, and even if SQLite said "failed" for a write that did reach the disk. Nothing else is trusted: no flag to write, no order between two files.

- Written in a neighbour (`.tmp`), flushed, then renamed: whole or not there.
- Taken back before the session left open is closed, otherwise the mark would move.
- The database refuses at the next start too: it does not open, as today, and the file stays for the next time.
- Unreadable content, or changes that this database refuses by its own rules: put away, and the start goes on. It must never keep the data closed.
- Full disk: the file is refused like the rest, and the question is asked. No room is reserved ahead: one more permanent file, rewritten in place, for a case where Playprint can say the truth.

**Choice:** once the hours are safe in the file, "Quitter" closes without a question. The question of the brief says how much will be lost: with the file, nothing is.

**The pause** is a waiting change too: it travels in the file. Alone, it never raises the question: no time is lost.

## Global constraints

- All is well: the first try succeeds and closing is as immediate as before.
- No session counted twice, no hour invented. An attempt to leave that fails cuts no session: the tracker is put back as it was.
- French, "tu", no technical word. Enter and Escape keep Playprint open.
- No schema change, no version number, no change of `held.rs`, of the hooks or of the setup.
- Lock order of `gate.rs` unchanged. Nothing here enters the gate.
- Invented titles only. No real window, mouse, keyboard or clipboard in a test.

## Review focus

1. The lock leaves while the question is shown: it must stop announcing a loss.
2. The file cannot be deleted after it was taken: the next start must not count it again.
3. The player deletes the last session between the refusal and the closing: the mark must follow.
4. "Quitter" twice, or again while the question is open: one try at a time, one question.
5. The question comes over another dialog: Escape and Tab must stay in the question.

---

### Task 1: the failing test, then the file in the store

**Files:** create `crates/playprint-core/src/waiting.rs`; change `engine.rs` (serde on `Change`), `store.rs`, `lib.rs`; tests in `store.rs` and `tracker.rs`.

**Produces:**
- `waiting::{Mark, Waiting, file_of(&Path) -> PathBuf}`; `Waiting { mark, changes: Vec<Change>, paused: Option<bool> }` with `write(&self, &Path) -> io::Result<()>` and `read(&Path) -> io::Result<Option<Waiting>>`.
- `Store::keep_waiting(&self, Vec<Change>, Option<bool>) -> io::Result<()>`, `Store::forget_waiting(&self) -> bool`, `Store::saved_ms(&self) -> u64` (the last segment as written).

- [ ] In `tracker.rs`, `what_waits_is_there_after_a_restart`: play 60 s, hold the database, play 600 s, `stop`, release, restart. Expect 660 s. Run it: 0.4.0 gives about 60 s. Keep the output for the report.
- [ ] `Mark` read by one function, inside each transaction that touches sessions or the pause (`apply`, `delete_session`, `replace_rows`, `set_paused`, `finish_first_launch` if it does) and kept only after the commit.
- [ ] `Store::open` takes the file back. Tests: taken once, a file left behind is not taken again, another database ignores it, damaged content is put away, a refusal keeps it.
- [ ] Commit.

### Task 2: the tracker

**Files:** `tracker.rs`.

**Produces:**
- `pub enum End { Saved, Aside, Lost }`
- `Tracker::stop(&mut self) -> End`: ends for good; can be called again and then tries again.
- `Tracker::leave(&mut self, may_wait_aside: bool) -> End`: the same, but the tracker is as it was unless it is `Saved`, or `Aside` when allowed.
- `Tracker::waiting_ms(&self) -> u64`: what would be lost now, 0 when nothing was refused.

- [ ] On each refusal the file is written if the last one is 15 s old, and at once when a session is ended (pause, lock, sleep, leaving). What would end the running session is in it. It is deleted after the first write that succeeds.
- [ ] Tests, each followed by a restart: held then released before, during and after the closing; never released; full disk (`max_page_count`) with the file accepted and refused; the lost time is exact; an attempt that fails leaves one single session; a pause; a kill (the tracker dropped without `stop`) loses 15 s at most; lock and sleep during the refusal.
- [ ] Commit.

### Task 3: the vault

**Files:** `vault/mod.rs` (`is_database` knows the file and its neighbour), `vault/tests.rs`.

- [ ] Erasing removes it; a recovery moves it with the unreadable files and the new data does not take it; a restore leaves none.
- [ ] Commit.

### Task 4: the ways out

**Files:** create `src-tauri/src/closing.rs`; change `tracking.rs`, `tray.rs`, `main.rs`, `window.rs`, `commands.rs`, `data.rs`.

**Produces:** commands `closing() -> Option<{ lostMs }>`, `keep_open()`, `quit_anyway()`; event `closing-changed`.

- [ ] `closing::leave_patiently(tracking, patience, wait) -> Way { Leave, Ask }` and `closing::end(tracking, patience)`, without Tauri, tested with a real lock on an invented database: free, released on the way, never released with the file accepted, then refused.
- [ ] "Quitter" runs on a thread of its own, one at a time. `RunEvent::Exit` ends with the file, unless the player already decided.
- [ ] The update: refused before the copy with `HOURS`, and the same words when `hold` refuses. Test: refused, nothing authorized, no copy left, then accepted once the lock is gone, with every hour there.
- [ ] Commit.

### Task 5: the question

**Files:** create `src/closing/Closing.tsx`, `src/closing/closingText.ts` and its test; change `api.ts`, `main.tsx`, `ui/Dialog.tsx`, `preview/main.ts`, `preview/states.ts`, `app.test.tsx`.

- [ ] Beside `App`, so over every screen, the first launch and the Rewind included.
- [ ] "Garder Playprint ouvert" has the focus: Enter and Escape give it. "Quitter quand même" is the other one.
- [ ] Once nothing waits any more, the same box says so, and quitting loses nothing.
- [ ] States `closingLost`, `closingLostShort`, `closingSaved`, `closingOverDialog`. Both themes, 1280 x 800 and 1024 x 680.
- [ ] Commit.

### Task 6: documents and the whole check

- [ ] `AGENTS.md` (rules of the file, `closing.rs`, preview states), `README.md` (what happens, the file in "Data").
- [ ] `npm run check` in one command, with the limits of the brief. Captures in `.orca-shots/`.

## Risks

- **A mark that matches by chance.** It would take another database with the same numbers and the same last segment to the millisecond: a copy of this very moment, which these changes do complete.
- **The file held by an antivirus at start.** Reading it is tried for a second, then the data does not open and says so, rather than closing the session and losing the file's hours.
- **Not seen for real:** the real end of a Windows session, a real full disk, a real setup over an open Playprint. Nothing here may run them.
