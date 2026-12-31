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

use crate::clipboard::{self, Windows};
use crate::data::SILENT;
use crate::tracking::{CHANGED, Tracking};

/// The page numbers the images it makes, each one above the last. A choice that
/// changes drops the one being made, even if it is already here.
pub struct Images {
    vault: Vault,
    dropped: AtomicU64,
}

/// Never shown: the page already said why.
const DROPPED: &str = "La carte a changé.";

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

    fn save(&self, image: u64, target: &Path, png: &[u8]) -> Result<(), String> {
        clipboard::decode(png)?;
        let saved = self
            .vault
            .save_image(target, png, || self.is_wanted(image))
            .map_err(|error| error.to_string())?;
        saved.then_some(()).ok_or_else(|| DROPPED.into())
    }
}

#[tauri::command(async)]
pub fn open_card(tracking: State<'_, Tracking>, period: Period) -> Result<OpenCard, String> {
    // Only read, and kept in memory.
    tracking
        .follow(|tracker| tracker.open_card(period, &Local))?
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn share_figures(
    tracking: State<'_, Tracking>,
    period: Period,
    hidden: BTreeSet<GameId>,
) -> Result<ShareFigures, String> {
    tracking
        .with(|tracker| tracker.share_figures(period, &hidden, &Local))?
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

/// Only called on a click on "Copier l'image".
#[tauri::command(async)]
pub fn copy_image(images: State<'_, Images>, request: Request<'_>) -> Result<(), String> {
    let (image, png) = received(&request)?;
    let copied = clipboard::copy(png, &mut Windows, || images.is_wanted(image), thread::sleep)?;
    copied.then_some(()).ok_or_else(|| DROPPED.into())
}

/// The path was chosen in the window Windows opens to save a file.
#[tauri::command(async)]
pub fn save_image(app: AppHandle, request: Request<'_>) -> Result<String, String> {
    let (image, png) = received(&request)?;
    let target = target_of(header(&request, "path")?)?;
    let folder = target.parent().map(Path::to_path_buf).unwrap_or_default();
    // A drive that never answers is given up before anything starts.
    app.state::<Checks>()
        .within(PATIENCE, move || drop(folder.metadata()))
        .ok_or(SILENT)?;
    app.state::<Images>().save(image, &target, png)?;
    Ok(target.to_string_lossy().into_owned())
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

/// A header only holds plain letters: the page writes the others as `%C3%A9`. The
/// file always ends in `.png`, whatever was typed.
fn target_of(path: &str) -> Result<PathBuf, String> {
    let path = percent_decode_str(path)
        .decode_utf8()
        .map_err(|_| NOT_RECEIVED)?;
    let target = PathBuf::from(path.as_ref());
    let is_png = target
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("png"));
    if is_png {
        return Ok(target);
    }
    let mut name = target.into_os_string();
    name.push(".png");
    Ok(name.into())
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
    }

    #[test]
    fn only_the_card_is_saved_and_only_while_it_is_wanted() {
        let folder = tempfile::tempdir().unwrap();
        let data = folder.path().join("data");
        std::fs::create_dir(&data).unwrap();
        let images = Images::new(data);
        let target = folder.path().join("Playprint.png");
        let card = png(1600, 900);
        assert!(images.save(1, &target, b"not a png").is_err());
        assert!(images.save(1, &target, &png(10, 10)).is_err());
        images.drop_up_to(1);
        assert_eq!(images.save(1, &target, &card), Err(DROPPED.into()));
        assert!(!target.exists());
        images.save(2, &target, &card).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), card);
    }

    #[test]
    fn the_file_is_always_a_png() {
        let target = |path: &str| target_of(path).unwrap().to_string_lossy().into_owned();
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
