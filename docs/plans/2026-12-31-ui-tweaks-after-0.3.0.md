# Five interface tweaks seen in 0.3.0

Goal: soften the banner fade, slide the period selector, align the heading of Jeux,
close "Jeux installés" on Actualiser, and open a game from the Top 3.

Nothing else changes: no tracking, stored data, share card or version number.
"Before" captures are taken in the preview first (`.orca-shots/`, not committed).

## Task 1: banner fade

- `src/styles/game.css`: the three linear gradients of the wide veil, and the side
  mask of very wide windows, become eased stops (no change of slope anywhere), so no
  line shows where a fade starts, ends or crosses another.
- Window buttons sit on the first 34 px: the veil keeps its full strength there.
  `--veil-bar` 66 % → 70 % (`tokens.css`), because 66 % gives 4.3:1 in light on a black
  picture. `contrast.test.ts` asks 4.5 of `text-body` through it.
- Words keep at least `--veil-text` up to their end.
- Verify: preview, `state=pictures` (white and black), both themes, 1280x800 and 1024x680.

## Task 2: sliding period background

- `PeriodPicker.tsx`: one `span.picker-thumb`, placed from the checked label
  (`offsetLeft`, `offsetWidth`), rendered only once measured so the first display
  cannot move. A `ResizeObserver` keeps it on the label.
- `overview.css`: it carries the background; `translate` and `width` transition.
  The global reduced motion rule of `base.css` already stops transitions.
- Tests: the thumb follows the choice; its motion is a CSS transition that the
  reduced motion rule stops.

## Task 3: heading of Jeux

- `games.css`: `text-box: trim-both cap alphabetic` on the title and on its count,
  so the flex row centres the capitals of one on the digits of the other.
- Verify: preview with 1, 2 and 3 digits, both themes, 150 %; measured centres.

## Task 4: Actualiser closes the window

- `src/ui/useRefresh.ts`, held by `App`: `{ asked, error, start() }`. One call at a
  time; a refused call keeps its reason.
- `Stores.tsx`: `onRefresh`; the click closes the dialog. While a refresh runs the
  button stays disabled and does nothing. The dialog gives the focus back to
  `#stores`.
- `Games.tsx`: while the refresh the player asked for runs, the status line says so.
  Afterwards the stores that need attention are listed in a notice, and a refused
  call shows its reason. Both live in `App`, so they survive a change of screen.
- Preview: `refreshUnreadable` and `refreshRefused` states.

## Task 5: Top 3 opens the game page

- `Ranking.tsx`: each row is a button (`rank-<id>`), named by the game, described by
  its figures; hover and focus like the cards of Jeux; no text selection.
- `App.tsx`: the visit remembers that the page was opened from Aperçu and where it
  was scrolled. The back button says « Aperçu » and returns there, same period, focus
  on the row. From Jeux, nothing changes.
- `Overview.tsx`: keeps the last figures so that coming back draws the page at once;
  without that, neither the scroll nor the focus has anything to land on.

## Tests

`jsdom` as a development dependency: `src/app.test.tsx` draws the real `App` over a
mocked Rust and covers points 2, 4 and 5.

## Review focus

- Click Actualiser twice, or reopen the dialog during a refresh: one call only.
- The game opened from the Top 3 is no longer there on return: focus must not be lost.
- Going to Jeux by the menu from a page opened from Aperçu: top of Jeux.
- A change of period made quickly: the background ends on the last choice.

## Risks

- `text-box` needs WebView2 133 or later (evergreen on Windows 11); older engines
  ignore it and keep today's layout.
- The real window is not run: WebView2 rendering stays to be seen.
