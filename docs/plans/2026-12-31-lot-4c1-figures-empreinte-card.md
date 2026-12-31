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

1. **Shares.** `shares` in `stats.rs` is the one rule, for Aperçu and for the card, over
   the whole ranking. A game under 1 % shows "< 1 %" and never gains a point. The others
   are rounded down; those that lost one half or more may gain one point, the greatest
   loss first, equal times together or not at all, while the shares and the real weight
   of the games under 1 %, rounded up, stay at 100 or less. An exact share never changes.
   "Et N autres jeux" is what the top three leave, as displayed, so it takes what each
   of them lost or gained: it can be almost three points above its real weight (six equal
   games give 52 for 50), or a point and a half under it, and so differ from the only
   game it stands for.
2. **Lines.** 19 lines a zone. Four colours share them: each of the top three, and the
   rest in the neutral one. **The guarantee of one line is for a colour, not for a game:
   proportion comes first.** Each colour with hours keeps a line; every other line goes
   to the colour that lacks the most, the better ranked first on a tie. Order from the
   inside: the ranking of the period, so a colour stays at its place. Within the
   neutral lines, each game has its own when there are enough; otherwise the small games
   share them, and choosing one of them lights the line it shares.
3. **Strengthened drawing** when at most two days were played, or a single zone. It
   leaves little by little during the first five minutes of a third day or of a second
   zone (`outsideTwoDaysMs` says the first one). Its dashes keep their places.
4. **Anecdote.** The busiest day, if three days were played and none equals it. Else
   the longest session, if there are three and none equals it, and the period does not
   cut it. Else nothing. A day and a duration, never an hour.
5. **Texture of a year.** Hours by quarter of month (4 a zone), aligned on the zones.
   The mockup used weeks, which drift from the months. It only digs, between the middles
   of two months: a month is never drawn above its hours.
6. **Period.** The three periods of Aperçu, same type: same period, same totals.
7. **PNG.** Encoded by the browser, then only the chunks that make the picture are
   kept (`IHDR`, `PLTE`, `tRNS`, `sRGB`, `IDAT`, `IEND`).
8. **Size of a zone.** At its middle, a zone is as large as its own hours say and nothing
   else: more hours are never smaller, equal hours are equal, no hours are neither
   coloured nor swollen. The soft part is between two middles, by a monotone curve that
   never goes past either of them.
   A session that starts never makes the drawing jump: the size, the colour and all they
   change around come from nothing in five minutes (or 30 % of the most played zone when
   the whole period is shorter).
   At its middle, the colour and the lit game of a zone are its own too, at any stage of
   its presence: its neighbours only weigh between two middles.
9. **No star.** 31 narrow days at full height would be spikes. When a side would climb
   more than the width of a zone, the whole drawing gets flatter by one factor, so the
   order of the days is kept.
10. **No crossing.** Both sides of a line are on the ray of each point, in order from the
    centre, and a line takes at most 72 % of the room. On steep sides it gets thinner.
11. **Speed.** The shapes and colours of a moment are kept with `print`. A frame that only
    lights a game builds no shape, and only the lines of that game get new colours. While
    the zones come, only the colours of those that move are worked out again.
12. **Fonts.** The file waits five seconds for them, then fails with the words to show: it
    is never made with other fonts. On screen the card is drawn after a second with what
    there is, and again when they come. A new request is drawn before the next paint, with
    the letters and covers already there: a game just hidden never stays on screen.

## Task 1: one rule for shares

`crates/playprint-core/src/stats.rs`: `pub(crate) fn shares(parts: &[u64]) -> Vec<u64>`,
used by `period_stats` and by `share_figures` for the whole ranking;
`pub(crate) fn ranking(&Report)`. Tests: 50.5/49.5 gives 51/49; three equal give 33 each;
59.9/39.9/0.2 gives 60/39/0; four equal and a small one give 24 each; never above 100, room
left for a "< 1 %", never a longer game with a smaller share, over many invented cases.

## Task 2: figures

`crates/playprint-core/src/share.rs`:
`pub fn share_figures(sessions, hidden: &BTreeSet<GameId>, period, today, since, timezone, name) -> ShareFigures`

```
ShareFigures { from, to, trackingSince, unit, totalMs, sessions, daysPlayed, outsideTwoDaysMs,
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
- **The date the tracking started.** That method gives `share_figures` the day of
  `Store::tracking_since_without(&hidden)`, with the same `hidden`, never the one of
  `Store::tracking_since`: "Suivi depuis le" would say when a hidden game was added or
  played. With nothing hidden both are the same.
- **A file already asked.** `cardFile` only knows the request it was given. If a game is
  hidden while a file is being made, drop that file and ask again: do not copy or save it.
- **In motion.** Call `prepare` once for each `ShareFigures`, and keep that object and
  the colours of `cardColours` from a frame to the next: what is kept hangs on them.
- **Covers in the file.** A canvas that holds a picture of another origin cannot be
  saved. The `cover:` scheme answers without `Access-Control-Allow-Origin`: `respond` in
  `src-tauri/src/covers.rs` must send it for the page's own origin. Until then the card
  asks for the pictures with `crossOrigin` and falls back to the initials.
- `cardFile` fails with the words to show, `emptyText` says beforehand why there is no
  card, `factText` gives the anecdote.
- `copy_png` of lot 1 expects 1600 x 900, the size of the file.
