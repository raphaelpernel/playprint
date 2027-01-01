# Design shotgun: installer

Drawings of the NSIS wizard. **All data is fictional** (the user name, the folder, the sizes). Nothing here was taken from a running setup: no setup was built or opened.

## Question

Can the installation wizard look like the app, and with how much work?

## Variants

- **A · Plain settings** (recommended): Tauri's template as it is, images, texts, and additions to the hooks file the app already has.
- **B · Own template**: a copy of Tauri's template without the folder page and the reinstall page.

The study, with the sources: [the plan](../../../plans/2026-12-31-lot-4e-installer-study.md).

## Choice

**A**, chosen by the owner on 1 January 2027. He decides again after seeing the real pages. Built from [this plan](../../../plans/2027-01-01-lot-4e-installer.md): the images that ship are drawn by `release/images.mjs`, those of this folder stay as drafts.

## What is faithful and what is not

Positions and sizes come from the dialog resources of NSIS 3.13 and from Modern UI 2, in dialog units, with the base units of Segoe UI 9 pt measured on Windows 11 (7 x 15 px at 100 %, 10 x 25 px at 150 %). Title bar, buttons, check boxes, progress bar and message boxes are imitations of Windows 11: line breaks and a pixel here and there may differ on the real installer.

## Images (drafts)

In `images/`, 24-bit BMP, made from the symbol (`src/shell/symbol.ts`) and the colours of `src/styles/tokens.css` by `art.html`.

| File | Size | Where | Colours |
| --- | --- | --- | --- |
| `side-100.bmp` | 191 x 362 | welcome and finish pages | dark: `#090b11`, `#f6f8ff`, `#a6b0c3`, symbol `#aeedff` `#639dff` `#7974ff`, lines `#639dff` |
| `side-150.bmp` | 273 x 603 | same, at 150 % | same |
| `header-100.bmp` | 175 x 66 | top right of the other pages, and of the uninstaller | white, symbol `#00a5ff` `#1259fa` `#3433ee` |
| `header-150.bmp` | 250 x 109 | same, at 150 % | same |

The icon stays `src-tauri/icons/icon.ico`: it already holds 16 to 256 px.

The sizes are those of Segoe UI 9 pt. With NSIS's own font they would be 164 x 314 and 150 x 57 (the sizes NSIS and Tauri recommend), and 245 x 483 and 225 x 88 at 150 %.

## Draw again

From the repository root, with Pillow and Microsoft Edge. No window opens:

    python docs/chief/design-shotgun/installer/render.py

It writes the bitmaps in `images/` and the captures in `.orca-shots/` (not committed): `4e-<a|b>-<page>-<100|150>.png` and `4e-<a|b>-comparison.png`. `index.html` also opens in a browser: both sheets, or one page with `?dir=a&page=05-fin&dpi=144`.
