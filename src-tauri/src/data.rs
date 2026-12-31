//! Saving, restoring and erasing everything, one at a time. The rules are in
//! `playprint_core::vault`; here is only the order between the tracker, the
//! covers and Windows.

use std::fs::File;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::Local;
use playprint_core::chosen::{Checks, PATIENCE};
use playprint_core::store::{FIRST_COVERS, Theme};
use playprint_core::vault::{Staged, Summary, Vault, VaultError};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::covers::{self, Gallery};
use crate::detection;
use crate::startup::Startup;
use crate::tracking::{self, Tracking, open_tracker};
use crate::window;

const BUSY: &str = "Une autre action sur tes données est en cours. Attends qu'elle se termine.";
const SILENT: &str = "Ce disque ne répond pas. S'il est sur le réseau, vérifie qu'il est allumé et connecté, puis réessaie.";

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
    let gallery = app.state::<Gallery>();
    data.vault
        .save(gallery.engine(), target, now_utc_ms())
        .map_err(said)
}

pub fn inspect(app: &AppHandle, source: &Path) -> Result<Inspected, String> {
    let data = app.state::<Data>();
    let mut checked = data.alone()?;
    // Leaves its folder before the next one takes it.
    *checked = None;
    let file = source.to_path_buf();
    answers(app, move || drop(File::open(file)))?;
    let current_unreadable = !is_readable(app, &data.vault)?;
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

/// Tries again first, if the data could not be opened. When that works, the app
/// goes on with it as after a start.
fn is_readable(app: &AppHandle, vault: &Vault) -> Result<bool, String> {
    let tracking = app.state::<Tracking>();
    let was_closed = tracking.with(|_| ()).is_err();
    let readable = vault.is_readable(tracking.held(), open_tracker);
    if was_closed && let Ok(Ok(name)) = tracking.with(|tracker| tracker.covers_folder()) {
        let _ = app.state::<Gallery>().replace(|| Ok(vault.covers(&name)));
        follow_new_data(app);
        detection::start_once(app);
    }
    tracking::refresh(app);
    readable.map_err(said)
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
    let (gallery, tracking) = (app.state::<Gallery>(), app.state::<Tracking>());
    let now_said = Local::now().format("%Y-%m-%d %Hh%Mm%S").to_string();
    // The answer the player saw may be old: the data can be back since.
    if current_unreadable && is_readable(app, &data.vault)? {
        return Err(said(VaultError::Readable));
    }
    let restored = if current_unreadable {
        data.vault.recover(
            tracking.held(),
            staged,
            &now_said,
            open_tracker,
            |replace| gallery.replace(replace),
        )
    } else {
        data.vault.restore(
            tracking.held(),
            gallery.engine(),
            staged,
            (now_utc_ms(), &now_said),
            |replace| gallery.replace(replace),
        )
    };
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
    let startup = app.state::<Startup>();
    startup.set_with(false, || data.vault.mark_erasing().map_err(said))?;
    // Also an entry that Windows was already told not to follow.
    let _ = startup.set(false);
    let (gallery, tracking) = (app.state::<Gallery>(), app.state::<Tracking>());
    let erased = gallery.replace(|| {
        data.vault.erase(tracking.held(), open_tracker)?;
        Ok(data.vault.covers(FIRST_COVERS))
    });
    window::forget_page(app);
    follow_new_data(app);
    tracking::refresh(app);
    erased.map_err(said)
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
