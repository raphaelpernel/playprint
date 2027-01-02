# A launcher never blocks an update

> Executed inline (`superpowers:executing-plans`).

**Goal:** a program of Steam, Battle.net or Epic that runs is never "a game running", whatever added the game entry that names it and whatever that entry is called.

**Cause:** `add_game` accepts any `.exe`, and `Rules` does not filter what the player chose. A launcher added by hand is therefore a game for `Tracker::running_game` and `Tracker::open_game`, which every update check goes through. Store detection never makes a launcher a game (`rules::is_helper`). The setup has no game check.

**Decided (A1):** the update ignores launcher programs. Counting, sessions and recorded hours do not change. Refusing to add a launcher (A2) and no longer counting one (A3) are out.

## Rules

- One list, `LAUNCHER_PROGRAMS` in `crates/playprint-core/src/rules.rs`, read by `pub fn is_launcher_program(path: &str) -> bool`.
- Recognised by program, never by title: the file name alone when it can only be the launcher's; the file name **and** the launcher's own folder when the name is common (`agent.exe`, `crashreportclient.exe`, `unrealcefsubprocess.exe`), so that a game with such a file still blocks.
- `is_helper` (detection, open-windows mark) is left as it is: changing it would change what is counted.
- `Tracker::tick` does not keep a launcher in `running`; `Tracker::open_game` skips launcher programs among those that run. Both `running_game` users follow: the update button and the daily check.
- Unchanged: `CannotTell`, nothing looked at before activation, paused and unconfirmed games block, ignored games and unanswered titles do not.

## Steps

1. Failing tests in `tracker.rs`: a hand-added `Battle.net.exe` under an invented name, seen then left behind, and one never seen, block nothing; the three launchers with their helpers together block nothing; it still counts its session; a game beside them is still named, also in a launcher's folder or with a common file name.
   Run `cargo test -p playprint-core launcher`: they fail.
2. `is_launcher_program` with its own test in `rules.rs`, then the two filters in `tracker.rs`. Same command: they pass.
3. `README.md` (Updates) and `AGENTS.md` (the rule on updates).
4. `npm run check` with the limits of the brief; `git fetch origin`.

## Risks

- A game the player knows only through a launcher entry (the launcher added under the game's name) no longer holds the update back. That is the decision; the game's own program, added by hand, would.
- The names are those known for these launchers. A program they add later would block as today.
- The daily check may now run while only a launcher entry is "running". The screens still treat its session as play, as today.
