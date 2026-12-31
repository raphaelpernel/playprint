//! Reads the stores' files on a thread of its own, at start and on demand.

use std::path::PathBuf;
use std::sync::Arc;

use playprint_core::detection::Detection;
use playprint_core::sources::{Places, scan_all};
use tauri::{AppHandle, Manager};

use crate::covers;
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
            covers::wake(&applier);
        },
    );
}

/// The first time only: "Actualiser" does it again on demand.
pub fn start_once(app: &AppHandle) {
    let known = app
        .state::<Tracking>()
        .with(|tracker| tracker.has_looked_for_games());
    if known == Ok(false) {
        start(app);
    }
}

fn tell(app: &AppHandle, detecting: bool) {
    let _ = app
        .state::<Tracking>()
        .with(|tracker| tracker.set_detecting(detecting));
    tracking::refresh(app);
}

/// The test identity can be given invented stores. No other one listens.
fn places(app: &AppHandle) -> Places {
    invented_stores(app).map_or_else(Places::of_this_pc, |root| Places::under(&root))
}

pub fn invented_stores(app: &AppHandle) -> Option<PathBuf> {
    let root = std::env::var_os("PLAYPRINT_TEST_STORES").map(PathBuf::from);
    root.filter(|_| app.config().identifier.ends_with(".test"))
}
