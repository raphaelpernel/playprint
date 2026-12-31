//! Between the updates and the rest of the app.

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use chrono::Utc;
use playprint_core::store::StoreError;
use playprint_core::tracker::Tracker;
use serde::Serialize;
use tauri::{AppHandle, Manager};

use super::github::GitHub;
use super::{Host, Outcome, Problem, Updates, View};
use crate::data;
use crate::tracking::Tracking;
use crate::window;

/// Opened with Windows, Playprint is often there before the network.
const FIRST_AFTER: Duration = Duration::from_secs(30);
/// Between two looks at the clock: nothing is asked of anyone.
const LOOK_EVERY: Duration = Duration::from_mins(1);

struct Shell(AppHandle);

impl Host for Shell {
    fn may_check(&self) -> bool {
        let tracking = self.0.state::<Tracking>();
        let may = tracking.with(Tracker::may_check_updates);
        matches!(may, Ok(Ok(true)))
    }

    fn running_game(&self) -> Option<String> {
        let tracking = self.0.state::<Tracking>();
        // Without readable data no game is known, and `replace` refuses.
        tracking.follow(Tracker::running_game).ok().flatten()
    }

    fn open_game(&self) -> Option<String> {
        let tracking = self.0.state::<Tracking>();
        tracking.follow(Tracker::open_game).ok().flatten()
    }

    fn checked(&self) {
        let now = Utc::now().timestamp_millis();
        // Not written while the data is replaced: the next one will be.
        let _ = self
            .0
            .state::<Tracking>()
            .change(|tracker| tracker.set_update_checked(now));
    }

    fn replace(&self, version: &str, launch: &mut dyn FnMut() -> Problem) -> Problem {
        data::replace_app(&self.0, version, launch)
    }

    fn changed(&self) {
        window::tell_update(&self.0);
    }
}

/// Before the window: what became of the last setup is in the first answer.
pub fn prepare(app: &AppHandle) {
    let installing = app
        .state::<Tracking>()
        .follow(Tracker::take_update_installing);
    let current = app.package_info().version.to_string();
    let outcome = match installing {
        Ok(Ok(Some(version))) => Some(Outcome::of(version, &current)),
        _ => None,
    };
    if matches!(outcome, Some(Outcome::Updated { .. })) {
        data::forget_old_versions(app);
    }
    app.manage(Arc::new(Updates::new(
        Box::new(GitHub(app.clone())),
        Box::new(Shell(app.clone())),
        outcome,
    )));
}

pub fn start(app: &AppHandle) {
    let updates = Arc::clone(&app.state::<Arc<Updates>>());
    thread::spawn(move || {
        thread::sleep(FIRST_AFTER);
        loop {
            updates.tick(Instant::now());
            thread::sleep(LOOK_EVERY);
        }
    });
}

/// Runs what the player pressed on a thread of its own: it may wait for the
/// network, and the page follows the state.
pub fn ask(app: &AppHandle, action: impl FnOnce(&Updates) + Send + 'static) {
    let updates = Arc::clone(&app.state::<Arc<Updates>>());
    thread::spawn(move || action(&updates));
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shown {
    #[serde(flatten)]
    view: View,
    /// Whether Playprint asks by itself, `None` until the player was told.
    automatic: Option<bool>,
    /// Allowed to, but not before the tracking or a first click.
    waiting: bool,
    last_check_utc_ms: Option<i64>,
}

pub fn view(app: &AppHandle) -> Result<Shown, String> {
    let view = app.state::<Arc<Updates>>().view();
    app.state::<Tracking>().with(|tracker| {
        let read = || -> Result<Shown, StoreError> {
            let automatic = tracker.update_check()?;
            Ok(Shown {
                view,
                automatic,
                waiting: automatic == Some(true) && !tracker.may_check_updates()?,
                last_check_utc_ms: tracker.update_checked()?,
            })
        };
        read().map_err(|error| error.to_string())
    })?
}

pub fn choose(app: &AppHandle, automatic: bool) -> Result<(), String> {
    app.state::<Tracking>()
        .change(|tracker| tracker.set_update_check(automatic))?
        .map_err(|error| error.to_string())?;
    window::tell_update(app);
    Ok(())
}
