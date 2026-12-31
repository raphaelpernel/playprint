# Lot 4, part D: the Rewind

**Goal:** the player watches a year in four short views, sees the empreinte draw itself, and
ends on the card to share.

**Architecture:** one command, `rewind`, reads everything once and answers with the figures of
every year that has some: no state in Rust, so nothing can move while the player watches. The
page plays them in `src/rewind`: `Sequence.tsx` owns the views and the keys, `scene.ts` paints
the empreinte and the names of the months, `run.ts` is the only animation. The figures are
`share_figures` with nothing hidden, so the totals are those of Aperçu.

**Spec:** the brief of the task, the chosen mockup (`docs/chief/design-shotgun/rewind`, variant
"Final", shared colours), the product brief, sections 5 to 7. The mockup wins on the look.

## Constraints

- Out: the look of the card and of the empreinte, the rules of sharing, updates, installer.
- `main.rs` and `App.tsx` only get the lines they need. `commands.rs` is not touched.
- Invented titles only. Nothing here copies, saves or writes.
- A frame costs less than 8 ms, calculation and drawing.

## Decisions

1. **One reading.** `Rewind { today, years: [ShareFigures], hidden, choice }`, the oldest year
   first. A year without play is not in the list, nor one after today (the clock of Windows went
   back): Aperçu cannot reach it either. Default: this year, else the last one with play. Coming
   back from the share screen reads again: what was hidden there must be known.
2. **Full window.** The menu and the tracking card leave while the sequence plays; the window bar
   stays, over the page. The sequence starts under it: the mockup had nothing there. Loading,
   failure and the empty preview are ordinary pages, with the menu and its filled icon.
3. **The drawing.** As in the mockup: it draws itself month by month in the first view, stays
   through the next two, and draws itself again in the card of the last one. That last drawing is
   painted over the finished card, then removed: the card itself does not change.
4. **Moving on.** A click beside the controls, the right arrow or Espace first finishes a drawing
   in progress, then moves on. A button does what it says at once. Nothing but "Partager" leaves
   the last view, so that one press too many does not. A key held down counts once. Échap closes
   the open list of games first, then leaves to where the player came from.
5. **The anecdote** is `fact` of `share_figures`: the busiest day, else the longest session, else
   nothing and three steps. Its month is lit in the drawing: `focus` of `drawEmpreinte` also
   takes a zone.
6. **A chosen game** lights its lines and its months, whose names are also written, for those who
   do not see the drawing or its colours.
7. **Left out of the mockup:** "Voir la carte seule", which only served the mockup, and "Pas assez
   de jours joués", which would be false when two days are equal. The steps differ by their
   height too, not only by a colour.
8. **The last view** shows every game, with the nickname and the covers chosen for the cards. When
   games of that year are hidden, one line says how many will not be on the shared image.
9. **Screen readers.** One hidden status says each view once, whole. The focus stays on the button
   that was pressed, and goes to the page when that button is gone.
10. **Still.** With reduced motion, or in a window that nobody sees, everything is drawn at once.

## Task 1: core and command

`share.rs`: `pub struct Rewind { today, years: Vec<ShareFigures>, hidden, choice }`.
`tracker.rs`: `pub fn rewind<Tz>(&self, timezone: &Tz) -> Result<Rewind, StoreError>`.
`src-tauri/src/share.rs`: command `rewind`; one line in `main.rs`.

Tests: `annee.json` through the tracker, every figure equal to `Tracker::stats` for its year; a
session in progress counted, and the answer unchanged by what follows; New Year night in both
years; a year without play and a future one absent; hidden games counted and named in `hidden`;
nothing played, no year.

## Task 2: drawing

- `share/empreinte.ts`: `focus?: { game: number } | { zone: number }`, with `strength`.
- `rewind/run.ts`: `class Run { start(ms, step); finish(): boolean; stop(); running }`.
- `rewind/scene.ts`: `placeOf(width, height)`, `labelsOf(print, shown)`,
  `paintScene(ctx, scene)`; `class Scene` keeps what is on the canvas.

Tests: a lit zone changes no colour and leaves the others paler; the names of the months stay in
the canvas and apart from the lines and from each other in every case of a year, at the three
sizes; `Run` finishes, stops, and never asks for a frame once over or hidden.

## Task 3: page

`rewind/words.ts`, `Rewind.tsx` (reading, failure, empty), `Sequence.tsx`, `Podium.tsx`,
`Drawing.tsx`, `LastCard.tsx`, `styles/rewind.css`, `ui/useStill.ts`; `api.ts`, `icons.tsx`,
`Sidebar.tsx`; `App.tsx` (`Visit.share` becomes the period of the card); `ShareScreen.tsx` gets
`from`, the word on its way back.

Tests, the real `App` over a mocked Rust: way in and back, with the focus; every key; finish then
move on; three steps; years, default, New Year's Day; frozen figures when Rust says more; choice of
a game and its months; the hidden line, one, many, all; share and back; empty, not activated,
failure and retry; one announcement a view; words for one game, two, one day, 3,000 hours.

## Task 4: preview, documents, checks

States `rewind*` and `screen=rewind&view=`; `screen=card&view=rewind` says what a frame of the
Rewind costs at the three sizes. `docs/lot-4d-verification.md`, README, AGENTS.md. Captures in
`.orca-shots/`, both themes at 1280 x 800, 1024 x 680 and 2560 x 1080. `npm run check`. Merge
`origin/dev` if it moved.

## Review focus

- Midnight on 31 December while the sequence plays: same year, same figures.
- 1 January, before any play: the Rewind opens on the year that just ended.
- Every game of the year hidden: the Rewind is whole, the line says that nothing can be shared.
- A title without spaces, or right to left, at 1024 x 680 with the list open.
- Keys while the list of years has the focus: they choose a year, not a view.
