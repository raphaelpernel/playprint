//! What the share screen asks: the card, the choices, and its image. Nothing here
//! sends anything: an image goes to the clipboard or to a file, on a click.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};
use std::thread;
use std::time::{Duration, Instant};

use chrono::Local;
use percent_encoding::percent_decode_str;
use playprint_core::chosen::{Checks, PATIENCE};
use playprint_core::engine::GameId;
use playprint_core::share::{OpenCard, ShareFigures};
use playprint_core::stats::Period;
use playprint_core::store::CardChoice;
use playprint_core::vault::Vault;
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Manager, State};

use crate::clipboard::{self, Board, Copied, Windows};
use crate::data::SILENT;
use crate::tracking::{CHANGED, Tracking};

/// How often a turn is asked for again, while an update waits for it.
const LOOK_EVERY: Duration = Duration::from_millis(20);

/// The page numbers the images it makes, each one above the last. A choice that
/// changes drops the one being made, even if it is already here.
pub struct Images {
    vault: Vault,
    dropped: AtomicU64,
    /// One copy at a time, and one save. As each one drops those before it, the one
    /// that waited finds out at its turn: the last asked is the last written.
    copying: Mutex<()>,
    saving: Mutex<()>,
}

/// No image is being copied or saved, and one asked meanwhile waits: it wrote
/// nothing yet, not even a temporary file.
pub struct Still<'a> {
    _saving: MutexGuard<'a, ()>,
    _copying: MutexGuard<'a, ()>,
}

impl Images {
    /// `data` is Playprint's own folder, where no image is saved.
    pub fn new(data: PathBuf) -> Self {
        Self {
            vault: Vault::new(data),
            dropped: AtomicU64::new(0),
            copying: Mutex::default(),
            saving: Mutex::default(),
        }
    }

    /// Before Playprint ends for an update: what has started ends first. `None` if
    /// that takes longer than `patience`, as a save on a drive that never answers.
    pub fn still(&self, patience: Duration) -> Option<Still<'_>> {
        let limit = Instant::now() + patience;
        // The save first, which may be long: a copy goes on meanwhile.
        Some(Still {
            _saving: turn_before(&self.saving, limit)?,
            _copying: turn_before(&self.copying, limit)?,
        })
    }

    fn drop_up_to(&self, image: u64) {
        self.dropped.fetch_max(image, Ordering::AcqRel);
    }

    fn is_wanted(&self, image: u64) -> bool {
        self.dropped.load(Ordering::Acquire) < image
    }

    /// A new image is only made once the page gave up the ones before: this holds
    /// even if it could not say so.
    fn start(&self, image: u64) {
        self.drop_up_to(image.saturating_sub(1));
    }

    pub fn copy<B: Board>(&self, image: u64, png: &[u8], board: &mut B) -> Result<Copied, String> {
        let _turn = self.copying.lock().unwrap_or_else(PoisonError::into_inner);
        clipboard::copy(png, board, || self.is_wanted(image), thread::sleep)
    }

    /// False if it was dropped: nothing is left of it.
    pub fn save(&self, image: u64, target: &Target, png: &[u8]) -> Result<bool, String> {
        clipboard::decode(png)?;
        let _turn = self.saving.lock().unwrap_or_else(PoisonError::into_inner);
        self.vault
            .save_image(&target.path, png, target.agreed, || self.is_wanted(image))
            .map_err(|error| error.to_string())
    }
}

fn turn_before(turn: &Mutex<()>, limit: Instant) -> Option<MutexGuard<'_, ()>> {
    loop {
        match turn.try_lock() {
            Ok(ours) => return Some(ours),
            Err(TryLockError::Poisoned(ours)) => return Some(ours.into_inner()),
            Err(TryLockError::WouldBlock) if Instant::now() >= limit => return None,
            Err(TryLockError::WouldBlock) => thread::sleep(LOOK_EVERY),
        }
    }
}

#[tauri::command(async)]
pub fn open_card(
    tracking: State<'_, Tracking>,
    opening: u64,
    period: Period,
) -> Result<OpenCard, String> {
    // Only read, and kept in memory.
    tracking
        .follow(|tracker| tracker.open_card(opening, period, &Local))?
        .map_err(|error| error.to_string())?
        .ok_or_else(|| CHANGED.into())
}

#[tauri::command(async)]
pub fn share_figures(
    tracking: State<'_, Tracking>,
    opening: u64,
    period: Period,
    hidden: BTreeSet<GameId>,
) -> Result<ShareFigures, String> {
    tracking
        .with(|tracker| tracker.share_figures(opening, period, &hidden, &Local))?
        .map_err(|error| error.to_string())?
        .ok_or_else(|| CHANGED.into())
}

#[tauri::command(async)]
pub fn set_hidden_games(
    tracking: State<'_, Tracking>,
    hidden: BTreeSet<GameId>,
) -> Result<(), String> {
    tracking
        .change(|tracker| tracker.set_hidden_games(&hidden))?
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn set_card_choice(tracking: State<'_, Tracking>, choice: CardChoice) -> Result<(), String> {
    tracking
        .change(|tracker| tracker.set_card_choice(choice))?
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn cancel_image(images: State<'_, Images>, image: u64) {
    images.drop_up_to(image);
}

/// Only called on a click on "Copier l'image". The page is told what the clipboard
/// holds in the end, also when it no longer wanted the image.
#[tauri::command]
pub async fn copy_image(app: AppHandle, request: Request<'_>) -> Result<Copied, String> {
    let (image, png) = received(&request)?;
    app.state::<Images>().start(image);
    aside(move || app.state::<Images>().copy(image, &png, &mut Windows)).await
}

/// The path was chosen in the window Windows opens to save a file. Answers with the
/// file, or nothing if the image was dropped.
#[tauri::command]
pub async fn save_image(app: AppHandle, request: Request<'_>) -> Result<Option<String>, String> {
    let (image, png) = received(&request)?;
    let target = target_of(header(&request, "path")?)?;
    app.state::<Images>().start(image);
    aside(move || save(&app, image, &target, &png)).await
}

/// Waiting for another program or a disk must not hold the other commands.
async fn aside<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| error.to_string())?
}

fn save(
    app: &AppHandle,
    image: u64,
    target: &Target,
    png: &[u8],
) -> Result<Option<String>, String> {
    let folder = target
        .path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    // A drive that never answers is given up before anything starts.
    app.state::<Checks>()
        .within(PATIENCE, move || drop(folder.metadata()))
        .ok_or(SILENT)?;
    let saved = app.state::<Images>().save(image, target, png)?;
    Ok(saved.then(|| target.path.to_string_lossy().into_owned()))
}

const NOT_RECEIVED: &str = "L'image n'a pas été reçue.";

fn received(request: &Request<'_>) -> Result<(u64, Vec<u8>), String> {
    let image = header(request, "image")?
        .parse()
        .map_err(|_| NOT_RECEIVED)?;
    match request.body() {
        InvokeBody::Raw(png) => Ok((image, png.clone())),
        InvokeBody::Json(_) => Err(NOT_RECEIVED.into()),
    }
}

fn header<'a>(request: &'a Request<'_>, name: &str) -> Result<&'a str, String> {
    let value = request.headers().get(name);
    value
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| NOT_RECEIVED.into())
}

pub struct Target {
    path: PathBuf,
    /// Windows asked before giving the path of a file that exists. It never asked
    /// about a path that is not the one it gave.
    agreed: bool,
}

/// A header only holds plain letters: the page writes the others as `%C3%A9`. The
/// file always ends in `.png`, whatever was typed.
pub fn target_of(path: &str) -> Result<Target, String> {
    let path = percent_decode_str(path)
        .decode_utf8()
        .map_err(|_| NOT_RECEIVED)?;
    let target = PathBuf::from(path.as_ref());
    let is_png = target
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("png"));
    if is_png {
        return Ok(Target {
            path: target,
            agreed: true,
        });
    }
    let mut name = target.into_os_string();
    name.push(".png");
    Ok(Target {
        path: name.into(),
        agreed: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clipboard::tests::png;

    #[test]
    fn an_image_is_dropped_with_those_before_it() {
        let folder = tempfile::tempdir().unwrap();
        let images = Images::new(folder.path().into());
        assert!(images.is_wanted(7));
        images.drop_up_to(7);
        // The answers of the page may come in any order.
        images.drop_up_to(3);
        assert!(!images.is_wanted(3) && !images.is_wanted(7));
        assert!(images.is_wanted(8));
        // The page could not say that it gave up the eighth.
        images.start(9);
        assert!(!images.is_wanted(8) && images.is_wanted(9));
    }

    #[test]
    fn only_the_card_is_saved_and_only_while_it_is_wanted() {
        let folder = tempfile::tempdir().unwrap();
        let data = folder.path().join("data");
        std::fs::create_dir(&data).unwrap();
        let images = Images::new(data);
        let file = folder.path().join("Playprint.png");
        let target = target_of(&file.to_string_lossy()).unwrap();
        let card = png(1600, 900);
        assert!(images.save(1, &target, b"not a png").is_err());
        assert!(images.save(1, &target, &png(10, 10)).is_err());
        images.drop_up_to(1);
        assert_eq!(images.save(1, &target, &card), Ok(false));
        assert!(!file.exists());
        assert_eq!(images.save(2, &target, &card), Ok(true));
        assert_eq!(std::fs::read(&file).unwrap(), card);
        assert_eq!(images.save(3, &target, &card), Ok(true), "Windows asked");
    }

    /// Two saves wait for one that writes. Whichever comes in first, the file is the
    /// last one asked, and the one it replaced wrote nothing.
    #[test]
    fn saves_take_their_turn_and_the_last_one_asked_wins() {
        let folder = tempfile::tempdir().unwrap();
        let data = folder.path().join("data");
        std::fs::create_dir(&data).unwrap();
        let images = Images::new(data);
        let (older, newer) = (png(1600, 900), {
            let mut bytes = std::io::Cursor::new(Vec::new());
            image::RgbaImage::from_pixel(1600, 900, image::Rgba([1, 2, 3, 255]))
                .write_to(&mut bytes, image::ImageFormat::Png)
                .unwrap();
            bytes.into_inner()
        });
        for order in [[1, 2], [2, 1]] {
            let old = target_of(&folder.path().join("old.png").to_string_lossy()).unwrap();
            let same = target_of(&folder.path().join("a.png").to_string_lossy()).unwrap();
            for of_older in [&same, &old] {
                let base = images.dropped.load(Ordering::Acquire) + 1;
                let turn = images.saving.lock().unwrap();
                thread::scope(|scope| {
                    let asked = order.map(|which| {
                        let (target, png) = match which {
                            1 => (of_older, &older),
                            _ => (&same, &newer),
                        };
                        let images = &images;
                        images.start(base + which);
                        let save = scope.spawn(move || images.save(base + which, target, png));
                        thread::sleep(std::time::Duration::from_millis(100));
                        assert!(!save.is_finished(), "it writes during another one");
                        (which, save)
                    });
                    assert!(!same.path.exists() && !old.path.exists());
                    drop(turn);
                    for (which, save) in asked {
                        assert_eq!(save.join().unwrap(), Ok(which == 2));
                    }
                });
                assert_eq!(std::fs::read(&same.path).unwrap(), newer);
                assert!(!old.path.exists());
                std::fs::remove_file(&same.path).unwrap();
            }
        }
    }

    /// What an update does before it ends this Playprint.
    #[test]
    fn once_images_are_still_the_next_one_writes_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let data = folder.path().join("data");
        std::fs::create_dir(&data).unwrap();
        let images = Images::new(data);
        let soon = Duration::from_millis(50);
        for busy in [&images.saving, &images.copying] {
            let writing = busy.lock().unwrap();
            assert!(images.still(soon).is_none());
            drop(writing);
            // What was taken on the way was given back.
            assert!(images.still(soon).is_some());
        }
        let shown = folder.path().join("shown");
        std::fs::create_dir(&shown).unwrap();
        let target = target_of(&shown.join("a.png").to_string_lossy()).unwrap();
        let card = png(1600, 900);
        let still = images.still(soon).unwrap();
        thread::scope(|scope| {
            let save = scope.spawn(|| images.save(1, &target, &card));
            thread::sleep(Duration::from_millis(300));
            assert!(!save.is_finished());
            // Killed here, Playprint leaves nothing, not even a temporary file.
            assert_eq!(shown.read_dir().unwrap().count(), 0);
            drop(still);
            assert_eq!(save.join().unwrap(), Ok(true));
        });
        assert_eq!(std::fs::read(&target.path).unwrap(), card);
        assert_eq!(shown.read_dir().unwrap().count(), 1);
    }

    #[test]
    fn a_file_that_windows_did_not_ask_about_is_never_replaced() {
        let folder = tempfile::tempdir().unwrap();
        let data = folder.path().join("data");
        std::fs::create_dir(&data).unwrap();
        let images = Images::new(data);
        let theirs = folder.path().join("a.b.png");
        std::fs::write(&theirs, "theirs").unwrap();
        let typed = folder.path().join("a.b");
        let target = target_of(&typed.to_string_lossy()).unwrap();
        let said = images.save(1, &target, &png(1600, 900)).unwrap_err();
        assert!(said.contains("« a.b.png » existe déjà"), "{said}");
        assert_eq!(std::fs::read(&theirs).unwrap(), b"theirs");
    }

    #[test]
    fn the_file_is_always_a_png() {
        let target = |path: &str| target_of(path).unwrap().path.to_string_lossy().into_owned();
        assert_eq!(
            target("D%3A%5CMes%20images%5C%C3%A9t%C3%A9.png"),
            r"D:\Mes images\été.png"
        );
        assert_eq!(target("D%3A%5Ca.PNG"), r"D:\a.PNG");
        // "a.b" is a name that the player typed, not another kind of file.
        assert_eq!(target("D%3A%5Ca.b"), r"D:\a.b.png");
        assert!(target_of("%FF").is_err());
    }
}
