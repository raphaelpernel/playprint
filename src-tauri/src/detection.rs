//! Reads the stores' files on a thread of its own, at start and on demand.

use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use playprint_core::detection::Detection;
use playprint_core::sources::{Places, scan_all};
use tauri::{AppHandle, Manager};

use crate::covers;
use crate::tracking::{self, Tracking};

/// Returns at once. The tracker is only held to hand over the result, so an
/// observation never waits for a disk. False if one is already running.
pub fn start(app: &AppHandle) -> bool {
    let (reader, applier) = (app.clone(), app.clone());
    let generation = || {
        let tracking = app.state::<Tracking>();
        tracking.with(|tracker| tracker.generation()).ok()
    };
    let asked_for = generation();
    app.state::<Arc<Detection>>().start(
        || tell(app, true),
        move || scan_all(&places(&reader)),
        move |detected| {
            let applied = applier
                .state::<Tracking>()
                // Not into data that replaced the one it was started for.
                .with(|tracker| {
                    if Some(tracker.generation()) == asked_for {
                        tracker.apply_detection(detected)
                    } else {
                        Ok(())
                    }
                });
            if let Ok(Err(error)) = applied {
                eprintln!("The detected games were not saved ({error})");
            }
            tell(&applier, false);
            covers::wake(&applier);
        },
    )
}

/// After a restore: the stores of this PC are read for the new data, once the
/// detection that may be running for the earlier one is over.
pub fn start_again(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        for _ in 0..600 {
            if start(&app) {
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
    });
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
