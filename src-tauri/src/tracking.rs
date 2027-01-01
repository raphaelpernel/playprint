//! The tracking thread. It never waits for the window or the page.

use std::path::Path;
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use playprint_core::engine::OBSERVE_EVERY_MS;
use playprint_core::observe::SystemClock;
use playprint_core::store::Store;
use playprint_core::tracker::{Status, Tracker};
use playprint_core::vault::{Held, Vault};
use playprint_core::windows::WindowsObserver;
use playprint_core::windows_events;
use tauri::{AppHandle, Manager};

use crate::covers;
use crate::gate::{Gate, Inside};
use crate::tray::Tray;
use crate::window;

/// The player chose something, and what it was about is not there any more.
pub const CHANGED: &str = "Tes données viennent de changer. Recommence ce choix.";

const LISTEN_AGAIN_AFTER: Duration = Duration::from_secs(30);

/// All the data is being replaced.
pub const BUSY: &str = "Une autre action sur tes données est en cours. Attends qu'elle se termine.";

/// The tracker, or why the local data could not be opened.
///
/// Whoever writes says how: `change` for what starts now, `with_same` for what
/// waited for something slow, `follow` for the tracker's own work.
pub struct Tracking {
    held: Held,
    gate: Gate,
}

pub fn open_tracker(database: &Path) -> Result<Tracker, String> {
    Store::open(database)
        .and_then(|store| {
            Tracker::new(
                store,
                Box::new(SystemClock::new()),
                Box::new(WindowsObserver),
            )
        })
        .map_err(|error| error.to_string())
}

impl Tracking {
    /// What the player confirmed is finished before anything is opened.
    pub fn open(vault: &Vault) -> Self {
        Self::new(vault.open(open_tracker))
    }

    pub fn new(tracker: Result<Tracker, String>) -> Self {
        Self {
            held: Mutex::new(tracker),
            gate: Gate::default(),
        }
    }

    /// For what replaces all the data at once.
    pub fn held(&self) -> &Held {
        &self.held
    }

    pub fn gate(&self) -> &Gate {
        &self.gate
    }

    /// Only reads.
    pub fn with<T>(&self, action: impl FnOnce(&Tracker) -> T) -> Result<T, String> {
        self.follow(|tracker| action(tracker))
    }

    /// To write something now. Refused while all the data is replaced.
    pub fn enter(&self) -> Result<Inside<'_>, String> {
        self.gate.try_enter().ok_or_else(|| BUSY.into())
    }

    /// The same, for something that is only in the database.
    pub fn change<T>(&self, action: impl FnOnce(&mut Tracker) -> T) -> Result<T, String> {
        let _inside = self.enter()?;
        self.follow(action)
    }

    /// Outside of the gate: for the tracker's own work, which a replacement
    /// holds back by itself, and for what is only in memory.
    pub fn follow<T>(&self, action: impl FnOnce(&mut Tracker) -> T) -> Result<T, String> {
        self.lock()
            .as_mut()
            .map(action)
            .map_err(|error| error.clone())
    }

    /// Names the data there now, for `same` and `with_same`. Refused while it is
    /// replaced: what the player chose is about the data that leaves.
    pub fn data(&self) -> Result<u64, String> {
        let _inside = self.enter()?;
        self.with(Tracker::generation)
    }

    /// To write what waited for a drive since it was asked: other data may have
    /// come meanwhile, where the same number is another game. Nothing can come
    /// any more until the answer is dropped.
    pub fn same(&self, data: u64) -> Result<Inside<'_>, String> {
        let inside = self.gate.enter();
        if self.with(Tracker::generation)? == data {
            Ok(inside)
        } else {
            Err(CHANGED.into())
        }
    }

    pub fn with_same<T>(
        &self,
        data: u64,
        action: impl FnOnce(&mut Tracker) -> T,
    ) -> Result<T, String> {
        let _inside = self.same(data)?;
        self.follow(action)
    }

    pub fn state(&self) -> State {
        match &*self.lock() {
            Ok(tracker) => State {
                status: tracker.status(),
                paused: tracker.is_active().then(|| tracker.is_paused()),
            },
            Err(message) => State {
                status: Status::Error {
                    message: message.clone(),
                },
                paused: None,
            },
        }
    }

    /// See `Tracker::stop`. Without data there is nothing to lose.
    pub fn stop(&self) -> bool {
        self.follow(Tracker::stop).unwrap_or(true)
    }

    /// See `Tracker::leave`.
    pub fn leave(&self) -> bool {
        self.follow(Tracker::leave).unwrap_or(true)
    }

    /// See `Tracker::leave_losing`.
    pub fn leave_losing(&self, at_most_ms: u64) -> bool {
        self.follow(|tracker| tracker.leave_losing(at_most_ms))
            .unwrap_or(true)
    }

    fn lock(&self) -> MutexGuard<'_, Result<Tracker, String>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What the icon shows, read in one go.
#[derive(Clone, PartialEq, Eq)]
pub struct State {
    pub status: Status,
    /// Nothing can be paused without the local data, nor before the player
    /// agreed to the tracking.
    pub paused: Option<bool>,
}

/// Wakes the display thread.
struct Display(SyncSender<()>);

/// Updates the icon and the page, both from the tracker's current state.
/// Never waits: if the display is late, it will read the latest state.
pub fn refresh(app: &AppHandle) {
    if let Some(display) = app.try_state::<Display>() {
        let _ = display.0.try_send(());
    }
}

/// Sends the time of the running session each time its second changes. The
/// thread only turns while a game counts and the window can be seen; the rest
/// of the time it waits to be woken. It observes nothing.
fn show_time(app: AppHandle) -> SyncSender<()> {
    let (playing, woken) = mpsc::sync_channel::<()>(1);
    thread::spawn(move || {
        while woken.recv().is_ok() {
            while window::is_seen(&app)
                && let Ok(Some(now)) = app
                    .state::<Tracking>()
                    .with(|tracker| tracker.session_now())
            {
                window::tell_time(&app, now);
                thread::sleep(until_next_second(now.duration_ms));
            }
        }
    });
    playing
}

fn until_next_second(duration_ms: u64) -> Duration {
    // A little after, so that the second has really changed.
    Duration::from_millis(1_000 - duration_ms % 1_000 + 5)
}

/// Separate threads: updating the icon and the window waits for the main thread,
/// and nothing that happens there may delay an observation.
pub fn start(app: AppHandle, mut tray: Tray) {
    let (changed, changes) = mpsc::sync_channel::<()>(1);
    app.manage(Display(changed));

    let playing = show_time(app.clone());
    let display = app.clone();
    thread::spawn(move || {
        let mut shown = None;
        while changes.recv().is_ok() {
            let state = display.state::<Tracking>().state();
            if matches!(state.status, Status::InGame { .. }) && window::is_seen(&display) {
                let _ = playing.try_send(());
            }
            // A game that starts for the first time may now have its cover.
            if shown.as_ref() != Some(&state) {
                covers::wake(&display);
            }
            shown = Some(state.clone());
            tray.show(state);
            window::notify(&display);
        }
    });

    let tracked = app.clone();
    thread::spawn(move || {
        // Without these events, the tracker's own checks still see a lock and
        // add no time during a sleep.
        loop {
            let tracked = tracked.clone();
            if let Err(error) = windows_events::listen(move |event| {
                let _ = tracked
                    .state::<Tracking>()
                    .follow(|tracker| tracker.on_system_event(event));
                refresh(&tracked);
            }) {
                eprintln!("No window for the events ({:#010x})", error.code().0);
            }
            thread::sleep(LISTEN_AGAIN_AFTER);
        }
    });

    thread::spawn(move || {
        let rhythm = Duration::from_millis(OBSERVE_EVERY_MS);
        let mut next = Instant::now();
        loop {
            let _ = app.state::<Tracking>().follow(Tracker::tick);
            refresh(&app);

            next = (next + rhythm).max(Instant::now());
            thread::sleep(next.saturating_duration_since(Instant::now()));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_is_sent_when_its_second_changes() {
        for (now, wait) in [(0, 1_005), (999, 6), (1_000, 1_005), (4_200_400, 605)] {
            assert_eq!(until_next_second(now), Duration::from_millis(wait));
        }
    }

    #[test]
    fn a_choice_made_on_other_data_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let open = |name: &str| open_tracker(&folder.path().join(name));
        let tracking = Tracking::new(open("one.db"));
        let data = tracking.data().unwrap();
        assert_eq!(tracking.with_same(data, |_| 7), Ok(7));
        *tracking.lock() = open("two.db");
        assert_eq!(tracking.with_same(data, |_| 7), Err(CHANGED.into()));
    }
}
