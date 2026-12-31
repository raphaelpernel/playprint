# Lot 4B: updates inside the app. Implementation plan

> Executed inline (`superpowers:executing-plans`), task by task.

**Goal:** a player who installed Playprint gets the next version from the app: one click, a progress bar, the app comes back, hours intact.

**Architecture:** the Tauri updater plugin asks, downloads, verifies and launches. Around it, `src-tauri/src/update/` holds a state machine without Tauri (`mod.rs`), tested with a fake release, and the real source (`github.rs`), tested against a local server. The page only shows the state Rust gives. The replacement of the app goes through the gate of lot 4A, with a copy of the data first.

**Spec:** the Chief's brief for lot 4B and the MVP brief (sections 1, 2, 8, 10), not stored here.

## Global constraints

- Nothing is downloaded or installed without a click. No Windows notification, no window coming forward, no sound, nothing during a game.
- Off, or before the player was told: no automatic request at all.
- Only a higher version, never a prerelease, only from this repository's releases over HTTPS, only signed with our key.
- Never print the private key nor its password. Only the public key is here. `npm run check` and ordinary builds need no key.
- No setup is run, the app is not opened, no script of `scripts/` is started.
- Out: look of the installer, Rewind, sharing, Aperçu, Jeux, game page, version number, publication.

## Decisions

| Subject | Decision |
| --- | --- |
| Address | `https://github.com/raphaelpernel/playprint/releases/latest/download/latest.json`. GitHub's "latest" already leaves prereleases out; the comparison refuses them again. The address carries no variable, not even the version. |
| Where a file may come from | The address in `latest.json` must be under this repository's `releases/download/`. Redirections stay on `github.com` and `*.githubusercontent.com`, over HTTPS. With another endpoint (test identity), only that same origin. |
| Signature | `requireSignedVersion`: the version is inside the signature, so an old signed setup cannot be announced as a new one. |
| Development build | No endpoint: it must never offer the real setup. |
| Test identity | Local address and `dangerousInsecureTransportProtocol` only in `tauri.test.conf.json`. A real try replaces the public key by a throwaway one, so our key never signs a test setup. |
| Consent | One preference, `update_check`: absent = not told yet, `1`, `0`. A new player answers it in the last step of the first launch (on by default). Everyone else sees one notice, and nothing is asked of GitHub by itself before they answer it. "Vérifier maintenant" is a click: it always works. |
| Rhythm | 30 s after the start (Windows may still be connecting), then a day after the last try, whatever its result. A minute-long wait between two looks at the clock. Postponed while a game runs. A failure stays silent. |
| A game is running | Not only the one in the foreground: the tracker remembers the processes of games it saw, and asks Windows whether they still run. Nothing new is observed. |
| Game that starts during the download | The download ends, the installation waits for a click once the game is closed (`ready`). |
| "Plus tard" | Kept in memory for that version: it comes back with the next version or the next start. Réglages always shows it. |
| Before installing | One lock (`Data::alone`), gate closed, session ended and saved (`Tracker::hold`), game checked again, copy in `copies/Avant mise à jour <date>.playprint` (the last two are kept), mark `update_installing`. Any refusal undoes it all and the tracking goes on. |
| Launch | By the plugin: `/P /UPDATE /R`, without the arguments of this start, since `--hidden` would hide the window. The icon near the clock is hidden just before, and comes back if Windows refuses. |
| Setup that fails | `installer/hooks.nsh`: the program is copied before it is replaced, put back if the setup fails, and Playprint is opened again. It finds the mark with another version and says that nothing was installed. |
| What belongs to this PC | `update_check`, `update_checked`, `update_installing` stay in a restore, like the pause. After a recovery the notice comes back. |
| Page rights | None on the plugin: the page only calls our commands. |

## New dependencies

| Crate | Why | Licence |
| --- | --- | --- |
| `tauri-plugin-updater` 2.14, `native-tls` and `system-proxy` only | Chosen by the owner. Windows' own TLS and certificates, like the covers; no `rustls`, no `zip` | MIT or Apache-2.0 |
| `reqwest` 0.13, no feature | Already there through Tauri. Named only to refuse redirections elsewhere and to limit silences | MIT or Apache-2.0 |

No npm package.

## Review focus

1. GitHub answers 404, a login page of a hotel, or a release without a setup: a plain sentence, the app unchanged.
2. The setup is launched while Windows started Playprint hidden: the window must come back visible.
3. A game left in the background for more than two minutes: its session is over, but it still runs. Refused.
4. A choice "off" on this PC, then a restore of a backup made with it on: stays off.
5. A download that never ends: given up after 30 s of silence, and "Annuler" answers at once.

## Tasks

### 1. Signing key
In the project's secrets folder, outside every workspace, with `tauri signer generate`, its output sent nowhere. Sign and verify a temporary file. Public key in `tauri.conf.json`.

### 2. Store and tracker (`playprint-core`)
`Store`/`Tracker`: `update_check() -> Option<bool>`, `set_update_check(bool)`, `update_checked() -> Option<i64>`, `set_update_checked(i64)`, `set_update_installing(Option<&str>)`, `take_update_installing() -> Option<String>`; `finish_first_launch(activate, choice, updates: Option<bool>)`; `Tracker::running_game(&mut self) -> Option<String>`; `Overview::running`.
Tests: absent is not a yes; the first launch writes it with the rest or not at all; a restore keeps the three rows of this PC; a game in the background for five minutes still runs, then ends; nothing new is looked at while paused.

### 3. Vault
`copy_before_update(held covers, now) -> Result<PathBuf>`: verified copy, two kept. `last_copy` only answers for restores. The erasure removes both kinds.
Tests: the copy can be restored with the same totals; a third one removes the first; a full disk leaves nothing.

### 4. State machine (`src-tauri/src/update/mod.rs`)
`Updates { check, download, cancel, install, postpone, tick, view }` over two traits: `Source`/`Release` (GitHub) and `Host` (tracker, gate, page).
Tests: off or not told, no request in ten days; start then once a day; silent automatic failure; a click while an automatic check runs shows its result; every failure keeps the offer and the app; cancel; "Plus tard"; game before, during and after the download; two clicks, one download.

### 5. Real source (`src-tauri/src/update/github.rs`)
Tests on a local server with a throwaway signature: higher, same, older, prerelease; 404, 500, not JSON, no Windows entry, other address, other redirection; cut, silent and too large download; altered file, other key, older setup announced as newer; headers hold nothing about the player; configuration of the real build.

### 6. Shell
Commands, thread, `data::install_update`, tray, capabilities untouched. Tests on invented data: the session is ended and in the copy; refused during a restore; a refusal gives the tracking, the pause and the gate back.

### 7. Setup and tools
`hooks.nsh`, `tauri.release.conf.json`, `release/` (build with the key read by path, `latest.json` made and checked, real try with the test identity). A real setup is built and never run: its signature is verified and the local address looked for in it.

### 8. Page
`src/update/`: strip under the screens, which covers and moves nothing, part "Mises à jour" in Réglages, first launch, `leaves.ts`. Preview states `update*`. Both themes, 1280 x 800, 1024 x 680, 150 %, keyboard.

### 9. Documents
`docs/RELEASING.md`, `docs/lot-4b-verification.md`, README, AGENTS.md, "Who writes" of lot 4A. `git fetch`, merge `origin/dev` if it moved, `npm run check`.
