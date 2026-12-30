//! Reads the stores' files on a thread of its own, at start and on demand.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use playprint_core::sources::{Places, scan_all};
use tauri::{AppHandle, Manager};

use crate::tracking::{self, Tracking};

/// Whether a detection is running: a second one would only repeat it.
#[derive(Default)]
pub struct Detection(AtomicBool);

/// Returns at once. The tracker is only held to hand over the result, so an
/// observation never waits for a disk.
pub fn start(app: &AppHandle) {
    if app.state::<Detection>().0.swap(true, Ordering::AcqRel) {
        return;
    }
    tell(app, true);
    let app = app.clone();
    thread::spawn(move || {
        let scans = scan_all(&places(&app));
        let _ = app
            .state::<Tracking>()
            .with(|tracker| tracker.apply_scans(&scans));
        app.state::<Detection>().0.store(false, Ordering::Release);
        tell(&app, false);
    });
}

fn tell(app: &AppHandle, detecting: bool) {
    let _ = app
        .state::<Tracking>()
        .with(|tracker| tracker.set_detecting(detecting));
    tracking::refresh(app);
}

/// The test identity can be given invented stores. No other one listens.
fn places(app: &AppHandle) -> Places {
    let invented = std::env::var_os("PLAYPRINT_TEST_STORES").map(PathBuf::from);
    match invented {
        Some(root) if app.config().identifier.ends_with(".test") => Places::under(&root),
        _ => Places::of_this_pc(),
    }
}
