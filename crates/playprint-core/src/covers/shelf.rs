//! The covers folder: one folder per game, named by Playprint's identifier.
//!
//! `cover` and `wide` were found, `player` was chosen. Files are written aside
//! then renamed, so what has its final name is complete. Each image ends with
//! its length and checksum: a file damaged since is told without decoding it.

use std::fs::{self, File};
use std::io::{self, Cursor, ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{PoisonError, RwLock};

use image::ImageReader;
use serde::{Deserialize, Serialize};

use super::picture::{Clean, MAX_ENCODED};
use super::{Image, Kind, Origin};
use crate::engine::GameId;
use crate::path::is_link;

pub(super) const PLAYER: &str = "player";
const NAMES: [&str; 3] = ["cover", "wide", PLAYER];
const EXTENSIONS: [&str; 2] = ["jpg", "png"];
const STATE: &str = "state.json";
/// Ends every image kept, then its length and checksum. Image readers, the
/// page's included, ignore what follows the end of a JPEG or PNG.
const SEAL: &[u8; 4] = b"PPCV";
const SEAL_BYTES: usize = SEAL.len() + 8 + 8;
/// No file written here is longer.
const MAX_KEPT: u64 = (MAX_ENCODED + SEAL_BYTES) as u64;

pub(super) enum Kept {
    Image(Image),
    /// A file is there, and it is not what was written.
    Damaged,
    Nothing,
}

pub(super) fn name(kind: Kind) -> &'static str {
    match kind {
        Kind::Cover => NAMES[0],
        Kind::Wide => NAMES[1],
    }
}

/// What must be remembered beside the images.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct State {
    pub cover: Slot,
    pub wide: Slot,
    /// After a network failure.
    pub retry: Option<Retry>,
    /// The AppID a title search gave.
    pub found: Option<Found>,
}

impl State {
    pub fn slot(&mut self, kind: Kind) -> &mut Slot {
        match kind {
            Kind::Cover => &mut self.cover,
            Kind::Wide => &mut self.wide,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Slot {
    pub origin: Option<Origin>,
    pub absent: Option<Absent>,
    /// After a downloaded image could not be written.
    pub retry: Option<Retry>,
}

/// Steam answered that it has no such image.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Absent {
    /// What was asked: another title or AppID is asked anew.
    pub asked: String,
    pub at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Retry {
    pub at_ms: i64,
    pub failures: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct Found {
    pub title: String,
    pub app: u32,
}

pub(super) struct Shelf(RwLock<PathBuf>);

impl Shelf {
    pub fn new(folder: PathBuf) -> Self {
        Self(RwLock::new(folder))
    }

    /// Every picture is read and written there from now on.
    pub fn move_to(&self, folder: PathBuf) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = folder;
    }

    pub fn root(&self) -> PathBuf {
        let folder = self.0.read().unwrap_or_else(PoisonError::into_inner);
        folder.clone()
    }

    fn folder(&self, game: GameId) -> PathBuf {
        self.root().join(game.to_string())
    }

    /// Fails when nothing could be kept for this game.
    pub fn prepare(&self, game: GameId) -> io::Result<()> {
        fs::create_dir_all(self.folder(game))
    }

    /// A damaged or missing file is an empty memory.
    pub fn state(&self, game: GameId) -> State {
        fs::read(self.folder(game).join(STATE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save_state(&self, game: GameId, state: &State) -> io::Result<()> {
        self.prepare(game)?;
        write(&self.folder(game), STATE, &serde_json::to_vec(state)?)
    }

    /// Reads the whole file and checks it, without decoding its pixels.
    pub fn image(&self, game: GameId, name: &str, origin: Origin) -> Kept {
        let mut found = Kept::Nothing;
        for extension in EXTENSIONS {
            let path = self.folder(game).join(format!("{name}.{extension}"));
            match kept_bytes(&path) {
                Err(error) if error.kind() == ErrorKind::NotFound => continue,
                Ok(bytes) => {
                    if let Some((width, height)) = sealed(&bytes).and_then(dimensions) {
                        return Kept::Image(Image {
                            path,
                            width,
                            height,
                            origin,
                        });
                    }
                }
                Err(_) => {}
            }
            found = Kept::Damaged;
        }
        found
    }

    /// The image alone, without what was written after it.
    pub fn bytes(&self, game: GameId, name: &str) -> Option<(Vec<u8>, &'static str)> {
        EXTENSIONS.iter().find_map(|extension| {
            let path = self.folder(game).join(format!("{name}.{extension}"));
            let mut bytes = kept_bytes(&path).ok()?;
            let length = sealed(&bytes)?.len();
            bytes.truncate(length);
            let kind = if *extension == "png" {
                "image/png"
            } else {
                "image/jpeg"
            };
            Some((bytes, kind))
        })
    }

    /// `None` only when there is no such image: one that is there and cannot be
    /// read, or is not what was written, is an error.
    pub fn whole(&self, game: GameId, name: &str) -> io::Result<Option<Vec<u8>>> {
        let mut found = Ok(None);
        for extension in EXTENSIONS {
            let path = self.folder(game).join(format!("{name}.{extension}"));
            match kept_bytes(&path) {
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => found = Err(error),
                Ok(mut bytes) => match sealed(&bytes).map(<[u8]>::len) {
                    Some(length) => {
                        bytes.truncate(length);
                        return Ok(Some(bytes));
                    }
                    None => found = Err(ErrorKind::InvalidData.into()),
                },
            }
        }
        found
    }

    pub fn keep(
        &self,
        game: GameId,
        name: &str,
        picture: &Clean,
        origin: Origin,
    ) -> io::Result<Image> {
        self.prepare(game)?;
        let folder = self.folder(game);
        let file = format!("{name}.{}", picture.extension);
        // Written before anything is removed: a full disk loses nothing.
        let aside = set_aside(&folder, &file, &seal(&picture.bytes))?;
        // The other format would hide the new image or outlive it.
        let replaced = EXTENSIONS
            .iter()
            .filter(|extension| **extension != picture.extension)
            .try_for_each(|extension| remove(&folder.join(format!("{name}.{extension}"))))
            .and_then(|()| fs::rename(&aside, folder.join(&file)));
        if let Err(error) = replaced {
            let _ = fs::remove_file(&aside);
            return Err(error);
        }
        Ok(Image {
            path: folder.join(file),
            width: picture.width,
            height: picture.height,
            origin,
        })
    }

    pub fn remove_image(&self, game: GameId, name: &str) -> io::Result<()> {
        for extension in EXTENSIONS {
            remove(&self.folder(game).join(format!("{name}.{extension}")))?;
        }
        Ok(())
    }

    /// Removes what Playprint wrote, and nothing else found there. Fails if the
    /// folder is a link: what is in it is somewhere else.
    pub fn delete_all(&self) -> io::Result<()> {
        let root = self.root();
        if is_link(&root)? {
            return Err(ErrorKind::NotADirectory.into());
        }
        let games = match root.read_dir() {
            Ok(games) => games,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };
        for game in games {
            let game = game?;
            let numbered = game.file_name().to_string_lossy().parse::<GameId>().is_ok();
            // A link is not a folder of ours.
            if !numbered || !game.file_type()?.is_dir() {
                continue;
            }
            for file in game.path().read_dir()? {
                let file = file?;
                let is_file = file.file_type()?.is_file();
                if is_file && is_ours(&file.file_name().to_string_lossy()) {
                    remove(&file.path())?;
                }
            }
            // Stays if something else is in it.
            let _ = fs::remove_dir(game.path());
        }
        Ok(())
    }
}

fn is_ours(file: &str) -> bool {
    let is_final = |name: &str| {
        name == STATE
            || NAMES.iter().any(|own| {
                EXTENSIONS
                    .iter()
                    .any(|extension| name == format!("{own}.{extension}"))
            })
    };
    // `cover.jpg.1234-0.tmp` is left by an interrupted write.
    match file.strip_suffix(".tmp") {
        Some(rest) => rest
            .rsplit_once('.')
            .is_some_and(|(name, _)| is_final(name)),
        None => is_final(file),
    }
}

fn remove(file: &Path) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Refused from its length before any memory is taken for it, and never read
/// further, should it grow meanwhile.
fn kept_bytes(path: &Path) -> io::Result<Vec<u8>> {
    let file = File::open(path)?;
    let too_long = || io::Error::from(ErrorKind::InvalidData);
    let length = file.metadata()?.len();
    if length > MAX_KEPT {
        return Err(too_long());
    }
    let mut bytes = Vec::with_capacity(length as usize);
    file.take(MAX_KEPT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_KEPT {
        return Err(too_long());
    }
    Ok(bytes)
}

fn set_aside(folder: &Path, file: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let aside = folder.join(format!("{file}.{}-{number}.tmp", std::process::id()));
    if let Err(error) = fs::write(&aside, bytes) {
        let _ = fs::remove_file(&aside);
        return Err(error);
    }
    Ok(aside)
}

/// Written aside, then renamed: never half a file under its name.
fn write(folder: &Path, file: &str, bytes: &[u8]) -> io::Result<()> {
    let aside = set_aside(folder, file, bytes)?;
    let renamed = fs::rename(&aside, folder.join(file));
    if renamed.is_err() {
        let _ = fs::remove_file(&aside);
    }
    renamed
}

fn seal(image: &[u8]) -> Vec<u8> {
    let mut bytes = image.to_vec();
    bytes.extend(SEAL);
    bytes.extend((image.len() as u64).to_le_bytes());
    bytes.extend(checksum(image).to_le_bytes());
    bytes
}

/// The image, if the file is exactly as it was written.
fn sealed(bytes: &[u8]) -> Option<&[u8]> {
    let (image, seal) = bytes.split_at_checked(bytes.len().checked_sub(SEAL_BYTES)?)?;
    let seal = seal.strip_prefix(SEAL)?;
    let (length, sum) = seal.split_at(8);
    let whole =
        length == (image.len() as u64).to_le_bytes() && sum == checksum(image).to_le_bytes();
    whole.then_some(image)
}

/// FNV-1a: tells an accident, not a forger, and needs no library.
fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |sum, byte| {
        (sum ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn dimensions(image: &[u8]) -> Option<(u32, u32)> {
    ImageReader::new(Cursor::new(image))
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()
}
