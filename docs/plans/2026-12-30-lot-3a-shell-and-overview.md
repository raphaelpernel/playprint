# Lot 3A: shell, themes and Aperçu. Implementation plan

> Executed inline (`superpowers:executing-plans`), task by task.

**Goal:** give Playprint its real frame (menu, tracking card, window bar, two themes, fonts, icons), its first real screen, Aperçu, and a page that shows every screen with invented data.

**Architecture:** Rust stays the only place that measures and adds up. `report.rs` learns to look at a period, and a new `stats.rs` turns that report into what Aperçu shows. The page draws, and listens to one event. The window is created in Rust, so that its theme, its background and its size are right before it is visible.

**Tech stack:** Tauri 2, Rust, React + TypeScript, plain CSS with tokens, `@appica/icons-react`. No chart library: the bars are HTML, so they take the focus.

**Spec:** the Chief's brief for lot 3A, the MVP brief (sections 2, 4, 5, 7) and the "Contour" design kit, none of them stored here.

## Global constraints

- Every figure comes from Rust, percentages and averages included. The page only formats and draws.
- No clock and no loop in the page. Nothing is sent to it while the window is hidden.
- No database migration. The theme is one more row of `preferences`.
- Text at 4.5:1 or more in both themes. Colours only as tokens named by role.
- Transitions from 150 to 220 ms, none with reduced motion.
- Nothing from the network. Invented titles only.
- The app is never opened on this PC during this work: the preview page is the only runtime check.

## Decisions

| Subject | Decision |
| --- | --- |
| Theme | The page follows `prefers-color-scheme`, live. The choice System, Clair or Sombre is applied in Rust with the theme of the window, which WebView2 passes on to the page. So there is one rule in the page and no script to run before the first paint. |
| No flash | The window is created hidden, with the background of the theme, then shown. The style sheet gives the same background before any script runs. |
| Window bar | No Windows decorations, with the shadow kept. Tauri handles the edges and the double click on `data-tauri-drag-region`. |
| Snap layouts | Windows 11 only opens them over a zone that answers `HTMAXBUTTON`, which a web page cannot do. A small invisible child window covers the maximise button, as Windows Terminal does, answers that, and tells the page about the hover. The page button stays for the keyboard and assistive tools. |
| Size | 1280 x 800, at least 1024 x 680, both cut down to the free area of the screen. At 150 % on 1920 x 1080 that area is about 1280 x 672, less than the minimum. |
| Periods | `week` is the last 7 days with today, `month` the whole current month, `year` a whole year. The average divides by the days that are over or started, counted from the start of the tracking. |
| Start of the tracking | The oldest of the first game record and the first segment. Nothing else is stored, and it avoids a migration. |
| Chart | One tab stop, arrow keys between the bars, the exact durations in a bubble, and the same content as a hidden table. |
| Icons | Appica has all of them. Tabler and Lucide are not installed. |
| Fonts | The kit's files, converted to WOFF2 without removing any glyph. |

## What only a real window can prove

Snap layouts over the maximise button, resizing from each edge and corner, dragging, double click, maximise without covering the taskbar, the opening at 150 %, no flash at opening, the live change of the Windows theme, the program, setup and notification icons.

## Review focus

- A session that crosses midnight or New Year: counted once in each period, with only its own part of the time.
- The clock change days (23 h and 25 h): the bars still add up to the total.
- An answer for an old period that arrives after a newer one: ignored.
- A total of 1 000 hours at 1024 px: it shrinks, and never covers the symbol.
- A title of 80 characters in the card, the legend, the top 3 and the bubble: cut, with the whole title available.

## Tasks

### 1. A report over a period
`crates/playprint-core/src/report.rs`. `report_between(sessions, timezone, days: RangeInclusive<NaiveDate>) -> Report`, and `report` becomes the same over all days. `Report` gains `by_day_game: BTreeMap<(NaiveDate, GameId), u64>`. The 30 s rule still looks at the whole session.
Tests: a session across midnight is one session in each day's report and one in both; New Year by year; the 23 h and 25 h days in Paris; an empty period; a running session under 30 s; the week sample gives its known totals through a period.

### 2. The figures of Aperçu
Create `stats.rs`: `Period { Week, Month, Year { year } }`, `period_stats(sessions, games, period, today, since, timezone) -> PeriodStats` with `from`, `to`, `trackingSince`, `years`, `unit`, `totalMs`, `sessions`, `games`, `averageMs`, `top` (3 at most, with `percent`), `others`, `bars` (`start`, `totalMs`, `parts` in the order of `top` then others), `everPlayed`. `Store::tracking_since`, `Tracker::stats`, command `stats`.
Tests: the bars, the top and the others always add up to the total; percentages based on the full total; four games give an "others"; the average over started days; the years on offer; February; an absurd year does not crash.

### 3. The theme
`Theme { System, Light, Dark }` in `store.rs`, saved under `theme`, default System, also for an unknown value. `Tracker::theme`, `Tracker::set_theme`, command `set_theme`, applied to the window and its background.
Tests: default, kept after reopening, unknown value.

### 4. The window
`window.rs` builds the window from the configuration (`create: false`): theme, background, size, centred on the free area, then shown. `snap.rs` holds the child window of the maximise button. Rights of the page: drag, double click, minimise, maximise, close, read the maximised state.
Tests: `fit` at 100 %, 150 % and on a tiny screen; the child window of a hidden parent answers `HTMAXBUTTON`, follows the size and reports the hover.

### 5. Icons
The kit's `.ico` for the program, the setup and the shortcuts. Notification icons at 16, 20, 24 and 32 px, in three states with different shapes: normal, pause bars, exclamation mark.
Test: each status gives its icon.

### 6. Foundations of the page
`src/styles/` (tokens, base, one file per part), fonts and licences, `Icon`, `Cover` with initials. `src/theme.ts`.
Tests: initials, dates, durations; a test reads the tokens and computes the contrast of every pair.

### 7. The preview page
`preview.html`, `src/preview/`: invented data behind Tauri's own test doubles, so that the real `main.tsx` runs unchanged. `npm run screens`. State, theme and screen from the address or a small selector. Not an input of the build, checked on `dist`.

### 8. Shell and Jeux
`Shell`, `Sidebar`, `TrackingCard`, `WindowBar`. The plain screen moves to `Library.tsx`. The image copy test leaves the page. The validation scripts go to Jeux first.
Tests: words of the card for each state.

### 9. Aperçu
`overview/`: hero, period choice, chart, top 3, and the empty, short, long and failing states.
Tests: scale of the axis, dates, size of the total.

### 10. Checks and documents
Captures at 1280 x 800, 1024 x 680, 2560 x 1080 and at scale 1.5, both themes, next to the mockups. Contrast measured on the pixels behind the text of the hero. `npm run check`. README, AGENTS.md, `docs/lot-3a-verification.md` for the single pass on the real window.
