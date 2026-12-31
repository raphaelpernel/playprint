# Lot 4, part C2: the share screen

**Goal:** from Aperçu, the player turns the period on screen into an image, chooses what the
others see, and pastes it in Discord or saves it.

**Architecture:** the tracker keeps one reading of the sessions for the card
(`Tracker::open_card`), so that nothing moves while the player chooses; each choice asks
`share_figures` again over that same reading. The page draws the card with what part C1
made, and a small machine (`share/maker.ts`) owns the image being made: any change of the
card drops it, in the page and in Rust. Rust alone touches the clipboard and the disk.

**Spec:** the brief of the task, the chosen mockup (variant "Final", view "share"), the plan
of part C1 ("What C2 needs"), the product brief, sections 5, 6 and 10.

## Constraints

- Another task changes the updates, `data.rs`, Réglages and the first launch: `main.rs`,
  `App.tsx` and `main.tsx` only get the lines they need, the commands are in a new file.
- Out: the Rewind and its menu entry, the look of the card.
- Nothing here ever writes to the real clipboard: a test gives its own `Board`.
- Invented titles only.

## Decisions

1. **One reading.** Opening the screen reads the sessions once, the running one included,
   with the names and the day. Hiding a game, or midnight, does not move the other
   figures. When a session is in progress, or something was counted since, a line says
   until when the card counts, with "Actualiser". Nothing refreshes by itself.
   The reading is in the tracker: a restore or an erasure takes it away with the data.
   It is made at one instant, published only once all of it succeeded, and has the number
   of its opening: an older opening never replaces a newer one, and figures are only given
   for the opening they are asked for. "Partie en cours comprise" is about that reading:
   not a game started later, nor a hidden one.
2. **Hidden games** are a column of `games` (migration 5), like `ignored`. Not a
   preference: a list there would pass the 1,000 characters that a backup accepts. They
   follow the data in a backup, as every other choice does. So a backup made before a
   game was hidden shows it again: said in the verification document.
   A game just hidden leaves the words for screen readers at once, and what can leave too.
   Its drawing leaves with the new figures, which take a few milliseconds, or after 50 ms
   without them: an empty card of the same size takes its place. So the old drawing can
   stay for three images of the screen, which is what avoids a flash at every choice.
   After 5 s without figures, the screen says so and offers to try again.
3. **The page holds the choice, the database remembers it.** The card obeys at once; if
   it cannot be saved, it still obeys, and the screen says it will not be remembered.
4. **Nickname.** The card follows the one of Réglages until the player writes another one
   for the card. Writing the same one again follows it anew. Off leaves it out.
   Réglages said that the nickname never leaves the PC: its line now names the cards.
5. **What is shown is what leaves.** The screen and the file take their covers from the
   same shelf (`share/shelf.ts`): a cover that failed on screen has its initials in the
   file too. A cover that arrives later changes the card, so it drops an image being made.
6. **A dropped image.** Each image has a number, and is followed until its real end is
   known. A change cancels it in the page, then in Rust (`cancel_image`, tried twice; a new
   image also cancels those before it). The screen says that nothing was copied or saved
   only once Rust confirmed it. If the image had already left, the warning stays through
   later changes, until another copy or save, or until the screen is left. The one about
   a file names it with its whole path, and stays through other saves: it goes once a newer
   image is in that same file (or with a copy, or the screen). Two ways to write one path,
   as a network drive and its address, count as two files.
   One copy and one save work at a time in Rust, each in its turn: a new one drops those
   before it, so that one that waited writes nothing, and the last asked is the last
   written. They work outside the async runtime. Without an answer after 10 s, the screen
   says that the image may have left, and the buttons work again; a save behind a drive
   that never answers still waits for it.
   Between a choice and its figures, nothing can be made: a click waits for the figures.
7. **Clipboard.** Every format is prepared first. Then the clipboard is opened (busy:
   tried again for one second, then said, and saving stays there), and the cancellation is
   looked at once it is ours, before emptying it and again before each format. Nobody
   can read it until it is closed. Dropped after it was emptied, the clipboard stays empty:
   what it held before is lost. When only one format goes in, refused or dropped, the page says that it is copied
   and that some applications may not see it. `arboard` could not do this: it is replaced by
   the few calls to Windows of `clipboard.rs`, and only reads the result back in a test, in
   a private window station.
8. **File.** `Playprint <period>.png`. Written beside its target, on the disk, then
   renamed: an earlier file is whole, old or new. Playprint's own folder is refused, since
   it is erased with the data. Rust checks that it is a PNG of 1600 x 900.
   The cancellation is looked at before the temporary file is created, before and after it
   is written, and right before the renaming: that is the point of no return, and what
   changes later is about an image that already left. No other program can open that file
   meanwhile. It is marked, so that Windows deletes it if Playprint is killed. A cleanup
   goes through the open file, never by its name; one that fails is tried again, then said
   with the name of the file. **What remains possible:** the mark must be cleared just
   before the renaming, so Playprint killed between the two may leave the temporary file.
   So may a power cut, at any moment. On a disk that refuses the mark, the save goes on with
   the ordinary cleanup, and Playprint killed at any moment may leave it. Nothing more is
   planned for it. An update of Playprint is not one of these cases: it waits for
   every image that Rust received (`Images::ask`, `still`), or is refused after 10 s.
   When ".png" had to be added to the name, the player only agreed to replace the name
   without it: a file that is already there stays, and the screen asks for another name.
9. **Covers.** `cover:` answers allow the page's own origin and no other
   (`http://tauri.localhost`, the development server in development). A request that
   names another origin gets nothing.
10. **Layout.** Card and Discord size on the left, choices and actions on the right. The
    right column keeps the height of the window: only the list of games scrolls, so both
    actions are always visible at 1024 x 680. The list keeps two games whole, whatever is
    said: beyond that, the column scrolls under the two actions.
11. **"Partager"** is the last thing of the first line of Aperçu, on the right, as in
    Contour. Before any session at all, that line has no period either: the button comes
    with it.
12. The card takes the theme of the app, as in the mockup.

## Task 1: core

`store.rs`: migration 5 `ALTER TABLE games ADD COLUMN hidden ...`; `hidden_games()`,
`set_hidden_games(&[GameId])` (the whole list, one transaction), `card_choice()`,
`set_card_choice(&CardChoice { covers, with_nickname, nickname: Option<String> })`.
`vault/check.rs` reads them and refuses a wrong nickname, as for the other one.
`tracker.rs`: `open_card(opening, period, tz) -> Card { taken_utc_ms, total_ms, running, games, hidden, choice }`,
`share_figures(opening, period, hidden, tz) -> ShareFigures`, both setters.

Tests: the example week through the tracker (18 h 42, then 12 h 34, 8 sessions, 2 games);
a running session does not move the card until it is opened again; the date without the
hidden games; choices kept after a restart and through a backup; 400 hidden games in a
backup; an unknown number is nothing; a restore forgets the reading; `stats` and `history`
are the same before and after hiding.

## Task 2: shell

`src-tauri/src/share.rs`: commands `open_card`, `share_figures`, `set_hidden_games`,
`set_card_choice`, `copy_image`, `save_image`, `cancel_image`; `Images` (numbers of the
dropped ones). `clipboard.rs`: `trait Board` (prepare, open, empty, give, close),
`copy(png, board, is_wanted, wait)`. `copy_test_image` leaves. `vault`: `save_image(target,
png, is_wanted)`. `covers.rs`: the header. Writes of the choices go through
`Tracking::change`: added to "Who writes" of the plan of lot 4A.

Tests: busy then free, always busy, refused; dropped before, and while waiting; not a PNG,
wrong size; a file replaced whole, refused, dropped, in Playprint's folder; no header for
another origin.

## Task 3: page

`api.ts`; `share/maker.ts` (`Maker`: `follow(request)`, `copy()`, `save()`), `share/shelf.ts`,
`share/useCard.ts` (reading, hidden games, choices), `share/ShareScreen.tsx` and its parts,
`styles/share.css`; `Overview.tsx` (button), `App.tsx` (a visit). `share/words.ts`:
`fileName(figures)`.

Tests of `Maker` with a false interface: dropped at each step (dialog, drawing, copy),
cancelled dialog, failure then success, a click while the figures come. Tests of the real
`App` over a mocked Rust: way in and back with the focus, disabled with its reason, every
choice, all hidden, search, an answer that comes late, a refusal to save the choice, the
words for screen readers without the hidden game.

## Task 4: preview, documents, checks

States `share*` for each state of the brief, `screen=share`. `sunday0` without a game at 0 h.
`docs/lot-4c-verification.md`, README, AGENTS.md. Captures in `.orca-shots/`, both themes at
1280 x 800, 1024 x 680 and 2560 x 1080. `npm run check`. Merge `origin/dev` if it moved.

## Review focus

- Hiding a game while the image is copied: nothing of it reaches the clipboard.
- Two quick choices whose answers come in the wrong order: the last choice wins.
- A network drive that sleeps: the save says so and the buttons come back.
- A nickname of 31 letters or of spaces: the card never shows half of it.
- All the games of the period hidden, and others hidden elsewhere: "Tout afficher" works.
