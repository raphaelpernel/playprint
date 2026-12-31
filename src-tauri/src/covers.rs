//! Finds the covers on a thread of its own and hands them to the page.
//!
//! The page asks for `cover://localhost/<game>-<cover or wide>-<version>`: a
//! number and a word, never a path. Only images kept in Playprint's own covers
//! folder are ever read for it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use playprint_core::chosen::{Checks, PATIENCE};
use playprint_core::covers::{
    Art, Caches, Cancel, Consent, Covers, Failed, Game, Image, Missing, Origin, PlayerImage, Reply,
    Transport, WinHttp,
};
use playprint_core::engine::GameId;
use playprint_core::tracker::CoverGame;
use playprint_core::vault::VaultError;
use serde::Serialize;
use tauri::http::{Request, Response, StatusCode, header};
use tauri::{AppHandle, Manager, UriSchemeContext, UriSchemeResponder, Wry};

use crate::detection;
use crate::tracking::{CHANGED, Tracking};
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
    /// Held while a cover is looked for and shown, so that a deletion comes
    /// before or after it, never in the middle.
    looking: Mutex<()>,
    /// Counts the replacements of all the data: a number names another game
    /// after each of them, even when the folder has the same name.
    replaced: AtomicU64,
    rows: Mutex<HashMap<GameId, Row>>,
    /// What was already looked for, with the answer to try again later or not.
    asked: Mutex<HashMap<GameId, (Question, bool)>>,
}

/// The same question about a game has the same answer.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Question {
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
    // Only the test identity can have invented stores.
    let engine = match detection::invented_stores(app) {
        Some(stores) => Covers::new(folder, Caches::under(&stores), network_of_a_validation()),
        None => Covers::new(folder, Caches::of_this_pc(), Box::new(WinHttp)),
    };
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

/// A permission changed: the requests it allowed stop now, those that wait
/// included, and what is still allowed starts again. Call it once the change is
/// recorded.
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
    if let Some(questions) = questions(app) {
        for question in questions {
            let id = question.game.id;
            gallery.show(id, &gallery.engine.kept(id));
        }
        window::tell_covers(app);
    }
}

fn questions(app: &AppHandle) -> Option<Vec<Question>> {
    let tracking = app.state::<Tracking>();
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
            looking: Mutex::new(()),
            replaced: AtomicU64::new(0),
            rows: Mutex::default(),
            asked: Mutex::default(),
        }
    }

    fn halt(&self) {
        std::mem::take(&mut *self.cancel()).cancel();
    }

    /// Answers every question in turn. The way to stop is taken before the
    /// permissions are read: a no recorded after that stops this turn, and one
    /// recorded before is read. No request can leave between the two.
    fn look(
        &self,
        seen: impl Fn() -> bool,
        questions: impl Fn() -> Option<Vec<Question>>,
        changed: impl Fn() -> bool,
        tell: impl Fn(),
    ) {
        let read = || {
            let cancel = self.cancel().clone();
            // Without an answer nothing is known to be allowed.
            (cancel, questions().unwrap_or_default())
        };
        let (mut cancel, mut list) = read();
        while seen()
            && let Some(question) = self.next(&list)
        {
            let new = {
                let _one = self.looking.lock().unwrap_or_else(PoisonError::into_inner);
                if cancel.is_cancelled() {
                    // While waiting, the data may have been replaced: the same
                    // number would be another game.
                    self.asked().retain(|_, (_, later)| !*later);
                    (cancel, list) = read();
                    continue;
                }
                let art = self.fetch(&question, &cancel);
                let later = matches!(
                    art.missing,
                    Some(Missing::Unreachable | Missing::NotSaved | Missing::Cancelled)
                );
                let id = question.game.id;
                self.asked().insert(id, (question, later));
                self.show(id, &art)
            };
            if self.quitting.load(Ordering::Acquire) {
                return;
            }
            if new {
                tell();
            }
            if changed() || cancel.is_cancelled() {
                if cancel.is_cancelled() {
                    // What was stopped is asked again, if it is still allowed.
                    self.asked().retain(|_, (_, later)| !*later);
                }
                (cancel, list) = read();
            }
        }
    }

    /// Runs `change`, which replaces all the data and says where its pictures
    /// are. No question about the earlier games is answered after it.
    pub fn replace(
        &self,
        change: impl FnOnce() -> Result<PathBuf, VaultError>,
    ) -> Result<(), VaultError> {
        self.halt();
        let _one = self.looking.lock().unwrap_or_else(PoisonError::into_inner);
        let folder = change();
        // Also when it failed: an erasure may be half done.
        self.replaced.fetch_add(1, Ordering::AcqRel);
        self.engine.use_folder(folder?);
        // The data is written: whoever reads the questions now reads the new
        // ones, and whoever read them before is stopped.
        self.halt();
        self.asked().clear();
        self.known().clear();
        Ok(())
    }

    pub fn engine(&self) -> &Covers {
        &self.engine
    }

    /// Deletes every picture, the player's own included. The rows then say what
    /// is really left, even if some file could not be deleted.
    pub fn delete_all(&self) -> Result<(), String> {
        self.halt();
        let _one = self.looking.lock().unwrap_or_else(PoisonError::into_inner);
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
    pub fn set(&self, checks: &Checks, game: GameId, original: &Path) -> Result<(), String> {
        let original = original.to_path_buf();
        let data = self.replaced.load(Ordering::Acquire);
        let read = checks.within(PATIENCE, move || PlayerImage::read(&original));
        let image = read
            .ok_or("Le disque de cette image ne répond pas. S'il est sur le réseau, vérifie qu'il est allumé et connecté, puis réessaie.")?
            .map_err(|_| "Cette image ne peut pas être utilisée. Choisis un fichier JPG, PNG ou WebP entier, de 20 Mo au maximum.")?;
        self.keep(data, game, &image)
    }

    /// `data` is what `replaced` said when the game was chosen.
    fn keep(&self, data: u64, game: GameId, image: &PlayerImage) -> Result<(), String> {
        if self.replaced.load(Ordering::Acquire) != data {
            return Err(CHANGED.into());
        }
        self.engine
            .keep_player_image(game, image)
            .map_err(|_| "L'image n'a pas pu être enregistrée dans le dossier de Playprint.")?;
        self.show(game, &self.engine.kept(game));
        Ok(())
    }

    pub fn remove(&self, game: GameId) -> Result<(), String> {
        self.engine
            .remove_player_image(game)
            .map_err(|_| "L'image n'a pas pu être retirée. Réessaie dans un instant.")?;
        self.show(game, &self.engine.kept(game));
        // While the player had an image, no other was looked for.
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

    fn fetch(&self, question: &Question, cancel: &Cancel) -> Art {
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
        self.engine.fetch(&game, now_utc_ms(), cancel)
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
    tauri::async_runtime::spawn_blocking(move || {
        let found = asked_for(request.uri().path()).and_then(|(game, wide)| {
            let gallery = app.try_state::<Gallery>()?;
            gallery.engine.bytes(game, wide)
        });
        responder.respond(respond(found));
    });
}

fn respond(found: Option<(Vec<u8>, &'static str)>) -> Response<Vec<u8>> {
    let response = match found {
        // The address changes with the picture, so it can be kept in memory.
        Some((bytes, kind)) => Response::builder()
            .header(header::CONTENT_TYPE, kind)
            .header(header::CACHE_CONTROL, "private, max-age=86400")
            .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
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
mod tests {
    use playprint_core::sources::SourceId;

    use super::*;

    fn gallery(folder: &Path) -> Gallery {
        with_network(folder, NoNetwork)
    }

    fn with_network(folder: &Path, network: impl Transport + 'static) -> Gallery {
        let folders = (folder.join("covers"), Caches::under(folder));
        let engine = Covers::new(folders.0, folders.1, Box::new(network));
        Gallery::new(engine, mpsc::sync_channel(1).0)
    }

    fn question(id: GameId, name: &str, confirmed: bool) -> Question {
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
        let gallery = gallery(folder.path());
        let checks = Checks::default();
        let original = folder.path().join("mine.png");
        image::RgbImage::from_pixel(30, 40, image::Rgb([1, 2, 3]))
            .save(&original)
            .unwrap();
        gallery.set(&checks, 7, &original).unwrap();
        std::fs::remove_file(&original).unwrap();
        let rows = gallery.rows();
        let cover = rows[0].cover.as_ref().unwrap();
        assert_eq!((rows[0].game_id, rows[0].chosen), (7, true));
        assert_eq!((cover.width, cover.height), (30, 40));
        assert!(cover.version > 0);
        let served = respond(gallery.engine.bytes(7, false));
        assert_eq!(served.status(), StatusCode::OK);
        assert_eq!(served.headers()[header::CONTENT_TYPE], "image/jpeg");
        let nothing = respond(gallery.engine.bytes(8, false));
        assert_eq!(nothing.status(), StatusCode::NOT_FOUND);

        let gone = gallery.set(&checks, 7, &original).unwrap_err();
        assert!(gone.contains("JPG, PNG ou WebP"));
        assert_eq!(gallery.rows(), rows, "the image it had stays");

        gallery
            .asked()
            .insert(7, (question(7, "Sept", true), false));
        gallery.remove(7).unwrap();
        assert!(gallery.rows().is_empty() && gallery.asked().is_empty());
    }

    #[test]
    fn an_image_chosen_before_an_erasure_is_not_kept_after_it() {
        let folder = tempfile::tempdir().unwrap();
        let gallery = gallery(folder.path());
        let original = folder.path().join("mine.png");
        image::RgbImage::new(30, 40).save(&original).unwrap();
        let data = gallery.replaced.load(Ordering::Acquire);
        // The drive answers after the erasure, which keeps the folder's name.
        let image = PlayerImage::read(&original).unwrap();
        let same = gallery.engine.folder();
        gallery.replace(|| Ok(same)).unwrap();
        assert_eq!(gallery.keep(data, 7, &image).unwrap_err(), CHANGED);
        assert!(gallery.rows().is_empty() && gallery.engine.bytes(7, false).is_none());
        gallery.set(&Checks::default(), 7, &original).unwrap();
        assert!(gallery.rows()[0].chosen);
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
        let allowed = AtomicBool::new(true);
        let questions = || {
            let download = allowed.load(Ordering::SeqCst);
            let games = (1..=5).map(|id| Question {
                download,
                ..question(id, "Jeu", true)
            });
            Some(games.collect())
        };
        let look = || gallery.look(|| true, questions, || false, || ());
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
        let next = folder.path().join("covers-1");
        thread::scope(|scope| {
            let worker = scope.spawn(|| gallery.look(|| true, questions, || false, || ()));
            started.recv().unwrap();
            gallery
                .replace(|| {
                    replaced.store(true, Ordering::SeqCst);
                    Ok(next.clone())
                })
                .unwrap();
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

    #[test]
    fn deleting_the_pictures_leaves_neither_files_nor_rows() {
        let folder = tempfile::tempdir().unwrap();
        let gallery = gallery(folder.path());
        let original = folder.path().join("mine.png");
        image::RgbImage::from_pixel(30, 40, image::Rgb([1, 2, 3]))
            .save(&original)
            .unwrap();
        for game in [7, 8] {
            gallery.set(&Checks::default(), game, &original).unwrap();
        }
        gallery
            .asked()
            .insert(7, (question(7, "Sept", true), false));
        gallery.delete_all().unwrap();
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
