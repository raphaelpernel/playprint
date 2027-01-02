//! The player's data as a whole: saved in one file, replaced by one, or erased.
//!
//! - A file is untrusted. It is copied into Playprint's folder, checked there,
//!   and only that copy is used after. Nothing written in it is ever opened.
//! - A restore is one transaction of the live database. The pictures are in a
//!   new folder, complete before, which the same transaction names: what a
//!   crash leaves is all old or all new.
//! - An erasure starts with a mark on the disk. From there it only goes
//!   forward, at the next start if needed. The mark goes before a new database
//!   exists, so that it can never erase new hours.
//! - Data that cannot be read is replaced too, and never deleted: its files are
//!   moved together into a dated folder. The new database waits in that folder
//!   under a name of its own (`READY`), which is what says that the change is
//!   decided: from there the next start finishes it. Only what is certainly
//!   broken is replaced so: neither what is held or refused for now, nor what a
//!   newer Playprint may read. It is looked at again just before it moves.
//! - A link in Playprint's folder is never entered to delete, nor to put copies
//!   or files aside: what it leads to is not ours. Only the link may go.
//!
//! Nothing here may run on the tracking thread. The tracker is only held for a
//! moment: to end the session, to replace the rows, and to erase.

use std::fs::{self, DirEntry, File};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use chrono::Utc;
use rusqlite::{Connection, ErrorCode, OpenFlags};
use serde::Serialize;

use crate::covers::{self, Covers, PlayerImage};
use crate::engine::GameId;
use crate::path::is_link;
use crate::store::{FIRST_COVERS, Store, StoreError, VERSION, is_covers_folder, reason, version};
use crate::tracker::Tracker;

use draft::Draft;

mod check;
mod draft;
mod file;
#[cfg(test)]
mod tests;

/// The tracker, or why the local data could not be opened.
pub type Held = Mutex<Result<Tracker, String>>;

pub const EXTENSION: &str = "playprint";
const DATABASE: &str = "playprint.db";
/// Copies made before each restore and each update.
const COPIES: &str = "copies";
const BEFORE_RESTORE: &str = "Avant restauration ";
const BEFORE_UPDATE: &str = "Avant mise à jour ";
/// Of those made before an update. The others are never deleted by themselves.
const UPDATES_KEPT: usize = 2;
/// Files that could not be read, one folder for each time.
const UNREADABLE: &str = "unreadable";
/// There, the database that takes the place of the unreadable one.
const READY: &str = "ready.db";
const ERASING: &str = "erase.pending";
const CONFIRMED: &[u8] = b"erase";
/// Where files are prepared. Never needed after a restart.
const SAVING: &str = "backup.tmp";
const CHECKING: &str = "check.tmp";
const RESTORING: &str = "restore.tmp";
/// Another program, often an antivirus, may hold a file for a moment.
const TRIES: u32 = 20;
const BETWEEN_TRIES: Duration = Duration::from_millis(100);
/// How long another program may keep the database before it is said.
const READ_PATIENCE: Duration = Duration::from_millis(if cfg!(test) { 200 } else { 5_000 });
/// Names tried for a file prepared beside another one.
const ASIDE_NAMES: u32 = 100;

/// What a backup holds, counted as on the screens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub made_utc_ms: i64,
    /// Games with a session that counts.
    pub games: usize,
    pub total_ms: u64,
    pub sessions: usize,
    pub last_utc_ms: Option<i64>,
}

#[derive(Debug, thiserror::Error)]
pub enum VaultError {
    #[error("Ce fichier n'est pas une sauvegarde de Playprint. Choisis un fichier « .playprint ».")]
    NotABackup,
    #[error("Cette sauvegarde est incomplète ou abîmée. Choisis-en une autre.")]
    Damaged,
    #[error(
        "Cette sauvegarde vient d'une version plus récente de Playprint. Installe la dernière version pour la restaurer."
    )]
    Newer,
    #[error("Ce fichier est bien trop gros pour être une sauvegarde de Playprint.")]
    TooLarge,
    #[error("Ce fichier est introuvable.")]
    Missing,
    #[error("Ce fichier ne peut pas être lu ({0}).")]
    Unreadable(io::Error),
    #[error(
        "Choisis un autre dossier : celui-ci appartient à Playprint et disparaît avec tes données."
    )]
    OwnFolder,
    #[error("Tes données et tes images sont trop volumineuses pour un seul fichier.")]
    TooMuch,
    #[error("{}", refused(.0))]
    NotSaved(io::Error),
    #[error("Le fichier écrit ne se relit pas correctement. Il n'a pas été gardé.")]
    NotVerified,
    #[error(
        "« {0} » existe déjà dans ce dossier et n'a pas été remplacé. Enregistre l'image sous un autre nom."
    )]
    Taken(String),
    #[error(
        "Un enregistrement n'a pas abouti : son fichier provisoire est resté dans le dossier choisi, « {0} ». Supprime-le."
    )]
    Left(String),
    #[error("La copie de tes données actuelles n'a pas pu être faite. {0}")]
    NoCopy(Box<VaultError>),
    #[error(
        "L'image que tu as choisie pour « {0} » ne peut pas être lue. Réessaie dans un instant. Si ça continue, choisis-en une autre ou retire-la sur la page du jeu."
    )]
    Picture(String),
    #[error(
        "Tes données actuelles ne peuvent pas être vérifiées pour l'instant ({0}). Attends un peu, puis réessaie."
    )]
    Held(String),
    #[error(
        "Tes données actuelles sont à nouveau lisibles. Choisis encore une fois la sauvegarde pour les comparer."
    )]
    Readable,
    #[error(
        "Dans le dossier de Playprint, « {0} » est un lien vers un autre dossier. Playprint n'y écrit rien. Enlève ce lien, puis réessaie."
    )]
    Elsewhere(&'static str),
    #[error("La session en cours n'a pas pu être enregistrée. {0}")]
    Session(String),
    #[error(
        "Playprint n'arrive pas à enregistrer {} de jeu, et cette restauration perdrait ce temps. Pour l'accepter, clique sur Quitter dans l'icône près de l'horloge, puis sur « Quitter quand même ». Rouvre Playprint et recommence avant de jouer.",
        duration_text(*.0)
    )]
    Hours(u64),
    #[error("{0}")]
    Closed(String),
    #[error("Tes données n'ont pas pu être remplacées. {0}")]
    Store(#[from] StoreError),
    #[error(
        "Un fichier est encore utilisé par un autre programme : la restauration n'est pas terminée. Quitte Playprint puis rouvre-le, elle finira toute seule."
    )]
    Waiting,
    #[error("L'effacement n'a pas pu commencer. {}", refused(.0))]
    NotErased(io::Error),
    #[error(
        "Un fichier est encore utilisé par un autre programme : l'effacement n'est pas terminé. Quitte Playprint puis rouvre-le, il finira tout seul."
    )]
    Unfinished,
}

/// Of what is written: a source that fails says so itself.
impl From<io::Error> for VaultError {
    fn from(error: io::Error) -> Self {
        Self::NotSaved(error)
    }
}

/// As `exactDuration` in `src/format.ts`: « 2 h 14 min », « 1 min 59 s ». To the
/// second, since the player decides what to lose with it.
fn duration_text(ms: u64) -> String {
    // Under a second, there is still something to lose.
    let seconds = (ms / 1000).max(1);
    [
        (seconds / 3600, "h"),
        (seconds / 60 % 60, "min"),
        (seconds % 60, "s"),
    ]
    .into_iter()
    .filter(|(count, _)| *count > 0)
    .map(|(count, unit)| format!("{count}\u{a0}{unit}"))
    .collect::<Vec<_>>()
    .join(" ")
}

fn refused(error: &io::Error) -> String {
    match error.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => {
            "Il n'y a plus assez de place sur ce disque.".into()
        }
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => {
            "Windows refuse l'écriture dans ce dossier.".into()
        }
        ErrorKind::NotFound => "Ce dossier est introuvable.".into(),
        _ => format!("L'écriture a échoué ({error})."),
    }
}

/// Where a test makes something fail, or looks at the disk as a crash would
/// leave it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Snapshot,
    Write,
    Pictures,
    Place,
    Hold,
    Copy,
    Folder,
    Replace,
    Rows,
    Clean,
    Ready,
    Aside,
    Switch,
    Back,
    Mark,
    Erase,
    Unmark,
    Leave,
}

#[cfg(test)]
type Probe = Box<dyn Fn(Step) -> io::Result<()> + Send + Sync>;

/// Playprint's own folder, and everything it keeps there.
pub struct Vault {
    root: PathBuf,
    #[cfg(test)]
    probe: Probe,
}

/// A backup that was checked. Its files leave with it.
#[derive(Debug)]
pub struct Staged {
    folder: PathBuf,
    pub summary: Summary,
    pictures: file::Pictures,
}

impl Staged {
    fn database(&self) -> PathBuf {
        self.folder.join(DATABASE)
    }

    fn covers(&self) -> PathBuf {
        self.folder.join(FIRST_COVERS)
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

impl Vault {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            #[cfg(test)]
            probe: Box::new(|_| Ok(())),
        }
    }

    pub fn database(&self) -> PathBuf {
        self.root.join(DATABASE)
    }

    /// `name` is what `Tracker::covers_folder` says.
    pub fn covers(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    #[cfg(test)]
    fn at(&self, step: Step) -> io::Result<()> {
        (self.probe)(step)
    }

    #[cfg(not(test))]
    #[expect(clippy::unused_self, reason = "only tests look at the steps")]
    fn at(&self, _: Step) -> io::Result<()> {
        Ok(())
    }

    /// Writes everything into `target`, and says so only once the file was read
    /// back. An earlier file there is replaced at the end, or not at all. The
    /// tracking goes on: the running session is saved up to its last point.
    pub fn save(
        &self,
        covers: &Covers,
        target: &Path,
        now_utc_ms: i64,
    ) -> Result<Summary, VaultError> {
        self.is_elsewhere(target)?;
        self.write(covers, target, now_utc_ms)
    }

    /// What is in Playprint's own folder disappears with the data. Answers with the
    /// folder of `target`.
    fn is_elsewhere(&self, target: &Path) -> Result<PathBuf, VaultError> {
        let folder = target
            .parent()
            .ok_or_else(|| VaultError::NotSaved(ErrorKind::NotFound.into()))?
            .canonicalize()?;
        if folder.starts_with(self.root.canonicalize()?) {
            return Err(VaultError::OwnFolder);
        }
        Ok(folder)
    }

    /// Saves an image to share. An earlier file there is replaced at the end, or
    /// not at all; without `replace`, never. False if it is no longer wanted, which
    /// is asked again after everything that may wait for the disk: until the name
    /// is given, what may have just been hidden is in no file that can be read.
    pub fn save_image(
        &self,
        target: &Path,
        image: &[u8],
        replace: bool,
        is_wanted: impl Fn() -> bool,
    ) -> Result<bool, VaultError> {
        let folder = self.is_elsewhere(target)?;
        let name = target.file_name().unwrap_or_default();
        let target = folder.join(name);
        let taken = || VaultError::Taken(name.to_string_lossy().into_owned());
        let is_there = is_taken(&target);
        if is_there && !replace {
            return Err(taken());
        }
        if !is_wanted() {
            return Ok(false);
        }
        let mut draft = Draft::beside(&target)?;
        let _ = self.at(Step::Mark).and_then(|()| draft.mark());
        let mut work = || {
            if !is_wanted() {
                return Ok(false);
            }
            draft.write(image)?;
            if !is_wanted() {
                return Ok(false);
            }
            draft.sync()?;
            // Nobody agreed to replace a file that came since.
            draft.place(&target, is_there, || {
                self.at(Step::Place)?;
                Ok(is_wanted())
            })
        };
        let saved = work();
        if matches!(saved, Ok(true)) {
            return Ok(true);
        }
        let removed = draft.remove(|remove| {
            patiently(|| {
                self.at(Step::Leave)?;
                remove()
            })
        });
        if let Err(name) = removed {
            return Err(VaultError::Left(name.to_string_lossy().into_owned()));
        }
        saved.map_err(|error: io::Error| match error.kind() {
            ErrorKind::AlreadyExists => taken(),
            _ => error.into(),
        })
    }

    fn write(
        &self,
        covers: &Covers,
        target: &Path,
        now_utc_ms: i64,
    ) -> Result<Summary, VaultError> {
        let work = Work::new(self.root.join(SAVING))?;
        let (aside, summary) = self.write_aside(covers, &work, target, now_utc_ms)?;
        self.at(Step::Place)?;
        aside.place(target)?;
        Ok(summary)
    }

    fn write_aside(
        &self,
        covers: &Covers,
        work: &Work,
        target: &Path,
        now_utc_ms: i64,
    ) -> Result<(Aside, Summary), VaultError> {
        self.at(Step::Snapshot)?;
        let copy = work.0.join(DATABASE);
        snapshot(&self.database(), &copy)?;
        self.at(Step::Write)?;
        // One that is there and cannot be read must not be left out: after a
        // restore, this file is all that remains of it.
        let picture = |game| {
            patiently(|| covers.player_picture(game))
                .map_err(|_| VaultError::Picture(name_of(&copy, game)))
        };
        let mut own = Vec::new();
        for game in game_ids(&copy)? {
            if picture(game)?.is_some() {
                own.push(game);
            }
        }
        let (aside, file) = Aside::beside(target)?;
        let between = || self.at(Step::Pictures);
        let pictures = file::write(file, now_utc_ms, &copy, &own, picture, between)?;
        // The same checks as for a restore: "saved" means it can come back.
        match self.read(&aside.0, CHECKING) {
            Ok(staged) if staged.pictures == pictures => Ok((aside, staged.summary.clone())),
            Err(VaultError::NotSaved(error)) => Err(error.into()),
            _ => Err(VaultError::NotVerified),
        }
    }

    /// Checks a file entirely. Nothing of the current data is touched.
    pub fn inspect(&self, source: &Path) -> Result<Staged, VaultError> {
        self.read(source, RESTORING)
    }

    fn read(&self, source: &Path, work: &str) -> Result<Staged, VaultError> {
        let work = Work::new(self.root.join(work))?;
        let copy = work.0.join("file");
        let made_utc_ms = file::take(source, &copy)?;
        let mut parts = file::Parts::open(&copy)?;
        let database = work.0.join(DATABASE);
        parts.database(&database)?;
        let summary = check::database(&database, made_utc_ms)?;

        let folder = work.0.join(FIRST_COVERS);
        fs::create_dir(&folder)?;
        let mut games = game_ids(&database)?;
        let mut pictures = file::Pictures::new();
        for _ in 0..parts.count()? {
            let (game, bytes) = parts.picture()?;
            // Each game at most once, and only one of these games.
            let place = games.iter().position(|known| *known == game);
            games.swap_remove(place.ok_or(VaultError::Damaged)?);
            if bytes.is_empty() {
                continue;
            }
            PlayerImage::from_backup(&bytes)
                .ok_or(VaultError::Damaged)?
                .keep_in(&folder, game)?;
            pictures.push((game, file::sum_of(&bytes)));
        }
        parts.end()?;
        fs::remove_file(copy)?;
        Ok(Staged {
            folder: work.keep(),
            summary,
            pictures,
        })
    }

    /// Replaces everything by what was checked, after a copy of the current
    /// data whose path is returned. On an error, the current data is as it was,
    /// except that the running session is ended.
    ///
    /// `switch` runs the replacement it is given, and moves the covers to the
    /// folder it answers.
    pub fn restore(
        &self,
        held: &Held,
        covers: &Covers,
        staged: Staged,
        (now_utc_ms, now_said): (i64, &str),
        switch: impl FnOnce(&mut dyn FnMut() -> Result<PathBuf, VaultError>) -> Result<(), VaultError>,
    ) -> Result<PathBuf, VaultError> {
        self.at(Step::Hold)?;
        with(held, Tracker::hold)?.map_err(VaultError::Session)?;
        let done = self.replace(held, covers, &staged, (now_utc_ms, now_said), switch);
        // Whatever happened, the tracking goes on.
        let _ = with(held, Tracker::release);
        done
    }

    fn replace(
        &self,
        held: &Held,
        covers: &Covers,
        staged: &Staged,
        (now_utc_ms, now_said): (i64, &str),
        switch: impl FnOnce(&mut dyn FnMut() -> Result<PathBuf, VaultError>) -> Result<(), VaultError>,
    ) -> Result<PathBuf, VaultError> {
        let no_copy = |error: VaultError| VaultError::NoCopy(Box::new(error));
        let copy = self.new_copy(BEFORE_RESTORE, now_said).map_err(no_copy)?;
        self.at(Step::Copy)
            .map_err(VaultError::from)
            .and_then(|()| self.write(covers, &copy, now_utc_ms))
            .map_err(no_copy)?;

        let name = self.new_covers()?;
        let folder = self.covers(&name);
        let replaced = self
            .at(Step::Folder)
            .and_then(|()| patiently(|| fs::rename(staged.covers(), &folder)))
            .map_err(VaultError::from)
            .and_then(|()| {
                switch(&mut || {
                    self.at(Step::Replace)?;
                    with(held, |tracker| {
                        tracker.replace_with(&staged.database(), &name, &mut || self.at(Step::Rows))
                    })??;
                    Ok(folder.clone())
                })
            });
        if let Err(error) = replaced {
            let _ = covers::delete_folder(folder);
            let _ = fs::remove_file(copy);
            return Err(error);
        }
        // The rest is only room to free: the next start does it if this fails.
        if self.at(Step::Clean).is_ok() {
            self.tidy(&name);
        }
        Ok(copy)
    }

    /// Copies everything before another Playprint takes the place of this one. The
    /// tracking goes on, as during a backup: what is counted meanwhile stays in the
    /// live data, which an update does not replace.
    pub fn copy_before_update(
        &self,
        covers: &Covers,
        (now_utc_ms, now_said): (i64, &str),
    ) -> Result<PathBuf, VaultError> {
        let no_copy = |error: VaultError| VaultError::NoCopy(Box::new(error));
        let copy = self.new_copy(BEFORE_UPDATE, now_said).map_err(no_copy)?;
        self.at(Step::Copy)
            .map_err(VaultError::from)
            .and_then(|()| self.write(covers, &copy, now_utc_ms))
            .map_err(no_copy)?;
        Ok(copy)
    }

    /// Removes the copy of this name, made before an update that did not take
    /// place. Whether it is gone.
    pub fn forget_copy(&self, name: &str) -> bool {
        let Ok(all) = listed(&self.root.join(COPIES)) else {
            return false;
        };
        let is_own = |copy: &&DirEntry| name.starts_with(BEFORE_UPDATE) && copy.file_name() == name;
        let own = all.iter().find(is_own);
        own.is_none_or(|copy| gone(fs::remove_file(copy.path())).is_ok())
    }

    /// Only once the new version has started: until then, each copy may be the
    /// one that is needed.
    pub fn forget_old_copies(&self) {
        for path in self.copies(BEFORE_UPDATE).iter().rev().skip(UPDATES_KEPT) {
            let _ = fs::remove_file(path);
        }
    }

    /// The copies made for this reason, the last one at the end.
    fn copies(&self, why: &str) -> Vec<PathBuf> {
        let entries = listed(&self.root.join(COPIES)).unwrap_or_default();
        let is_ours = |entry: &DirEntry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            entry.file_type().is_ok_and(|kind| kind.is_file())
                && name.starts_with(why)
                && Path::new(&*name)
                    .extension()
                    .is_some_and(|own| own == EXTENSION)
        };
        let mut copies: Vec<_> = entries
            .iter()
            .filter(|entry| is_ours(entry))
            .map(DirEntry::path)
            .collect();
        copies.sort_by_key(|path| {
            let modified = path.metadata().and_then(|about| about.modified());
            (modified.ok(), path.clone())
        });
        copies
    }

    /// Finishes what the player confirmed before the last stop, then opens the
    /// data. Call it at start.
    pub fn open(
        &self,
        open: impl FnOnce(&Path) -> Result<Tracker, String>,
    ) -> Result<Tracker, String> {
        self.finish_erasing()
            .and_then(|()| self.finish_recovering())
            .map_err(|error| error.to_string())?;
        open(&self.database())
    }

    /// Whether the current data can be shown and copied: no means that it is
    /// broken for good. If it could not be opened it is tried again first: a
    /// file held for a moment is not lost. Fails when that cannot be known now,
    /// or when it is not to be replaced: a newer Playprint can read it, or an
    /// earlier action is not finished.
    pub fn is_readable(
        &self,
        held: &Held,
        open: impl FnOnce(&Path) -> Result<Tracker, String>,
    ) -> Result<bool, VaultError> {
        let shown = {
            let mut tracker = lock(held);
            if tracker.is_err() {
                *tracker = self.open(open);
            }
            if let Err(error) = &*tracker
                && self.is_unfinished()
            {
                return Err(VaultError::Closed(error.clone()));
            }
            Shown::by(&tracker)
        };
        if self.is_broken(&shown)? {
            return Ok(false);
        }
        match shown {
            // Nothing is wrong in it: something else keeps it from opening.
            Shown::Closed(error) => Err(VaultError::Closed(error)),
            Shown::Read(_) => Ok(true),
        }
    }

    fn is_unfinished(&self) -> bool {
        is_taken(&self.root.join(ERASING))
            || !self.decided().is_ok_and(|folders| folders.is_empty())
    }

    /// Whether the current data is certainly broken, by what is wrong in it and
    /// nothing else. A file that is held, refused or on a failing disk may be
    /// good: that is an error, never a yes.
    fn is_broken(&self, shown: &Shown) -> Result<bool, VaultError> {
        if self.is_newer()? {
            return Err(VaultError::Closed(StoreError::NewerDatabase.to_string()));
        }
        // What the screens read may be right, and the rest damaged.
        let work = Work::new(self.root.join(CHECKING))?;
        let copy = work.0.join(DATABASE);
        match snapshot(&self.database(), &copy) {
            Ok(()) => {}
            Err(VaultError::Store(error)) if is_damage(&error) => return Ok(true),
            Err(VaultError::Store(error)) => return Err(held(&error)),
            Err(error) => return Err(error),
        }
        // Nobody else holds the copy: what fails there comes from its content.
        if let Err(error) = open_and_read(&copy) {
            return if is_damage(&error) || is_wrong_content(&error) {
                Ok(true)
            } else {
                Err(held(&error))
            };
        }
        // The copy is made anew: it does not have a broken index of the file.
        let there = match shown {
            Shown::Read(Ok(())) => return Ok(false),
            Shown::Read(Err(error)) if is_damage(error) || is_wrong_content(error) => {
                return Ok(true);
            }
            Shown::Read(Err(error)) => return Err(held(error)),
            Shown::Closed(_) => is_whole(&self.database()),
        };
        match there {
            Ok(whole) => Ok(!whole),
            Err(error) if is_damage(&error) => Ok(true),
            Err(error) => Err(held(&error)),
        }
    }

    /// Fails when it cannot be known. A file that is no database has no
    /// version, and a broken one can still say its own.
    fn is_newer(&self) -> Result<bool, VaultError> {
        match look_at(&self.database()).and_then(|database| version(&database)) {
            Ok(version) => return Ok(version > VERSION),
            Err(StoreError::NewerDatabase) => return Ok(true),
            Err(error) if is_damage(&error) => {}
            Err(error) => return Err(held(&error)),
        }
        let mut start = [0; 64];
        let read = File::open(self.database()).and_then(|mut file| file.read_exact(&mut start));
        match read {
            Err(error) if error.kind() == ErrorKind::UnexpectedEof => return Ok(false),
            Err(error) => return Err(VaultError::Held(error.to_string())),
            Ok(()) => {}
        }
        // The format of SQLite: its name first, then `user_version` at 60.
        let version = i32::from_be_bytes([start[60], start[61], start[62], start[63]]);
        let is_ours = usize::try_from(version).is_ok_and(|version| version <= VERSION);
        Ok(start.starts_with(b"SQLite format 3\0") && !is_ours)
    }

    /// Puts what was checked in place of data that cannot be read. Its files
    /// are moved, not deleted, into the folder that is returned. What
    /// `is_readable` said may be old: it is looked at again just before, and
    /// data that is not broken stays. The consent to the tracking cannot be read
    /// either: the tracking stays off until the player activates it again.
    /// Refused while the tracker holds hours that this data does not take.
    ///
    /// On an error, the current files are back where they were, or
    /// `VaultError::Waiting` says that the next start finishes.
    pub fn recover(
        &self,
        held: &Held,
        staged: Staged,
        now_said: &str,
        open: impl FnOnce(&Path) -> Result<Tracker, String>,
        switch: impl FnOnce(&mut dyn FnMut() -> Result<PathBuf, VaultError>) -> Result<(), VaultError>,
    ) -> Result<PathBuf, VaultError> {
        let name = self.new_covers()?;
        let folder = self.covers(&name);
        let next = staged.folder.join(READY);
        self.prepare(&staged, &next, &name)?;
        self.at(Step::Folder)
            .and_then(|()| patiently(|| fs::rename(staged.covers(), &folder)))?;

        let mut aside = PathBuf::new();
        let mut open = Some(open);
        // From there, these pictures are those of the data in place, or of the
        // data that the next start puts in place.
        let mut is_decided = false;
        let done = switch(&mut || {
            let mut tracker = lock(held);
            if !self.is_broken(&Shown::by(&tracker))? {
                return Err(VaultError::Readable);
            }
            aside = self.new_aside(now_said)?;
            // Broken data refuses the hours too: they are in memory only, and the
            // player alone can give them up, by quitting.
            if let Ok(tracker) = &mut *tracker
                && !tracker.leave()
                && tracker.waiting_ms() > 0
            {
                return Err(VaultError::Hours(tracker.waiting_ms()));
            }
            // Leaving it closes the database: its files can move.
            *tracker = Err(VaultError::Waiting.to_string());
            let moved = self.set_aside(&next, &aside);
            is_decided = matches!(moved, Ok(()) | Err(VaultError::Waiting));
            // Opening now would make an empty database if the old one is away.
            if !matches!(moved, Err(VaultError::Waiting))
                && let Some(open) = open.take()
            {
                *tracker = open(&self.database());
            }
            moved?;
            match &*tracker {
                Ok(_) => Ok(folder.clone()),
                Err(error) => Err(VaultError::Closed(error.clone())),
            }
        });
        match done {
            Ok(()) => Ok(aside),
            Err(error) => {
                if !is_decided {
                    let _ = covers::delete_folder(folder);
                }
                Err(error)
            }
        }
    }

    /// A whole database at `next`, as on a PC where the first launch was
    /// passed without activating the tracking.
    fn prepare(&self, staged: &Staged, next: &Path, covers: &str) -> Result<(), VaultError> {
        let mut store = Store::open(next)?;
        store.finish_first_launch(false, None, None)?;
        store.replace_with(&staged.database(), covers, &mut || self.at(Step::Rows))?;
        store.close_whole()?;
        File::options().write(true).open(next)?.sync_all()?;
        Ok(())
    }

    /// Fails with everything as it was, or with `Waiting`.
    fn set_aside(&self, next: &Path, aside: &Path) -> Result<(), VaultError> {
        let decided = fs::create_dir_all(aside)
            .and_then(|()| self.at(Step::Ready))
            .and_then(|()| patiently(|| fs::rename(next, aside.join(READY))));
        if let Err(error) = decided {
            let _ = fs::remove_dir(aside);
            return Err(error.into());
        }
        let Err(error) = self.switch_to(aside) else {
            return Ok(());
        };
        // The old files first: while one is missing, only `READY` can end this.
        self.put_back(aside)
            .and_then(|()| patiently(|| fs::remove_file(aside.join(READY))))
            .map_err(|_| VaultError::Waiting)?;
        let _ = fs::remove_dir(aside);
        Err(error.into())
    }

    /// Moves the unreadable files, then puts the new database in place. Can be
    /// called again wherever it stopped: while `READY` is there, the database
    /// under the usual name is the unreadable one.
    fn switch_to(&self, aside: &Path) -> io::Result<()> {
        let ready = aside.join(READY);
        let covers = Store::staged(&ready)
            .and_then(|store| store.covers_folder())
            .map_err(io::Error::other)?;
        for (name, path) in self.entries()? {
            if is_database(&name) || (is_covers_folder(&name) && name != covers) {
                self.at(Step::Aside)?;
                let place = free(aside, &name);
                patiently(|| fs::rename(&path, &place))?;
            }
        }
        self.at(Step::Switch)?;
        patiently(|| fs::rename(&ready, self.database()))
    }

    fn put_back(&self, aside: &Path) -> io::Result<()> {
        for moved in aside.read_dir()? {
            let moved = moved?;
            let place = self.root.join(moved.file_name());
            if moved.file_name() != READY && !is_taken(&place) {
                self.at(Step::Back)?;
                patiently(|| fs::rename(moved.path(), &place))?;
            }
        }
        Ok(())
    }

    /// The folders whose new database is not in place yet.
    fn decided(&self) -> io::Result<Vec<PathBuf>> {
        let folders = own_folders(&self.root.join(UNREADABLE))?;
        let mut decided = Vec::new();
        for folder in folders {
            let folder = folder.path();
            if folder.join(READY).try_exists()? {
                decided.push(folder);
            }
        }
        Ok(decided)
    }

    /// Finishes the replacement of data that could not be read, if there is
    /// one. Call it before any data is opened.
    fn finish_recovering(&self) -> Result<(), VaultError> {
        for folder in self.decided().map_err(|_| VaultError::Waiting)? {
            self.switch_to(&folder).map_err(|_| VaultError::Waiting)?;
        }
        Ok(())
    }

    fn new_aside(&self, now_said: &str) -> Result<PathBuf, VaultError> {
        Ok(free(&self.own_folder(UNREADABLE)?, now_said))
    }

    /// Makes this folder if needed. Never a link: nothing is written elsewhere.
    fn own_folder(&self, name: &'static str) -> Result<PathBuf, VaultError> {
        let folder = self.root.join(name);
        if is_link(&folder)? {
            return Err(VaultError::Elsewhere(name));
        }
        fs::create_dir_all(&folder)?;
        Ok(folder)
    }

    /// Where the last files that could not be read are.
    pub fn last_unreadable(&self) -> Option<PathBuf> {
        let folders = own_folders(&self.root.join(UNREADABLE)).ok()?;
        folders.iter().map(DirEntry::path).max()
    }

    /// A place that no other copy has.
    fn new_copy(&self, why: &str, now_said: &str) -> Result<PathBuf, VaultError> {
        let folder = self.own_folder(COPIES)?;
        let named = |more: &str| folder.join(format!("{why}{now_said}{more}.{EXTENSION}"));
        let mut path = named("");
        let mut number = 2;
        while is_taken(&path) {
            path = named(&format!(" ({number})"));
            number += 1;
        }
        Ok(path)
    }

    fn new_covers(&self) -> io::Result<String> {
        let mut last = 0;
        for entry in self.root.read_dir()? {
            let name = entry?.file_name();
            let number = name.to_str().and_then(|name| name.strip_prefix("covers-"));
            last = last.max(number.and_then(|n| n.parse::<u32>().ok()).unwrap_or(0));
        }
        let name = format!("covers-{}", last.saturating_add(1));
        if is_covers_folder(&name) {
            Ok(name)
        } else {
            Err(ErrorKind::AlreadyExists.into())
        }
    }

    /// The copy made before the last restore.
    pub fn last_copy(&self) -> Option<PathBuf> {
        self.copies(BEFORE_RESTORE).pop()
    }

    /// Removes what a crash left, and the pictures of replaced data.
    /// `covers` is the folder in use.
    pub fn tidy(&self, covers: &str) {
        for work in [SAVING, CHECKING, RESTORING] {
            let _ = fs::remove_dir_all(self.root.join(work));
        }
        for (name, path) in self.entries().unwrap_or_default() {
            if is_covers_folder(&name) && name != covers {
                let _ = covers::delete_folder(path);
            }
        }
    }

    fn entries(&self) -> io::Result<Vec<(String, PathBuf)>> {
        let entries = match self.root.read_dir() {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            entries => entries?,
        };
        entries
            .map(|entry| {
                let entry = entry?;
                Ok((
                    entry.file_name().to_string_lossy().into_owned(),
                    entry.path(),
                ))
            })
            .collect()
    }

    /// The player confirmed: from here the erasure is always finished. Fails
    /// before anything changed.
    pub fn mark_erasing(&self) -> Result<(), VaultError> {
        let mark = self.root.join(ERASING);
        // Of an erasure that started and must end: never taken back.
        if fs::read(&mark).is_ok_and(|content| content == CONFIRMED) {
            return Ok(());
        }
        self.at(Step::Mark)
            .and_then(|()| gone(fs::remove_file(&mark)))
            .and_then(|()| File::create_new(&mark))
            .and_then(|mut file| {
                let written = file.write_all(CONFIRMED).and_then(|()| file.sync_all());
                drop(file);
                if written.is_err() {
                    let _ = fs::remove_file(&mark);
                }
                written
            })
            .map_err(VaultError::NotErased)
    }

    /// Erases everything, then `open` starts from nothing. The tracker is held
    /// all along, so nothing is counted nor shown in between. Call
    /// `mark_erasing` first. Can be called again after a failure.
    pub fn erase(
        &self,
        held: &Held,
        open: impl FnOnce(&Path) -> Result<Tracker, String>,
    ) -> Result<(), VaultError> {
        let mut tracker = lock(held);
        // Leaving it closes the database. Its last seconds go with the rest.
        *tracker = Err(VaultError::Unfinished.to_string());
        self.finish_erasing()?;
        *tracker = open(&self.database());
        match &*tracker {
            Ok(_) => Ok(()),
            Err(error) => Err(VaultError::Closed(error.clone())),
        }
    }

    /// Finishes an erasure that was confirmed, if there is one. Call it at
    /// start, before any data is opened.
    pub fn finish_erasing(&self) -> Result<(), VaultError> {
        let mark = self.root.join(ERASING);
        let unfinished = |_: io::Error| VaultError::Unfinished;
        match fs::read(&mark) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(unfinished(error)),
            // Half written: the player was told that nothing had started.
            Ok(content) if content != CONFIRMED => {
                return gone(fs::remove_file(&mark)).map_err(unfinished);
            }
            Ok(_) => {}
        }
        for (name, path) in self.entries().map_err(unfinished)? {
            let Some(remove) = eraser(&name) else {
                continue;
            };
            self.at(Step::Erase)
                .and_then(|()| patiently(|| remove(&path)))
                .map_err(unfinished)?;
        }
        self.at(Step::Unmark)
            .and_then(|()| patiently(|| gone(fs::remove_file(&mark))))
            .map_err(unfinished)
    }
}

/// The database, or one of the files that SQLite keeps beside it.
fn is_database(name: &str) -> bool {
    let side = name.strip_prefix(DATABASE);
    matches!(side, Some("" | "-wal" | "-shm" | "-journal"))
}

/// `name` in `folder`, or with a number if it is taken: nothing is replaced.
fn free(folder: &Path, name: &str) -> PathBuf {
    let mut path = folder.join(name);
    let mut number = 2;
    while is_taken(&path) {
        path = folder.join(format!("{name} ({number})"));
        number += 1;
    }
    path
}

/// Something has this name, or may have it.
fn is_taken(path: &Path) -> bool {
    !matches!(path.symlink_metadata(), Err(error) if error.kind() == ErrorKind::NotFound)
}

/// What is in a folder of ours: nothing if it is missing, or if its name is a
/// link to somewhere else.
fn listed(folder: &Path) -> io::Result<Vec<DirEntry>> {
    if is_link(folder)? {
        return Ok(Vec::new());
    }
    match folder.read_dir() {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        entries => entries?.collect(),
    }
}

/// The folders really there: a link is none.
fn own_folders(folder: &Path) -> io::Result<Vec<DirEntry>> {
    let mut folders = Vec::new();
    for entry in listed(folder)? {
        if entry.file_type()?.is_dir() {
            folders.push(entry);
        }
    }
    Ok(folders)
}

/// How to erase what has this name in Playprint's folder, or `None` for what is
/// not the player's data.
fn eraser(name: &str) -> Option<fn(&Path) -> io::Result<()>> {
    let migration_copy = |name: &str| {
        let name = name.strip_prefix("playprint.v")?;
        let version = name
            .strip_suffix(".bak.tmp")
            .or_else(|| name.strip_suffix(".bak"))?;
        version
            .bytes()
            .all(|byte| byte.is_ascii_digit())
            .then_some(())
    };
    if is_database(name) || migration_copy(name).is_some() {
        Some(|path| gone(fs::remove_file(path)))
    } else if is_covers_folder(name) {
        Some(|path| covers::delete_folder(path.to_path_buf()))
    } else if [SAVING, CHECKING, RESTORING, UNREADABLE].contains(&name) {
        // A link in it, or it if it is one, is removed and not followed.
        Some(|path| gone(fs::remove_dir_all(path)))
    } else if name == COPIES {
        Some(delete_copies)
    } else {
        None
    }
}

/// Only the copies, finished or not: anything else there is not ours.
fn delete_copies(folder: &Path) -> io::Result<()> {
    for copy in listed(folder)? {
        if !copy.file_type()?.is_file() {
            continue;
        }
        let path = copy.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let is_ours = [BEFORE_RESTORE, BEFORE_UPDATE]
            .iter()
            .any(|why| name.starts_with(why))
            && (name.ends_with(".playprint") || name.ends_with(".tmp"));
        if is_ours {
            gone(fs::remove_file(&path))?;
        }
    }
    // Stays if something else is in it. Of a link, only the link goes.
    let _ = fs::remove_dir(folder);
    Ok(())
}

/// Already gone is gone.
fn gone(removed: io::Result<()>) -> io::Result<()> {
    match removed {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn patiently<T>(action: impl Fn() -> io::Result<T>) -> io::Result<T> {
    for _ in 1..TRIES {
        let done = action();
        // Waiting does not repair a file.
        let is_damaged = |error: &io::Error| error.kind() == ErrorKind::InvalidData;
        if done.as_ref().err().is_none_or(is_damaged) {
            return done;
        }
        thread::sleep(BETWEEN_TRIES);
    }
    action()
}

/// A file written beside the one it becomes. Made by this save under a name that
/// nobody had, so it is the only one to remove if the save fails.
struct Aside(PathBuf);

impl Aside {
    fn beside(target: &Path) -> io::Result<(Self, File)> {
        for number in 0..ASIDE_NAMES {
            let mut path = target.as_os_str().to_owned();
            path.push(format!(".{}-{number}.tmp", std::process::id()));
            let path = PathBuf::from(path);
            match File::create_new(&path) {
                Ok(file) => return Ok((Self(path), file)),
                Err(error) if error.kind() == ErrorKind::NotFound || !is_taken(&path) => {
                    return Err(error);
                }
                Err(_) => {}
            }
        }
        Err(ErrorKind::AlreadyExists.into())
    }

    fn place(mut self, target: &Path) -> io::Result<()> {
        fs::rename(&self.0, target)?;
        self.0 = PathBuf::new();
        Ok(())
    }
}

impl Drop for Aside {
    fn drop(&mut self) {
        if !self.0.as_os_str().is_empty() {
            let _ = fs::remove_file(&self.0);
        }
    }
}

/// A folder to work in, removed on every way out but `keep`.
struct Work(PathBuf);

impl Work {
    fn new(path: PathBuf) -> io::Result<Self> {
        gone(fs::remove_dir_all(&path))?;
        fs::create_dir_all(&path)?;
        Ok(Self(path))
    }

    fn keep(mut self) -> PathBuf {
        std::mem::take(&mut self.0)
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        if !self.0.as_os_str().is_empty() {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}

/// What the current data gives to the screens.
enum Shown {
    Read(Result<(), StoreError>),
    /// Why it did not open.
    Closed(String),
}

impl Shown {
    fn by(tracker: &Result<Tracker, String>) -> Self {
        match tracker {
            Ok(tracker) => Self::Read(tracker.overview(&Utc).map(drop)),
            Err(error) => Self::Closed(error.clone()),
        }
    }
}

fn held(error: &StoreError) -> VaultError {
    VaultError::Held(match error {
        StoreError::Sqlite(error) => reason(error),
        error => error.to_string(),
    })
}

/// SQLite says that the content of the file is wrong. Everything else (held,
/// refused, a disk that fails, no more room) says nothing about it.
fn is_damage(error: &StoreError) -> bool {
    let StoreError::Sqlite(error) = error else {
        return false;
    };
    matches!(
        error.sqlite_error_code(),
        Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase | ErrorCode::ConstraintViolation)
    )
}

/// SQLite reads it, and it is not what Playprint writes: a table is missing, or
/// a value is not of its kind.
fn is_wrong_content(error: &StoreError) -> bool {
    let StoreError::Sqlite(error) = error else {
        return false;
    };
    matches!(
        error,
        rusqlite::Error::FromSqlConversionFailure(..)
            | rusqlite::Error::IntegralValueOutOfRange(..)
            | rusqlite::Error::InvalidColumnType(..)
            | rusqlite::Error::Utf8Error(..)
    ) || error.sqlite_error_code() == Some(ErrorCode::Unknown)
}

/// Opens a copy as at start, and reads what the app needs.
fn open_and_read(copy: &Path) -> Result<(), StoreError> {
    let store = Store::open(copy)?;
    store.games()?;
    store.claims()?;
    store.sessions()?;
    store.nickname()?;
    store.covers_folder()?;
    Ok(())
}

/// Reads all of the file, its indexes included.
fn is_whole(database: &Path) -> Result<bool, StoreError> {
    let said: String =
        look_at(database)?.query_row("PRAGMA integrity_check(1)", [], |row| row.get(0))?;
    Ok(said == "ok")
}

/// The current database, only to read it. Its writer never waits.
fn look_at(database: &Path) -> Result<Connection, StoreError> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection = Connection::open_with_flags(database, flags)?;
    connection.busy_timeout(READ_PATIENCE)?;
    Ok(connection)
}

/// One consistent moment of a database that is being written.
fn snapshot(database: &Path, copy: &Path) -> Result<(), VaultError> {
    look_at(database)?
        .execute("VACUUM INTO ?1", [copy.to_string_lossy()])
        .map_err(|error| match error.sqlite_error_code() {
            Some(ErrorCode::DiskFull) => VaultError::NotSaved(ErrorKind::StorageFull.into()),
            _ => VaultError::Store(error.into()),
        })?;
    Ok(())
}

/// For a message only.
fn name_of(database: &Path, game: GameId) -> String {
    let name = look_at(database).and_then(|database| {
        let query = "SELECT name FROM games WHERE id = ?1";
        Ok(database.query_row(query, [game], |row| row.get(0))?)
    });
    name.unwrap_or_else(|_| "un jeu".into())
}

fn game_ids(database: &Path) -> Result<Vec<GameId>, VaultError> {
    let connection = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let ids = connection
        .prepare("SELECT id FROM games ORDER BY id")?
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(ids)
}

fn lock(held: &Held) -> MutexGuard<'_, Result<Tracker, String>> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

fn with<T>(held: &Held, action: impl FnOnce(&mut Tracker) -> T) -> Result<T, VaultError> {
    lock(held)
        .as_mut()
        .map(action)
        .map_err(|error| VaultError::Closed(error.clone()))
}
