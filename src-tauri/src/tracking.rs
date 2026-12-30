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
use playprint_core::windows::WindowsObserver;
use playprint_core::windows_events;
use tauri::{AppHandle, Manager};

use crate::tray::Tray;
use crate::window;

const LISTEN_AGAIN_AFTER: Duration = Duration::from_secs(30);

/// The tracker, or why the local data could not be opened.
pub struct Tracking(Mutex<Result<Tracker, String>>);

impl Tracking {
    pub fn open(database: &Path) -> Self {
        let tracker = Store::open(database)
            .and_then(|store| {
                Tracker::new(
                    store,
                    Box::new(SystemClock::new()),
                    Box::new(WindowsObserver),
                )
            })
            .map_err(|error| error.to_string());
        Self(Mutex::new(tracker))
    }

    pub fn with<T>(&self, action: impl FnOnce(&mut Tracker) -> T) -> Result<T, String> {
        self.lock()
            .as_mut()
            .map(action)
            .map_err(|error| error.clone())
    }

    pub fn state(&self) -> State {
        match &*self.lock() {
            Ok(tracker) => State {
                status: tracker.status(),
                paused: Some(tracker.is_paused()),
            },
            Err(message) => State {
                status: Status::Error {
                    message: message.clone(),
                },
                paused: None,
            },
        }
    }

    pub fn stop(&self) {
        // Without data there is nothing to stop.
        let _ = self.with(Tracker::stop);
    }

    fn lock(&self) -> MutexGuard<'_, Result<Tracker, String>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// What the icon shows, read in one go.
#[derive(Clone, PartialEq, Eq)]
pub struct State {
    pub status: Status,
    /// Nothing can be paused without the local data.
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

/// Separate threads: updating the icon and the window waits for the main thread,
/// and nothing that happens there may delay an observation.
pub fn start(app: AppHandle, mut tray: Tray) {
    let (changed, changes) = mpsc::sync_channel::<()>(1);
    app.manage(Display(changed));

    let display = app.clone();
    thread::spawn(move || {
        while changes.recv().is_ok() {
            let state = display.state::<Tracking>().state();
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
                    .with(|tracker| tracker.on_system_event(event));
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
            let _ = app.state::<Tracking>().with(Tracker::tick);
            refresh(&app);

            next = (next + rhythm).max(Instant::now());
            thread::sleep(next.saturating_duration_since(Instant::now()));
        }
    });
}
