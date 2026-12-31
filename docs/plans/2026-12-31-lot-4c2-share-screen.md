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
2. **Hidden games** are a column of `games` (migration 5), like `ignored`. Not a
   preference: a list there would pass the 1,000 characters that a backup accepts. They
   follow the data in a backup, as every other choice does. So a backup made before a
   game was hidden shows it again: said in the verification document.
3. **The page holds the choice, the database remembers it.** The card obeys at once; if
   it cannot be saved, it still obeys, and the screen says it will not be remembered.
4. **Nickname.** The card follows the one of Réglages until the player writes another one
   for the card. Writing the same one again follows it anew. Off leaves it out.
   Réglages said that the nickname never leaves the PC: its line now names the cards.
5. **What is shown is what leaves.** The screen and the file take their covers from the
   same shelf (`share/shelf.ts`): a cover that failed on screen has its initials in the
   file too. A cover that arrives later changes the card, so it drops an image being made.
6. **A dropped image.** Each image has a number. A change cancels it in the page, then in
   Rust (`cancel_image`), which looks at it again just before the clipboard and just
   before the file takes its name. The screen says that nothing was copied or saved.
   Between a choice and its figures, nothing can be made: a click waits for the figures.
7. **Clipboard.** Busy: tried again for one second, then said, and saving stays there.
8. **File.** `Playprint <period>.png`. Written beside its target, on the disk, then
   renamed: an earlier file is whole, old or new. Playprint's own folder is refused, since
   it is erased with the data. Rust checks that it is a PNG of 1600 x 900.
9. **Covers.** `cover:` answers allow the page's own origin and no other
   (`http://tauri.localhost`, the development server in development). A request that
   names another origin gets nothing.
10. **Layout.** Card and Discord size on the left, choices and actions on the right. The
    right column keeps the height of the window: only the list of games scrolls, so both
    actions are always visible at 1024 x 680.
11. **"Partager"** is the last thing of the first line of Aperçu, on the right, as in
    Contour. Before any session at all, that line has no period either: the button comes
    with it.
12. The card takes the theme of the app, as in the mockup.

## Task 1: core

`store.rs`: migration 5 `ALTER TABLE games ADD COLUMN hidden ...`; `hidden_games()`,
`set_hidden_games(&[GameId])` (the whole list, one transaction), `card_choice()`,
`set_card_choice(&CardChoice { covers, with_nickname, nickname: Option<String> })`.
`vault/check.rs` reads them and refuses a wrong nickname, as for the other one.
`tracker.rs`: `open_card(period, tz) -> Card { taken_utc_ms, total_ms, games, hidden, choice }`,
`share_figures(period, hidden, tz) -> ShareFigures`, both setters.

Tests: the example week through the tracker (18 h 42, then 12 h 34, 8 sessions, 2 games);
a running session does not move the card until it is opened again; the date without the
hidden games; choices kept after a restart and through a backup; 400 hidden games in a
backup; an unknown number is nothing; a restore forgets the reading; `stats` and `history`
are the same before and after hiding.

## Task 2: shell

`src-tauri/src/share.rs`: commands `open_card`, `share_figures`, `set_hidden_games`,
`set_card_choice`, `copy_image`, `save_image`, `cancel_image`; `Images` (numbers of the
dropped ones). `clipboard.rs`: `trait Board { fn put(&mut self, &RgbaImage) -> Result<(), Refused> }`,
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
