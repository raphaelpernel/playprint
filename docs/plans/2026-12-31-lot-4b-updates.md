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
| Where a file may come from | The address in `latest.json` must be under this repository's `releases/download/`. Redirections stay, over HTTPS, under this repository's `releases/download/` and `releases/latest/download/`, or on the hosts that serve the files: `release-assets.githubusercontent.com` ("Needed for downloading release assets" in GitHub's documentation, [Self-hosted runners reference](https://docs.github.com/en/actions/reference/runners/self-hosted-runners); also where a public release sent us on 2026-12-31) and `objects.githubusercontent.com` (same page, for the updates of GitHub's own runner, which are release files). Never `*.githubusercontent.com`, where anyone can put a file. With another endpoint (test identity), only that same origin. |
| Size of the answers | `latest.json` is asked by our own request, since the plugin reads an answer of any size: 64 KB at most, whether the size is announced or not. The plugin then compares and chooses as usual (`restore_update`). 2,000 characters of the notes are read, six lines of 160 shown. The setup: 200 MB at most. |
| Signature | `requireSignedVersion`: the version is inside the signature, so an old signed setup cannot be announced as a new one. |
| Development build | No endpoint: it must never offer the real setup. |
| Test identity | Local address, `dangerousInsecureTransportProtocol` and another public key only in `tauri.test.conf.json`: the key of the automated tests, whose private half no longer exists, so an ordinary test build accepts no setup at all, ours included. A real try replaces it by a throwaway one. |
| Consent | One preference, `update_check`: absent = not told yet, `1`, `0`. A new player answers it in the last step of the first launch (on by default). Everyone else sees one notice, and nothing is asked of GitHub by itself before they answer it. Allowed or not, nothing either before the tracking was activated once, or GitHub answered to "Vérifier maintenant"; a pause does not stop the checks. "Vérifier maintenant" is a click: it always works. The permission is read again right before the request. |
| Rhythm | 30 s after the start (Windows may still be connecting), then a day after the last try, whatever its result. A minute-long wait between two looks at the clock. Postponed while a game runs. A failure stays silent. |
| A game is running | Not only the one in the foreground: the tracker remembers the processes of games it saw, and asks Windows whether they still run. When the player clicks, and again as the very last step before the setup starts, Playprint also looks at the files of all the programs that run (`Tracker::open_game`): a game may have started during the copy, or during a pause, when nothing is observed. Nothing of it is kept, and nothing is looked at before the tracking was activated. A program that Windows refuses to identify is not recognised, as in the tracking. If Windows does not give the list of the programs, that is not "no game": nothing is downloaded nor installed, and it is said. |
| Game that starts during the download | The download ends, the installation waits for a click once the game is closed (`ready`). |
| "Plus tard" | Kept in memory for that version: it comes back with the next version or the next start. Réglages always shows it. The daily check and "Vérifier maintenant" go on, also when the file is already there. The same version keeps its file if its signature still matches; any other answer of GitHub takes its place, a version taken back included. |
| Before installing | The setup gets ready first, the tracking going on. Then one lock (`Data::alone`), still tracking: copy in `copies/Avant mise à jour <date>.playprint` (the last two are kept, once the new version has started), and mark `update_installing` with both versions and the name of that copy. Then the gate closes, for a moment only: same data, no game, session ended and saved (`Tracker::hold`), no game again, authorization. Nothing is observed since `hold`: after two seconds, nothing is authorized. The game is looked at before `hold` too, so that a refusal never cuts its session in two. Any refusal undoes it all and the tracking goes on. |
| Launch | By us, not by the plugin (`update/held.rs`): the setup is written, kept open against writing and deletion, read again and verified through that handle, then started with `/P /UPDATE /R` and its three signals. The arguments of this start stay out, since `--hidden` would hide the window. Its first step takes back the handles from the programs that it would start. It is put in a job of Windows before its first instruction: whatever it starts ends with it. Limit: this is hardening. A program that runs as the player could already replace Playprint itself. |
| Handing over to the setup | Our section comes before Tauri's: until Playprint ended, not even the folder is created. Three handles without a name, inherited by the setup alone and given by number: `/WAITED=` (ready), `/DECISION=`, `/ENDING=` (this Playprint, to see it end). Without a name, nothing can exist before, and another program can neither find nor imitate them. The setup does all that can refuse and writes nothing (folder, program that can be read, room on the disk), says that it is ready, then waits for our end, ten minutes at most: our copy of the data may be long. `decision` is the only point of decision: a token that Windows gives once. Playprint takes it to authorize, then closes; the setup takes it to give up. Whoever comes second knows it, so the two never decide differently, whatever the order at the limit. Not ready in a minute, a game, other data, a doubt: no authorization, the setup and all that it started are ended (ten seconds at most), Playprint stays and says why. Dead at the moment of the authorization: Playprint stays too, since the setup writes nothing before our end. The setup waits for that end 30 seconds at least: a Playprint that wakes up more than five seconds after its decision stays open, and ends the setup. A setup that Windows does not end is said (`Problem::Lingers`), and finds the decision given back. Codes: 3 no room, 4 folder of another program, 5 not authorized, 6 program that cannot be read, 7 Playprint did not end. |
| Other data | An erasure, a restore or a recovery ends the check, the offer, the download and the file (`Updates::forget`, with the gate closed). Each wait remembers the data it began with: the date of a check is written through `with_same`, an installation is refused if the data is another one (`Whole::replace_app`). The day of the last try stays: it is about this PC. |
| Two identities, two folders | `installer/hooks.nsh` refuses a folder that holds the program or the uninstaller of the other identity, or an uninstaller that nothing links to this product: before the first page, then in the first section, before any write. Whatever the folder comes from: earlier installation, `/D`, page of the folder. |
| Setup that fails | `installer/hooks.nsh`: once authorized and Playprint ended, the program is copied before it is replaced, put back if the setup fails, and Playprint is opened again. A failure before the first change of the program opens the one that is there at once. The setup says it to the Playprint that it opens (`--not-installed`), which then says that nothing was installed. The mark alone says nothing: with the same version there, it is what a refusal could not remove, and it is put away with its copy, quietly (`settle_update`). A copy that cannot be put back runs nothing and says so. The new version deletes `.exe.old` when it starts. **Accepted limit:** a setup killed by force after the authorization, or a power cut, opens nothing and says nothing at the next start. So does a PC frozen exactly between the last check of Playprint and its end. Killed before it writes the program, the old one is whole and the player opens it. |
| Traces of the PC that builds | `trim-paths` in the release profile. `release/traces.mjs` unpacks the setup and refuses it if it finds the user name, the profile or the project's folder. |
| What belongs to this PC | `update_check`, `update_checked`, `update_installing` stay in a restore, like the pause. After a recovery the notice comes back. |
| Page rights | None on the plugin: the page only calls our commands. |

## Left for the installer

The next task decides about a setup template of our own. A point for it: today the program is written in place, so a power cut during that second can leave one that does not open, and no hook runs after a power cut. The new program should be written beside, flushed to the disk, then take the place of the old one in one step (`ReplaceFile`, or `MoveFileEx` with replace and write-through). Until then, `docs/RELEASING.md` says what the player does.

## New dependencies

| Crate | Why | Licence |
| --- | --- | --- |
| `tauri-plugin-updater` 2.14, `native-tls` and `system-proxy` only | Chosen by the owner. Windows' own TLS and certificates, like the covers; no `rustls`, no `zip` | MIT or Apache-2.0 |
| `reqwest` 0.13, no feature | Already there through Tauri. Named to ask for `latest.json` with a limit, refuse redirections elsewhere and limit silences | MIT or Apache-2.0 |
| `tempfile` 3 | Already there through the updater and the tests. The folder of the setup that is about to run | MIT or Apache-2.0 |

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
`Store`/`Tracker`: `update_check() -> Option<bool>`, `set_update_check(bool)`, `update_checked() -> Option<i64>`, `set_update_checked(i64)`, `set_update_installing(Option<&Installing>)`, `update_installing() -> Option<Installing>`; `finish_first_launch(activate, choice, updates: Option<bool>)`; `Tracker::running_game(&mut self) -> Option<String>`; `Overview::running`.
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
