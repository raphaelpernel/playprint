# Lot 4, part C1: figures, empreinte and card

**Goal:** the part shared by the Rewind and the share card: one calculation in the
engine, one drawing of the empreinte and of the 1600 x 900 card, visible only in the
preview.

**Architecture:** `share.rs` arranges what `report_between` and `period_stats` add up,
after the hidden games are removed. The page draws on a canvas: the same pixels are
shown and saved. Every line of the empreinte is one closed shape filled with one conic
gradient, so a colour depends only on the angle: no pieces, no teeth, no seams.

**Spec:** the brief of the task, the chosen mockup (variant "Final", shared colours)
and the product brief, sections 4, 6, 8 and 10. The mockup wins where they differ.

## Constraints

- Not touched: vault, covers, detection, tracker, Réglages, `data.rs`, `covers.rs`,
  `commands.rs`, `main.rs`. Nothing is wired to the shell.
- Invented titles and covers drawn in code. No file from the design kit.
- Colours of the card: roles `--card-*` of `tokens.css`, both themes on one line.
- No glow, no gradient on figures.

## Decisions

1. **Shares.** `stats.rs` gets one rule used by Aperçu and by the card: the top three
   and the rest are rounded so that they never exceed 100 (largest remainder; equal
   times get equal shares, or none of them gets the spare point). While another game
   was played, the first one never says 100. After the third game each share is
   rounded down, so the list never exceeds the share of the rest. Aperçu may move by
   one point.
2. **Lines.** 19 lines a zone. Four colours share them: each of the top three, and the
   rest in the neutral one. Each colour with hours keeps a line; every other line goes
   to the colour that lacks the most, the better ranked first on a tie. Order from the
   inside: the ranking of the period, so a colour stays at its place. Within the
   neutral lines, each game has its own when there are enough; otherwise small games
   share one.
3. **Strengthened drawing** when at most two days were played, or a single zone.
4. **Anecdote.** The busiest day, if three days were played and none equals it. Else
   the longest session, if there are three and none equals it, and the period does not
   cut it. Else nothing. A day and a duration, never an hour.
5. **Texture of a year.** Hours by quarter of month (4 a zone), aligned on the zones.
   The mockup used weeks, which drift from the months.
6. **Period.** The three periods of Aperçu, same type: same period, same totals.
7. **PNG.** Encoded by the browser, then only the chunks that make the picture are
   kept (`IHDR`, `PLTE`, `tRNS`, `sRGB`, `IDAT`, `IEND`).

## Task 1: one rule for shares

`crates/playprint-core/src/stats.rs`: `pub(crate) fn shares(parts: &[u64]) -> Vec<u64>`,
used by `period_stats` for the top and the others; `pub(crate) fn ranking(&Report)`.
Tests: 50.5/49.5 gives 51/49; three equal give 33 each; 99.7/0.3 gives 99/0; never above
100 and never a longer game with a smaller share over many invented cases.

## Task 2: figures

`crates/playprint-core/src/share.rs`:
`pub fn share_figures(sessions, hidden: &BTreeSet<GameId>, period, today, since, timezone, name) -> ShareFigures`

```
ShareFigures { from, to, trackingSince, unit, totalMs, sessions, daysPlayed,
               games: [Ranked { id, name, durationMs, sessions, percent }],  // whole, sorted
               others: { games, durationMs, percent } | null,
               zones: [Zone { start, totalMs, games: [ms in the order of `games`] }],
               texture: [ms] ,                                              // years only
               fact: { kind: day | session, day, durationMs, game } | null,
               empty: never | nothing | hidden | null }
```

Tests: `semaine.json` (18 h 42; World of Warcraft hidden: 12 h 34, 8 sessions, 2
games), `annee.json` (486 h, 226 sessions, 221 days), each alone; equality with
`period_stats` for each period; midnight, 31 December, clock changes, 28 to 31 days; the
rules of the anecdote; hidden games absent from every field; the three reasons.

## Task 3: words

`src/share/figures.ts` (types), `src/share/words.ts` (period, "Suivi depuis le", others,
anecdote, reasons), `src/format.ts` (`headline(ms)`: no minutes from 100 h).
Tests in `src/share/words.test.ts`.

## Task 4: empreinte

- `src/share/lines.ts`: `linesOf(zone, lines)`, decision 2.
- `src/share/shape.ts`: outline, smoothing, radius of each line. Pure numbers.
- `src/share/empreinte.ts`: `prepare(figures)` once, then
  `drawEmpreinte(ctx, print, { x, y, scale, colours, progress, focus })` per frame.
  `progress` goes from 0 to 1, zone after zone; `focus` is `{ game, strength }`, the place
  of a game in the ranking and how much it stands out.
- `src/shell/symbol.ts`: the path of the logo, shared with `Logo.tsx`.

Tests over every case of the preview: lines never cross nor touch, the drawing stays
in its place, same calls twice, partial drawing leaves the later zones untouched,
one game lights only its zones, allocation always adds up to 19.

## Task 5: card

- `src/share/text.ts`: fit on one line, wrap on two, cut between graphemes.
- `src/share/drawCard.ts`: `drawCard(ctx, card)`; `src/share/colours.ts`: roles read from
  the tokens for a given theme; `src/share/pictures.ts`: fonts and covers;
  `src/share/png.ts`: chunks; `src/share/file.ts`: `cardFile(card): Promise<Blob>`;
  `src/share/Card.tsx`: the canvas, or the reason when there is nothing.

Tests with a recording context: every text inside the margins, no two texts overlap,
for every case. `contrast.test.ts` gets the pairs of the card. PNG chunks listed.

## Task 6: preview

`screen=card&card=<case>&width=1600|400|both&view=card|motion|file`. Cases: year, week,
month, 28 days, empty zones, one zone, one game, 40 games, 90 %, uneven, 3 s, 3 000 h,
two days, no nickname, long nickname, emoji, other script, long titles, odd covers,
missing, loading, hidden, nothing, never. `motion` gives the time of a frame, `file` the
size and chunks of the real PNG. Checked: `dist` holds none of it.

## Task 7: documents, checks

README, AGENTS.md. `npm run check`. Captures in `.orca-shots/`. Merge `origin/dev` if it
moved.

## Review focus

- A game hidden from the card still named somewhere in the figures: absent everywhere.
- A cover that never answers: the file is made with the initials after a few seconds.
- A title without spaces, or a right to left nickname: cut inside its column.
- A period with one second of play beside 3,000 hours elsewhere: still drawn, no
  division by zero.
- A session cut by the period called the longest: no claim made.

## What C2 needs

- A command `share_figures(period: Period, hidden: Vec<GameId>) -> ShareFigures`, next to
  `stats` in `commands.rs`, calling a method of `Tracker` beside `Tracker::stats`. The
  list to hide games from is the same call with nothing hidden.
- **Covers in the file.** A canvas that holds a picture of another origin cannot be
  saved. The `cover:` scheme answers without `Access-Control-Allow-Origin`: `respond` in
  `src-tauri/src/covers.rs` must send it for the page's own origin. Until then the card
  asks for the pictures with `crossOrigin` and falls back to the initials.
- `cardFile` fails with the words to show, `emptyText` says beforehand why there is no
  card, `factText` gives the anecdote.
- `copy_png` of lot 1 expects 1600 x 900, the size of the file.
