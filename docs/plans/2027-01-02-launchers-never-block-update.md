# A launcher is not a game

> Executed inline (`superpowers:executing-plans`).

**Goal:** a program of Steam, Battle.net or Epic never holds an update back (A1), cannot be added as a game (A2), and no longer counts when it already was (A3).

**Cause:** `add_game` accepts any `.exe`, and `Rules` does not filter what the player chose. A launcher added by hand is therefore a game for the tracker and for the update check. Store detection never makes a launcher a game (`rules::is_helper`). The setup has no game check.

**Architecture:** one list in `rules.rs`, and three places that read it. `Rules::find` answers nothing for a launcher's program: counting, what is shown as played and both update checks follow from it, without a filter of their own. `GameFile::check` refuses it, which is the only door for a file of the player's. `open_windows::list` does not offer it. No database change: nothing recorded is touched.

## Interfaces

- `rules.rs`: `const LAUNCHER_PROGRAMS`, `pub fn launcher_of(path: &str) -> Option<&'static str>` (`Steam`, `Battle.net`, `Epic Games`). Recognised by program, never by title: the file name alone when it can only be the launcher's; the file name and the launcher's own folder when the name is common (`agent.exe`, `crashreportclient.exe`, `unrealcefsubprocess.exe`).
- `is_helper` (detection) is left as it is: changing it would change what is counted in games.
- `GameError::Launcher(name)`: « {name} est un launcher, pas un jeu : Playprint compte les jeux que tu lances avec. »
- `GameState::Launcher` and `GameRow::launcher`: the file of the entry is a launcher's and no known client of a detected game counts beside it.
- Screen: a notice on the game's page with « Ignorer ce jeu », its line in the lists, and no sentence that says it is counted or followed.

## Steps

1. Failing tests in `tracker.rs` for an entry made before (written through the store, as the earlier version did): never a game running, no new time, past hours kept, an open session closed at start, its state, counting again with a real game's file; a game with a similar name or in a launcher's folder is accepted and counted; adding and correcting are refused. Tests of the list in `rules.rs`, of the window list in `open_windows.rs`, of a restored backup in `vault/tests.rs`. Run, see them fail.
2. `rules.rs`, `chosen.rs`, `tracker.rs`, `open_windows.rs`. Run, see them pass.
3. Failing tests in `src/app.test.tsx` for the page and the list, then `gameText.ts`, `GamePage.tsx`, `Dialogs.tsx`, `Games.tsx`, `api.ts`, a preview state.
4. `README.md` and `AGENTS.md`.
5. `npm run check` with the limits of the brief; captures without any window; `git fetch origin`.

## Risks

- A game known only through a launcher entry stops counting. Decided: its past hours stay, and giving it the game's program makes it count again.
- The names are those known for these launchers. A program they add later would be a plain program again.
- The app cannot delete a game: an entry and its hours can only be ignored, or its sessions deleted one by one. Nothing is built for it here.
