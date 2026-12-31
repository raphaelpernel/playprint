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
//!   decided: from there the next start finishes it.
//!
//! Nothing here may run on the tracking thread. The tracker is only held for a
//! moment: to end the session, to replace the rows, and to erase.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use chrono::Utc;
use rusqlite::{Connection, ErrorCode, OpenFlags};
use serde::Serialize;

use crate::covers::{self, Covers, PlayerImage};
use crate::engine::GameId;
use crate::store::{FIRST_COVERS, Store, StoreError, VERSION, is_covers_folder, version};
use crate::tracker::Tracker;

mod check;
mod file;
#[cfg(test)]
mod tests;

/// The tracker, or why the local data could not be opened.
pub type Held = Mutex<Result<Tracker, String>>;

pub const EXTENSION: &str = "playprint";
const DATABASE: &str = "playprint.db";
/// Copies made before each restore.
const COPIES: &str = "copies";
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
    #[error("La copie de tes données actuelles n'a pas pu être faite. {0}")]
    NoCopy(Box<VaultError>),
    #[error("La session en cours n'a pas pu être enregistrée. {0}")]
    Session(String),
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
        let folder = target
            .parent()
            .ok_or_else(|| VaultError::NotSaved(ErrorKind::NotFound.into()))?
            .canonicalize()?;
        if folder.starts_with(self.root.canonicalize()?) {
            return Err(VaultError::OwnFolder);
        }
        self.write(covers, target, now_utc_ms)
    }

    fn write(
        &self,
        covers: &Covers,
        target: &Path,
        now_utc_ms: i64,
    ) -> Result<Summary, VaultError> {
        let mut aside = target.as_os_str().to_owned();
        aside.push(format!(".{}.tmp", std::process::id()));
        let aside = PathBuf::from(aside);
        let work = Work::new(self.root.join(SAVING))?;
        let written = self
            .write_aside(covers, &work, &aside, now_utc_ms)
            .and_then(|summary| {
                self.at(Step::Place)?;
                fs::rename(&aside, target)?;
                Ok(summary)
            });
        if written.is_err() {
            let _ = fs::remove_file(&aside);
        }
        written
    }

    fn write_aside(
        &self,
        covers: &Covers,
        work: &Work,
        aside: &Path,
        now_utc_ms: i64,
    ) -> Result<Summary, VaultError> {
        self.at(Step::Snapshot)?;
        let copy = work.0.join(DATABASE);
        let games = snapshot(&self.database(), &copy)?;
        self.at(Step::Write)?;
        let own: Vec<GameId> = games
            .into_iter()
            .filter(|game| covers.player_picture(*game).is_some())
            .collect();
        file::write(
            aside,
            now_utc_ms,
            &copy,
            &own,
            |game| covers.player_picture(game),
            || self.at(Step::Pictures),
        )?;
        // The same checks as for a restore: "saved" means it can come back.
        match self.read(aside, CHECKING) {
            Ok(staged) => Ok(staged.summary.clone()),
            Err(VaultError::NotSaved(error)) => Err(error.into()),
            Err(_) => Err(VaultError::NotVerified),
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
        }
        parts.end()?;
        fs::remove_file(copy)?;
        Ok(Staged {
            folder: work.keep(),
            summary,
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
        let copy = self
            .new_copy(now_said)
            .map_err(|error| no_copy(error.into()))?;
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

    /// Whether the current data can be shown and copied. If it could not be
    /// opened it is tried again first: a file held for a moment is not lost.
    /// Fails when it is not to be replaced: a newer Playprint can read it, or an
    /// earlier action is not finished.
    pub fn is_readable(
        &self,
        held: &Held,
        open: impl FnOnce(&Path) -> Result<Tracker, String>,
    ) -> Result<bool, VaultError> {
        {
            let mut tracker = lock(held);
            if tracker.is_err() {
                *tracker = self.open(open);
            }
            match &*tracker {
                Err(error) if self.is_unfinished() || self.is_newer() => {
                    return Err(VaultError::Closed(error.clone()));
                }
                Err(_) => return Ok(false),
                Ok(tracker) if tracker.overview(&Utc).is_err() => return Ok(false),
                Ok(_) => {}
            }
        }
        // What the screens read may be right, and the rest damaged.
        let work = Work::new(self.root.join(CHECKING))?;
        Ok(match snapshot(&self.database(), &work.0.join(DATABASE)) {
            Err(VaultError::Damaged) => false,
            Err(VaultError::Store(StoreError::Sqlite(error))) => !matches!(
                error.sqlite_error_code(),
                Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
            ),
            _ => true,
        })
    }

    fn is_unfinished(&self) -> bool {
        self.root.join(ERASING).exists() || !self.decided().is_ok_and(|folders| folders.is_empty())
    }

    fn is_newer(&self) -> bool {
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        Connection::open_with_flags(self.database(), flags)
            .is_ok_and(|connection| version(&connection).is_ok_and(|version| version > VERSION))
    }

    /// Puts what was checked in place of data that cannot be read. Its files
    /// are moved, not deleted, into the folder that is returned. Only call it
    /// when `is_readable` said no. The consent to the tracking cannot be read
    /// either: the tracking stays off until the player activates it again.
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

        let aside = self.new_aside(now_said);
        let mut open = Some(open);
        let done = switch(&mut || {
            let mut tracker = lock(held);
            if let Ok(tracker) = &mut *tracker {
                tracker.stop();
            }
            // Leaving it closes the database: its files can move.
            *tracker = Err(VaultError::Waiting.to_string());
            let moved = self.set_aside(&next, &aside);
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
                // Still those of the data that is, or will be, in place.
                if !matches!(error, VaultError::Waiting | VaultError::Closed(_)) {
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
        store.finish_first_launch(false, None)?;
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
            if moved.file_name() != READY && !place.exists() {
                self.at(Step::Back)?;
                patiently(|| fs::rename(moved.path(), &place))?;
            }
        }
        Ok(())
    }

    /// The folders whose new database is not in place yet.
    fn decided(&self) -> io::Result<Vec<PathBuf>> {
        let folders = match self.root.join(UNREADABLE).read_dir() {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            folders => folders?,
        };
        let mut decided = Vec::new();
        for folder in folders {
            let folder = folder?.path();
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

    fn new_aside(&self, now_said: &str) -> PathBuf {
        free(&self.root.join(UNREADABLE), now_said)
    }

    /// Where the last files that could not be read are.
    pub fn last_unreadable(&self) -> Option<PathBuf> {
        let folders = self.root.join(UNREADABLE).read_dir().ok()?;
        folders
            .filter_map(Result::ok)
            .map(|folder| folder.path())
            .filter(|path| path.is_dir())
            .max()
    }

    /// A place that no other copy has.
    fn new_copy(&self, now_said: &str) -> io::Result<PathBuf> {
        let folder = self.root.join(COPIES);
        fs::create_dir_all(&folder)?;
        let named =
            |more: &str| folder.join(format!("Avant restauration {now_said}{more}.{EXTENSION}"));
        let mut path = named("");
        let mut number = 2;
        while path.exists() {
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
        let copies = self.root.join(COPIES).read_dir().ok()?;
        copies
            .filter_map(Result::ok)
            .map(|copy| copy.path())
            .filter(|path| path.extension().is_some_and(|own| own == EXTENSION))
            .max_by_key(|path| {
                (
                    path.metadata().and_then(|about| about.modified()).ok(),
                    path.clone(),
                )
            })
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
        self.at(Step::Mark)
            .and_then(|()| {
                let mut file = File::create(&mark)?;
                file.write_all(CONFIRMED)?;
                file.sync_all()
            })
            .map_err(|error| {
                let _ = fs::remove_file(&mark);
                VaultError::NotErased(error)
            })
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
    while path.exists() {
        path = folder.join(format!("{name} ({number})"));
        number += 1;
    }
    path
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
        Some(|path| gone(fs::remove_dir_all(path)))
    } else if name == COPIES {
        Some(delete_copies)
    } else {
        None
    }
}

/// Only the copies, finished or not: anything else there is not ours.
fn delete_copies(folder: &Path) -> io::Result<()> {
    for copy in folder.read_dir()? {
        let path = copy?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let is_ours = name.starts_with("Avant restauration ")
            && (name.ends_with(".playprint") || name.ends_with(".tmp"));
        if is_ours {
            gone(fs::remove_file(&path))?;
        }
    }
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

fn patiently(action: impl Fn() -> io::Result<()>) -> io::Result<()> {
    for _ in 1..TRIES {
        if action().is_ok() {
            return Ok(());
        }
        thread::sleep(BETWEEN_TRIES);
    }
    action()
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

/// One consistent moment of a database that is being written, read without
/// making its writer wait. Returns its games.
fn snapshot(database: &Path, copy: &Path) -> Result<Vec<GameId>, VaultError> {
    let read = |error: rusqlite::Error| VaultError::Store(error.into());
    let connection = Connection::open_with_flags(
        database,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(read)?;
    connection
        .busy_timeout(Duration::from_secs(5))
        .map_err(read)?;
    connection
        .execute("VACUUM INTO ?1", [copy.to_string_lossy()])
        .map_err(|error| match error.sqlite_error_code() {
            Some(ErrorCode::DiskFull) => VaultError::NotSaved(ErrorKind::StorageFull.into()),
            _ => read(error),
        })?;
    game_ids(copy)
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
