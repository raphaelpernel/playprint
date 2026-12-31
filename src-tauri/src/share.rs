//! What the share screen asks: the card, the choices, and its image. Nothing here
//! sends anything: an image goes to the clipboard or to a file, on a click.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;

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

use crate::clipboard::{self, Copied, Windows};
use crate::data::SILENT;
use crate::tracking::{CHANGED, Tracking};

/// The page numbers the images it makes, each one above the last. A choice that
/// changes drops the one being made, even if it is already here.
pub struct Images {
    vault: Vault,
    dropped: AtomicU64,
}

impl Images {
    /// `data` is Playprint's own folder, where no image is saved.
    pub fn new(data: PathBuf) -> Self {
        Self {
            vault: Vault::new(data),
            dropped: AtomicU64::new(0),
        }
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

    /// False if it was dropped: nothing is left of it.
    fn save(&self, image: u64, target: &Target, png: &[u8]) -> Result<bool, String> {
        clipboard::decode(png)?;
        self.vault
            .save_image(&target.path, png, target.agreed, || self.is_wanted(image))
            .map_err(|error| error.to_string())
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
#[tauri::command(async)]
pub fn copy_image(images: State<'_, Images>, request: Request<'_>) -> Result<Copied, String> {
    let (image, png) = received(&request)?;
    images.start(image);
    clipboard::copy(png, &mut Windows, || images.is_wanted(image), thread::sleep)
}

/// The path was chosen in the window Windows opens to save a file. Answers with the
/// file, or nothing if the image was dropped.
#[tauri::command(async)]
pub fn save_image(app: AppHandle, request: Request<'_>) -> Result<Option<String>, String> {
    let (image, png) = received(&request)?;
    let images = app.state::<Images>();
    images.start(image);
    let target = target_of(header(&request, "path")?)?;
    let folder = target
        .path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default();
    // A drive that never answers is given up before anything starts.
    app.state::<Checks>()
        .within(PATIENCE, move || drop(folder.metadata()))
        .ok_or(SILENT)?;
    let saved = images.save(image, &target, png)?;
    Ok(saved.then(|| target.path.to_string_lossy().into_owned()))
}

const NOT_RECEIVED: &str = "L'image n'a pas été reçue.";

fn received<'a>(request: &'a Request<'_>) -> Result<(u64, &'a [u8]), String> {
    let image = header(request, "image")?
        .parse()
        .map_err(|_| NOT_RECEIVED)?;
    match request.body() {
        InvokeBody::Raw(png) => Ok((image, png)),
        InvokeBody::Json(_) => Err(NOT_RECEIVED.into()),
    }
}

fn header<'a>(request: &'a Request<'_>, name: &str) -> Result<&'a str, String> {
    let value = request.headers().get(name);
    value
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| NOT_RECEIVED.into())
}

struct Target {
    path: PathBuf,
    /// Windows asked before giving the path of a file that exists. It never asked
    /// about a path that is not the one it gave.
    agreed: bool,
}

/// A header only holds plain letters: the page writes the others as `%C3%A9`. The
/// file always ends in `.png`, whatever was typed.
fn target_of(path: &str) -> Result<Target, String> {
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
