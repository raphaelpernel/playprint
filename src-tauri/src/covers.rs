//! Finds the covers on a thread of its own and hands them to the page.
//!
//! The page asks for `cover://localhost/<game>-<cover or wide>-<version>`: a
//! number and a word, never a path. Only images kept in Playprint's own covers
//! folder are ever read for it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use playprint_core::chosen::{Checks, PATIENCE};
use playprint_core::covers::{
    Art, Caches, Cancel, Consent, Covers, Failed, Finding, Game, Image, Missing, Origin,
    PlayerImage, Reply, Transport, WinHttp,
};
use playprint_core::engine::GameId;
use playprint_core::tracker::{CoverGame, Tracker};
use playprint_core::vault::VaultError;
use serde::Serialize;
use tauri::http::{HeaderValue, Request, Response, StatusCode, header};
use tauri::{AppHandle, Manager, UriSchemeContext, UriSchemeResponder, Url, Wry};

use crate::gate::Closed;
use crate::reach::{self, Reach};
use crate::tracking::Tracking;
use crate::window;

pub const SCHEME: &str = "cover";

/// The engine itself waits longer and longer between two requests that fail.
const TRY_AGAIN_AFTER: Duration = Duration::from_secs(10 * 60);

/// The pictures of one game, as the page knows them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    game_id: GameId,
    cover: Option<Picture>,
    wide: Option<Picture>,
    /// The cover is the player's own.
    chosen: bool,
    /// The player's own image was damaged since: it has to be chosen again.
    damaged: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Picture {
    /// Pixels, so that nothing moves when it arrives.
    width: u32,
    height: u32,
    /// Changes with the picture, and so does its address.
    version: u64,
}

pub struct Gallery {
    engine: Arc<Covers>,
    /// Stops the requests allowed so far. A new one follows each halt.
    cancel: Mutex<Cancel>,
    quitting: AtomicBool,
    wake: SyncSender<()>,
    /// Held while pictures and their rows change together, never while a cover
    /// is looked for. After the gate, see `gate.rs`.
    showing: Mutex<()>,
    rows: Mutex<HashMap<GameId, Row>>,
    /// What was already looked for, with the answer to try again later or not.
    asked: Mutex<HashMap<GameId, (Question, bool)>>,
    /// Called when the pictures are about to be replaced.
    #[cfg(test)]
    pub probe: Mutex<Box<dyn FnMut() + Send>>,
}

/// The same question about a game has the same answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    game: CoverGame,
    download: bool,
}

struct NoNetwork;

impl Transport for NoNetwork {
    fn get(&self, _: &str, _: usize, _: &Cancel) -> Result<Reply, Failed> {
        Err(Failed)
    }
}

/// For a validation of the test identity: the pictures of these games only, a
/// few times. The title search stays closed.
struct Few<T> {
    network: T,
    apps: Vec<u32>,
    left: AtomicUsize,
}

const FEW: usize = 10;

impl<T: Transport> Few<T> {
    /// `apps` as in `49520,1055540`.
    fn new(network: T, apps: &str) -> Self {
        Self {
            network,
            apps: apps.split(',').filter_map(|app| app.parse().ok()).collect(),
            left: AtomicUsize::new(FEW),
        }
    }
}

impl<T: Transport> Transport for Few<T> {
    fn get(&self, url: &str, limit: usize, cancel: &Cancel) -> Result<Reply, Failed> {
        let named = |app: &u32| url.contains(&format!("/apps/{app}/"));
        if !self.apps.iter().any(named) {
            return Err(Failed);
        }
        let take = |left: usize| left.checked_sub(1);
        self.left
            .try_update(Ordering::Relaxed, Ordering::Relaxed, take)
            .map_err(|_| Failed)?;
        self.network.get(url, limit, cancel)
    }
}

/// Invented games are never asked of Steam, except those a validation names.
fn network_of_a_validation() -> Box<dyn Transport> {
    match std::env::var("PLAYPRINT_TEST_DOWNLOADS") {
        Ok(apps) => Box::new(Few::new(WinHttp, &apps)),
        Err(_) => Box::new(NoNetwork),
    }
}

pub fn prepare(app: &AppHandle, folder: PathBuf) {
    let (caches, network): (_, Box<dyn Transport>) = match reach::of(app) {
        Reach::ThisPc => (Caches::of_this_pc(), Box::new(WinHttp)),
        Reach::Invented(stores) => (Caches::under(&stores), network_of_a_validation()),
        Reach::Nothing => (Caches::none(), Box::new(NoNetwork)),
    };
    let engine = Covers::new(folder, caches, network);
    let (wake, wakes) = mpsc::sync_channel(1);
    app.manage(Gallery::new(engine, wake));
    let app = app.clone();
    thread::spawn(move || work(&app, &wakes));
}

/// Something changed: a game, a permission, or the window is seen again. Never
/// waits.
pub fn wake(app: &AppHandle) {
    if let Some(gallery) = app.try_state::<Gallery>() {
        let _ = gallery.wake.try_send(());
    }
}

/// A permission changed, or what is asked about a game: the requests it allowed
/// stop now, those that wait included, and what is still allowed starts again.
/// Call it once the change is recorded.
pub fn permission_changed(app: &AppHandle) {
    if let Some(gallery) = app.try_state::<Gallery>() {
        gallery.halt();
    }
    wake(app);
}

/// Files are only ever complete, so nobody waits for the thread.
pub fn stop(app: &AppHandle) {
    if let Some(gallery) = app.try_state::<Gallery>() {
        gallery.quitting.store(true, Ordering::Release);
        gallery.halt();
    }
}

/// Looks for covers only while the window is seen: nobody waits for a picture
/// behind a game, and a request then would be for nothing.
fn work(app: &AppHandle, wakes: &Receiver<()>) {
    let gallery = app.state::<Gallery>();
    show_kept(app);
    loop {
        gallery.look(
            &app.state::<Tracking>(),
            || window::is_seen(app),
            || questions(app),
            || wakes.try_recv().is_ok(),
            || window::tell_covers(app),
        );
        if gallery.quitting.load(Ordering::Acquire) {
            return;
        }
        let retry = gallery.asked().values().any(|(_, later)| *later);
        let woken = if retry && window::is_seen(app) {
            wakes.recv_timeout(TRY_AGAIN_AFTER) != Err(mpsc::RecvTimeoutError::Disconnected)
        } else {
            wakes.recv().is_ok()
        };
        if !woken {
            return;
        }
        gallery.asked().retain(|_, (_, later)| !*later);
    }
}

/// What is already there, all at once, before looking for the rest.
pub fn show_kept(app: &AppHandle) {
    let gallery = app.state::<Gallery>();
    // The rows are of the data that the questions were read from.
    let tracking = app.state::<Tracking>();
    {
        let _inside = tracking.gate().enter();
        let _one = gallery.showing();
        for question in questions(app).unwrap_or_default() {
            let id = question.game.id;
            gallery.show(id, &gallery.engine.kept(id));
        }
    }
    window::tell_covers(app);
}

fn questions(app: &AppHandle) -> Option<Vec<Question>> {
    questions_of(&app.state::<Tracking>())
}

pub fn questions_of(tracking: &Tracking) -> Option<Vec<Question>> {
    let read = tracking.with(|tracker| Ok((tracker.cover_games()?, tracker.cover_download()?)));
    let (games, download) = read
        .ok()?
        .map_err(|_: playprint_core::store::StoreError| ())
        .ok()?;
    let questions = games.into_iter().map(|game| Question { game, download });
    Some(questions.collect())
}

impl Gallery {
    fn new(engine: Covers, wake: SyncSender<()>) -> Self {
        Self {
            engine: Arc::new(engine),
            cancel: Mutex::default(),
            quitting: AtomicBool::new(false),
            wake,
            showing: Mutex::new(()),
            rows: Mutex::default(),
            asked: Mutex::default(),
            #[cfg(test)]
            probe: Mutex::new(Box::new(|| ())),
        }
    }

    /// Stops what is looked for now: what is still allowed is asked again.
    pub fn halt(&self) {
        std::mem::take(&mut *self.cancel()).cancel();
    }

    /// Answers every question in turn. The way to stop is taken before the
    /// permissions are read: a no recorded after that stops this turn, and one
    /// recorded before is read. No request can leave between the two.
    ///
    /// The question is also read again before each request and before anything
    /// is kept: if it is not the same any more (the game is ignored, has another
    /// title, lost its only session), nobody has to remember to stop it.
    ///
    /// A cache or a server may never answer: it is waited for outside of the
    /// gate and of every lock, on this only thread. What it gives is kept inside
    /// the gate, if nothing was stopped and the data is still the same. Else it
    /// is dropped, with nothing on the disk, and the questions are read again.
    pub fn look(
        &self,
        tracking: &Tracking,
        seen: impl Fn() -> bool,
        questions: impl Fn() -> Option<Vec<Question>>,
        changed: impl Fn() -> bool,
        tell: impl Fn(),
    ) {
        let read = || {
            let cancel = self.cancel().clone();
            // Before the questions: other data between the two is then seen.
            let data = tracking.with(Tracker::generation);
            // Without an answer nothing is known to be allowed.
            let list = data.is_ok().then(&questions).flatten();
            (cancel, data.unwrap_or_default(), list.unwrap_or_default())
        };
        let is_same = |question: &Question| questions().is_some_and(|list| list.contains(question));
        let (mut cancel, mut data, mut list) = read();
        while seen()
            && let Some(question) = self.next(&list)
        {
            let prepare = || {
                let _inside = tracking.same(data).map_err(|_| Missing::Cancelled)?;
                if !is_same(&question) {
                    // Not a failure of the network, to be tried again later.
                    self.halt();
                    return Err(Missing::Cancelled);
                }
                self.engine.prepare(question.game.id)
            };
            let finding = self.find(&question, &cancel, &prepare);
            if self.quitting.load(Ordering::Acquire) {
                return;
            }
            let published = self.publish(tracking, (data, &cancel), question, finding, is_same);
            if published == Some(true) {
                tell();
            }
            let stopped = published.is_none() || cancel.is_cancelled();
            if stopped {
                // Asked again, if it is still allowed.
                self.asked().retain(|_, (_, later)| !*later);
            }
            if changed() || stopped {
                (cancel, data, list) = read();
            }
        }
    }

    /// Keeps and shows what was found, and says whether the page has something
    /// new to read. `None` if it came too late.
    fn publish(
        &self,
        tracking: &Tracking,
        (data, cancel): (u64, &Cancel),
        question: Question,
        finding: Finding,
        is_same: impl Fn(&Question) -> bool,
    ) -> Option<bool> {
        let _inside = tracking.same(data).ok()?;
        let _one = self.showing();
        // Looked at last: a deletion is inside the gate too, and stops what is
        // looked for before it takes `showing`.
        if cancel.is_cancelled() || !is_same(&question) {
            return None;
        }
        let art = self.engine.publish(finding);
        let later = matches!(
            art.missing,
            Some(Missing::Unreachable | Missing::NotSaved | Missing::Cancelled)
        );
        let id = question.game.id;
        self.asked().insert(id, (question, later));
        Some(self.show(id, &art))
    }

    /// Closes the gate: nothing is written among the pictures nor in the
    /// database until the answer is dropped, and no request leaves.
    pub fn close<'a>(&self, tracking: &'a Tracking) -> Closed<'a> {
        tracking.gate().close(|| self.halt())
    }

    /// Runs `change`, which replaces all the data and says where its pictures
    /// are. No question about the earlier games is answered after it.
    pub fn replace(
        &self,
        _: &Closed<'_>,
        change: impl FnOnce() -> Result<PathBuf, VaultError>,
    ) -> Result<(), VaultError> {
        #[cfg(test)]
        (self.probe.lock().unwrap())();
        let changed = change();
        // Whoever reads the questions now reads those of the data there now,
        // and whoever read them before is stopped. Also when it failed: an
        // erasure may be half done.
        self.halt();
        self.engine.use_folder(changed?);
        self.asked().clear();
        self.known().clear();
        Ok(())
    }

    pub fn engine(&self) -> &Covers {
        &self.engine
    }

    /// Deletes every picture, the player's own included. The rows then say what
    /// is really left, even if some file could not be deleted.
    pub fn delete_all(&self, tracking: &Tracking) -> Result<(), String> {
        let _inside = tracking.enter()?;
        self.halt();
        let _one = self.showing();
        let deleted = self.engine.delete_all();
        self.asked().clear();
        let games: Vec<GameId> = self.known().keys().copied().collect();
        for game in games {
            self.show(game, &self.engine.kept(game));
        }
        deleted.map_err(|_| {
            "Certaines images n'ont pas pu être supprimées. Réessaie dans un instant.".into()
        })
    }

    pub fn rows(&self) -> Vec<Row> {
        self.known().values().cloned().collect()
    }

    /// The drive is only asked outside of everything, and not for ever.
    pub fn set(
        &self,
        tracking: &Tracking,
        checks: &Checks,
        game: GameId,
        original: &Path,
    ) -> Result<(), String> {
        let original = original.to_path_buf();
        let data = tracking.data()?;
        let read = checks.within(PATIENCE, move || PlayerImage::read(&original));
        let image = read
            .ok_or("Le disque de cette image ne répond pas. S'il est sur le réseau, vérifie qu'il est allumé et connecté, puis réessaie.")?
            .map_err(|_| "Cette image ne peut pas être utilisée. Choisis un fichier JPG, PNG ou WebP entier, de 20 Mo au maximum.")?;
        self.keep(tracking, data, game, &image)
    }

    /// `data` is what was there when the game was chosen.
    pub fn keep(
        &self,
        tracking: &Tracking,
        data: u64,
        game: GameId,
        image: &PlayerImage,
    ) -> Result<(), String> {
        let _inside = tracking.same(data)?;
        let _one = self.showing();
        self.engine
            .keep_player_image(game, image)
            .map_err(|_| "L'image n'a pas pu être enregistrée dans le dossier de Playprint.")?;
        self.show(game, &self.engine.kept(game));
        Ok(())
    }

    pub fn remove(&self, tracking: &Tracking, game: GameId) -> Result<(), String> {
        let _inside = tracking.enter()?;
        // While the player had an image, no other was looked for: what is being
        // found now says nothing about it.
        self.halt();
        let _one = self.showing();
        self.engine
            .remove_player_image(game)
            .map_err(|_| "L'image n'a pas pu être retirée. Réessaie dans un instant.")?;
        self.show(game, &self.engine.kept(game));
        self.asked().remove(&game);
        Ok(())
    }

    /// The first game whose question has no answer yet.
    fn next(&self, questions: &[Question]) -> Option<Question> {
        let asked = self.asked();
        let is_new = |question: &&Question| {
            asked
                .get(&question.game.id)
                .is_none_or(|(known, _)| known != *question)
        };
        questions.iter().find(is_new).cloned()
    }

    fn find(
        &self,
        question: &Question,
        cancel: &Cancel,
        prepare: &dyn Fn() -> Result<(), Missing>,
    ) -> Finding {
        let CoverGame {
            id,
            name,
            source,
            confirmed,
        } = &question.game;
        let game = Game {
            id: *id,
            name,
            source: source.as_ref().map(|(source, id)| (*source, id.as_str())),
            consent: Consent {
                download: question.download,
                confirmed: *confirmed,
            },
        };
        self.engine.find(&game, now_utc_ms(), cancel, prepare)
    }

    /// Whether the page has something new to read.
    fn show(&self, game: GameId, art: &Art) -> bool {
        let row = Row {
            game_id: game,
            cover: art.cover.as_ref().map(picture),
            wide: art.wide.as_ref().map(picture),
            chosen: matches!(&art.cover, Some(image) if image.origin == Origin::Player),
            damaged: art.player_damaged,
        };
        let empty = row.cover.is_none() && row.wide.is_none() && !row.damaged;
        let mut known = self.known();
        if empty {
            return known.remove(&game).is_some();
        }
        known.insert(game, row.clone()) != Some(row)
    }

    fn showing(&self) -> MutexGuard<'_, ()> {
        self.showing.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn cancel(&self) -> MutexGuard<'_, Cancel> {
        self.cancel.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn known(&self) -> MutexGuard<'_, HashMap<GameId, Row>> {
        self.rows.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn asked(&self) -> MutexGuard<'_, HashMap<GameId, (Question, bool)>> {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn picture(image: &Image) -> Picture {
    let written = image.path.metadata().and_then(|about| about.modified());
    Picture {
        width: image.width,
        height: image.height,
        version: written.map_or(0, since_1970_ms),
    }
}

fn since_1970_ms(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

fn now_utc_ms() -> i64 {
    since_1970_ms(SystemTime::now()) as i64
}

/// Reads off the thread of the window: a disk may be slow.
pub fn answer(
    context: UriSchemeContext<'_, Wry>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = context.app_handle().clone();
    let page = page_origin(app.config().build.dev_url.as_ref(), tauri::is_dev());
    if !may_read(request.headers().get(header::ORIGIN), &page) {
        return responder.respond(respond(None, &page));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let found = asked_for(request.uri().path()).and_then(|(game, wide)| {
            let gallery = app.try_state::<Gallery>()?;
            gallery.engine.bytes(game, wide)
        });
        responder.respond(respond(found, &page));
    });
}

/// Where the page of the app comes from.
fn page_origin(dev_url: Option<&Url>, is_dev: bool) -> String {
    match dev_url {
        Some(url) if is_dev => url.origin().ascii_serialization(),
        _ => "http://tauri.localhost".into(),
    }
}

/// An `<img>` says nothing of who asks; the shared card, which has to be saved
/// with the picture in it, does.
fn may_read(origin: Option<&HeaderValue>, page: &str) -> bool {
    origin.is_none_or(|origin| origin == page)
}

/// The page may put the picture in the image it saves; any other could not.
fn respond(found: Option<(Vec<u8>, &'static str)>, page: &str) -> Response<Vec<u8>> {
    let response = match found {
        // The address changes with the picture, so it can be kept in memory.
        Some((bytes, kind)) => Response::builder()
            .header(header::CONTENT_TYPE, kind)
            .header(header::CACHE_CONTROL, "private, max-age=86400")
            .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
            .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, page)
            .body(bytes),
        None => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Vec::new()),
    };
    response.unwrap_or_default()
}

/// `/12-wide-1767225600000`: anything else is nothing.
fn asked_for(path: &str) -> Option<(GameId, bool)> {
    let mut parts = path.strip_prefix('/')?.split('-');
    let game: u32 = parts.next()?.parse().ok()?;
    let wide = match parts.next()? {
        "cover" => false,
        "wide" => true,
        _ => return None,
    };
    parts.next()?.parse::<u64>().ok()?;
    parts.next().is_none().then_some((game.into(), wide))
}

#[cfg(test)]
pub mod tests {
    use playprint_core::sources::SourceId;

    use super::*;
    use crate::tracking::open_tracker;

    pub fn gallery(folder: &Path) -> Gallery {
        with_network(folder, NoNetwork)
    }

    pub fn with_network(folder: &Path, network: impl Transport + 'static) -> Gallery {
        let folders = (folder.join("covers"), Caches::under(folder));
        let engine = Covers::new(folders.0, folders.1, Box::new(network));
        Gallery::new(engine, mpsc::sync_channel(1).0)
    }

    fn tracking(folder: &Path) -> Tracking {
        Tracking::new(open_tracker(&folder.join("data.db")))
    }

    pub fn question(id: GameId, name: &str, confirmed: bool) -> Question {
        Question {
            game: CoverGame {
                id,
                name: name.into(),
                source: Some((SourceId::Steam, id.to_string())),
                confirmed,
            },
            download: true,
        }
    }

    const PAGE: &str = "http://tauri.localhost";

    #[test]
    fn only_the_page_of_the_app_may_read_a_picture() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let dev_url = config["build"]["devUrl"].as_str().unwrap();
        let dev_url = Url::parse(dev_url).unwrap();
        assert_eq!(page_origin(Some(&dev_url), false), PAGE);
        assert_eq!(page_origin(Some(&dev_url), true), "http://localhost:1420");

        assert!(may_read(None, PAGE));
        assert!(may_read(Some(&HeaderValue::from_static(PAGE)), PAGE));
        for other in [
            "https://tauri.localhost",
            "http://tauri.localhost.example",
            "http://localhost:1420",
            "https://example.com",
            "null",
        ] {
            assert!(
                !may_read(Some(&HeaderValue::from_static(other)), PAGE),
                "{other}"
            );
        }
    }

    #[test]
    fn an_address_is_a_number_a_word_and_a_version() {
        assert_eq!(asked_for("/12-cover-5"), Some((12, false)));
        assert_eq!(asked_for("/12-wide-0"), Some((12, true)));
        for refused in [
            "",
            "/",
            "/12",
            "/12-cover",
            "/12-player-5",
            "/-1-cover-5",
            "/12-cover-5-6",
            "/12-cover-x",
            "/..%2f12-cover-5",
            "/../12-cover-5",
            "/C:/12-cover-5",
        ] {
            assert_eq!(asked_for(refused), None, "{refused}");
        }
    }

    #[test]
    fn a_question_is_asked_once_until_it_changes() {
        let folder = tempfile::tempdir().unwrap();
        let gallery = gallery(folder.path());
        let mut list = [question(1, "Un", true), question(2, "Deux", false)];
        let mut order = Vec::new();
        while let Some(next) = gallery.next(&list) {
            order.push(next.game.id);
            gallery.asked().insert(next.game.id, (next, false));
        }
        assert_eq!(order, [1, 2]);
        // Now played, so now confirmed.
        list[1].game.confirmed = true;
        assert_eq!(gallery.next(&list).unwrap().game.id, 2);
        list[1].game.confirmed = false;
        list[0].download = false;
        assert_eq!(gallery.next(&list).unwrap().game.id, 1);
    }

    #[test]
    fn the_players_image_is_shown_served_and_taken_back() {
        let folder = tempfile::tempdir().unwrap();
        let (gallery, tracking) = (gallery(folder.path()), tracking(folder.path()));
        let checks = Checks::default();
        let original = folder.path().join("mine.png");
        image::RgbImage::from_pixel(30, 40, image::Rgb([1, 2, 3]))
            .save(&original)
            .unwrap();
        gallery.set(&tracking, &checks, 7, &original).unwrap();
        std::fs::remove_file(&original).unwrap();
        let rows = gallery.rows();
        let cover = rows[0].cover.as_ref().unwrap();
        assert_eq!((rows[0].game_id, rows[0].chosen), (7, true));
        assert_eq!((cover.width, cover.height), (30, 40));
        assert!(cover.version > 0);
        let served = respond(gallery.engine.bytes(7, false), PAGE);
        assert_eq!(served.status(), StatusCode::OK);
        assert_eq!(served.headers()[header::CONTENT_TYPE], "image/jpeg");
        assert_eq!(served.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN], PAGE);
        let nothing = respond(gallery.engine.bytes(8, false), PAGE);
        assert_eq!(nothing.status(), StatusCode::NOT_FOUND);

        let gone = gallery.set(&tracking, &checks, 7, &original).unwrap_err();
        assert!(gone.contains("JPG, PNG ou WebP"));
        assert_eq!(gallery.rows(), rows, "the image it had stays");

        gallery
            .asked()
            .insert(7, (question(7, "Sept", true), false));
        gallery.remove(&tracking, 7).unwrap();
        assert!(gallery.rows().is_empty() && gallery.asked().is_empty());
    }

    /// A server that keeps the first request waiting until it is stopped, then
    /// answers the others with a picture.
    struct Slow {
        asked: Arc<Mutex<Vec<String>>>,
        waiting: SyncSender<()>,
    }

    impl Transport for Slow {
        fn get(&self, url: &str, _: usize, cancel: &Cancel) -> Result<Reply, Failed> {
            let first = {
                let mut asked = self.asked.lock().unwrap();
                asked.push(url.to_owned());
                asked.len() == 1
            };
            if first {
                self.waiting.send(()).unwrap();
                let limit = std::time::Instant::now() + Duration::from_secs(10);
                while !cancel.is_cancelled() {
                    assert!(std::time::Instant::now() < limit, "never stopped");
                    thread::sleep(Duration::from_millis(2));
                }
                return Err(Failed);
            }
            let mut png = std::io::Cursor::new(Vec::new());
            image::RgbImage::from_pixel(60, 90, image::Rgb([9, 9, 9]))
                .write_to(&mut png, image::ImageFormat::Png)
                .unwrap();
            Ok(Reply::Body(png.into_inner()))
        }
    }

    #[test]
    fn turning_the_download_off_stops_every_request_at_once() {
        let folder = tempfile::tempdir().unwrap();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let (waiting, started) = mpsc::sync_channel(1);
        let network = Slow {
            asked: asked.clone(),
            waiting,
        };
        let gallery = with_network(folder.path(), network);
        let (allowed, tracking) = (AtomicBool::new(true), tracking(folder.path()));
        let questions = || {
            let download = allowed.load(Ordering::SeqCst);
            let games = (1..=5).map(|id| Question {
                download,
                ..question(id, "Jeu", true)
            });
            Some(games.collect())
        };
        let look = || gallery.look(&tracking, || true, questions, || false, || ());
        thread::scope(|scope| {
            let worker = scope.spawn(look);
            started.recv().unwrap();
            // The player says no: recorded first, then told.
            allowed.store(false, Ordering::SeqCst);
            gallery.halt();
            worker.join().unwrap();
        });
        assert_eq!(asked.lock().unwrap().len(), 1, "no other request left");
        assert!(gallery.rows().is_empty());

        // Yes again: asked now, without the wait that follows a failure.
        allowed.store(true, Ordering::SeqCst);
        gallery.halt();
        look();
        assert_eq!(gallery.rows().len(), 5);
        let after = asked.lock().unwrap().len();

        // No again: what is kept stays shown, and nothing is asked.
        allowed.store(false, Ordering::SeqCst);
        gallery.halt();
        look();
        assert_eq!(
            (gallery.rows().len(), asked.lock().unwrap().len()),
            (5, after)
        );
    }

    #[test]
    fn replacing_the_data_forgets_every_question_about_the_earlier_games() {
        let folder = tempfile::tempdir().unwrap();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let (waiting, started) = mpsc::sync_channel(1);
        let network = Slow {
            asked: asked.clone(),
            waiting,
        };
        let gallery = with_network(folder.path(), network);
        // The same numbers, other games: only the new ones have a Steam number
        // above 100.
        let replaced = AtomicBool::new(false);
        let questions = || {
            let more = if replaced.load(Ordering::SeqCst) {
                100
            } else {
                0
            };
            let games = (1..=3).map(|id| {
                let mut one = question(id, "Jeu", true);
                one.game.source = Some((SourceId::Steam, (id + more).to_string()));
                one
            });
            Some(games.collect())
        };
        let (next, tracking) = (folder.path().join("covers-1"), tracking(folder.path()));
        let gate = tracking.gate();
        thread::scope(|scope| {
            let worker =
                scope.spawn(|| gallery.look(&tracking, || true, questions, || false, || ()));
            started.recv().unwrap();
            let closed = gate.close(|| gallery.halt());
            // The request is stopped. Before anything is replaced, the worker
            // is back with what it found, and stays at the gate.
            let limit = std::time::Instant::now() + Duration::from_secs(10);
            while gate.waiting() == 0 && asked.lock().unwrap().len() == 1 {
                assert!(std::time::Instant::now() < limit, "it never got there");
                thread::yield_now();
            }
            let change = || {
                replaced.store(true, Ordering::SeqCst);
                Ok(next.clone())
            };
            gallery.replace(&closed, change).unwrap();
            drop(closed);
            worker.join().unwrap();
        });
        let asked = asked.lock().unwrap();
        // The first one was already on its way when the data changed.
        assert!(asked.len() > 1 && asked[0].contains("/apps/1/"));
        assert!(asked[1..].iter().all(|url| url.contains("/apps/10")));
        assert_eq!(gallery.rows().len(), 3);
        assert_eq!(next.read_dir().unwrap().count(), 3);
        for game in 1..=3 {
            let before = folder.path().join("covers").join(game.to_string());
            assert!(!before.join("cover.jpg").exists());
        }
    }

    /// The game had the player's picture when the search began, so no cover was
    /// looked for: that must not count as an answer.
    #[test]
    fn a_picture_taken_back_during_a_search_gives_way_to_the_next_cover() {
        let folder = tempfile::tempdir().unwrap();
        let (waiting, started) = mpsc::sync_channel(1);
        let network = Slow {
            asked: Arc::default(),
            waiting,
        };
        let gallery = with_network(folder.path(), network);
        let tracking = tracking(folder.path());
        let original = folder.path().join("mine.png");
        image::RgbImage::new(30, 40).save(&original).unwrap();
        let checks = Checks::default();
        gallery.set(&tracking, &checks, 1, &original).unwrap();
        let questions = || Some(vec![question(1, "Jeu", true)]);
        thread::scope(|scope| {
            let look = || gallery.look(&tracking, || true, questions, || false, || ());
            let worker = scope.spawn(look);
            // The wide picture is on its way.
            started.recv().unwrap();
            gallery.remove(&tracking, 1).unwrap();
            worker.join().unwrap();
        });
        let rows = gallery.rows();
        assert!(rows[0].cover.is_some() && !rows[0].chosen);
    }

    #[test]
    fn deleting_the_pictures_leaves_neither_files_nor_rows() {
        let folder = tempfile::tempdir().unwrap();
        let (gallery, tracking) = (gallery(folder.path()), tracking(folder.path()));
        let original = folder.path().join("mine.png");
        image::RgbImage::from_pixel(30, 40, image::Rgb([1, 2, 3]))
            .save(&original)
            .unwrap();
        for game in [7, 8] {
            gallery
                .set(&tracking, &Checks::default(), game, &original)
                .unwrap();
        }
        gallery
            .asked()
            .insert(7, (question(7, "Sept", true), false));
        gallery.delete_all(&tracking).unwrap();
        assert!(gallery.rows().is_empty() && gallery.asked().is_empty());
        assert_eq!(gallery.engine.bytes(7, false), None);
        assert_eq!(folder.path().join("covers").read_dir().unwrap().count(), 0);
        assert!(original.exists(), "the player's file is not Playprint's");
    }

    #[test]
    fn a_validation_only_downloads_the_pictures_it_names() {
        struct Counted(Arc<AtomicUsize>);
        impl Transport for Counted {
            fn get(&self, _: &str, _: usize, _: &Cancel) -> Result<Reply, Failed> {
                self.0.fetch_add(1, Ordering::Relaxed);
                Ok(Reply::NotFound)
            }
        }
        let asked = Arc::new(AtomicUsize::new(0));
        let few = Few::new(Counted(asked.clone()), "49520,1055540");
        let get = |url: &str| few.get(url, 1, &Cancel::default()).is_ok();
        let image = |app: u32| {
            format!("https://shared.steamstatic.com/store_item_assets/steam/apps/{app}/a.jpg")
        };
        assert!(!get(&image(4952)));
        assert!(!get(&image(149_520)));
        assert!(!get(
            "https://store.steampowered.com/api/storesearch/?term=Lune"
        ));
        assert_eq!(asked.load(Ordering::Relaxed), 0);
        for turn in 0..12 {
            assert_eq!(get(&image(49_520)), turn < FEW);
        }
        assert!(!get(&image(1_055_540)));
        assert_eq!(asked.load(Ordering::Relaxed), FEW);
        assert!(Few::new(NoNetwork, "").apps.is_empty());
    }
}
