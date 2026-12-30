//! Finds the covers on a thread of its own and hands them to the page.
//!
//! The page asks for `cover://localhost/<game>-<cover or wide>-<version>`: a
//! number and a word, never a path. Only images kept in Playprint's own covers
//! folder are ever read for it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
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
use serde::Serialize;
use tauri::http::{Request, Response, StatusCode, header};
use tauri::{AppHandle, Manager, UriSchemeContext, UriSchemeResponder, Wry};

use crate::detection;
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
    cancel: Cancel,
    wake: SyncSender<()>,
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

pub fn prepare(app: &AppHandle, folder: PathBuf) {
    // Invented games are never asked of Steam.
    let engine = match detection::invented_stores(app) {
        Some(stores) => Covers::new(folder, Caches::under(&stores), Box::new(NoNetwork)),
        None => Covers::new(folder, Caches::of_this_pc(), Box::new(WinHttp)),
    };
    let (wake, wakes) = mpsc::sync_channel(1);
    app.manage(Gallery {
        engine: Arc::new(engine),
        cancel: Cancel::default(),
        wake,
        rows: Mutex::default(),
        asked: Mutex::default(),
    });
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

/// Files are only ever complete, so nobody waits for the thread.
pub fn stop(app: &AppHandle) {
    if let Some(gallery) = app.try_state::<Gallery>() {
        gallery.cancel.cancel();
    }
}

/// Looks for covers only while the window is seen: nobody waits for a picture
/// behind a game, and a request then would be for nothing.
fn work(app: &AppHandle, wakes: &Receiver<()>) {
    let gallery = app.state::<Gallery>();
    if let Some(questions) = questions(app) {
        // First what is already there, all at once.
        for question in questions {
            let id = question.game.id;
            gallery.show(id, &gallery.engine.kept(id));
        }
        window::tell_covers(app);
    }
    loop {
        let mut list = questions(app).unwrap_or_default();
        while window::is_seen(app)
            && let Some(question) = gallery.next(&list)
        {
            let art = gallery.fetch(&question);
            if gallery.cancel.is_cancelled() {
                return;
            }
            let later = matches!(
                art.missing,
                Some(Missing::Unreachable | Missing::NotSaved | Missing::Cancelled)
            );
            let changed = gallery.show(question.game.id, &art);
            gallery.asked().insert(question.game.id, (question, later));
            if changed {
                window::tell_covers(app);
            }
            if wakes.try_recv().is_ok() {
                list = questions(app).unwrap_or(list);
            }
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
    pub fn rows(&self) -> Vec<Row> {
        self.known().values().cloned().collect()
    }

    /// The drive is only asked outside of everything, and not for ever.
    pub fn set(&self, checks: &Checks, game: GameId, original: &Path) -> Result<(), String> {
        let original = original.to_path_buf();
        let read = checks.within(PATIENCE, move || PlayerImage::read(&original));
        let image = read
            .ok_or("Le disque de cette image ne répond pas. S'il est sur le réseau, vérifie qu'il est allumé et connecté, puis réessaie.")?
            .map_err(|_| "Cette image ne peut pas être utilisée. Choisis un fichier JPG, PNG ou WebP entier, de 20 Mo au maximum.")?;
        self.engine
            .keep_player_image(game, &image)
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

    fn fetch(&self, question: &Question) -> Art {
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
        self.engine.fetch(&game, now_utc_ms(), &self.cancel)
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
        Gallery {
            engine: Arc::new(Covers::new(
                folder.join("covers"),
                Caches::under(folder),
                Box::new(NoNetwork),
            )),
            cancel: Cancel::default(),
            wake: mpsc::sync_channel(1).0,
            rows: Mutex::default(),
            asked: Mutex::default(),
        }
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
}
