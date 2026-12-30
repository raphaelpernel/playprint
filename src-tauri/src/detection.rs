//! Reads the stores' files on a thread of its own, at start and on demand.

use std::path::PathBuf;
use std::sync::Arc;

use playprint_core::detection::Detection;
use playprint_core::sources::{Places, scan_all};
use tauri::{AppHandle, Manager};

use crate::tracking::{self, Tracking};

/// Returns at once. The tracker is only held to hand over the result, so an
/// observation never waits for a disk.
pub fn start(app: &AppHandle) {
    let (reader, applier) = (app.clone(), app.clone());
    app.state::<Arc<Detection>>().start(
        || tell(app, true),
        move || scan_all(&places(&reader)),
        move |detected| {
            let applied = applier
                .state::<Tracking>()
                .with(|tracker| tracker.apply_detection(detected));
            if let Ok(Err(error)) = applied {
                eprintln!("The detected games were not saved ({error})");
            }
            tell(&applier, false);
        },
    );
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
