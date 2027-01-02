# Lot 4E, step 2: the styled installer, direction A. Implementation plan

> Executed inline (`superpowers:executing-plans`), task by task.

**Goal:** the setup and the uninstaller have the app's images, colours and words, without an own template, and the owner can look at every real page with one command.

**Architecture:** Tauri's template stays. What is ours is `src-tauri/installer/`: `hooks.nsh`, `French.nsh` (all the words), `images/` (four bitmaps drawn by `release/images.mjs`). Tests read the template inside the CLI that is installed, compile our words with Tauri's NSIS, and measure the dialogs. The command for the owner is a third use of `scripts/pass.ps1`.

**Spec:** `2026-12-31-lot-4e-installer-study.md` (texts, what must be kept) and the Chief's brief, not stored here.

## Constraints

- No setup, uninstaller nor script of `scripts/` is run, except `scripts/pass/test*.ps1`. No window is opened.
- The handover of an update does not change: checks, signal and wait stay where they are. In `RefuseFolderOfOthers`, the refusal stays first.
- No own template, no version change, no key.

## Decisions

| Subject | Decision |
| --- | --- |
| Font | NSIS's own. Measured from the dialog of NSIS and Windows' fonts: with Segoe UI 9 the folder field ends at 130 px for a box at 125 (125 %), and 162 for 150 (150 %). With the default font it always ends above. So no `SetFont`, and the images take the sizes of the default font: 164 x 314 and 150 x 57, then 245 x 483 and 225 x 88. A test measures it again. |
| Images | Drawn by a small program of ours, in plain JavaScript, without a browser nor a font: the letters are outlines kept beside it. Same bytes on every PC, which a test checks. |
| Centre of the side image | Lines at equal distances of one small triangle: they can neither cross nor pile up. |
| Which set | The 100 % images below 120 DPI, the 150 % ones from there: nearer to the box at 125 %, and the only ones large enough at 200 %. Windows stretches them. |
| "Par-dessus" | `$ReinstallPageCheck` is 2 only when `SemverCompare` says that the installed version is older and that version is known. |
| Two sentences for one string | Tauri has one string for "uninstall first" whether the installed version is older or newer. Ours reads a variable chosen after the same comparison. |
| "Mise à jour en cours" | The same way, chosen with the images: right from the first moment of the window, and the hooks around the program do not move. |
| Branding | `bundle.copyright` is "Playprint": left empty, NSIS writes its own name there. |
| Abort messages | On one line of 300 units. Those of the study that do not fit are shortened, and a test measures them. |
| Template watched | `release/template.test.mjs` reads the template inside `@tauri-apps/cli`, so it fails as soon as the package changes, before any build. |
| The owner's command | `npm run setup:pages`. The owner clicks, the script recognises each page by its controls, takes its picture with `PrintWindow`, and reads the two choices. Setups of `npm run update:build`, folder, marks, cleaning and watch of `npm run update:try`. It closes and removes what it made, except the pictures and the report. |
| After "Terminer" | The script unticks "Ouvrir Playprint Test" once the picture is taken: opened from there, the app would be one more thing to close. |
| Cancel, then a second click | "Mettre à jour" and "Installer" wait 0.7 s when they take the place of "Annuler", for whatever reason the download ended. |

## Tasks

1. **"Annuler" fix.** `src/ui/useHeldAfter.ts`, `UpdateStrip.tsx`, `Updates.tsx`. Test in `app.test.tsx`: mouse, key, both places, then a click that counts.
2. **Images.** `release/images.mjs`, `release/letters.mjs`, `src-tauri/installer/images/*.bmp`, `release/images.test.mjs` (same bytes, sizes, colours, lines that never touch). The drafts stay in `docs/chief`, whose page says what was chosen.
3. **Words and hooks.** `French.nsh`, `hooks.nsh`, the configuration. `release/words.nsi` and `words.test.mjs`: each page's sentence as the compiled program says it, nobody is told "vous", and it fits. `hooks.test.mjs` knows the new steps and their order.
4. **Template watched.** `release/template.mjs`, `template.test.mjs`. Each line we rely on, with what depends on it, and tried on a changed template.
5. **A built setup.** `release/look.mjs`, asked by `release/build.mjs` too and by `npm run setup:check`: images and words inside, no "vous", no trace.
6. **The owner's command.** `Win.Controls` in `windows.cs`, `scripts/pass/pages.ps1`, `-Pages` in `pass.ps1`, `scripts/pass/test-pages.ps1` which stops at every point.
7. **Documents**, then `npm run check`, then the setups of the test identity, looked into and never run.

## Review focus

1. Cancel in the middle of a page, or another folder chosen: the command says so and leaves nothing.
2. A page that goes too fast to be seen: said, never called a failure of the installer.
3. An update started by Playprint: no wizard, same codes, same order.
4. An installed version without a number, or newer: "par-dessus" is not checked.
5. A Windows at 125 % or 200 %: the images are stretched, nothing overlaps.

## After the first review

| Subject | Decision |
| --- | --- |
| A folder typed between two looks | The script that watches can always be late, so the test setup itself refuses, in its first section and before the first page: any folder but the one of the pass, or no pass. The real setup holds nothing of it. The silent update gets the folder from the app, which got it from the pass. |
| By hand | A test setup started by hand refuses. The long try by hand of lot 4B is gone: the guided one shows the main part, tests the rest. |
| Lines of the template | The expected lines are told page by page, with what is lost without them. The rest is a print of each part, so that no line can go without a word. |
| Order of the words and the images | Free: one reads the registry and sets variables, the other reads the scale and writes two temporary files. Neither reads what the other made, and both end before the first page. |
| A doubt about the folder | A "NOTE" with both values, and the pages go on: the setup refuses by itself. The first three tries of the owner stopped there, on a difference that the real pages, opened out of sight, never showed. |
| What was not seen | "PAS VU", and the end is "Pas concluant". A page without its picture is not a page shown. |

## After the second review

| Subject | Decision |
| --- | --- |
| What this is for | Whatever the owner clicks, types or closes, a stop at any moment, and a test setup opened by mistake. Not someone who forges a mark: no proof of a live pass. |
| The folder | Already there, an ordinary one, like the one of the pass, and the three lines of the mark are read. The marks are in 16 bits, which NSIS reads whatever the accents. |
| "Désinstaller avant" | Refused by the uninstaller of the test identity, when it runs from its own folder: only a setup starts it there. Code 1 is what Tauri's page takes for "Annuler", and it comes back. |
| `validate-update.ps1` | Removed. Two things that only it checked are at the end of the block `update` of the pass: a setup run over an open Playprint, and the uninstallation that erases. |
| The older validations | `Initialize-Test` refuses a folder that is there, rather than emptying it. |
| A sure failure | Recorded before the picture, and not lost without it. |

## Not verified here

No real page is seen: the pictures come from the owner's run.
