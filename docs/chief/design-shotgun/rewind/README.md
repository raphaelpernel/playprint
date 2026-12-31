# Design shotgun: Rewind, share card and empreinte

Throwaway mockup. **All data is fictional** (invented games, sessions, nickname and covers).

## Question

What should the Rewind, its share card and the empreinte look like, and how does the empreinte show the games played?

## Variants

- **A · Sillons**: the empreinte grows month by month and runs through all the views.
- **B · Affiche**: large type only, the empreinte appears at the end as a few heavy lines.
- **C · Podium**: inside the app shell, covers in front, the empreinte as the setting.
- **Final**: the Rewind of A, ending on a card with A's blue and B's layout.

## Choice (2026-12-31)

**Final, with shared colours** ("Couleurs : partagées"), everything else as shown:
[open the chosen view](index.html?v=f&colors=shared).

Why: every game played counts in the drawing, not only the first of each month.

A, B and C are kept as an archive.

## To fix when building

- On the card, "Et N autres jeux" sticks out past the right end of the line above it.
- On the card, a two-line title pushes the percentage against the bottom edge.

## Open it

From the repository root, so that the app's tokens and fonts load:

    python -m http.server 8765 --bind 127.0.0.1

then http://127.0.0.1:8765/docs/chief/design-shotgun/rewind/index.html

Every setting of the panel is kept in the address. `panel=off` hides the panel.
