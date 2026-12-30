# Lot 3C: Jeux, game page and covers. Implementation plan

> Executed inline (`superpowers:executing-plans`), task by task.

**Goal:** replace the plain games screen, add the page of a game, show the covers, let the player delete a wrong session, and stop a hand-chosen file from ever holding the tracker.

**Architecture:** Rust stays the only place that measures, adds up and decides. The tracker answers three new questions (history of a game, who may have a cover, the time counted right now) and learns two actions (rename, delete a session). A `covers` thread in the shell owns the engine of part B and hands pictures to the page through a `cover:` address that only knows a game number. The page draws.

**Tech stack:** as before. No new dependency.

**Spec:** the Chief's brief for lot 3C, the MVP brief (sections 3, 4, 5, 7) and the "Contour" kit, none of them stored here.

## Global constraints

- No database migration: the network preference is a row of `preferences`, "confirmed" is read from what already exists, deletion only removes rows.
- The tracker is never held during a disk or network wait that a player's choice can cause.
- Observation stays at 2 s. Nothing new runs while the window is hidden or minimised.
- Text at 4.5:1 (3:1 for large text and icons), computed for a white and for a black picture.
- Solid colours, no glow, sentence case. Transitions of 150 to 220 ms.
- Invented titles only. No game image in the repository.
- The app is never opened on this PC: the preview page is the only runtime check.

## Decisions

| Subject | Decision |
| --- | --- |
| Crop of a cover | Printed titles sit at the very top or in the last third of a cover. A card shows the picture **from its top edge**, about the first 57 % of a 2:3 cover, then fades to a solid footer. A title at the top is whole, a title at the bottom is entirely hidden: never cut in two. Nothing is drawn over the top of a picture, so source and "En jeu" go in the footer. |
| Landscape places (top 3, tracking card) | Steam's wide picture first: it has no printed title. Without it, the top 3 uses the same crop from the top, and the tracking card shows the small cover whole. |
| Text on a picture | Always on a solid colour or on a veil whose opacity is computed in `contrast.test.ts` from the tokens, against white and against black. |
| Played and detected | Played games are the grid of the mockup. Games never played are a second group of compact rows, titled "Pas encore joués", each saying "Détecté" or "Ajouté à la main". |
| Order of Jeux | Notices, tools, games to confirm, played, not played yet, ignored (folded). |
| "Actualiser" | One icon button beside "Ajouter un jeu" opens a panel: the message of each store and the button. A dot says that a store needs attention. |
| Timer | The time counted "if it stopped now", which is exactly what the engine would save. A thread of the shell sends it once per second, aligned on the second that changes, only while the window can be seen and a game runs. |
| File chosen by hand | Checked on a thread of its own, 6 s at most, before the tracker is asked anything. Four stuck checks at most. |
| Confirmed game | It has a file chosen by the player, or a session that counts. Ignored games ask nothing. |
| Pictures for the page | `cover:` protocol, path `<game>-<cover or wide>-<version>`. Anything else is a 404. The page never sees a file path. |
| History | Finished sessions only, newest first, the short ones included and explained. A period keeps the sessions that have some time in it, as Aperçu does. |
| Session actions | One action exists, so a button with its own name rather than a menu of one entry. |

## Review focus

1. Deleting the session while the last changes could not be written: nothing half deleted, the running session refused.
2. A cover that disappears or is damaged between two reads: initials, no error, no jump.
3. A page of the history that no longer exists after a deletion: the last one is shown.
4. A drive that never answers, chosen several times: the count stops at four, the tracker never waits.
5. A 80 character title, 1 000 hours, 300 games, 5 000 sessions.

## Tasks

### 1. Tracker: names, deletion, history, live time
`store.rs`: `rename(game, name)`, `delete_session(id)` (one transaction, closed sessions only, `StoreError::{UnknownSession, SessionRunning}`), `sessions_of(game)`, `cover_download()`, `set_cover_download(bool)` (true by default).
`report.rs`: `GameTotal.last_utc_ms`. New `history.rs`: `Span { All, Week, Month, Year { year } }`, `history(sessions, span, today, offset, limit, timezone) -> History { total, uncounted, offset, years, rows }`, built on `report_between`.
`engine.rs`: `live_at(now)`. `tracker.rs`: `rename`, `delete_session`, `history`, `session_now() -> Option<SessionNow { id, ms }>`, `cover_games() -> Vec<CoverGame>`; `GameRow.last_played_utc_ms`, `SessionRow.game_id`, `Overview.today`.
Tests: a deletion refused in the middle leaves the session whole (trigger that fails); a copy of the files taken before and after shows it whole or gone; totals, period, top and history follow; the running session is refused; a name survives a refresh; `live_at` equals what `stop` saves at every instant; 5 000 sessions timed; a detected game is not confirmed, an added, answered or played one is.

### 2. Item 270: the chosen file
New `chosen.rs`: `GameFile::check(path)`, `within(limit, work) -> Result<T, TooLong>`, `GameFile::check_within`. `Tracker::{add_game, change_file}` take a `&GameFile`. `GameError::Unreachable`.
Tests: a check that never ends returns at its limit while the tracker keeps observing, pausing and stopping; the fifth stuck check is refused at once.

### 3. Shell: commands, timer, covers
`tracking.rs`: timer thread. `window.rs`: `is_seen`, minimised included. New `src-tauri/src/covers.rs`: folder `covers` in the app's data folder, worker, index in memory, `cover:` protocol, cancel at Quitter, no network for the test identity with invented stores. `covers/mod.rs`: `Covers::bytes(game, Shown)`. Commands `check_file`, `history`, `delete_session`, `rename_game`, `covers`, `set_cover`, `remove_cover`, `cover_download`, `set_cover_download`. `tauri.conf.json`: `img-src http://cover.localhost`.
Tests: address parsing; which game is fetched next; served bytes have no seal; a seen window only.

### 4. Preview
Pictures drawn in `src/preview/pictures.ts` (light, dark, busy, printed title at the top and at the bottom, wide). A small in-memory Rust stand-in for sessions, deletion, rename, ignore, covers, waiting and refused files. New states and `?game=`. Absent from `dist`, checked.

### 5. Page foundations
`Cover` (crop, load, fallback), `Dialog` (native, safe first focus, focus returned), `Menu`, `Select`, `timer.ts`, `covers.ts`, tokens and their contrast tests, `text.ts` for search and sort with tests.

### 6. Jeux
`src/games/`: `GamesScreen`, `GameCard`, `ToConfirm`, `NotPlayed`, `Ignored`, `Stores`, `AddGame`. Search, sort, source and scroll live in `App`.

### 7. Game page
`src/game/`: `GamePage`, `Hero`, `CurrentSession`, `History`, `DeleteSession`, `GameMenu` and its dialogs.

### 8. Aperçu and tracking card
Pictures in both; one pause control only.

### 9. Checks and documents
Captures in both themes at 1280 x 800, 1024 x 680, 2560 x 1080 and 150 %, next to the mockups. Keyboard path. Selectors of `scripts/` follow the new screen (not run: they take the foreground). `npm run check`. README, AGENTS.md, `docs/lot-3c-verification.md`.

## What only a real window can prove

The `cover:` address inside WebView2, real covers, the file picker, a real network drive, the timer once a second, and nothing running once hidden.
