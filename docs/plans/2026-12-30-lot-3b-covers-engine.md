# Lot 3B: covers engine

**Goal:** a module of `playprint-core` that finds, checks and keeps a cover (and, for Steam games, a wide image) per game. Not connected to the app.

**Spec:** task brief "lot 3, part B: covers engine" and the study of 30 December 2026 (not in this repository).

## Decisions

| Subject | Decision |
| --- | --- |
| HTTPS | WinHTTP, through the `windows` crate already used: system TLS and proxy, no new network dependency. Cookies, authentication and automatic redirections are off; redirections are followed by our code, to `*.steamstatic.com` and `*.steampowered.com` only. |
| Images | `image` 0.25 (already linked in the app), `jpeg`, `png` and `webp` only. Every image is decoded then written again as JPEG, or PNG when it has transparency: nothing but pixels is kept. EXIF orientation is applied first. |
| Limits | 10 MB received, 20 MB for the player's file, 8192 px a side, 32 million pixels; a larger image is reduced to fit 1200 x 1800 (cover) or 2560 x 1440 (wide); 18.4 MB once written again (the largest kept image gives 14.7 MB). |
| Storage | `<folder>/<game id>/` with `cover`, `wide`, `player` (`.jpg` or `.png`) and `state.json`. Written aside, then renamed. No migration. |
| Damage | Each kept image ends with its length and a checksum (FNV-1a), checked at each read without decoding. |
| Unwritable memory | Held in the process until it can be written. |
| Memory | "No image" is asked again after 30 days, or when the title or AppID changes. A network failure after 10 min, doubled each time, 24 h at most; the same, per image, when a downloaded image cannot be written. |
| Addresses | `shared.steamstatic.com/store_item_assets/steam/apps/<id>/library_600x900_2x.jpg`, `.../library_hero.jpg` (same folder as the study's address), `store.steampowered.com/api/storesearch/?term=…&l=english&cc=FR`. |
| Battle.net choice | `default` locale of the catalogues. WoW: retail `WOW_KEY_ART*` before any other; then newest catalogue file, then key name. |
| Steam cache | `appcache/librarycache/<id>/` and its direct subfolders, French file first. Links under the cache are not followed. |

## How the app must call it

- Never from the tracking thread, and never while holding the tracker. One thread of its own owns the fetches.
- `kept(game)` reads only the covers folder: use it to draw. `fetch(game, now, cancel)` reads caches and may wait for the network: worker thread only. Fetches run one at a time, so one request at a time.
- On quit, `cancel.cancel()`. A call that is already waiting ends at its time limit; the thread does not need to be joined, and files are only ever complete.
- `download` comes from the player's setting, `confirmed` is true once the player has confirmed this game. Both default to false.

## Tasks

Each ends with `cargo test -p playprint-core covers` passing and a commit.

1. **Picture** — `Cargo.toml`, `covers/picture.rs`: `clean(bytes, limit) -> Option<Clean { bytes, ext, width, height }>`. Tests with generated images: the three formats accepted; other format, truncated, huge dimensions, too many bytes refused; EXIF gone and orientation applied.
2. **Caches** — `covers/local.rs`, `mod place` made `pub(crate)`: `Caches { steam, battle_net }`, `of_this_pc`, `under`; `steam_images(app, Kind) -> Vec<PathBuf>`, `battle_net_images(product) -> Vec<PathBuf>`. Tests with invented caches: order, French first, blur left out, Chinese left out, stable choice, hash that is not a hash, links and network spellings refused.
3. **Online** — `covers/online.rs`, `covers/winhttp.rs`: `Transport`, `Reply`, `Cancel`, `download`, `search`. Tests with a fake network: addresses, redirections, identical title only.
4. **Service** — `covers/mod.rs`, `covers/shelf.rs`: `Covers::{new, kept, fetch, set_player_image, remove_player_image, delete_all}`. Tests: order, consent, kept once, absence, retry delay, offline, player image, cancel, one source failing, delete.
5. **Around** — `examples/covers.rs` (counts only, temporary folder), ignored live test (at most ten requests), README, AGENTS.md, measures, `npm run check`.

## Risks

- A panic in a decoder would stop the app (`panic = "abort"`): only the three decoders of `image` are built, behind size limits.
- Steam and Battle.net cache layouts are undocumented: any surprise gives "no image".
- WinHTTP is `unsafe` code that the fake network does not exercise: the live check does.

## Review focus

1. A server answering 200 with a web page: no file kept, absence remembered (task 4).
2. The covers folder cannot be written: "not saved", no half file (task 4).
3. A damaged `state.json`: treated as empty, images still shown (task 4).
4. A title with `&`, `#`, accents: encoded, never splits the address (task 3).
5. A clock set back after a failure: does not block retries for ever (task 4).
