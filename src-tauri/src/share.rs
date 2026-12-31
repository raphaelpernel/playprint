//! What the share screen asks: the card, the choices, and its image. Nothing here
//! sends anything: an image goes to the clipboard or to a file, on a click.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};
use std::thread;
use std::time::{Duration, Instant};

use chrono::Local;
use percent_encoding::percent_decode_str;
use playprint_core::chosen::{Checks, PATIENCE};
use playprint_core::engine::GameId;
use playprint_core::share::{OpenCard, Rewind, ShareFigures};
use playprint_core::stats::Period;
use playprint_core::store::CardChoice;
use playprint_core::vault::Vault;
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Manager, State};

use crate::clipboard::{self, Board, Copied, Windows};
use crate::data::SILENT;
use crate::tracking::{CHANGED, Tracking};

/// How often an update looks again whether the images ended.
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
    /// Received and not answered yet, whatever they wait for.
    asked: Mutex<Vec<u64>>,
}

/// An image that Rust received, until its answer: the only way to copy or save one.
/// An update waits for it, unless it was dropped.
pub struct Asked {
    images: Arc<Images>,
    image: u64,
}

impl Drop for Asked {
    fn drop(&mut self) {
        let mut asked = self.images.asked();
        if let Some(place) = asked.iter().position(|image| *image == self.image) {
            asked.swap_remove(place);
        }
    }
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
            asked: Mutex::default(),
        }
    }

    /// A new image is only made once the page gave up the ones before: this holds
    /// even if it could not say so.
    pub fn ask(self: &Arc<Self>, image: u64) -> Asked {
        self.drop_up_to(image.saturating_sub(1));
        self.asked().push(image);
        Asked {
            images: Arc::clone(self),
            image,
        }
    }

    fn asked(&self) -> MutexGuard<'_, Vec<u64>> {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the player waits for an image. Not for one that was dropped.
    pub fn is_awaited(&self) -> bool {
        self.asked().iter().any(|image| self.is_wanted(*image))
    }

    /// Before Playprint ends for an update: every image that is awaited ends first,
    /// and what a dropped one was writing. `None` if that takes longer than
    /// `patience`, as a save on a drive that never answers.
    pub fn still(&self, patience: Duration) -> Option<Still<'_>> {
        let limit = Instant::now() + patience;
        loop {
            // Asked before and after: one may come while the turns are taken.
            if !self.is_awaited()
                && let Some(_saving) = turn(&self.saving)
                && let Some(_copying) = turn(&self.copying)
                && !self.is_awaited()
            {
                return Some(Still { _saving, _copying });
            }
            if Instant::now() >= limit {
                return None;
            }
            thread::sleep(LOOK_EVERY);
        }
    }

    pub fn drop_up_to(&self, image: u64) {
        self.dropped.fetch_max(image, Ordering::AcqRel);
    }

    fn is_wanted(&self, image: u64) -> bool {
        self.dropped.load(Ordering::Acquire) < image
    }
}

impl Asked {
    fn is_wanted(&self) -> bool {
        self.images.is_wanted(self.image)
    }

    pub fn copy<B: Board>(&self, png: &[u8], board: &mut B) -> Result<Copied, String> {
        let turn = self.images.copying.lock();
        let _turn = turn.unwrap_or_else(PoisonError::into_inner);
        clipboard::copy(png, board, || self.is_wanted(), thread::sleep)
    }

    /// False if it was dropped: nothing is left of it.
    pub fn save(&self, target: &Target, png: &[u8]) -> Result<bool, String> {
        clipboard::decode(png)?;
        let turn = self.images.saving.lock();
        let _turn = turn.unwrap_or_else(PoisonError::into_inner);
        // The turn is not kept for a drive that nobody waits for any more.
        if !self.is_wanted() {
            return Ok(false);
        }
        let vault = &self.images.vault;
        vault
            .save_image(&target.path, png, target.agreed, || self.is_wanted())
            .map_err(|error| error.to_string())
    }
}

/// Only if nobody has it.
fn turn(turn: &Mutex<()>) -> Option<MutexGuard<'_, ()>> {
    match turn.try_lock() {
        Ok(ours) => Some(ours),
        Err(TryLockError::Poisoned(ours)) => Some(ours.into_inner()),
        Err(TryLockError::WouldBlock) => None,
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

/// The years of the player, for them alone.
#[tauri::command(async)]
pub fn rewind(tracking: State<'_, Tracking>) -> Result<Rewind, String> {
    tracking
        .with(|tracker| tracker.rewind(&Local))?
        .map_err(|error| error.to_string())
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
pub fn cancel_image(images: State<'_, Arc<Images>>, image: u64) {
    images.drop_up_to(image);
}

/// Only called on a click on "Copier l'image". The page is told what the clipboard
/// holds in the end, also when it no longer wanted the image.
#[tauri::command]
pub async fn copy_image(app: AppHandle, request: Request<'_>) -> Result<Copied, String> {
    let (asked, png) = received(&app, &request)?;
    aside(move || asked.copy(&png, &mut Windows)).await
}

/// The path was chosen in the window Windows opens to save a file. Answers with the
/// file, or nothing if the image was dropped.
#[tauri::command]
pub async fn save_image(app: AppHandle, request: Request<'_>) -> Result<Option<String>, String> {
    let (asked, png) = received(&app, &request)?;
    let target = target_of(header(&request, "path")?)?;
    let look = |folder: &Path| drop(folder.metadata());
    aside(move || save(&asked, &app.state::<Checks>(), &target, &png, look)).await
}

/// Waiting for another program or a disk must not hold the other commands.
async fn aside<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| error.to_string())?
}

/// `look` asks something of the folder, which may never answer.
pub fn save(
    asked: &Asked,
    checks: &Checks,
    target: &Target,
    png: &[u8],
    look: impl FnOnce(&Path) + Send + 'static,
) -> Result<Option<String>, String> {
    let folder = target
        .path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    // A drive that never answers is given up before anything starts.
    checks
        .within(PATIENCE, move || look(&folder))
        .ok_or(SILENT)?;
    let saved = asked.save(target, png)?;
    Ok(saved.then(|| target.path.to_string_lossy().into_owned()))
}

const NOT_RECEIVED: &str = "L'image n'a pas été reçue.";

fn received(app: &AppHandle, request: &Request<'_>) -> Result<(Asked, Vec<u8>), String> {
    let image = header(request, "image")?
        .parse()
        .map_err(|_| NOT_RECEIVED)?;
    let asked = app.state::<Arc<Images>>().ask(image);
    match request.body() {
        InvokeBody::Raw(png) => Ok((asked, png.clone())),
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
        let images = Arc::new(Images::new(folder.path().into()));
        assert!(images.is_wanted(7));
        images.drop_up_to(7);
        // The answers of the page may come in any order.
        images.drop_up_to(3);
        assert!(!images.is_wanted(3) && !images.is_wanted(7));
        assert!(images.is_wanted(8));
        // The page could not say that it gave up the eighth.
        let _ninth = images.ask(9);
        assert!(!images.is_wanted(8) && images.is_wanted(9));
    }

    #[test]
    fn only_the_card_is_saved_and_only_while_it_is_wanted() {
        let folder = tempfile::tempdir().unwrap();
        let data = folder.path().join("data");
        std::fs::create_dir(&data).unwrap();
        let images = Arc::new(Images::new(data));
        let file = folder.path().join("Playprint.png");
        let target = target_of(&file.to_string_lossy()).unwrap();
        let card = png(1600, 900);
        assert!(images.ask(1).save(&target, b"not a png").is_err());
        assert!(images.ask(1).save(&target, &png(10, 10)).is_err());
        images.drop_up_to(1);
        assert_eq!(images.ask(1).save(&target, &card), Ok(false));
        assert!(!file.exists());
        assert_eq!(images.ask(2).save(&target, &card), Ok(true));
        assert_eq!(std::fs::read(&file).unwrap(), card);
        assert_eq!(
            images.ask(3).save(&target, &card),
            Ok(true),
            "Windows asked"
        );
    }

    /// Two saves wait for one that writes. Whichever comes in first, the file is the
    /// last one asked, and the one it replaced wrote nothing.
    #[test]
    fn saves_take_their_turn_and_the_last_one_asked_wins() {
        let folder = tempfile::tempdir().unwrap();
        let data = folder.path().join("data");
        std::fs::create_dir(&data).unwrap();
        let images = Arc::new(Images::new(data));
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
                        let asked = images.ask(base + which);
                        let save = scope.spawn(move || asked.save(target, png));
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
        let images = Arc::new(Images::new(data));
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
            let save = scope.spawn(|| images.ask(1).save(&target, &card));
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
    fn an_image_frees_its_turn_on_every_path() {
        let folder = tempfile::tempdir().unwrap();
        let data = folder.path().join("data");
        std::fs::create_dir(&data).unwrap();
        let images = Arc::new(Images::new(data.clone()));
        let checks = Checks::default();
        let card = png(1600, 900);
        let to = |path: PathBuf| target_of(&path.to_string_lossy()).unwrap();
        let good = to(folder.path().join("a.png"));
        let refused = [
            (&good, b"not a png".to_vec()),
            (&to(data.join("a.png")), card.clone()),
            (&to(folder.path().join("none").join("a.png")), card.clone()),
        ];
        for (number, (target, png)) in refused.iter().enumerate() {
            let asked = images.ask(1 + number as u64);
            assert!(images.is_awaited());
            let look = |folder: &Path| drop(folder.metadata());
            assert!(
                save(&asked, &checks, target, png, look).is_err(),
                "{number}"
            );
            drop(asked);
            assert!(!images.is_awaited(), "{number}");
        }
        // Dropped, it no longer counts, even before it knows.
        let asked = images.ask(8);
        images.drop_up_to(8);
        assert!(!images.is_awaited() && images.still(Duration::ZERO).is_some());
        // Nor does it hide the one that takes its place.
        let next = images.ask(9);
        drop(asked);
        assert!(images.is_awaited() && images.still(Duration::ZERO).is_none());
        // A thread that fails gives it back too.
        let failed = thread::spawn(move || {
            let _next = next;
            panic!("on purpose");
        });
        assert!(failed.join().is_err() && !images.is_awaited());
    }

    #[test]
    fn a_file_that_windows_did_not_ask_about_is_never_replaced() {
        let folder = tempfile::tempdir().unwrap();
        let data = folder.path().join("data");
        std::fs::create_dir(&data).unwrap();
        let images = Arc::new(Images::new(data));
        let theirs = folder.path().join("a.b.png");
        std::fs::write(&theirs, "theirs").unwrap();
        let typed = folder.path().join("a.b");
        let target = target_of(&typed.to_string_lossy()).unwrap();
        let said = images.ask(1).save(&target, &png(1600, 900)).unwrap_err();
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
