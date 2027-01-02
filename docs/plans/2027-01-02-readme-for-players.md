# README for players

**Goal:** a player who lands on the repository understands what Playprint does, sees it and downloads it. Technical content moves to `docs/`.

**Describes:** the published 0.4.1 (tag `v0.4.1`).

## Files

- `README.md`: rewritten in French, with "tu". Order: icon, name, one sentence, links; screenshot; what it does; the shared card; install; data and network; short questions; developers and licence.
- `docs/DEVELOPMENT.md` (new, English): build tools and commands, screens in a browser, how it behaves, covers and updates, data, save and restore, further documents, licences.
- `docs/images/`: `overview-light.png`, `overview-dark.png`, `card.png`, each under 500 KB.
- `src/preview/states.ts`: one state, `readme`, with no game picture (initials), so the screenshots can be taken again. Never built.
- `AGENTS.md`: tools are now in `docs/DEVELOPMENT.md`; one rule for what the README is. `docs/RELEASING.md` says nothing about the README: unchanged.

## Steps

1. Add the `readme` preview state. `npm ci`, serve with `npm run screens`, capture with a headless Chromium (script outside the repository), look at each picture.
2. Write `docs/DEVELOPMENT.md` from the sections removed from the README.
3. Write `README.md`. Each statement is checked against a file of the code.
4. Update `AGENTS.md`.
5. Render with `gh api markdown` and GitHub's stylesheet, headless: desktop light, desktop dark, narrow. Save in `.orca-shots/`.
6. `npm run check`.

## Risks

- A statement that is true of the code but not what a player sees: names are copied from the components.
- The setup may fetch WebView2 from Microsoft: said with the network calls.
- The preview gives invented games a Battle.net origin: no captured screen shows origins.
