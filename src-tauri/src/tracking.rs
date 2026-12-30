//! The tracking thread. It never waits for the window or the page.

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use playprint_core::engine::OBSERVE_EVERY_MS;
use playprint_core::observe::SystemClock;
use playprint_core::store::Store;
use playprint_core::tracker::{Status, Tracker};
use playprint_core::windows::WindowsObserver;
use tauri::{AppHandle, Manager};

use crate::tray::Tray;
use crate::window;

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

    pub fn status(&self) -> Status {
        match &*self.lock() {
            Ok(tracker) => tracker.status(),
            Err(message) => Status::Error {
                message: message.clone(),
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

/// Two threads: updating the icon and the window waits for the main thread,
/// and nothing that happens there may delay an observation.
pub fn start(app: AppHandle, mut tray: Tray) {
    let (observed, observations) = mpsc::sync_channel::<()>(1);

    let display = app.clone();
    thread::spawn(move || {
        while observations.recv().is_ok() {
            let status = display.state::<Tracking>().status();
            tray.show_status(&status);
            window::notify(&display);
        }
    });

    thread::spawn(move || {
        let rhythm = Duration::from_millis(OBSERVE_EVERY_MS);
        let mut next = Instant::now();
        loop {
            let _ = app.state::<Tracking>().with(Tracker::tick);
            // Never waits: if the display is late, it will read the latest state.
            let _ = observed.try_send(());

            next = (next + rhythm).max(Instant::now());
            thread::sleep(next.saturating_duration_since(Instant::now()));
        }
    });
}
