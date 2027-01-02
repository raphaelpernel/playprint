# Lot 4E, step 1: what the installer can look like

A study: no code of the app changed, no setup built or opened. Drawings: `docs/chief/design-shotgun/installer/` (captures in `.orca-shots/`, prefix `4e-`).

## Recommendation

1. Take **A, plain settings**: Tauri's template stays, the app's images and French "tu" come in, light background.
2. It gives the same look as an own template. It cannot remove the folder page (one click) nor the "already installed" page.
3. Cost: one small task (4 bitmaps, a language file, additions to `hooks.nsh`, 3 keys of configuration), then a check by hand on a real setup at 100 % and 150 %.
4. At each Tauri update: read the template's changes, check the texts; nothing to merge.
5. Take B only if those pages bother you: a copy of 727 lines to merge and retest at each Tauri update.

## Sources

- Template used here: `@tauri-apps/cli` 2.13.1 (`package-lock.json`), [`installer.nsi`](https://github.com/tauri-apps/tauri/blob/tauri-cli-v2.13.1/crates/tauri-bundler/src/bundle/windows/nsis/installer.nsi), [`pages/reinstall.nsh`](https://github.com/tauri-apps/tauri/blob/tauri-cli-v2.13.1/crates/tauri-bundler/src/bundle/windows/nsis/includes/pages/reinstall.nsh), [`pages/uninstall-confirm.nsh`](https://github.com/tauri-apps/tauri/blob/tauri-cli-v2.13.1/crates/tauri-bundler/src/bundle/windows/nsis/includes/pages/uninstall-confirm.nsh), [`French.nsh`](https://github.com/tauri-apps/tauri/blob/tauri-cli-v2.13.1/crates/tauri-bundler/src/bundle/windows/nsis/languages/French.nsh).
- Tauri: [Windows installer](https://v2.tauri.app/distribute/windows-installer/) (custom template, hooks, languages), [`NsisConfig`](https://v2.tauri.app/reference/config/#nsisconfig).
- NSIS: [Modern UI 2](https://nsis.sourceforge.io/Docs/Modern%20UI%202/Readme.html) (bitmaps, `MUI_BGCOLOR`), [chapter 4](https://nsis.sourceforge.io/Docs/Chapter4.html) (`ManifestDPIAware`, `SetCtlColors`, `BrandingText`). None of these pages says anything about a dark theme.
- Read on disk, in the NSIS 3.13 that Tauri downloads: `Contrib/Modern UI 2/`, `Contrib/UIs/modern*.exe` (dialog sizes), `Contrib/Language files/French.*`.

## The lines of the template that decide

| Lines of `installer.nsi` | What they mean for us |
| --- | --- |
| 3, 8 | DPI aware, per monitor: Windows does not blur the window; MUI stretches each bitmap to its box. |
| 48-49 | The hooks file is included before everything that follows: it can define things the pages read. |
| 136-137 | `BrandingText` is `bundle.copyright`, empty today. |
| 192-213 | `sidebarImage`, `headerImage`, `uninstallerHeaderImage`: one bitmap each. |
| 227-261 | Welcome, reinstall, folder, progress. Each has a fixed "before showing" function: a hook cannot remove a page. |
| 267-278 | Progress stays open (`MUI_FINISHPAGE_NOAUTOCLOSE`); `NSIS_HOOK_PREFINISHPAGE` comes after and may undo it. |
| 288-295 | Uninstaller: confirmation with the data box, then progress. |
| 309 | Our language file comes after NSIS's own French. |
| 404-509 | `Section Install`: `PREINSTALL`, the "app is running" check, then the writes. |

`reinstall.nsh`: the first choice ("Désinstaller avant d'installer") is checked unless the variable `ReinstallPageCheck` is 2; in an update it goes through without uninstalling. `uninstall-confirm.nsh`: the data box is placed in pixels (0, 100, 400 x 25 at 96 DPI).

## Wish by wish

| Wish | Plain settings (A) | Own template (B) |
| --- | --- | --- |
| Icon | Already set (`installerIcon`, `uninstallerIcon`). | Same. |
| Side image, banner | `sidebarImage`, `headerImage`, `uninstallerHeaderImage`. Banner on the right: `MUI_HEADERIMAGE_RIGHT` in the hooks. | Same. |
| Contour colours | In the images. | Same. |
| Dark | Images only. `MUI_BGCOLOR` could darken the header, welcome and finish pages, but Modern UI's `Finish.nsh` says that the text of check boxes then keeps its colour (NSIS bug 443). | Every page's background and the title bar could be dark. Push buttons and the progress bar stay light; check boxes go back to the classic look. Drawn on sheet B, not proposed. |
| French with "tu" | `customLanguageFiles` for Tauri's 28 sentences. NSIS's own are replaced by setting the same `LangString` again in that file (a warning, the build goes on: the CLI does not pass `/WX`), or by `MUI_*_TEXT_TOP` in the hooks. | Same. |
| Few pages | 4 (5 when already installed), 2 to uninstall. | 3, 2 to uninstall. |
| Sharp at 100 % and 150 % | One bitmap per setting, so a second one is needed: the hooks' `MUI_CUSTOMFUNCTION_GUIINIT` puts the 150 % one in its place (`$PLUGINSDIR\modern-wizard.bmp`, `SetBrandingImage`). | Same. |
| App's font | `SetFont "Segoe UI" 9` in the hooks, instead of Microsoft Sans Serif 8. Titles cannot use Space Grotesk. | Same. |
| Uninstaller, same look | Icon and banner. It has no page with a side image. | Same. |
| Update without a wizard | Unchanged (`/P /UPDATE /R`): a window with the bar, no click. | Unchanged. |

**What an own template costs.** `template` replaces `installer.nsi` only; its includes and the French strings still come from the CLI. So at each update of `@tauri-apps/cli`: merge the changes of the new `installer.nsi` into ours, then retest installation, update and uninstallation on real setups. That file changed 19 times in 2026 ([history](https://github.com/tauri-apps/tauri/commits/dev/crates/tauri-bundler/src/bundle/windows/nsis/installer.nsi)). A check that fails when the CLI's version changes would be needed, so that nobody forgets.

## Pages

**Today**, installation: welcome, (already installed), folder, progress (stays, "Suivant"), finish (open Playprint, desktop shortcut, both checked). No licence, no Start menu page. Reinstallation: the same with the "already installed" page, where uninstalling first is checked; choosing it opens the uninstaller in between. Uninstallation: confirmation with "Supprimer les données de l'application" (unchecked), progress (stays, "Fermer"). Update from the app: progress only.

**Recommended (A)**: welcome, (already installed, "Installer par-dessus" checked when the version there is older), folder, progress (goes on by itself), finish. Uninstallation: confirmation, progress (closes by itself). Shortest possible (B): welcome with "Installer", progress, finish.

What stays:

- **Folder**: not worth a choice for a per-user app, but A cannot remove the page. B removes it; `/D=` still works.
- **Delete my data**: unchecked, "Effacer aussi tes heures et tes réglages (définitif)". An update never erases.
- **Open at the end**: checked.

## Texts

Title bar: "Installation de Playprint", "Désinstallation de Playprint". Buttons: NSIS's own ("< Précédent", "Suivant >", "Installer", "Annuler", "Désinstaller", "Fermer", "Parcourir...", "Plus d'infos"), and "Terminer" on the last page.

| Page | Heading, then text |
| --- | --- |
| Welcome | "Installer Playprint". "Playprint compte ton temps de jeu et en fait tes statistiques. Tes heures restent sur ce PC. Clique sur Suivant pour continuer." (B, instead of the last sentence: "Si une ancienne version est là, elle est mise à jour et tes heures sont gardées.") |
| Already installed, older | "Playprint est déjà là", "Choisis comment continuer." "Une ancienne version de Playprint est installée. Tes heures sont gardées dans les deux cas." Choices: "Désinstaller l'ancienne version, puis installer", "Installer par-dessus (conseillé)". |
| Already installed, same | "Cette version de Playprint est déjà installée." Choices: "Réinstaller", "Désinstaller Playprint". |
| Already installed, newer | "Une version plus récente de Playprint est déjà installée. Il vaut mieux la garder : ferme cette fenêtre avec Annuler." Choices: "Désinstaller, puis installer l'ancienne", "Installer l'ancienne par-dessus". |
| Folder | "Où ranger Playprint ?", "Le dossier proposé convient très bien." "Playprint sera installé dans le dossier ci-dessous. Laisse-le tel quel, sauf si tu préfères un autre endroit." |
| Progress | "Installation en cours", "Encore un instant." |
| Progress, update | "Mise à jour en cours", "Playprint se rouvre tout seul." (set from `PREINSTALL` when `$UpdateMode` is 1) |
| Finish | "C'est prêt". "Playprint est installé. À la toute première ouverture, il te demande avant de compter quoi que ce soit." Boxes: "Ouvrir Playprint maintenant", "Ajouter un raccourci sur le bureau". |
| Playprint is open | "Playprint est ouvert. Appuie sur OK pour le fermer et continuer. Les heures déjà comptées sont gardées." |
| It could not be closed | "Playprint n'a pas pu être fermé. Quitte-le avec son icône près de l'horloge, puis recommence." |
| It runs with more rights | "Playprint est ouvert en administrateur, il ne peut pas être fermé d'ici. Quitte-le avec son icône près de l'horloge, puis recommence." |
| Uninstallation | "Désinstaller Playprint", "Rien n'est effacé sans ton accord." "Playprint va être retiré. Tes heures et tes réglages restent ici, pour une prochaine installation." Label "Dossier :". Box: "Effacer aussi tes heures et tes réglages (définitif)". |
| Uninstalling | "Désinstallation en cours", "Encore un instant." |
| Part of Windows missing (WebView2) | "Préparation d'un composant de Windows..." On failure: "Un composant de Windows dont Playprint a besoin n'a pas pu être installé. Vérifie ta connexion, puis relance l'installation." |
| Could not uninstall | "La désinstallation n'a pas abouti. Quitte Playprint, puis recommence." |

The two messages of our hooks (folder of another program, old version not put back) are already in "tu". Tauri's other sentences (WebView2 details, silent downgrade, old choice headers) are to be translated the same way in the language file.

**SmartScreen**, for the text of the GitHub release and the message sent with the link (not in the six lines of `latest.json`):

> Au premier lancement de l'installation, Windows peut afficher « Windows a protégé votre ordinateur » : Playprint n'a pas de certificat payant. Clique sur « Informations complémentaires », puis sur « Exécuter quand même ». Télécharge Playprint uniquement depuis cette page.

The words of Windows' own window are to be checked on a real download.

## What the building task must keep

- `-OwnFolder`, declared by `NSIS_HOOK_PREFINISHPAGE`, stays the first section, before `WebView2` and `Install`: the checks, the signal to Playprint and the wait stay before any write of the installation.
- `AllowSkipFiles off` and the copy of the program stay in `PREINSTALL`; `.onInstFailed` stays ours.
- `MUI_CUSTOMFUNCTION_GUIINIT` exists once and is already `RefuseFolderOfOthers`: the choice of the 150 % images and the checked "par-dessus" go **in that function, after the refusal**, and write in `$PLUGINSDIR` only.
- "Installer par-dessus" checked: `StrCpy $ReinstallPageCheck 2` when the installed `DisplayVersion` is older, only then (for the same version, the second choice is "uninstall"). This relies on a variable inside Tauri's page: a renaming would fail the build, not the player.
- `!undef MUI_FINISHPAGE_NOAUTOCLOSE` in `NSIS_HOOK_PREFINISHPAGE`; `SetAutoClose true` in `NSIS_HOOK_POSTUNINSTALL`.
- `release/hooks.test.mjs` and `release/installer.test.mjs` read these steps: teach them the new instructions. `release/traces.mjs` must still pass with the bitmaps.
- Left by lot 4B (replace the program in one step, against a power cut): not part of the look, not studied here. Decide it apart; it may change the choice between A and B.

## Not certain before a real setup

Nothing below could be tried: no setup was built.

- `SetFont` from the hooks, and the sizes that follow.
- NSIS sentences replaced by a second `LangString`, and no "vous" left.
- With Segoe UI at 150 %, the data box starts about 13 px above the bottom of the folder field (computed from `uninstall-confirm.nsh` and the dialog). If it shows: drop `SetFont`, or take B.
- The second bitmap at 150 %; how the images look at 125 % and 200 %.
- What the empty `BrandingText` shows today, and "Playprint" once `bundle.copyright` is set.
- The exact look of title bar, buttons and message boxes.
