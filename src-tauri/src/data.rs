//! Saving, restoring and erasing everything, one at a time. The rules are in
//! `playprint_core::vault`; here is only the order between the tracker, the
//! covers and Windows.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chrono::Local;
use playprint_core::chosen::{Checks, PATIENCE};
use playprint_core::store::{FIRST_COVERS, Installing, Theme};
use playprint_core::tracker::Tracker;
use playprint_core::vault::{Staged, Summary, Vault, VaultError};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::covers::{self, Gallery};
use crate::detection;
use crate::gate::Closed;
use crate::share::Images;
use crate::startup::Startup;
use crate::tracking::{self, BUSY, CHANGED, Tracking, open_tracker};
use crate::update::{self, Outcome, Problem, Setup, Updates};
use crate::window;

pub const SILENT: &str = "Ce disque ne répond pas. S'il est sur le réseau, vérifie qu'il est allumé et connecté, puis réessaie.";

/// For an image that is being copied or saved, before an update.
const IMAGE_PATIENCE: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 10 });
const IMAGE: &str = "Une image est encore en train d'être copiée ou enregistrée. La mise à jour n'a pas été lancée : réessaie dans un instant.";

const HOURS: &str = "Playprint n'arrive pas à enregistrer tes dernières heures de jeu pour l'instant. La mise à jour n'a pas été lancée : réessaie dans un instant.";

const NOT_IN_A_BACKUP: &str = "Playprint n'arrive pas à enregistrer tes dernières heures de jeu : elles manqueraient dans la sauvegarde, qui n'a pas été faite. Réessaie dans un instant. Si ton disque est plein, libère un peu de place.";

/// What a file holds, and what is there now.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inspected {
    #[serde(flatten)]
    summary: Summary,
    current_unreadable: bool,
}

struct Checked {
    staged: Staged,
    current_unreadable: bool,
}

pub struct Data {
    vault: Vault,
    /// Held during each action. What was checked waits here for the player.
    checked: Mutex<Option<Checked>>,
}

impl Data {
    pub fn new(vault: Vault) -> Self {
        Self {
            vault,
            checked: Mutex::new(None),
        }
    }

    /// Never waits: two of these actions one after the other would surprise.
    fn alone(&self) -> Result<MutexGuard<'_, Option<Checked>>, String> {
        match self.checked.try_lock() {
            Ok(checked) => Ok(checked),
            Err(TryLockError::Poisoned(checked)) => Ok(checked.into_inner()),
            Err(TryLockError::WouldBlock) => Err(BUSY.into()),
        }
    }

    pub fn forget(&self) {
        let mut checked = self.checked.lock().unwrap_or_else(PoisonError::into_inner);
        *checked = None;
    }

    pub fn last_copy(&self) -> Option<String> {
        let copy = self.vault.last_copy()?;
        Some(copy.to_string_lossy().into_owned())
    }

    pub fn last_unreadable(&self) -> Option<String> {
        let folder = self.vault.last_unreadable()?;
        Some(folder.to_string_lossy().into_owned())
    }
}

/// What a replacement changes, in the order that keeps it whole. `Closed` says
/// that nothing else writes, from the first step to the last.
struct Whole<'a> {
    vault: &'a Vault,
    tracking: &'a Tracking,
    gallery: &'a Gallery,
    updates: &'a Updates,
    images: &'a Images,
}

impl<'a> Whole<'a> {
    fn of(app: &'a AppHandle, data: &'a Data) -> Self {
        Self {
            vault: &data.vault,
            tracking: app.state::<Tracking>().inner(),
            gallery: app.state::<Gallery>().inner(),
            updates: app.state::<Arc<Updates>>().inner(),
            images: app.state::<Arc<Images>>().inner(),
        }
    }

    fn close(&self) -> Closed<'a> {
        self.gallery.close(self.tracking)
    }

    /// Tries again first, if the data could not be opened. Also says whether
    /// that worked: the app then goes on with it as after a start.
    fn is_readable(
        &self,
        closed: &Closed<'_>,
        open: impl FnOnce(&Path) -> Result<Tracker, String>,
    ) -> (Result<bool, VaultError>, bool) {
        let was_closed = self.tracking.with(|_| ()).is_err();
        let readable = self.vault.is_readable(self.tracking.held(), open);
        let name = self.tracking.with(Tracker::covers_folder);
        let mut is_back = false;
        if was_closed && let Ok(Ok(name)) = name {
            let _ = self
                .gallery
                .replace(closed, || Ok(self.vault.covers(&name)));
            self.updates.forget();
            is_back = true;
        }
        (readable, is_back)
    }

    fn restore(
        &self,
        closed: &Closed<'_>,
        staged: Staged,
        now: (i64, &str),
    ) -> Result<PathBuf, VaultError> {
        let held = self.tracking.held();
        let engine = self.gallery.engine();
        let restored = self.vault.restore(held, engine, staged, now, |replace| {
            self.gallery.replace(closed, replace)
        });
        self.follow_with_updates(restored)
    }

    fn recover(
        &self,
        closed: &Closed<'_>,
        staged: Staged,
        now_said: &str,
        open: impl FnOnce(&Path) -> Result<Tracker, String>,
    ) -> Result<PathBuf, VaultError> {
        let held = self.tracking.held();
        let recovered = self.vault.recover(held, staged, now_said, open, |replace| {
            self.gallery.replace(closed, replace)
        });
        self.follow_with_updates(recovered)
    }

    /// Before the gate opens again, for data that did change.
    fn follow_with_updates<T>(&self, replaced: Result<T, VaultError>) -> Result<T, VaultError> {
        if replaced.is_ok() {
            self.updates.forget();
        }
        replaced
    }

    /// The tracking goes on, and its last seconds are not in it. Hours that the
    /// database refuses are another matter: the file would say that it has all.
    fn save(&self, target: &Path, now_utc_ms: i64) -> Result<Summary, String> {
        let waits = |tracker: &mut Tracker| tracker.has_waiting() && tracker.waiting_ms() > 0;
        if let Ok(true) = self.tracking.follow(waits) {
            return Err(NOT_IN_A_BACKUP.into());
        }
        let engine = self.gallery.engine();
        self.vault.save(engine, target, now_utc_ms).map_err(said)
    }

    /// Copies everything, then hands over to the setup. Coming back means that it
    /// was not authorized: all is as before.
    fn replace_app(
        &self,
        data: Option<u64>,
        [from, version]: [&str; 2],
        now: (i64, &str),
        setup: &mut dyn Setup,
    ) -> Problem {
        if let Err(problem) = self.is_for(data) {
            return problem;
        }
        // `hold` would refuse them at the end: no copy is made for nothing.
        if let Ok(true) = self.tracking.follow(Tracker::has_waiting) {
            return Problem::Data(HOURS.into());
        }
        // It may take a while: the tracking goes on, as during a backup.
        let copy = match self.vault.copy_before_update(self.gallery.engine(), now) {
            Ok(copy) => copy,
            Err(error) => return Problem::Data(said(error)),
        };
        let name = copy.file_name().unwrap_or_default().to_string_lossy();
        let installing = Installing {
            version: version.into(),
            from: from.into(),
            copy: name.into_owned(),
        };
        let problem = match self.mark(Some(&installing)) {
            // An image ends first, while the gate is open and the tracking goes on:
            // its drive may be slow. The next one waits until this is decided.
            Ok(()) => match self.images.still(IMAGE_PATIENCE) {
                Some(_still) => self.hand_over(&self.close(), data, setup),
                None => Problem::Data(IMAGE.into()),
            },
            Err(error) => Problem::Data(error),
        };
        // What cannot be removed now is at the next start (`settle_update`): the
        // mark goes last, since it names the copy.
        if self.vault.forget_copy(&installing.copy) {
            let _ = self.mark(None);
        }
        problem
    }

    fn mark(&self, installing: Option<&Installing>) -> Result<(), String> {
        let marked = self
            .tracking
            .change(|tracker| tracker.set_update_installing(installing))?;
        marked.map_err(|error| error.to_string())
    }

    /// The last hours, the last look, then the authorization, which alone decides.
    /// Nothing is observed between `hold` and `release`: whatever may take long is
    /// done outside, and the setup is not authorized once this lasted too long.
    fn hand_over(&self, _: &Closed<'_>, data: Option<u64>, setup: &mut dyn Setup) -> Problem {
        // First without holding anything: the session of a game that runs would
        // be cut in two, and its first part may be too short to count.
        if let Err(problem) = self.is_for(data).and_then(|()| self.no_game()) {
            return problem;
        }
        let since = Instant::now();
        let held = self.tracking.follow(Tracker::hold);
        if let Err(unreadable) = held.and_then(|held| held.map_err(|_| HOURS.to_owned())) {
            return Problem::Data(unreadable);
        }
        let problem = match self.no_game() {
            // One may have come since the others ended: it waits, and would be lost.
            Ok(()) if self.images.is_awaited() => Problem::Data(IMAGE.into()),
            Ok(()) => setup.authorize(since),
            Err(problem) => problem,
        };
        // Whatever happened, the tracking goes on.
        let _ = self.tracking.follow(Tracker::release);
        problem
    }

    /// Refuses what was asked for data that is no longer there.
    fn is_for(&self, data: Option<u64>) -> Result<(), Problem> {
        match self.tracking.with(Tracker::generation) {
            Ok(there) if Some(there) == data => Ok(()),
            Ok(_) => Err(Problem::Data(CHANGED.into())),
            Err(unreadable) => Err(Problem::Data(unreadable)),
        }
    }

    fn no_game(&self) -> Result<(), Problem> {
        let open = update::open_game(self.tracking)?;
        open.map_or(Ok(()), |game| Err(Problem::Game(game)))
    }

    fn erase(
        &self,
        closed: &Closed<'_>,
        open: impl FnOnce(&Path) -> Result<Tracker, String>,
    ) -> Result<(), VaultError> {
        let erased = self.gallery.replace(closed, || {
            self.vault.erase(self.tracking.held(), open)?;
            Ok(self.vault.covers(FIRST_COVERS))
        });
        // Even if the rest is for the next start: the mark is on the disk.
        self.updates.forget();
        erased
    }
}

fn now_utc_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as i64)
}

fn said(error: VaultError) -> String {
    error.to_string()
}

/// A drive that never answers is given up before anything starts.
fn answers(app: &AppHandle, ask: impl FnOnce() + Send + 'static) -> Result<(), String> {
    let checks = app.state::<Checks>();
    checks.within(PATIENCE, ask).ok_or_else(|| SILENT.into())
}

pub fn save(app: &AppHandle, target: &Path) -> Result<Summary, String> {
    let data = app.state::<Data>();
    let _alone = data.alone()?;
    let folder = target.parent().map(Path::to_path_buf).unwrap_or_default();
    answers(app, move || drop(folder.metadata()))?;
    Whole::of(app, &data).save(target, now_utc_ms())
}

pub fn inspect(app: &AppHandle, source: &Path) -> Result<Inspected, String> {
    let data = app.state::<Data>();
    let mut checked = data.alone()?;
    // Leaves its folder before the next one takes it.
    *checked = None;
    let file = source.to_path_buf();
    answers(app, move || drop(File::open(file)))?;
    let current_unreadable = {
        let whole = Whole::of(app, &data);
        let closed = whole.close();
        !is_readable(app, &whole, closed)?.0
    };
    let staged = data.vault.inspect(source).map_err(said)?;
    let summary = staged.summary.clone();
    *checked = Some(Checked {
        staged,
        current_unreadable,
    });
    Ok(Inspected {
        summary,
        current_unreadable,
    })
}

/// Opens the gate again if the data came back, and the app follows it. Else the
/// gate is handed back, still closed.
fn is_readable<'a>(
    app: &AppHandle,
    whole: &Whole<'a>,
    closed: Closed<'a>,
) -> Result<(bool, Option<Closed<'a>>), String> {
    let (readable, is_back) = whole.is_readable(&closed, open_tracker);
    let closed = if is_back {
        drop(closed);
        follow_new_data(app);
        detection::start_once(app);
        None
    } else {
        Some(closed)
    };
    tracking::refresh(app);
    Ok((readable.map_err(said)?, closed))
}

pub fn restore(app: &AppHandle) -> Result<String, String> {
    let data = app.state::<Data>();
    let mut checked = data.alone()?;
    let Checked {
        staged,
        current_unreadable,
    } = checked
        .take()
        .ok_or("Cette sauvegarde n'est plus prête. Choisis à nouveau le fichier.")?;
    let now_said = Local::now().format("%Y-%m-%d %Hh%Mm%S").to_string();
    let whole = Whole::of(app, &data);
    let mut closed = whole.close();
    // The answer the player saw may be old: the data can be back since.
    if current_unreadable {
        closed = match is_readable(app, &whole, closed)? {
            (false, Some(closed)) => closed,
            _ => return Err(said(VaultError::Readable)),
        };
    }
    let restored = if current_unreadable {
        whole.recover(&closed, staged, &now_said, open_tracker)
    } else {
        whole.restore(&closed, staged, (now_utc_ms(), &now_said))
    };
    drop(closed);
    if restored.is_ok() {
        follow_new_data(app);
        detection::start_once(app);
    }
    // The session ended, even if the rest failed.
    tracking::refresh(app);
    let copy = restored.map_err(said)?;
    Ok(copy.to_string_lossy().into_owned())
}

/// Windows is asked first: if it refuses, nothing is erased. Once the mark is
/// on the disk the erasure is always finished, now or at the next start.
pub fn erase(app: &AppHandle) -> Result<(), String> {
    let data = app.state::<Data>();
    let mut checked = data.alone()?;
    *checked = None;
    let whole = Whole::of(app, &data);
    let closed = whole.close();
    let startup = app.state::<Startup>();
    startup.set_with(false, || data.vault.mark_erasing().map_err(said))?;
    // Also an entry that Windows was already told not to follow.
    let _ = startup.set(false);
    let erased = whole.erase(&closed, open_tracker);
    drop(closed);
    window::forget_page(app);
    follow_new_data(app);
    tracking::refresh(app);
    erased.map_err(said)
}

/// Ends this Playprint for the setup, which it then authorizes, or says why not.
/// Never in the middle of a backup, a restore or an erasure.
/// `asked_for` is the data that was there when the player said yes.
pub fn replace_app(
    app: &AppHandle,
    asked_for: Option<u64>,
    version: &str,
    setup: &mut dyn Setup,
) -> Problem {
    let data = app.state::<Data>();
    let _alone = match data.alone() {
        Ok(alone) => alone,
        Err(busy) => return Problem::Data(busy),
    };
    let now_said = Local::now().format("%Y-%m-%d %Hh%Mm%S").to_string();
    let whole = Whole::of(app, &data);
    let now = (now_utc_ms(), &*now_said);
    let versions = [&*app.package_info().version.to_string(), version];
    let problem = whole.replace_app(asked_for, versions, now, setup);
    covers::wake(app);
    tracking::refresh(app);
    problem
}

/// At start: what became of the setup of the run before. `has_failed` is what the
/// setup itself says, so once it was authorized. A mark alone says nothing: with
/// the same version still there, it is what a refusal could not remove.
pub fn settle_update(app: &AppHandle, has_failed: bool) -> Option<Outcome> {
    let current = app.package_info().version.to_string();
    let vault = &app.state::<Data>().vault;
    let outcome = settle(vault, &app.state::<Tracking>(), &current, has_failed);
    if matches!(outcome, Some(Outcome::Updated { .. })) {
        forget_old_program();
    }
    outcome
}

fn settle(vault: &Vault, tracking: &Tracking, current: &str, has_failed: bool) -> Option<Outcome> {
    let installing = tracking.with(Tracker::update_installing).ok()?.ok()??;
    let outcome = Outcome::of(&installing, current, has_failed);
    let is_settled = match outcome {
        Some(Outcome::Updated { .. }) => {
            vault.forget_old_copies();
            true
        }
        None if installing.from == current => vault.forget_copy(&installing.copy),
        _ => true,
    };
    // Else it is tried again at the next start.
    if is_settled {
        let _ = tracking.follow(|tracker| tracker.set_update_installing(None));
    }
    outcome
}

/// This Playprint is the new version, and it started: the one before, kept by
/// `installer/hooks.nsh`, can go.
fn forget_old_program() {
    if let Ok(program) = std::env::current_exe() {
        let old = program.with_added_extension("old");
        let _ = std::fs::remove_file(old.with_added_extension("part"));
        let _ = std::fs::remove_file(old);
    }
}

/// What the other parts of the app keep in memory comes from the new data.
fn follow_new_data(app: &AppHandle) {
    let theme = app.state::<Tracking>().with(|tracker| tracker.theme());
    let theme = theme.ok().and_then(Result::ok);
    window::set_theme(app, theme.unwrap_or(Theme::System));
    covers::show_kept(app);
    window::tell_covers(app);
    covers::wake(app);
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fs::OpenOptions;
    use std::os::windows::fs::OpenOptionsExt;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
    use std::sync::{OnceLock, Weak};
    use std::thread;
    use std::time::{Duration, Instant};

    use playprint_core::covers::{Cancel, Failed, PlayerImage, Reply, Transport};
    use playprint_core::observe::{Clock, Foreground, Observer, ProcessId, SystemClock};
    use playprint_core::store::{CardChoice, Store};

    use windows::Win32::Foundation::{CloseHandle, ERROR_IO_PENDING, HANDLE, WAIT_OBJECT_0};
    use windows::Win32::Storage::FileSystem::{FILE_FLAG_OVERLAPPED, FILE_SHARE_READ};
    use windows::Win32::System::IO::{DeviceIoControl, OVERLAPPED};
    use windows::Win32::System::Ioctl::FSCTL_REQUEST_BATCH_OPLOCK;
    use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

    use super::*;
    use crate::clipboard::{Board, Copied, Format, tests::png};
    use crate::covers::tests::{question, with_network};
    use crate::covers::{Question, questions_of};
    use crate::share::{self, target_of};
    use crate::update::{Host, Release, Source};

    const SAID: &str = "2027-01-15 09h00m00";
    /// The version there before the update to 9.1.0.
    const NOW: &str = "9.0.0";

    /// The real order of a replacement, on invented data.
    struct Pc {
        folder: tempfile::TempDir,
        vault: Vault,
        tracking: Tracking,
        gallery: Gallery,
        updates: Updates,
        images: Arc<Images>,
        github: Arc<Delayed>,
        image: PlayerImage,
    }

    /// GitHub, as slow as the test wants: it says that it is asked, for an answer
    /// or a file, and gives it once it is let go.
    #[derive(Default)]
    struct Delayed {
        asked: Moment,
        let_go: Moment,
        launches: AtomicU64,
        /// The setup itself takes its time to be ready, or stops there.
        is_slow: AtomicBool,
        stops: AtomicBool,
    }

    /// Something that happens once, on another thread.
    #[derive(Default)]
    struct Moment(Mutex<u64>, std::sync::Condvar);

    impl Moment {
        fn comes(&self) {
            *self.0.lock().unwrap() += 1;
            self.1.notify_all();
        }

        fn wait(&self) {
            let count = self.0.lock().unwrap();
            let limit = Duration::from_secs(10);
            let (mut count, late) = self
                .1
                .wait_timeout_while(count, limit, |count| *count == 0)
                .unwrap();
            assert!(!late.timed_out(), "it never came");
            *count -= 1;
        }
    }

    impl Delayed {
        fn answer(&self) {
            self.asked.comes();
            self.let_go.wait();
        }
    }

    struct GitHub(Arc<Delayed>);
    struct NewVersion(Arc<Delayed>);

    impl Source for GitHub {
        fn check(&self) -> Result<Option<Arc<dyn Release>>, Problem> {
            self.0.answer();
            Ok(Some(Arc::new(NewVersion(self.0.clone()))))
        }
    }

    impl Release for NewVersion {
        fn version(&self) -> &'static str {
            "9.1.0"
        }
        fn notes(&self) -> &'static str {
            ""
        }
        fn download(
            &self,
            _: &(dyn Fn(u64, Option<u64>) + Sync),
            _: &update::Cancel,
        ) -> Result<Vec<u8>, Problem> {
            // Already received when it is cancelled: the worst case.
            self.0.answer();
            Ok(vec![1])
        }
        fn is_of(&self, _: &[u8]) -> bool {
            true
        }
        fn prepare(&self, _: &[u8]) -> Result<Box<dyn Setup + '_>, Problem> {
            if self.0.is_slow.load(Ordering::SeqCst) {
                self.0.answer();
            }
            if self.0.stops.load(Ordering::SeqCst) {
                return Err(Problem::Stopped);
            }
            Ok(Box::new(|| {
                self.0.launches.fetch_add(1, Ordering::SeqCst);
                Problem::Refused
            }))
        }
    }

    /// `update/shell.rs`, without a window.
    struct PcHost(Arc<OnceLock<Weak<Pc>>>);

    impl PcHost {
        fn pc(&self) -> Arc<Pc> {
            self.0.get().unwrap().upgrade().unwrap()
        }
    }

    impl Host for PcHost {
        fn may_check(&self) -> bool {
            let may = self.pc().tracking.with(Tracker::may_check_updates);
            may.unwrap().unwrap()
        }
        fn running_game(&self) -> Option<String> {
            None
        }
        fn open_game(&self) -> Result<Option<String>, Problem> {
            update::open_game(&self.pc().tracking)
        }
        fn data(&self) -> Option<u64> {
            self.pc().tracking.data().ok()
        }
        fn checked(&self, data: Option<u64>) -> bool {
            update::note_check(&self.pc().tracking, data)
        }
        fn replace(&self, data: Option<u64>, version: &str, setup: &mut dyn Setup) -> Problem {
            let pc = self.pc();
            pc.whole()
                .replace_app(data, [NOW, version], (1, SAID), setup)
        }
        fn changed(&self) {}
    }

    impl Pc {
        /// One game, number 1, with a picture that the player chose.
        fn new() -> Arc<Self> {
            Self::with(NoServer)
        }

        fn with(network: impl Transport + 'static) -> Arc<Self> {
            let folder = tempfile::tempdir().unwrap();
            let root = folder.path().join("data");
            let original = folder.path().join("mine.png");
            image::RgbImage::new(30, 40).save(&original).unwrap();
            let image = PlayerImage::read(&original).unwrap();
            let vault = Vault::new(root.clone());
            let tracking = Tracking::open(&vault);
            let gallery = with_network(&root, network);
            let (github, own) = (Arc::<Delayed>::default(), Arc::<OnceLock<_>>::default());
            let pc = Self {
                images: Arc::new(Images::new(root)),
                folder,
                vault,
                tracking,
                gallery,
                updates: Updates::new(
                    Box::new(GitHub(github.clone())),
                    Box::new(PcHost(own.clone())),
                    None,
                ),
                github,
                image,
            };
            pc.add("Lune Rousse");
            let data = pc.tracking.data().unwrap();
            pc.gallery.keep(&pc.tracking, data, 1, &pc.image).unwrap();
            let pc = Arc::new(pc);
            own.set(Arc::downgrade(&pc)).unwrap();
            pc
        }

        fn add(&self, name: &str) {
            let exe = self.folder.path().join(format!("{name}.exe"));
            std::fs::write(&exe, "").unwrap();
            let file = Checks::default().game_file(&exe).unwrap();
            let added = self.tracking.change(|tracker| {
                tracker.finish_first_launch(false, None, None).unwrap();
                tracker.add_game(name, &file).unwrap()
            });
            added.unwrap();
        }

        fn whole(&self) -> Whole<'_> {
            Whole {
                vault: &self.vault,
                tracking: &self.tracking,
                gallery: &self.gallery,
                updates: &self.updates,
                images: &self.images,
            }
        }

        fn save(&self) -> PathBuf {
            let target = self.folder.path().join("mine.playprint");
            self.vault
                .save(self.gallery.engine(), &target, 1_800_000_000_000)
                .unwrap();
            target
        }

        fn names(&self) -> Vec<String> {
            let overview = self
                .tracking
                .with(|tracker| tracker.overview(&Local).unwrap());
            let games = overview.unwrap().games;
            games.into_iter().map(|game| game.name).collect()
        }

        fn has_picture(&self) -> bool {
            self.gallery.engine().bytes(1, false).is_some()
        }

        /// Everything under the data folder but the database.
        fn files(&self) -> Vec<PathBuf> {
            fn add(folder: &Path, all: &mut Vec<PathBuf>) {
                for entry in folder.read_dir().unwrap().map(Result::unwrap) {
                    if entry.file_type().unwrap().is_dir() {
                        add(&entry.path(), all);
                    }
                    if !entry.file_name().to_string_lossy().contains(".db") {
                        all.push(entry.path());
                    }
                }
            }
            let mut all = Vec::new();
            add(&self.folder.path().join("data"), &mut all);
            all.sort();
            all
        }

        /// Files of the player's pictures, wherever they are.
        fn pictures(&self) -> usize {
            fn count(folder: &Path) -> usize {
                let entries = folder.read_dir().unwrap().map(Result::unwrap);
                entries
                    .map(|entry| match entry.file_type().unwrap().is_dir() {
                        true => count(&entry.path()),
                        false => {
                            usize::from(entry.file_name().to_string_lossy().starts_with("player."))
                        }
                    })
                    .sum()
            }
            count(&self.folder.path().join("data"))
        }
    }

    struct NoServer;

    impl Transport for NoServer {
        fn get(&self, _: &str, _: usize, _: &Cancel) -> Result<Reply, Failed> {
            Err(Failed)
        }
    }

    /// A server that never looks at `cancel`, like a call of Windows that is
    /// waiting: says that it is asked, and answers once it is let go.
    struct Stalled {
        asked: SyncSender<()>,
        let_go: Mutex<Receiver<()>>,
    }

    impl Transport for Stalled {
        fn get(&self, _: &str, _: usize, _: &Cancel) -> Result<Reply, Failed> {
            let _ = self.asked.try_send(());
            // Also once the other end has left.
            let _ = self.let_go.lock().unwrap().recv();
            Ok(Reply::Body(cover()))
        }
    }

    /// Good enough to be kept.
    fn cover() -> Vec<u8> {
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(60, 90)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        png.into_inner()
    }

    /// A file whose opening does not end: Windows makes whoever opens it wait
    /// for the owner of this lock, until it is dropped.
    struct StalledFile {
        file: Option<File>,
        asked: HANDLE,
        /// Windows writes there until the lock is over.
        waiting: Box<OVERLAPPED>,
    }

    impl StalledFile {
        fn new(path: &Path) -> Self {
            use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
            let mut options = File::options();
            let options = options.read(true).custom_flags(FILE_FLAG_OVERLAPPED.0);
            let file = options.open(path).unwrap();
            // SAFETY: the event is closed in `drop`, after its last use.
            let asked = unsafe { CreateEventW(None, true, false, None) }.unwrap();
            let mut waiting = Box::new(OVERLAPPED {
                hEvent: asked,
                ..Default::default()
            });
            // SAFETY: `waiting` stays at its place until the lock is over.
            let locked = unsafe {
                DeviceIoControl(
                    HANDLE(file.as_raw_handle()),
                    FSCTL_REQUEST_BATCH_OPLOCK,
                    None,
                    0,
                    None,
                    0,
                    None,
                    Some(&mut *waiting),
                )
            };
            assert_eq!(locked.unwrap_err().code(), ERROR_IO_PENDING.to_hresult());
            Self {
                file: Some(file),
                asked,
                waiting,
            }
        }

        /// Until someone is stopped at the opening of the file.
        fn wait(&self) {
            assert!(self.waiting.hEvent == self.asked);
            // SAFETY: the event is open.
            let answer = unsafe { WaitForSingleObject(self.asked, 10_000) };
            assert_eq!(answer, WAIT_OBJECT_0, "nobody opened it");
        }
    }

    impl Drop for StalledFile {
        fn drop(&mut self) {
            self.file = None;
            // SAFETY: closing the file ended the lock.
            let _ = unsafe { CloseHandle(self.asked) };
        }
    }

    type Late = thread::JoinHandle<Result<(), String>>;
    type Fall = Box<dyn FnOnce(&Pc) -> Result<(), String> + Send>;

    /// Starts `action` and comes back once it is over, or stopped at the gate:
    /// this is the point where it falls, and not a delay.
    fn in_the_middle(
        pc: &Arc<Pc>,
        action: impl FnOnce(&Pc) -> Result<(), String> + Send + 'static,
    ) -> Late {
        let before = pc.tracking.gate().waiting();
        let own = Arc::clone(pc);
        let late = thread::spawn(move || action(&own));
        let limit = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while !late.is_finished() && pc.tracking.gate().waiting() == before {
            assert!(std::time::Instant::now() < limit, "it never got there");
            thread::yield_now();
        }
        late
    }

    /// What ends in the middle, and what it was started for.
    fn late_actions(data: u64) -> [Fall; 2] {
        [
            // The slow drive just gave the picture.
            Box::new(move |pc| pc.gallery.keep(&pc.tracking, data, 1, &pc.image)),
            // The slow drive just gave the file.
            Box::new(move |pc| {
                let renamed = pc
                    .tracking
                    .with_same(data, |tracker| tracker.rename(1, "Tard"))?;
                renamed.map_err(|error| error.to_string())
            }),
        ]
    }

    /// Runs `replacement` with every late action falling where `at` says.
    fn with_late_actions(
        pc: &Arc<Pc>,
        data: u64,
        at: Point,
        replacement: impl FnOnce(&Whole<'_>, &Closed<'_>, &dyn Fn()),
    ) -> Vec<Result<(), String>> {
        let late = Arc::new(Mutex::new(Vec::new()));
        let (own, started) = (Arc::clone(pc), late.clone());
        let fall = move || {
            for action in late_actions(data) {
                started.lock().unwrap().push(in_the_middle(&own, action));
            }
        };
        let whole = pc.whole();
        let closed = whole.close();
        match at {
            Point::BeforeSwitch => {
                *pc.gallery.probe.lock().unwrap() = Box::new(fall);
                replacement(&whole, &closed, &|| ());
                *pc.gallery.probe.lock().unwrap() = Box::new(|| ());
            }
            Point::BeforeOpening => replacement(&whole, &closed, &fall),
        }
        drop(closed);
        let late = std::mem::take(&mut *late.lock().unwrap());
        assert_eq!(late.len(), 2, "{at:?}: it did fall there");
        late.into_iter().map(|late| late.join().unwrap()).collect()
    }

    /// Where something slow ends.
    #[derive(Debug, Clone, Copy)]
    enum Point {
        /// The safety copy is written, and nothing is replaced yet.
        BeforeSwitch,
        /// The earlier data is gone, and the new one is not open yet.
        BeforeOpening,
    }

    fn changed() -> Vec<Result<(), String>> {
        vec![Err(CHANGED.into()), Err(CHANGED.into())]
    }

    #[test]
    fn what_ends_during_an_erasure_never_reaches_the_new_data() {
        for at in [Point::BeforeSwitch, Point::BeforeOpening] {
            let pc = Pc::new();
            let data = pc.tracking.data().unwrap();
            let late = with_late_actions(&pc, data, at, |whole, closed, fall| {
                let open = |database: &Path| {
                    fall();
                    open_tracker(database)
                };
                pc.vault.mark_erasing().unwrap();
                whole.erase(closed, open).unwrap();
            });
            assert_eq!(late, changed(), "{at:?}");
            assert_eq!(pc.pictures(), 0, "{at:?}");
            // The next game to receive this number has nothing of the earlier.
            pc.add("Vieux Donjon");
            assert_eq!(pc.names(), ["Vieux Donjon"], "{at:?}");
            assert!(!pc.has_picture(), "{at:?}");
        }
    }

    #[test]
    fn what_ends_during_a_restore_is_in_the_safety_copy_or_refused() {
        let pc = Pc::new();
        let source = pc.save();
        // The player takes the picture back, and chooses one again.
        pc.gallery.remove(&pc.tracking, 1).unwrap();
        let data = pc.tracking.data().unwrap();
        let staged = pc.vault.inspect(&source).unwrap();
        let mut copy = None;
        let late = with_late_actions(&pc, data, Point::BeforeSwitch, |whole, closed, _| {
            copy = Some(whole.restore(closed, staged, (1, SAID)).unwrap());
        });
        assert_eq!(late, changed(), "said, and not lost without a word");
        assert_eq!(pc.names(), ["Lune Rousse"]);
        assert!(pc.has_picture(), "the one of the backup");
        // Nor half of it anywhere: the copy has what was there before.
        let staged = pc.vault.inspect(&copy.unwrap()).unwrap();
        pc.whole()
            .restore(&pc.whole().close(), staged, (2, "2027-01-15 09h00m01"))
            .unwrap();
        assert!(!pc.has_picture());
        assert_eq!(pc.names(), ["Lune Rousse"]);
    }

    #[test]
    fn what_ends_during_a_recovery_never_reaches_the_new_data() {
        for at in [Point::BeforeSwitch, Point::BeforeOpening] {
            let pc = Pc::new();
            let source = pc.save();
            let data = pc.tracking.data().unwrap();
            let staged = pc.vault.inspect(&source).unwrap();
            let closed = Err("not a database".to_owned());
            drop(std::mem::replace(
                &mut *pc.tracking.held().lock().unwrap(),
                closed,
            ));
            std::fs::write(pc.vault.database(), "what is left of a database").unwrap();
            let late = with_late_actions(&pc, data, at, |whole, closed, fall| {
                let open = |database: &Path| {
                    fall();
                    open_tracker(database)
                };
                whole.recover(closed, staged, SAID, open).unwrap();
            });
            assert_eq!(late, changed(), "{at:?}");
            assert_eq!(pc.names(), ["Lune Rousse"], "{at:?}");
            // The one kept aside, and the one of the backup.
            assert!(pc.has_picture() && pc.pictures() == 2, "{at:?}");
        }
    }

    #[derive(Debug, Clone, Copy)]
    enum Slow {
        Download,
        Cache,
    }

    #[derive(Debug, Clone, Copy)]
    enum Action {
        Inspect,
        Restore,
        Recover,
        Erase,
        DeletePictures,
    }

    impl Action {
        fn run(self, pc: &Pc, source: &Path) {
            let whole = pc.whole();
            let staged = || pc.vault.inspect(source).unwrap();
            match self {
                Self::Inspect => {
                    let closed = whole.close();
                    assert!(whole.is_readable(&closed, open_tracker).0.unwrap());
                }
                Self::Restore => {
                    let now = (1, SAID);
                    whole.restore(&whole.close(), staged(), now).unwrap();
                }
                Self::Recover => {
                    let staged = staged();
                    *pc.tracking.held().lock().unwrap() = Err("broken".into());
                    std::fs::write(pc.vault.database(), "no database").unwrap();
                    let closed = whole.close();
                    whole.recover(&closed, staged, SAID, open_tracker).unwrap();
                }
                Self::Erase => {
                    let closed = whole.close();
                    pc.vault.mark_erasing().unwrap();
                    whole.erase(&closed, open_tracker).unwrap();
                }
                Self::DeletePictures => pc.gallery.delete_all(&pc.tracking).unwrap(),
            }
            // The player goes on, too.
            let changed = pc
                .tracking
                .change(|tracker| tracker.set_nickname("Zoé").is_ok());
            assert_eq!(changed, Ok(true));
        }
    }

    /// The reviewer's case: a cover is being looked for on a server or a disk
    /// that does not answer, and never notices that it should stop.
    #[test]
    fn nothing_waits_for_a_cover_that_never_comes() {
        for slow in [Slow::Download, Slow::Cache] {
            for action in [
                Action::Inspect,
                Action::Restore,
                Action::Recover,
                Action::Erase,
                Action::DeletePictures,
            ] {
                let when = format!("{slow:?}, {action:?}");
                let (asked, is_asked) = mpsc::sync_channel(1);
                let (let_go, wait) = mpsc::channel();
                let let_go: Sender<()> = let_go;
                let pc = Pc::with(Stalled {
                    asked,
                    let_go: Mutex::new(wait),
                });
                let source = pc.save();
                let cache = pc.folder.path().join(r"data\Steam\appcache\librarycache\2");
                let stalled = matches!(slow, Slow::Cache).then(|| {
                    std::fs::create_dir_all(&cache).unwrap();
                    let file = cache.join("library_600x900.jpg");
                    std::fs::write(&file, cover()).unwrap();
                    StalledFile::new(&file)
                });
                let (own, first) = (Arc::clone(&pc), AtomicBool::new(true));
                let worker = thread::spawn(move || {
                    // One turn: what is written after comes from there. The
                    // question itself stays the same.
                    let seen = || first.swap(false, Ordering::SeqCst);
                    let questions = || Some(vec![question(2, "Jeu", true)]);
                    own.gallery
                        .look(&own.tracking, seen, questions, || false, || ());
                });
                match &stalled {
                    Some(stalled) => stalled.wait(),
                    None => is_asked.recv().unwrap(),
                }

                let (own, from) = (Arc::clone(&pc), source.clone());
                let (done, is_done) = mpsc::channel();
                let running = thread::spawn(move || {
                    action.run(&own, &from);
                    done.send(()).unwrap();
                });
                let in_time = is_done.recv_timeout(Duration::from_secs(20));
                assert!(!worker.is_finished(), "{when}: the cover is still awaited");
                assert!(in_time.is_ok(), "{when}: stopped behind the cover");
                running.join().unwrap();

                let (before, rows) = (pc.files(), pc.gallery.rows());
                drop((stalled, let_go));
                worker.join().unwrap();
                assert_eq!(pc.files(), before, "{when}: it came too late");
                assert_eq!(pc.gallery.rows(), rows, "{when}");
            }
        }
    }

    /// The same cover, when it comes while the data is being replaced.
    #[test]
    fn a_cover_that_comes_during_a_replacement_is_dropped() {
        let (asked, is_asked) = mpsc::sync_channel(1);
        let (let_go, wait) = mpsc::channel::<()>();
        let pc = Pc::with(Stalled {
            asked,
            let_go: Mutex::new(wait),
        });
        let source = pc.save();
        let (own, first) = (Arc::clone(&pc), AtomicBool::new(true));
        let worker = thread::spawn(move || {
            let seen = || first.swap(false, Ordering::SeqCst);
            let questions = || Some(vec![question(2, "Jeu", true)]);
            let look = &own.gallery;
            look.look(&own.tracking, seen, questions, || false, || ());
        });
        is_asked.recv().unwrap();
        let whole = pc.whole();
        let closed = whole.close();
        drop(let_go);
        let limit = Instant::now() + Duration::from_secs(10);
        while pc.tracking.gate().waiting() == 0 {
            assert!(Instant::now() < limit, "it never got to the gate");
            thread::yield_now();
        }
        let staged = pc.vault.inspect(&source).unwrap();
        whole.restore(&closed, staged, (1, SAID)).unwrap();
        let before = pc.files();
        drop(closed);
        worker.join().unwrap();
        assert_eq!(pc.files(), before);
        assert!(pc.gallery.rows().is_empty());
    }

    /// Steam, for titles it knows by their first letter. One request waits until
    /// it is let go, whatever was cancelled.
    struct Steam {
        /// 1 for the first request.
        waits_at: usize,
        asked: Arc<Mutex<Vec<String>>>,
        stalled: Stalled,
    }

    impl Transport for Steam {
        fn get(&self, url: &str, limit: usize, cancel: &Cancel) -> Result<Reply, Failed> {
            let waits = {
                let mut asked = self.asked.lock().unwrap();
                asked.push(
                    url.rsplit(['=', '/'])
                        .nth(usize::from(!url.contains("term=")))
                        .unwrap()
                        .to_owned(),
                );
                asked.len() == self.waits_at
            };
            let image = if waits {
                self.stalled.get(url, limit, cancel)?
            } else {
                Reply::Body(cover())
            };
            let Some((_, name)) = url.split_once("term=") else {
                return Ok(image);
            };
            let id = u32::from(name.as_bytes()[0]);
            let item = serde_json::json!({ "type": "app", "name": name, "id": id });
            let answer = serde_json::json!({ "items": [item] });
            Ok(Reply::Body(answer.to_string().into_bytes()))
        }
    }

    /// A covers thread that is waiting for its first answer.
    struct Search {
        pc: Arc<Pc>,
        /// What was asked of Steam: a title, or the number of a game.
        asked: Arc<Mutex<Vec<String>>>,
        is_asked: Receiver<()>,
        let_go: Sender<()>,
    }

    impl Search {
        fn new() -> Self {
            Self::waiting_at(1)
        }

        fn waiting_at(waits_at: usize) -> Self {
            let asked = Arc::default();
            let (started, is_asked) = mpsc::sync_channel(1);
            let (let_go, wait) = mpsc::channel();
            let pc = Pc::with(Steam {
                waits_at,
                asked: Arc::clone(&asked),
                stalled: Stalled {
                    asked: started,
                    let_go: Mutex::new(wait),
                },
            });
            Self {
                pc,
                asked,
                is_asked,
                let_go,
            }
        }

        fn start(
            &self,
            questions: impl Fn(&Tracking) -> Option<Vec<Question>> + Send + 'static,
        ) -> thread::JoinHandle<()> {
            let own = Arc::clone(&self.pc);
            thread::spawn(move || {
                let questions = || questions(&own.tracking);
                own.gallery
                    .look(&own.tracking, || true, questions, || false, || ());
            })
        }

        /// The games other than the first one that have a cover.
        fn covers(&self) -> Vec<i64> {
            let engine = self.pc.gallery.engine();
            let has = |game: &i64| engine.kept(*game).cover.is_some();
            (2..=4).filter(has).collect()
        }
    }

    /// Both ways: the search is stopped by the command, or the choice is only
    /// recorded, as when it is lost without one.
    #[test]
    fn a_game_ignored_during_its_title_search_asks_nothing_more() {
        for is_told in [true, false] {
            let search = Search::new();
            let pc = &search.pc;
            for name in ["Jeu", "Voisin", "Zone"] {
                pc.add(name);
            }
            let worker = search.start(questions_of);
            search.is_asked.recv().unwrap();
            let first = search.asked.lock().unwrap()[0].clone();
            let names = ["Jeu", "Voisin", "Zone"];
            let place = names.iter().position(|name| *name == first).unwrap();
            let game = place as i64 + 2;
            let ignored = pc
                .tracking
                .change(|tracker| tracker.set_ignored(game, true).is_ok());
            assert_eq!(ignored, Ok(true));
            if is_told {
                pc.gallery.halt();
            }
            search.let_go.send(()).unwrap();
            worker.join().unwrap();
            // The others are served, each with one search and one picture.
            let asked = search.asked.lock().unwrap().clone();
            assert_eq!(asked.len(), 5, "{asked:?}");
            assert_eq!(asked.iter().filter(|one| **one == first).count(), 1);
            let number = first.as_bytes()[0].to_string();
            assert!(!asked.contains(&number), "{asked:?}");
            let others: Vec<i64> = (2..=4).filter(|one| *one != game).collect();
            assert_eq!(search.covers(), others);
        }
    }

    #[test]
    fn a_picture_on_its_way_for_an_ignored_game_is_not_kept() {
        for is_told in [true, false] {
            // After the search of its title.
            let search = Search::waiting_at(2);
            let pc = &search.pc;
            pc.add("Jeu");
            let worker = search.start(questions_of);
            search.is_asked.recv().unwrap();
            let ignored = pc
                .tracking
                .change(|tracker| tracker.set_ignored(2, true).is_ok());
            assert_eq!(ignored, Ok(true));
            if is_told {
                pc.gallery.halt();
            }
            search.let_go.send(()).unwrap();
            worker.join().unwrap();
            assert_eq!(*search.asked.lock().unwrap(), ["Jeu", "74"]);
            assert!(search.covers().is_empty());
        }
    }

    #[test]
    fn a_game_ignored_while_a_cache_is_read_asks_nothing() {
        for is_told in [true, false] {
            let search = Search::new();
            let pc = &search.pc;
            search.let_go.send(()).unwrap();
            let cache = pc.folder.path().join(r"data\Steam\appcache\librarycache\2");
            std::fs::create_dir_all(&cache).unwrap();
            let file = cache.join("library_600x900.jpg");
            std::fs::write(&file, "no image").unwrap();
            let stalled = StalledFile::new(&file);
            let is_followed = Arc::new(AtomicBool::new(true));
            let own = Arc::clone(&is_followed);
            let worker = search.start(move |_| {
                let confirmed = own.load(Ordering::SeqCst);
                Some(vec![
                    question(2, "Jeu", confirmed),
                    question(3, "Voisin", true),
                ])
            });
            stalled.wait();
            is_followed.store(false, Ordering::SeqCst);
            if is_told {
                pc.gallery.halt();
            }
            drop(stalled);
            worker.join().unwrap();
            // The cover and the wide picture of the other one.
            assert_eq!(*search.asked.lock().unwrap(), ["3", "3"]);
            assert_eq!(search.covers(), [3]);
        }
    }

    #[test]
    fn a_game_renamed_during_its_title_search_is_searched_by_its_new_title() {
        for is_told in [true, false] {
            let search = Search::new();
            let pc = &search.pc;
            pc.add("Jeu");
            let worker = search.start(questions_of);
            search.is_asked.recv().unwrap();
            let renamed = pc
                .tracking
                .change(|tracker| tracker.rename(2, "Autre").is_ok());
            assert_eq!(renamed, Ok(true));
            if is_told {
                pc.gallery.halt();
            }
            search.let_go.send(()).unwrap();
            worker.join().unwrap();
            assert_eq!(*search.asked.lock().unwrap(), ["Jeu", "Autre", "65"]);
            assert_eq!(search.covers(), [2]);
        }
    }

    /// The icon never waits, so the pause is not held by the gate: it belongs to
    /// this PC, and no replacement takes it from a backup.
    #[test]
    fn a_pause_during_a_restore_is_kept() {
        let pc = Pc::new();
        let source = pc.save();
        let activated = pc.tracking.change(|tracker| tracker.activate().is_ok());
        assert_eq!(activated, Ok(true));
        let own = Arc::clone(&pc);
        *pc.gallery.probe.lock().unwrap() = Box::new(move || {
            let paused = own.tracking.follow(|tracker| tracker.set_paused(true));
            paused.unwrap();
        });
        let staged = pc.vault.inspect(&source).unwrap();
        let whole = pc.whole();
        whole.restore(&whole.close(), staged, (1, SAID)).unwrap();
        *pc.gallery.probe.lock().unwrap() = Box::new(|| ());
        assert_eq!(pc.tracking.with(Tracker::is_paused), Ok(true));
        // Also written, and not only in memory.
        let mut held = pc.tracking.held().lock().unwrap();
        *held = Err(String::new());
        *held = open_tracker(&pc.vault.database());
        assert!(held.as_ref().unwrap().is_paused());
    }

    #[test]
    fn a_replacement_that_fails_lets_what_waited_go_on() {
        let pc = Pc::new();
        pc.gallery.remove(&pc.tracking, 1).unwrap();
        let data = pc.tracking.data().unwrap();
        let closed = pc.whole().close();
        let late = late_actions(data).map(|action| in_the_middle(&pc, action));
        assert!(!pc.has_picture() && pc.names() == ["Lune Rousse"]);
        let failed = pc.gallery.replace(&closed, || Err(VaultError::Damaged));
        assert!(failed.is_err());
        drop(closed);
        for late in late {
            assert_eq!(late.join().unwrap(), Ok(()));
        }
        assert!(pc.has_picture());
        assert_eq!(pc.names(), ["Tard"]);
    }

    #[test]
    fn nothing_new_starts_while_the_data_is_replaced() {
        let pc = Pc::new();
        let closed = pc.whole().close();
        let busy = || Err(BUSY.to_owned());
        let renamed = pc
            .tracking
            .change(|tracker| tracker.rename(1, "Autre").is_ok());
        assert_eq!(renamed.map(drop), busy());
        assert_eq!(pc.tracking.data().map(drop), busy());
        assert_eq!(pc.gallery.remove(&pc.tracking, 1), busy());
        assert_eq!(pc.gallery.delete_all(&pc.tracking), busy());
        let original = pc.folder.path().join("mine.png");
        let set = pc
            .gallery
            .set(&pc.tracking, &Checks::default(), 1, &original);
        assert_eq!(set, busy());
        assert!(pc.has_picture() && pc.names() == ["Lune Rousse"]);
        drop(closed);
        pc.gallery.remove(&pc.tracking, 1).unwrap();
        assert!(!pc.has_picture());
    }

    #[test]
    fn a_replacement_waits_for_what_is_being_written() {
        let pc = Pc::new();
        let inside = pc.tracking.enter().unwrap();
        let (own, order) = (Arc::clone(&pc), Arc::new(AtomicU64::new(0)));
        let (seen, stopped) = (order.clone(), std::sync::mpsc::channel());
        let replacement = thread::spawn(move || {
            let closing = || stopped.0.send(()).unwrap();
            let _closed = own.tracking.gate().close(closing);
            seen.load(Ordering::SeqCst)
        });
        // What is slow inside is told to stop before it is waited for.
        stopped.1.recv().unwrap();
        assert!(pc.tracking.enter().is_err());
        order.store(1, Ordering::SeqCst);
        drop(inside);
        assert_eq!(replacement.join().unwrap(), 1);
    }

    /// Starts the setup of an update, on invented data.
    fn update(pc: &Pc, setup: &mut dyn Setup) -> Problem {
        let data = pc.tracking.with(Tracker::generation).ok();
        let now = (1_800_000_000_000, SAID);
        pc.whole().replace_app(data, [NOW, "9.1.0"], now, setup)
    }

    /// A game that starts right after the copy was written: never observed.
    struct LateGame {
        copies: PathBuf,
        game: String,
        looks: Arc<AtomicU64>,
    }

    impl Observer for LateGame {
        fn foreground(&mut self) -> Foreground {
            Foreground::None
        }
        fn is_running(&mut self, _: ProcessId) -> bool {
            unreachable!("no game was ever seen")
        }
        fn session_locked(&mut self) -> Option<bool> {
            Some(false)
        }
        fn programs(&mut self) -> Option<Vec<String>> {
            self.looks.fetch_add(1, Ordering::SeqCst);
            let is_copied = std::fs::read_dir(&self.copies).is_ok_and(|all| all.count() > 0);
            Some(is_copied.then(|| self.game.clone()).into_iter().collect())
        }
    }

    /// The setup runs until it is authorized: then this Playprint is over.
    #[test]
    fn an_update_never_closes_playprint_while_hours_wait() {
        let pc = Pc::new();
        let evening = Evening::on(&pc);
        evening.play(&pc, true);
        evening.pass(&pc, 60);
        let keeper = rusqlite::Connection::open(pc.vault.database()).unwrap();
        keeper.execute_batch("BEGIN IMMEDIATE").unwrap();
        evening.pass(&pc, 16);
        evening.play(&pc, false);
        evening.pass(&pc, 4);
        for _ in 0..2 {
            let refused = update(&pc, &mut || unreachable!("hours wait"));
            assert_eq!(refused, Problem::Data(HOURS.into()));
            assert!(copies(&pc).is_empty());
            assert!(pc.tracking.enter().is_ok(), "the gate is open");
        }

        keeper.execute_batch("ROLLBACK").unwrap();
        let mut saved = Vec::new();
        let problem = update(&pc, &mut || {
            saved = played(&pc);
            assert_eq!(pc.tracking.with(Tracker::waiting_ms), Ok(0));
            Problem::Refused
        });
        assert_eq!((problem, saved), (Problem::Refused, vec![76]));
    }

    #[test]
    fn a_backup_never_misses_waiting_hours_in_silence() {
        let pc = Pc::new();
        let evening = Evening::on(&pc);
        evening.play(&pc, true);
        evening.pass(&pc, 60);
        let keeper = rusqlite::Connection::open(pc.vault.database()).unwrap();
        keeper.execute_batch("BEGIN IMMEDIATE").unwrap();
        evening.pass(&pc, 20);
        let target = pc.folder.path().join("mine.playprint");
        std::fs::write(&target, "an earlier one").unwrap();
        let saved = pc.whole().save(&target, 1);
        assert_eq!(saved.unwrap_err(), NOT_IN_A_BACKUP);
        assert_eq!(std::fs::read(&target).unwrap(), b"an earlier one");

        // Free again: written first, then saved, without waiting for the tracking.
        keeper.execute_batch("ROLLBACK").unwrap();
        let summary = pc.whole().save(&target, 1).unwrap();
        // All that was refused. A running session is saved every 15 s, as ever.
        assert!(summary.total_ms >= 65_000, "{summary:?}");
        assert_eq!(pc.tracking.with(Tracker::waiting_ms), Ok(0));
    }

    /// Only the pause waits: no hour is missing.
    #[test]
    fn a_pause_that_waits_does_not_refuse_a_backup() {
        let pc = Pc::new();
        let _evening = Evening::on(&pc);
        let keeper = rusqlite::Connection::open(pc.vault.database()).unwrap();
        keeper.execute_batch("BEGIN IMMEDIATE").unwrap();
        pc.tracking
            .follow(|tracker| tracker.set_paused(true))
            .unwrap();
        assert_eq!(pc.tracking.follow(Tracker::has_waiting), Ok(true));
        pc.whole()
            .save(&pc.folder.path().join("mine.playprint"), 1)
            .unwrap();
    }

    /// The database is taken right at the end, after the copy.
    #[test]
    fn hours_refused_at_the_last_moment_refuse_the_update_too() {
        let pc = Pc::new();
        let evening = Evening::on(&pc);
        evening.play(&pc, true);
        evening.pass(&pc, 60);
        // Closed right now: its session still has to end.
        evening.play(&pc, false);
        let keeper = rusqlite::Connection::open(pc.vault.database()).unwrap();
        keeper.execute_batch("BEGIN IMMEDIATE").unwrap();
        let data = pc.tracking.with(Tracker::generation).ok();
        let whole = pc.whole();
        let refused = whole.hand_over(&whole.close(), data, &mut || unreachable!("hours wait"));
        assert_eq!(refused, Problem::Data(HOURS.into()));
        keeper.execute_batch("ROLLBACK").unwrap();
        evening.pass(&pc, 2);
        // Seen for the first time after one second.
        assert_eq!(played(&pc), [59]);
    }

    #[test]
    fn a_game_that_starts_during_the_copy_stops_the_setup() {
        for (active, paused) in [(true, false), (true, true), (false, false)] {
            let pc = Pc::new();
            let looks = Arc::<AtomicU64>::default();
            let late = LateGame {
                copies: pc.folder.path().join("data").join("copies"),
                game: pc
                    .folder
                    .path()
                    .join("Lune Rousse.exe")
                    .display()
                    .to_string(),
                looks: looks.clone(),
            };
            {
                let mut held = pc.tracking.held().lock().unwrap();
                *held = Err(String::new());
                let store = Store::open(&pc.vault.database()).unwrap();
                let clock = Box::new(SystemClock::new());
                let mut tracker = Tracker::new(store, clock, Box::new(late)).unwrap();
                if active {
                    tracker.activate().unwrap();
                    tracker.set_paused(paused);
                }
                tracker.tick();
                assert_eq!(tracker.open_game(), Ok(None), "not open yet");
                *held = Ok(tracker);
            }
            let mut launches = 0;
            let problem = update(&pc, &mut || {
                launches += 1;
                Problem::Refused
            });
            if active {
                assert_eq!(problem, Problem::Game("Lune Rousse".into()));
                assert_eq!((launches, looks.load(Ordering::SeqCst)), (0, 2));
            } else {
                // The player never agreed: no program is looked at.
                assert_eq!((launches, looks.load(Ordering::SeqCst)), (1, 0));
            }
            // Nothing was recorded, and all goes on.
            let left = pc.tracking.follow(|tracker| {
                let sessions = tracker.overview(&Local).unwrap().recent.len();
                (sessions, tracker.update_installing().unwrap())
            });
            assert_eq!(left.unwrap(), (0, None));
            assert!(copies(&pc).is_empty() && pc.tracking.enter().is_ok());
        }
    }

    /// The time and the game of the test, which moves both.
    #[derive(Clone, Default)]
    struct Evening(Arc<Mutex<(u64, Option<String>)>>);

    impl Clock for Evening {
        fn now(&self) -> playprint_core::observe::Moment {
            let mono_ms = self.0.lock().unwrap().0;
            playprint_core::observe::Moment {
                mono_ms,
                utc_ms: 1_800_000_000_000 + mono_ms as i64,
            }
        }
    }

    impl Observer for Evening {
        fn foreground(&mut self) -> Foreground {
            let game = self.0.lock().unwrap().1.clone();
            let id = ProcessId { pid: 7, created: 1 };
            game.map_or(Foreground::None, |path| Foreground::Process { id, path })
        }
        fn is_running(&mut self, _: ProcessId) -> bool {
            self.0.lock().unwrap().1.is_some()
        }
        fn session_locked(&mut self) -> Option<bool> {
            Some(false)
        }
        fn programs(&mut self) -> Option<Vec<String>> {
            Some(self.0.lock().unwrap().1.clone().into_iter().collect())
        }
    }

    impl Evening {
        fn on(pc: &Pc) -> Self {
            let evening = Self::default();
            evening.watch(pc, evening.clone());
            evening
        }

        fn watch(&self, pc: &Pc, observer: impl Observer + 'static) {
            let mut held = pc.tracking.held().lock().unwrap();
            *held = Err(String::new());
            let store = Store::open(&pc.vault.database()).unwrap();
            let (clock, observer) = (Box::new(self.clone()), Box::new(observer));
            let mut tracker = Tracker::new(store, clock, observer).unwrap();
            tracker.activate().unwrap();
            *held = Ok(tracker);
        }

        fn play(&self, pc: &Pc, is_open: bool) {
            let game = pc.folder.path().join("Lune Rousse.exe");
            self.0.lock().unwrap().1 = is_open.then(|| game.display().to_string());
        }

        /// As the tracking thread does.
        fn pass(&self, pc: &Pc, seconds: u64) {
            for _ in 0..seconds {
                self.0.lock().unwrap().0 += 1_000;
                pc.tracking.follow(Tracker::tick).unwrap();
            }
        }
    }

    /// Its sessions, in seconds, the oldest first.
    fn played(pc: &Pc) -> Vec<u64> {
        let overview = pc
            .tracking
            .with(|tracker| tracker.overview(&Local).unwrap());
        let recent = overview.unwrap().recent.into_iter().rev();
        recent.map(|session| session.duration_ms / 1_000).collect()
    }

    #[test]
    fn a_game_played_while_the_setup_gets_ready_is_counted_whole() {
        for (stops, still_open) in [(true, false), (false, true), (true, true)] {
            let pc = Pc::new();
            let evening = Evening::on(&pc);
            pc.github.let_go.comes();
            pc.updates.check(true, Instant::now());
            pc.github.asked.wait();
            pc.github.is_slow.store(true, Ordering::SeqCst);
            pc.github.stops.store(stops, Ordering::SeqCst);
            pc.github.let_go.comes();
            let own = Arc::clone(&pc);
            let updating = thread::spawn(move || own.updates.download());
            // The download, then the setup, that needs 50 seconds.
            pc.github.asked.wait();
            pc.github.asked.wait();
            evening.pass(&pc, 5);
            evening.play(&pc, true);
            evening.pass(&pc, 40);
            // Nothing else waits either: a game can be added, a note changed.
            assert!(pc.tracking.enter().is_ok());
            evening.play(&pc, still_open);
            evening.pass(&pc, 5);
            pc.github.let_go.comes();
            updating.join().unwrap();
            let expected = if stops {
                Problem::Stopped
            } else {
                Problem::Game("Lune Rousse".into())
            };
            let failure = serde_json::to_value(pc.updates.view()).unwrap()["failure"].clone();
            assert_eq!(failure, expected.to_string());
            assert_eq!(pc.github.launches.load(Ordering::SeqCst), 0);
            // One session, that this did not cut.
            evening.pass(&pc, 20);
            evening.play(&pc, false);
            evening.pass(&pc, 1);
            let all = played(&pc);
            let least = if still_open { 60 } else { 38 };
            assert!(all.len() == 1 && all[0] >= least, "{all:?}");
            assert!(copies(&pc).is_empty());
        }
    }

    #[test]
    fn data_erased_while_the_setup_gets_ready_is_not_touched() {
        for replace in replacements() {
            let pc = followed();
            let before = pc.updates.view();
            pc.github.let_go.comes();
            pc.updates.check(true, Instant::now());
            pc.github.asked.wait();
            pc.github.is_slow.store(true, Ordering::SeqCst);
            pc.github.let_go.comes();
            let own = Arc::clone(&pc);
            let updating = thread::spawn(move || own.updates.download());
            pc.github.asked.wait();
            pc.github.asked.wait();
            replace(&pc, &|| ());
            let names = pc.names();
            pc.github.let_go.comes();
            updating.join().unwrap();
            assert_eq!(pc.github.launches.load(Ordering::SeqCst), 0);
            assert_eq!((pc.updates.view(), pc.names()), (before, names));
            let mark = pc.tracking.with(Tracker::update_installing);
            assert_eq!(mark.unwrap().unwrap(), None);
        }
    }

    fn copies(pc: &Pc) -> Vec<PathBuf> {
        let all = pc.files().into_iter();
        all.filter(|path| path.extension().is_some_and(|own| own == "playprint"))
            .collect()
    }

    #[test]
    fn the_data_is_copied_and_nothing_writes_when_the_setup_starts() {
        let pc = Pc::new();
        pc.tracking.change(Tracker::activate).unwrap().unwrap();
        let pause = |tracker: &mut Tracker| tracker.set_paused(true);
        pc.tracking.follow(pause).unwrap();
        let mut launches = 0;
        let problem = update(&pc, &mut || {
            launches += 1;
            let copy = copies(&pc).pop().unwrap();
            assert!(pc.vault.inspect(&copy).is_ok());
            assert!(pc.tracking.enter().is_err());
            // This is what the next Playprint finds if the setup ends this one.
            let left = pc.folder.path().join("left.db");
            let live = pc.vault.database();
            for more in ["", "-wal", "-shm"] {
                let of = |path: &Path| PathBuf::from(format!("{}{more}", path.display()));
                let _ = std::fs::copy(of(&live), of(&left));
            }
            let next = open_tracker(&left).unwrap();
            let installing = next.update_installing().unwrap().unwrap();
            assert_eq!((&*installing.version, &*installing.from), ("9.1.0", NOW));
            assert!(copy.ends_with(installing.copy));
            assert!(next.is_paused() && next.is_active());
            Problem::Refused
        });
        assert_eq!((problem, launches), (Problem::Refused, 1));
        // It did not start: everything is as before.
        assert!(copies(&pc).is_empty());
        assert!(pc.tracking.enter().is_ok());
        let left = pc.tracking.follow(|tracker| {
            let installing = tracker.update_installing().unwrap();
            (installing, tracker.is_paused(), tracker.is_active())
        });
        assert_eq!(left.unwrap(), (None, true, true));
        assert_eq!(pc.names(), ["Lune Rousse"]);
        assert!(pc.has_picture());
    }

    /// A clipboard that another program holds until the test lets it go.
    struct Held<'a>(&'a Delayed);

    impl Board for Held<'_> {
        type Ready = ();
        fn prepare(&mut self, _: Format, _: &[u8]) -> Result<(), String> {
            Ok(())
        }
        fn open(&mut self) -> bool {
            self.0.answer();
            true
        }
        fn empty(&mut self) -> Result<(), String> {
            Ok(())
        }
        fn give(&mut self, _: Format, (): ()) -> Result<(), String> {
            Ok(())
        }
        fn close(&mut self) {}
    }

    #[test]
    fn an_image_ends_before_the_setup_starts_and_the_next_one_waits() {
        let pc = Pc::new();
        let card = png(1600, 900);
        let shown = pc.folder.path().join("shown");
        std::fs::create_dir(&shown).unwrap();
        let target = target_of(&shown.join("a.png").to_string_lossy()).unwrap();
        let files = || shown.read_dir().unwrap().count();
        let clipboard = Delayed::default();
        let has_ended = AtomicBool::new(false);
        thread::scope(|scope| {
            let copy = scope.spawn(|| {
                let copied = pc.images.ask(1).copy(&card, &mut Held(&clipboard));
                has_ended.store(true, Ordering::SeqCst);
                copied
            });
            clipboard.asked.wait();
            scope.spawn(|| {
                // The update got as far as it can.
                let limit = Instant::now() + Duration::from_secs(10);
                let mark = || pc.tracking.with(Tracker::update_installing);
                while mark().unwrap().unwrap().is_none() {
                    assert!(Instant::now() < limit, "no mark");
                    thread::yield_now();
                }
                thread::sleep(Duration::from_millis(200));
                // Nothing else waits meanwhile.
                assert!(pc.tracking.enter().is_ok());
                clipboard.let_go.comes();
            });
            let mut save = None;
            let problem = update(&pc, &mut || {
                assert!(has_ended.load(Ordering::SeqCst), "cut in the middle");
                save = Some(scope.spawn(|| pc.images.ask(2).save(&target, &card)));
                thread::sleep(Duration::from_millis(200));
                assert_eq!(files(), 0, "Playprint may end now");
                Problem::Refused
            });
            assert_eq!(problem, Problem::Refused);
            assert_eq!(copy.join().unwrap(), Ok(Copied::Whole));
            assert_eq!(save.unwrap().join().unwrap(), Ok(true));
        });
        assert_eq!(std::fs::read(shown.join("a.png")).unwrap(), card);
        assert_eq!(files(), 1);
    }

    #[test]
    fn an_image_that_never_ends_refuses_the_update() {
        let pc = Pc::new();
        let card = png(1600, 900);
        let clipboard = Delayed::default();
        thread::scope(|scope| {
            let copy = scope.spawn(|| pc.images.ask(1).copy(&card, &mut Held(&clipboard)));
            clipboard.asked.wait();
            let problem = update(&pc, &mut || unreachable!());
            assert_eq!(problem, Problem::Data(IMAGE.into()));
            assert_eq!(left(&pc), (0, None));
            assert!(pc.tracking.enter().is_ok());
            clipboard.let_go.comes();
            assert_eq!(copy.join().unwrap(), Ok(Copied::Whole));
        });
        // Once it ended, the same click works.
        let mut launches = 0;
        update(&pc, &mut || {
            launches += 1;
            Problem::Refused
        });
        assert_eq!(launches, 1);
    }

    /// Neither holds a turn yet: the folder is only looked at.
    #[test]
    fn an_image_counts_from_the_moment_it_is_asked() {
        for (answers, is_dropped) in [(true, false), (false, false), (false, true)] {
            let which = (answers, is_dropped);
            let pc = Pc::new();
            let card = png(1600, 900);
            let shown = pc.folder.path().join("shown");
            std::fs::create_dir(&shown).unwrap();
            let file = shown.join("a.png");
            let target = target_of(&file.to_string_lossy()).unwrap();
            let checks = Checks::default();
            let drive = Arc::<Delayed>::default();
            thread::scope(|scope| {
                let save = scope.spawn(|| {
                    let drive = Arc::clone(&drive);
                    let look = move |_: &Path| drive.answer();
                    share::save(&pc.images.ask(1), &checks, &target, &card, look)
                });
                drive.asked.wait();
                if is_dropped {
                    pc.images.drop_up_to(1);
                }
                if answers {
                    scope.spawn(|| {
                        thread::sleep(Duration::from_millis(500));
                        drive.let_go.comes();
                    });
                }
                let mut launches = 0;
                let problem = update(&pc, &mut || {
                    launches += 1;
                    assert_eq!(file.exists(), answers, "{which:?}: lost");
                    Problem::Refused
                });
                let is_ready = answers || is_dropped;
                let expected = match is_ready {
                    true => Problem::Refused,
                    false => Problem::Data(IMAGE.into()),
                };
                assert_eq!(
                    (problem, launches),
                    (expected, u32::from(is_ready)),
                    "{which:?}"
                );
                assert_eq!(left(&pc), (0, None));
                if !answers {
                    drive.let_go.comes();
                }
                let saved = save.join().unwrap().unwrap();
                assert_eq!(saved.is_some(), !is_dropped, "{which:?}");
            });
            assert!(!pc.images.is_awaited(), "{which:?}");
        }
    }

    /// The last look: the turns are taken, and the image waits for them.
    #[test]
    fn an_image_asked_at_the_last_moment_refuses_the_update() {
        let pc = Pc::new();
        let asked = pc.images.ask(1);
        let data = pc.tracking.data().ok();
        let whole = pc.whole();
        let refused = whole.hand_over(&whole.close(), data, &mut || unreachable!());
        assert_eq!(refused, Problem::Data(IMAGE.into()));
        drop(asked);
        let mut launches = 0;
        whole.hand_over(&whole.close(), data, &mut || {
            launches += 1;
            Problem::Refused
        });
        assert_eq!(launches, 1);
    }

    /// The games hidden on the cards, and the choices of the cards.
    fn cards(tracker: &mut Tracker, opening: u64) -> (BTreeSet<i64>, CardChoice) {
        let period = playprint_core::stats::Period::Week;
        let card = tracker.open_card(opening, period, &Local).unwrap().unwrap();
        (card.hidden, card.choice)
    }

    #[test]
    fn what_is_hidden_on_the_cards_crosses_an_update() {
        let pc = Pc::new();
        let choice = CardChoice {
            covers: false,
            with_nickname: true,
            nickname: Some("Zo".into()),
        };
        let expected = (BTreeSet::from([1]), choice.clone());
        let chosen = pc.tracking.change(|tracker| {
            tracker.set_hidden_games(&[1].into()).unwrap();
            tracker.set_card_choice(choice).unwrap();
        });
        chosen.unwrap();
        let next = pc.folder.path().join("next");
        std::fs::create_dir(&next).unwrap();
        let problem = update(&pc, &mut || {
            // Nothing can be hidden now: the page says that it is not remembered.
            let late = |tracker: &mut Tracker| tracker.set_hidden_games(&[].into());
            assert!(pc.tracking.change(late).is_err());
            // This is what the next Playprint finds.
            let live = pc.vault.database();
            let there = Vault::new(next.clone()).database();
            for more in ["", "-wal", "-shm"] {
                let of = |path: &Path| PathBuf::from(format!("{}{more}", path.display()));
                let _ = std::fs::copy(of(&live), of(&there));
            }
            std::fs::create_dir_all(next.join("copies")).unwrap();
            let copy = copies(&pc).pop().unwrap();
            std::fs::copy(&copy, next.join("copies").join(copy.file_name().unwrap())).unwrap();
            Problem::Refused
        });
        assert_eq!(problem, Problem::Refused);
        let here = pc.tracking.follow(|tracker| cards(tracker, 1));
        assert_eq!(here.unwrap(), expected);

        let vault = Vault::new(next.clone());
        let tracking = Tracking::open(&vault);
        let version = "9.1.0".to_owned();
        let outcome = settle(&vault, &tracking, &version, false);
        assert_eq!(outcome, Some(Outcome::Updated { version }));
        let there = tracking.follow(|tracker| cards(tracker, 1));
        assert_eq!(there.unwrap(), expected);

        // Shown again since: the copy made before the update still has it hidden.
        let shown = pc
            .tracking
            .change(|tracker| tracker.set_hidden_games(&[].into()));
        shown.unwrap().unwrap();
        let copy = next.join("copies").read_dir().unwrap().next().unwrap();
        let staged = pc.vault.inspect(&copy.unwrap().path()).unwrap();
        let whole = pc.whole();
        whole.restore(&whole.close(), staged, (1, SAID)).unwrap();
        let back = pc.tracking.follow(|tracker| cards(tracker, 2));
        assert_eq!(back.unwrap(), expected);
    }

    /// What is left of an update that was refused.
    fn left(pc: &Pc) -> (usize, Option<Installing>) {
        let mark = pc.tracking.with(Tracker::update_installing);
        (copies(pc).len(), mark.unwrap().unwrap())
    }

    #[test]
    fn what_a_refusal_cannot_remove_is_put_away_at_the_next_start() {
        // The mark stays, then the copy, then both.
        for (keeps_mark, keeps_copy) in [(true, false), (false, true), (true, true)] {
            let pc = Pc::new();
            let which = (keeps_mark, keeps_copy);
            // An update that did take place left this one.
            let engine = pc.gallery.engine();
            let own = pc.vault.copy_before_update(engine, (1, "2027-01-01"));
            let database = rusqlite::Connection::open(pc.vault.database()).unwrap();
            let mut held = None;
            let problem = update(&pc, &mut || {
                let copy = copies(&pc).into_iter().find(|copy| {
                    let name = copy.file_name().unwrap().to_string_lossy();
                    name.contains(SAID)
                });
                if keeps_mark {
                    let refuses = "CREATE TRIGGER kept BEFORE DELETE ON preferences
                        BEGIN SELECT RAISE(ABORT, 'no'); END";
                    database.execute_batch(refuses).unwrap();
                }
                // Another program reads it, and does not let it be deleted.
                held = keeps_copy.then(|| {
                    let mut read = OpenOptions::new();
                    read.read(true)
                        .share_mode(FILE_SHARE_READ.0)
                        .open(copy.unwrap())
                        .unwrap()
                });
                Problem::Stopped
            });
            assert_eq!(problem, Problem::Stopped);
            let (count, mark) = left(&pc);
            assert_eq!(count, if keeps_copy { 2 } else { 1 }, "{which:?}");
            assert!(mark.is_some(), "{which:?}");
            assert!(pc.tracking.enter().is_ok());

            // The same version, twice while nothing can be removed, then after.
            let start = |current| settle(&pc.vault, &pc.tracking, current, false);
            assert_eq!([start(NOW), start(NOW)], [None, None], "{which:?}");
            drop(held);
            if keeps_mark {
                database.execute_batch("DROP TRIGGER kept").unwrap();
            }
            assert_eq!(start(NOW), None, "{which:?}");
            assert_eq!(left(&pc), (1, None), "{which:?}");
            assert!(own.unwrap().exists());
            assert_eq!(pc.names(), ["Lune Rousse"]);
        }
    }

    #[test]
    fn a_failure_is_only_said_by_the_setup_that_was_authorized() {
        for (current, has_failed) in [
            ("9.1.0", false),
            (NOW, true),
            (NOW, false),
            ("9.2.0", false),
        ] {
            let pc = Pc::new();
            let engine = pc.gallery.engine();
            let copy = pc.vault.copy_before_update(engine, (1, SAID)).unwrap();
            let installing = Installing {
                version: "9.1.0".into(),
                from: NOW.into(),
                copy: copy.file_name().unwrap().to_str().unwrap().into(),
            };
            pc.whole().mark(Some(&installing)).unwrap();
            let outcome = settle(&pc.vault, &pc.tracking, current, has_failed);
            let version = "9.1.0".to_owned();
            let expected = match (current, has_failed) {
                ("9.1.0", _) => Some(Outcome::Updated { version }),
                (_, true) => Some(Outcome::NotInstalled { version }),
                _ => None,
            };
            assert_eq!(outcome, expected);
            // Another version may have changed the data: its copy stays.
            let is_kept = current != NOW || has_failed;
            assert_eq!(left(&pc), (usize::from(is_kept), None));
            // Said once.
            assert_eq!(settle(&pc.vault, &pc.tracking, current, has_failed), None);
        }
    }

    /// Windows takes its time to say which programs run, once nothing is observed.
    struct SlowLook {
        evening: Evening,
        looks: u32,
    }

    impl Observer for SlowLook {
        fn foreground(&mut self) -> Foreground {
            self.evening.foreground()
        }
        fn is_running(&mut self, id: ProcessId) -> bool {
            self.evening.is_running(id)
        }
        fn session_locked(&mut self) -> Option<bool> {
            Some(false)
        }
        fn programs(&mut self) -> Option<Vec<String>> {
            self.looks += 1;
            if self.looks == 2 {
                thread::sleep(Duration::from_millis(300));
            }
            Some(Vec::new())
        }
    }

    #[test]
    fn the_authorization_knows_since_when_nothing_is_observed() {
        let pc = Pc::new();
        let evening = Evening::default();
        let observer = SlowLook {
            evening: evening.clone(),
            looks: 0,
        };
        evening.watch(&pc, observer);
        struct Late(Duration);
        impl Setup for Late {
            fn authorize(&mut self, held: Instant) -> Problem {
                self.0 = held.elapsed();
                Problem::Stopped
            }
            fn end(&mut self) -> Result<(), Problem> {
                Ok(())
            }
        }
        let mut late = Late(Duration::ZERO);
        assert_eq!(update(&pc, &mut late), Problem::Stopped);
        assert!(late.0 >= Duration::from_millis(300), "{:?}", late.0);
        // The tracking goes on.
        evening.play(&pc, true);
        evening.pass(&pc, 40);
        evening.play(&pc, false);
        evening.pass(&pc, 1);
        assert_eq!(played(&pc).len(), 1);
    }

    #[test]
    fn without_a_copy_the_setup_does_not_start() {
        let pc = Pc::new();
        // A file where the folder of the copies should be.
        std::fs::write(pc.folder.path().join("data").join("copies"), "").unwrap();
        let problem = update(&pc, &mut || unreachable!());
        assert!(matches!(problem, Problem::Data(_)), "{problem:?}");
        assert!(pc.tracking.enter().is_ok());
    }

    #[test]
    fn data_that_cannot_be_read_refuses_the_setup() {
        let pc = Pc::new();
        *pc.tracking.held().lock().unwrap() = Err("illisible".into());
        let problem = update(&pc, &mut || unreachable!());
        assert_eq!(problem, Problem::Data("illisible".into()));
    }

    /// Replaces the data, with something to do once the gate is closed.
    type Replacement = fn(&Pc, &dyn Fn());

    /// "Tout effacer", then "Restaurer".
    fn replacements() -> [Replacement; 2] {
        [
            |pc, during| {
                let whole = pc.whole();
                let closed = whole.close();
                during();
                pc.vault.mark_erasing().unwrap();
                whole.erase(&closed, open_tracker).unwrap();
            },
            |pc, during| {
                let staged = pc.vault.inspect(&pc.save()).unwrap();
                let whole = pc.whole();
                let closed = whole.close();
                during();
                whole.restore(&closed, staged, (1, SAID)).unwrap();
            },
        ]
    }

    /// The player's data, tracked, with the checks allowed.
    fn followed() -> Arc<Pc> {
        let pc = Pc::new();
        let ready = pc.tracking.change(|tracker| {
            tracker.activate().unwrap();
            tracker.set_update_check(true).unwrap();
        });
        ready.unwrap();
        pc
    }

    /// The years of the Rewind, beside what Aperçu says at that instant.
    #[test]
    fn the_rewind_reads_the_data_that_is_there_and_never_half_of_it() {
        let read = |pc: &Pc| {
            pc.tracking.with(|tracker| {
                let rewind = tracker.rewind(&Local).unwrap();
                let years: u64 = rewind.years.iter().map(|year| year.total_ms).sum();
                let total = tracker.overview(&Local).unwrap().total_ms;
                assert_eq!((years, rewind.total_ms), (total, total));
                total
            })
        };
        let [erase, restore] = replacements();
        for (replace, is_erased) in [(erase, true), (restore, false)] {
            let pc = Pc::new();
            let evening = Evening::on(&pc);
            evening.play(&pc, true);
            evening.pass(&pc, 100);
            evening.play(&pc, false);
            evening.pass(&pc, 200);
            let before = read(&pc).unwrap();
            assert!(before > 0);
            // The gate is closed: reading waits for nothing, as Aperçu does.
            replace(&pc, &|| assert_eq!(read(&pc), Ok(before)));
            let after = read(&pc).unwrap();
            assert_eq!(after, if is_erased { 0 } else { before });
        }

        // While the setup of an update holds everything, and after its refusal.
        let pc = Pc::new();
        let evening = Evening::on(&pc);
        evening.play(&pc, true);
        evening.pass(&pc, 100);
        evening.play(&pc, false);
        evening.pass(&pc, 200);
        let before = read(&pc).unwrap();
        let mut launches = 0;
        update(&pc, &mut || {
            launches += 1;
            assert_eq!(read(&pc), Ok(before));
            Problem::Refused
        });
        assert_eq!((launches, read(&pc)), (1, Ok(before)));

        // Data that is not there gives no year at all.
        *pc.tracking.held().lock().unwrap() = Err("closed".into());
        assert_eq!(read(&pc), Err("closed".into()));
    }

    fn date_of(pc: &Pc) -> Option<i64> {
        let date = pc.tracking.with(Tracker::update_checked);
        date.unwrap().unwrap()
    }

    #[test]
    fn an_answer_of_github_never_enters_the_data_that_took_the_place() {
        for (number, replace) in replacements().into_iter().enumerate() {
            for by_click in [true, false] {
                // The answer comes after it, then in the middle of it.
                for is_during in [false, true] {
                    let pc = followed();
                    let before = pc.updates.view();
                    let own = Arc::clone(&pc);
                    let late = thread::spawn(move || own.updates.check(by_click, Instant::now()));
                    pc.github.asked.wait();
                    replace(&pc, &|| {
                        if is_during {
                            pc.github.let_go.comes();
                            let limit = Instant::now() + Duration::from_secs(10);
                            while pc.tracking.gate().waiting() == 0 {
                                assert!(Instant::now() < limit, "not at the gate");
                                thread::yield_now();
                            }
                        }
                    });
                    if !is_during {
                        pc.github.let_go.comes();
                    }
                    late.join().unwrap();
                    let which = (number, by_click, is_during);
                    assert_eq!(date_of(&pc), None, "{which:?}");
                    assert_eq!(pc.updates.view(), before, "{which:?}");
                    if number == 0 {
                        // The new player agreed to nothing.
                        let may = pc.tracking.with(Tracker::may_check_updates);
                        assert!(!may.unwrap().unwrap(), "{which:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_setup_downloaded_for_the_data_before_never_starts() {
        for replace in replacements() {
            let pc = followed();
            let before = pc.updates.view();
            let offered = || {
                pc.github.let_go.comes();
                pc.updates.check(true, Instant::now());
                pc.github.asked.wait();
            };
            offered();
            assert!(date_of(&pc).is_some());
            // The download ends after.
            let own = Arc::clone(&pc);
            let late = thread::spawn(move || own.updates.download());
            pc.github.asked.wait();
            replace(&pc, &|| ());
            pc.github.let_go.comes();
            late.join().unwrap();
            assert_eq!(pc.updates.view(), before);

            // The file was there, waiting for a click.
            offered();
            pc.github.let_go.comes();
            pc.updates.download();
            pc.github.asked.wait();
            assert_eq!(pc.github.launches.load(Ordering::SeqCst), 1, "it is ready");
            replace(&pc, &|| ());
            pc.updates.install();
            assert_eq!(pc.updates.view(), before);
            assert_eq!(pc.github.launches.load(Ordering::SeqCst), 1);
        }
    }

    #[test]
    fn a_setup_asked_for_other_data_is_refused_at_the_last_moment() {
        let pc = Pc::new();
        let (whole, old) = (pc.whole(), pc.tracking.data().ok());
        replacements()[0](&pc, &|| ());
        let changed = Problem::Data(CHANGED.into());
        let never = &mut || unreachable!();
        let refused = whole.replace_app(old, [NOW, "9.1.0"], (1, SAID), never);
        assert_eq!(refused, changed);
        // Also once the gate is closed: that look is the one that counts.
        let late = whole.hand_over(&whole.close(), old, never);
        assert_eq!(late, changed);
    }

    #[test]
    fn an_update_waits_for_no_other_action_on_the_data() {
        let folder = tempfile::tempdir().unwrap();
        let data = Data::new(Vault::new(folder.path().to_path_buf()));
        let _restoring = data.alone().unwrap();
        assert_eq!(data.alone().err(), Some(BUSY.into()));
    }
}
