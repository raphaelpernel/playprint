//! The covers of the games, found, checked and kept on this PC.
//!
//! For each game, the first valid image wins: the player's own, Steam's cache,
//! Battle.net's, Steam's public images, then nothing (the screen draws the
//! initials). A request leaves only with the two permissions of `Consent`.
//!
//! Two halves. `find` reads caches and may wait for the network, or for a disk
//! that never answers: it holds no lock and writes nothing, not even a temporary
//! file. Call it from a thread of its own, never from the tracking thread nor
//! while holding anything. `publish` writes what was found, quickly. A `Finding`
//! that is no longer wanted is only dropped. To draw, `kept` reads the covers folder only. To quit, cancel: files are only
//! ever complete, so the thread needs no join.

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};

use crate::engine::GameId;
use crate::path::is_link;
use crate::sources::SourceId;

mod local;
mod online;
mod picture;
mod shelf;
#[cfg(test)]
mod tests;
#[cfg(windows)]
mod winhttp;

pub use local::Caches;
pub use online::{Failed, Reply, Transport};
#[cfg(windows)]
pub use winhttp::WinHttp;

pub(crate) use picture::MAX_PLAYER_BYTES as MAX_PICTURE;

use online::{Download, Search};
use picture::{COVER_BOX, MAX_BYTES, MAX_PLAYER_BYTES, WIDE_BOX};
use shelf::{Absent, Found, Kept, PLAYER, Retry, Shelf, Slot, State};

/// "Steam has no such image" is asked again after this.
const ABSENT_FOR_MS: i64 = 30 * 24 * 60 * 60 * 1000;
/// After a network failure, doubled each time.
const FIRST_RETRY_MS: i64 = 10 * 60 * 1000;
const LAST_RETRY_MS: i64 = 24 * 60 * 60 * 1000;

/// What the player agreed to. Both are needed for a request, both default to no.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Consent {
    /// Downloading is allowed.
    pub download: bool,
    /// The player confirmed this game.
    pub confirmed: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Game<'a> {
    pub id: GameId,
    pub name: &'a str,
    /// The store title behind the game: `TitleRecord::source` and `id`.
    pub source: Option<(SourceId, &'a str)>,
    pub consent: Consent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Origin {
    Player,
    SteamCache,
    BattleNetCache,
    SteamOnline,
    /// Kept earlier, and what was remembered about it was lost.
    Forgotten,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    /// In the covers folder.
    pub path: PathBuf,
    /// Pixels, for the screen to crop: covers are 2:3 or 3:4.
    pub width: u32,
    pub height: u32,
    pub origin: Origin,
}

/// Why there is no image. Holds no title and no path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    /// Nothing on this PC, and no permission to ask Steam.
    NotAllowed,
    NotFound,
    /// Offline or a failing server: asked again later.
    Unreachable,
    /// Not an image that can be shown safely.
    Refused,
    /// The covers folder cannot be written.
    NotSaved,
    Cancelled,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Art {
    pub cover: Option<Image>,
    /// Steam games only, and optional.
    pub wide: Option<Image>,
    /// Why no cover was found.
    pub missing: Option<Missing>,
    /// The player's own image cannot be shown any more: ask for it again. The
    /// cover is then the next source's.
    pub player_damaged: bool,
}

/// The cover, or the optional wide image of a Steam game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Cover,
    Wide,
}

impl Kind {
    /// What the kept image fits inside.
    fn fit(self) -> (u32, u32) {
        match self {
            Self::Cover => COVER_BOX,
            Self::Wide => WIDE_BOX,
        }
    }
}

/// Stops the calls that share it, when the app closes.
#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

pub struct Covers {
    shelf: Shelf,
    caches: Caches,
    network: Box<dyn Transport>,
    /// Writes wait for each other, never for a cache or a server.
    writing: Mutex<()>,
    /// What could not be written, kept for as long as the app runs.
    unsaved: Mutex<HashMap<GameId, State>>,
}

impl Covers {
    /// Everything is kept in `folder`, which the caller chooses.
    pub fn new(folder: PathBuf, caches: Caches, network: Box<dyn Transport>) -> Self {
        Self {
            shelf: Shelf::new(folder),
            caches,
            network,
            writing: Mutex::new(()),
            unsaved: Mutex::default(),
        }
    }

    /// What is already kept. No store is read and nothing is requested.
    pub fn kept(&self, game: GameId) -> Art {
        let mut state = self.state(game);
        let (player, player_damaged) = self.player_image(game);
        Art {
            cover: player.or_else(|| self.found_image(game, Kind::Cover, &mut state)),
            wide: self.found_image(game, Kind::Wide, &mut state),
            missing: None,
            player_damaged,
        }
    }

    /// The bytes of a kept image and their type, for the page to show. It only
    /// opens the file of that game, and refuses one that was damaged.
    pub fn bytes(&self, game: GameId, wide: bool) -> Option<(Vec<u8>, &'static str)> {
        let names: &[&str] = if wide {
            &[shelf::name(Kind::Wide)]
        } else {
            &[PLAYER, shelf::name(Kind::Cover)]
        };
        names.iter().find_map(|name| self.shelf.bytes(game, name))
    }

    /// `find`, then `publish`, for who has nothing else to protect.
    pub fn fetch(&self, game: &Game, now_utc_ms: i64, cancel: &Cancel) -> Art {
        self.publish(self.find(game, now_utc_ms, cancel, &|| self.prepare(game.id)))
    }

    /// Finds what is not kept yet, and only reads. An ignored or uninstalled
    /// game keeps what it has. `now_utc_ms` dates what is remembered.
    ///
    /// `prepare` is called before each request, and must call `Covers::prepare`
    /// or refuse: nothing is asked for what could not be kept, nor for a game
    /// that lost its permission since. To refuse for that, it also cancels.
    ///
    /// One call at a time, so one request at a time.
    pub fn find(
        &self,
        game: &Game,
        now_utc_ms: i64,
        cancel: &Cancel,
        prepare: &dyn Fn() -> Result<(), Missing>,
    ) -> Finding {
        let before = self.state(game.id);
        let mut search = Lookup {
            covers: self,
            game,
            state: before.clone(),
            now: now_utc_ms,
            cancel,
            prepare,
        };
        // The player's image comes before any other.
        let cover = match self.player_image(game.id) {
            (Some(_), _) => None,
            (None, _) => Some(search.image(Kind::Cover)),
        };
        let wide = steam_app(game).map(|_| search.image(Kind::Wide));
        Finding {
            game: game.id,
            now: now_utc_ms,
            cover,
            wide,
            state: search.state,
            before,
        }
    }

    /// Whether something can be kept for this game.
    pub fn prepare(&self, game: GameId) -> Result<(), Missing> {
        let _one = self.writing();
        self.shelf.prepare(game).map_err(|_| Missing::NotSaved)
    }

    /// Keeps what `find` brought back. The pictures must still be those of the
    /// same data, and nothing deleted since: the caller knows.
    pub fn publish(&self, finding: Finding) -> Art {
        let Finding {
            game,
            now,
            cover,
            wide,
            mut state,
            before,
        } = finding;
        let _one = self.writing();
        let mut keep = |kind, found: Result<Picked, Missing>| match found? {
            Picked::Kept(image) => Ok(image),
            Picked::New(picture, origin) => {
                let kept = self.shelf.keep(game, shelf::name(kind), &picture, origin);
                let slot = state.slot(kind);
                if kept.is_ok() {
                    *slot = Slot {
                        origin: Some(origin),
                        ..Slot::default()
                    };
                } else if origin == Origin::SteamOnline {
                    // Not downloaded again at each call.
                    slot.retry = Some(later(slot.retry.as_ref(), now));
                }
                kept.map_err(|_| Missing::NotSaved)
            }
        };
        // Without an answer, the player's image was there: it left since.
        let cover = cover.map_or(Err(Missing::Cancelled), |found| keep(Kind::Cover, found));
        let wide = wide.and_then(|found| keep(Kind::Wide, found).ok());
        if state != before {
            self.remember(game, state);
        }
        // Perhaps chosen meanwhile.
        let (player, player_damaged) = self.player_image(game);
        let cover = player.map_or(cover, Ok);
        Art {
            missing: cover.as_ref().err().copied(),
            cover: cover.ok(),
            wide,
            player_damaged,
        }
    }

    /// Copies the player's image: the original can then move or disappear.
    pub fn set_player_image(&self, game: GameId, original: &Path) -> Result<Image, Missing> {
        self.keep_player_image(game, &PlayerImage::read(original)?)
    }

    /// The second half of `set_player_image`, which never waits for the drive
    /// the player pointed at.
    pub fn keep_player_image(&self, game: GameId, image: &PlayerImage) -> Result<Image, Missing> {
        let _one = self.writing();
        self.shelf
            .keep(game, PLAYER, &image.0, Origin::Player)
            .map_err(|_| Missing::NotSaved)
    }

    /// The next `fetch` or `kept` goes back to the image that was found.
    pub fn remove_player_image(&self, game: GameId) -> Result<(), Missing> {
        let _one = self.writing();
        self.shelf
            .remove_image(game, PLAYER)
            .map_err(|_| Missing::NotSaved)
    }

    /// Deletes everything kept, images chosen by the player included. Does not
    /// wait for a `find` that is running: drop what it brings back.
    pub fn delete_all(&self) -> io::Result<()> {
        let _writes = self.writing();
        self.unsaved().clear();
        self.shelf.delete_all()
    }

    /// The pictures of other data are in another folder. Does not wait for a
    /// `find` that is running: drop what it brings back.
    pub fn use_folder(&self, folder: PathBuf) {
        let _writes = self.writing();
        self.unsaved().clear();
        self.shelf.move_to(folder);
    }

    pub fn folder(&self) -> PathBuf {
        self.shelf.root()
    }

    /// The player's own image, whole. `None` only when there is none.
    pub(crate) fn player_picture(&self, game: GameId) -> io::Result<Option<Vec<u8>>> {
        let _one = self.writing();
        self.shelf.whole(game, PLAYER)
    }

    fn writing(&self) -> MutexGuard<'_, ()> {
        self.writing.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn unsaved(&self) -> MutexGuard<'_, HashMap<GameId, State>> {
        self.unsaved.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn state(&self, game: GameId) -> State {
        let unsaved = self.unsaved().get(&game).cloned();
        unsaved.unwrap_or_else(|| self.shelf.state(game))
    }

    fn remember(&self, game: GameId, state: State) {
        if self.shelf.save_state(game, &state).is_ok() {
            self.unsaved().remove(&game);
        } else {
            self.unsaved().insert(game, state);
        }
    }

    /// The player's image, and whether it is there but damaged.
    fn player_image(&self, game: GameId) -> (Option<Image>, bool) {
        match self.shelf.image(game, PLAYER, Origin::Player) {
            Kept::Image(image) => (Some(image), false),
            Kept::Damaged => (None, true),
            Kept::Nothing => (None, false),
        }
    }

    /// The image found earlier, if it is still whole.
    fn found_image(&self, game: GameId, kind: Kind, state: &mut State) -> Option<Image> {
        let origin = state.slot(kind).origin.unwrap_or(Origin::Forgotten);
        match self.shelf.image(game, shelf::name(kind), origin) {
            Kept::Image(image) => Some(image),
            Kept::Damaged | Kept::Nothing => None,
        }
    }
}

/// An image the player pointed at, read, checked and ready to be kept.
pub struct PlayerImage(picture::Clean);

impl PlayerImage {
    /// The file can be anywhere, so this can take as long as its drive.
    pub fn read(original: &Path) -> Result<Self, Missing> {
        let bytes = player_file(original).map_err(|_| Missing::Refused)?;
        picture::clean(&bytes, MAX_PLAYER_BYTES, COVER_BOX)
            .map(Self)
            .ok_or(Missing::Refused)
    }
}

impl PlayerImage {
    /// From a backup, which can hold anything: checked like a new one, but an
    /// image that Playprint wrote keeps its bytes.
    pub(crate) fn from_backup(bytes: &[u8]) -> Option<Self> {
        picture::clean_again(bytes, MAX_PLAYER_BYTES, COVER_BOX).map(Self)
    }

    /// Kept in a covers folder that is not used yet, and really on the disk.
    pub(crate) fn keep_in(&self, folder: &Path, game: GameId) -> io::Result<()> {
        let shelf = Shelf::new(folder.to_path_buf());
        let kept = shelf.keep(game, PLAYER, &self.0, Origin::Player)?;
        File::options().write(true).open(kept.path)?.sync_all()
    }
}

/// Deletes a covers folder that is no longer used, or only what is ours in it.
/// Of a link, only the link.
pub(crate) fn delete_folder(folder: PathBuf) -> io::Result<()> {
    if !is_link(&folder)? {
        Shelf::new(folder.clone()).delete_all()?;
    }
    // Stays if something else is in it.
    let _ = std::fs::remove_dir(folder);
    Ok(())
}

fn steam_app(game: &Game) -> Option<u32> {
    match game.source {
        Some((SourceId::Steam, id)) => id.parse().ok(),
        _ => None,
    }
}

/// The file the player pointed at, wherever it is.
fn player_file(original: &Path) -> io::Result<Vec<u8>> {
    if !original.metadata()?.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut bytes = Vec::new();
    File::open(original)?
        .take(MAX_PLAYER_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

enum Picked {
    Kept(Image),
    /// Checked, and only in memory.
    New(picture::Clean, Origin),
}

/// What `find` brings back. Nothing of it is on the disk before `publish`.
pub struct Finding {
    game: GameId,
    now: i64,
    /// `None` when the player's image made it useless to look.
    cover: Option<Result<Picked, Missing>>,
    /// `None` when the game cannot have one.
    wide: Option<Result<Picked, Missing>>,
    state: State,
    before: State,
}

/// One `find`, source after source.
struct Lookup<'a> {
    covers: &'a Covers,
    game: &'a Game<'a>,
    state: State,
    now: i64,
    cancel: &'a Cancel,
    prepare: &'a dyn Fn() -> Result<(), Missing>,
}

impl Lookup<'_> {
    fn image(&mut self, kind: Kind) -> Result<Picked, Missing> {
        let game = self.game.id;
        if let Some(image) = self.covers.found_image(game, kind, &mut self.state) {
            return Ok(Picked::Kept(image));
        }
        let app = steam_app(self.game);
        if let Some(found) = app.and_then(|app| self.steam_cached(app, kind)) {
            return Ok(found);
        }
        if let (Kind::Cover, Some((SourceId::BattleNet, product))) = (kind, self.game.source) {
            let files = self.covers.caches.battle_net_images(product, self.cancel);
            if let Some(found) = first_valid(&files, kind, Origin::BattleNetCache) {
                return Ok(found);
            }
        }
        if self.cancel.is_cancelled() {
            return Err(Missing::Cancelled);
        }
        self.online(kind)
    }

    fn steam_cached(&self, app: u32, kind: Kind) -> Option<Picked> {
        let files = self.covers.caches.steam_images(app, kind);
        first_valid(&files, kind, Origin::SteamCache)
    }

    fn online(&mut self, kind: Kind) -> Result<Picked, Missing> {
        let Consent {
            download,
            confirmed,
        } = self.game.consent;
        if !(download && confirmed) {
            return Err(Missing::NotAllowed);
        }
        let app = steam_app(self.game);
        let title = online::title_key(self.game.name);
        if app.is_none() && title.is_empty() {
            return Err(Missing::NotFound);
        }
        let asked = match app {
            Some(app) => format!("app:{app}"),
            None => format!("title:{title}"),
        };
        let recent = |at: i64| (0..ABSENT_FOR_MS).contains(&(self.now - at));
        let absent = self.state.slot(kind).absent.as_ref();
        if absent.is_some_and(|absent| absent.asked == asked && recent(absent.at_ms)) {
            return Err(Missing::NotFound);
        }
        // Nothing is asked for what could not be kept.
        (self.prepare)()?;

        // A title already searched gives its AppID without a request, so the
        // cache of this PC is read even while a request has to wait.
        let found = self.state.found.as_ref();
        let found = found.filter(|found| app.is_none() && found.title == title);
        let found = found.map(|found| found.app);
        if let Some(found) = found.and_then(|app| self.steam_cached(app, kind)) {
            return Ok(found);
        }
        // A wait longer than the longest one means the clock was set back.
        let now = self.now;
        let waiting = |retry: &Retry| (1..=LAST_RETRY_MS).contains(&(retry.at_ms - now));
        if self.state.slot(kind).retry.as_ref().is_some_and(waiting) {
            return Err(Missing::NotSaved);
        }
        if self.state.retry.as_ref().is_some_and(waiting) {
            return Err(Missing::Unreachable);
        }

        let line = online::Line {
            network: self.covers.network.as_ref(),
            cancel: self.cancel,
            prepare: self.prepare,
        };
        let app = match app.or(found) {
            Some(app) => app,
            None => match online::search(&line, self.game.name) {
                Search::Found(app) => {
                    self.state.found = Some(Found { title, app });
                    // The cache of this PC comes before the public images.
                    if let Some(found) = self.steam_cached(app, kind) {
                        return Ok(found);
                    }
                    app
                }
                Search::None => return Err(self.absent(kind, asked, Missing::NotFound)),
                Search::Failed => return Err(self.failed()),
            },
        };
        match online::cover(&line, app, kind) {
            Download::Body(bytes) => {
                self.state.retry = None;
                match picture::clean(&bytes, MAX_BYTES, kind.fit()) {
                    Some(picture) => Ok(Picked::New(picture, Origin::SteamOnline)),
                    None => Err(self.absent(kind, asked, Missing::Refused)),
                }
            }
            Download::NotFound => {
                self.state.retry = None;
                Err(self.absent(kind, asked, Missing::NotFound))
            }
            Download::Refused => Err(self.absent(kind, asked, Missing::Refused)),
            Download::Failed => Err(self.failed()),
        }
    }

    fn absent(&mut self, kind: Kind, asked: String, reason: Missing) -> Missing {
        self.state.slot(kind).absent = Some(Absent {
            asked,
            at_ms: self.now,
        });
        reason
    }

    fn failed(&mut self) -> Missing {
        // Closing the app is not a failure of the network.
        if self.cancel.is_cancelled() {
            return Missing::Cancelled;
        }
        self.state.retry = Some(later(self.state.retry.as_ref(), self.now));
        Missing::Unreachable
    }
}

/// The first of these files that is a valid image.
fn first_valid(files: &[PathBuf], kind: Kind, origin: Origin) -> Option<Picked> {
    let picture = files.iter().find_map(|file| {
        let bytes = local::read(file, MAX_BYTES as u64)?;
        picture::clean(&bytes, MAX_BYTES, kind.fit())
    })?;
    Some(Picked::New(picture, origin))
}

/// When to try again after one more failure: the wait doubles each time.
fn later(last: Option<&Retry>, now: i64) -> Retry {
    let failures = last.map_or(0, |retry| retry.failures).saturating_add(1);
    let wait = FIRST_RETRY_MS
        .saturating_mul(1 << (failures - 1).min(20))
        .min(LAST_RETRY_MS);
    Retry {
        at_ms: now.saturating_add(wait),
        failures,
    }
}
