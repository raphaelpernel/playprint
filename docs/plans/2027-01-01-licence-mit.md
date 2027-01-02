# Playprint under the MIT licence

**Goal:** say clearly that Playprint is MIT, and keep the licences of what it holds from others right (item #265).

**Decisions:** holder "Copyright (c) 2026-2027 Zettael" (the owner's pseudonym, wherever an author or holder is written). No code, screen, setup or version change.

## Steps

1. `LICENSE`: the official MIT text. Check: same text as `public/licences/Appica-Icons-MIT.txt` but for the copyright line.
2. Manifests: `license = "MIT"` in `[workspace.package]`, `license.workspace = true` in the three crates, `"license": "MIT"` in `package.json` and the root entry of its lock. Check: `cargo metadata --locked`, `npm ci --dry-run` or `npm run check`.
3. `README.md`: a "Licence" section. `AGENTS.md`: replace the "decided before the first shared version" line.
4. Third parties: compare what is shipped (npm runtime dependencies, crates of `cargo tree -e normal` for `x86_64-pc-windows-msvc`, fonts, icons, assets) with `public/licences`. Missing notices go in `public/licences/Third-party-notices.txt`, written from the licence files of the packages. Check: every shipped package is named in it, no path of this PC.
5. `npm run check` with the three job limits.

## Risks

- The new notices file is embedded with the page but "Voir les licences" does not show it: that needs code, out of scope. Report it.
- The file does not follow a dependency change by itself: say so in `AGENTS.md`.

## Second round: the app gives the notices (chief's decision, full lane)

6. `src/app.test.tsx` first: "Voir les licences" gives Playprint's MIT text first, loads the other notices only when asked, and Tab reaches the texts.
7. `src/settings/OtherLicences.tsx` (new, loads `Third-party-notices.txt` on a click, one block per text, out-of-sight blocks not laid out); `Dialogs.tsx` gains two entries; `Dialog.tsx` counts `tabindex="0"` in its Tab turn, which it did not: the texts could not be reached by keyboard. Preview state `licences`.
8. `release/notices.test.mjs`: every shipped npm and Windows Rust package is listed with its version. Add Appica Icons to the list.
9. `npm run check`, two captures of the preview (light and dark) in Orca's browser.
