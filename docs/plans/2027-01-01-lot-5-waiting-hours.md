# Hours that wait are never lost in silence when Playprint closes

**Goal:** when the database refuses a write (held by another program, full disk), closing Playprint loses no hour without saying so.

**Architecture:** what the database refuses stays in the memory of the tracker, as before. `src-tauri/src/closing.rs` owns the way out: a few tries, then a question on the page with the time at stake. Everything else that would drop or miss those hours (update, backup, restore) is refused and says why.

**Tech:** Rust, React. No new dependency, no new file, no change of the schema.

**Spec:** the brief of item #277, and the decisions of its first review.

## Every way to close

"Waiting" is what the database refused: since the first refusal, which may be hours.

| How Playprint closes | 0.4.0, with waiting changes | After this lot |
| --- | --- | --- |
| "Quitter" near the clock | One try (250 ms), then `app.exit(0)` whatever the answer. **Lost, nothing said.** | Tries for 3 s, away from the thread of the window, the session and the tracking going on. Written: closes. Else stays open and asks, with the time that would be lost. |
| The buttons of that question | | The same last try. "Quitter quand même" accepts the time it showed, to the second, and ten seconds more, for the session that goes on: beyond, it asks again. "Quitter Playprint", once all is written, accepts no loss. |
| Its own update | `Tracker::hold` refuses, so does `mark` before it: never closes. But the words are SQLite's, and a copy of all the data may be made for nothing. | The same refusal, before the copy, in the player's words. "Réessayer" tries again. |
| End of the Windows session | tao receives `WM_ENDSESSION`, the app gets `RunEvent::Exit`: one try, then the end. **Lost, nothing said.** | Tries again for 3 s in all, whatever holds it back: the database, the disk or the tracker itself. Windows gives 5. Never a window. **What is still refused is lost.** |
| A setup started by hand, "OK" to close Playprint | Tauri's template calls `RmShutdown`: the same `WM_ENDSESSION`, so the same. **Lost.** | The same as the end of the Windows session. |
| A setup that Playprint started | This is the update. | The update. |
| Restore | `hold` refuses: nothing changes. | The same. |
| Restore over data that is broken | The tracker is stopped, its changes are **lost**. | Refused, with the time at stake and how to accept it. |
| Erase | Everything goes, which is what was asked. | The same. The backup offered before it is refused if it would miss hours; erasing all the same is the player's choice. |
| Killed by force, a crash, a power cut | **Everything that waited is lost.** | The same: out of reach. Without any refusal, 15 s at most. |

## Out of reach

- **Forced kill, crash, power cut during a refusal:** all that waited is lost, and nothing can say it.
- **End of the Windows session, or a setup that closes Playprint, during a refusal:** the same after 3 s. The next start cannot say it either: what would tell it has to be written somewhere, and there is no such place without a file.
- **A pause that could not be written** is lost with "Quitter" without a question: no time is at stake. The next start is then not in pause.

## Why there is no file beside the database

A first version kept the refused hours in `playprint.db-waiting`, taken back at the next start. It was taken out after the review:

- It had to be applied exactly once, on the exact state of the database it completed. Any mistake there invents hours or stops Playprint from opening, which is worse than what it repairs.
- It only helps when the database refuses a write and a file in the same folder does not: a lock, hardly ever a full disk. A lock usually leaves by itself, and the question covers it.
- Backup, restore, erasure and recovery each had one more file to know.

A question that tells the truth is smaller and safer.

## Rules

- **Written once.** `Store::apply_with_pause` writes the hours and the pause in one transaction. `Tracker::leave` tries the end on a copy of the engine: when it is refused there is nothing to put back.
- `Tracker::leave_losing` compares the loss and ends the tracking in one go.
- **One decision at a time** (`Asked` in `closing.rs`). Each try takes the tracker, then the lock that "Garder Playprint ouvert" also takes, reads whether the question is still there, and keeps both until it has ended the tracking or not. A question that was dismissed can no longer lose anything, however late the tracker comes. Once the end is decided, the question stays until the window goes: it is never acknowledged for nothing.
- **Each refusal is a new question, with a number.** An answer is only for the question it read. "Quitter" near the clock while one is on the screen belongs to that one: keeping it open cancels both.
- **A choice is a fresh press, on what is read.** A new question, a loss that comes back after the good news, or one that grew by more than ten seconds at once: the focus returns to "Garder Playprint ouvert", and the other button takes nothing for 0.7 s. A key that repeats, or a press that began before, is never an answer.
- **Backup:** tries to write first. Refused while hours wait, not for a pause alone. The last seconds of a running session, 15 at most, are still not in it, as before.
- **Recovery refuses rather than asks.** Smaller: no second question, no new command, and "Quitter quand même" is already the one place where a loss is accepted. The message says how to go on.
- **SQLite's words** never reach the player: `reason` in `store.rs`.

## Global constraints

- All is well: the first try succeeds and closing is as immediate as before.
- No session counted twice, no hour invented.
- French, "tu", no technical word. Enter and Escape keep Playprint open.
- No schema change, no version number, no change of `held.rs`, of the hooks or of the setup.
- Lock order of `gate.rs` unchanged. Nothing here enters the gate.
- Invented titles only. No real window, mouse, keyboard or clipboard in a test.

## Tests

- `tracker.rs`: a pause refused alone never writes a session twice; the lock leaves while playing, before the last try, after it; a failed attempt cuts nothing; the time said is the time lost; full disk (`max_page_count`); a kill invents nothing. Each is followed by a restart.
- `closing.rs`: closes at once when all is well; free in time; asks, and the session goes on; refused again after "Tes heures sont enregistrées"; a larger loss than the one shown; kept open during the last try, also while something else has the tracker; an answer to an older question; a decided end; the end of Windows with the database, then the tracker, held beyond its time.
- `data.rs`: the update, the backup, a backup with only a pause waiting. `vault/tests.rs`: restore and recovery.
- `closing.test.tsx`: focus, Enter, Escape, over another dialog, the figure that is read and the one that is sent, a button that changes its meaning under a double click, a held key or a press in progress.
- Preview states: `closingLost`, `closingLostShort`, `closingFreed`, `closingSaved`, `closingAgain`, `closingOverDialog`, `closingFirst`, `dataSaveWaiting`, `dataEraseWaiting`, `dataRestoreWaiting`.

**Not seen for real:** the real end of a Windows session, a real full disk, a real setup over an open Playprint. Nothing here may run them.
