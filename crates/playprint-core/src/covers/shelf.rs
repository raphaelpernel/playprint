//! The covers folder: one folder per game, named by Playprint's identifier.
//!
//! `cover` and `wide` were found, `player` was chosen. Files are written aside
//! then renamed, so what has its final name is complete.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use image::ImageReader;
use serde::{Deserialize, Serialize};

use super::picture::Clean;
use super::{Image, Kind, Origin};
use crate::engine::GameId;

pub(super) const PLAYER: &str = "player";
const NAMES: [&str; 3] = ["cover", "wide", PLAYER];
const EXTENSIONS: [&str; 2] = ["jpg", "png"];
const STATE: &str = "state.json";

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

pub(super) struct Shelf(pub PathBuf);

impl Shelf {
    fn folder(&self, game: GameId) -> PathBuf {
        self.0.join(game.to_string())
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

    pub fn image(&self, game: GameId, name: &str, origin: Origin) -> Option<Image> {
        EXTENSIONS.iter().find_map(|extension| {
            let path = self.folder(game).join(format!("{name}.{extension}"));
            let (width, height) = ImageReader::open(&path)
                .ok()?
                .with_guessed_format()
                .ok()?
                .into_dimensions()
                .ok()?;
            Some(Image {
                path,
                width,
                height,
                origin,
            })
        })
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
        // The other format would hide the new image or outlive it.
        for extension in EXTENSIONS {
            if extension != picture.extension {
                remove(&folder.join(format!("{name}.{extension}")))?;
            }
        }
        write(&folder, &file, &picture.bytes)?;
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

    /// Removes what Playprint wrote, and nothing else found there.
    pub fn delete_all(&self) -> io::Result<()> {
        let games = match self.0.read_dir() {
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
                if is_ours(&file.file_name().to_string_lossy()) {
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

/// Written aside, then renamed: never half a file under its name.
fn write(folder: &Path, file: &str, bytes: &[u8]) -> io::Result<()> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let aside = folder.join(format!("{file}.{}-{number}.tmp", std::process::id()));
    let written = fs::write(&aside, bytes).and_then(|()| fs::rename(&aside, folder.join(file)));
    if written.is_err() {
        let _ = fs::remove_file(&aside);
    }
    written
}
