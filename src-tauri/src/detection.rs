//! Reads the stores' files on a thread of its own, at start and on demand.

use std::path::PathBuf;
use std::sync::Arc;
use std::thread;

use playprint_core::detection::{Detection, once_free};
use playprint_core::sources::{Places, scan_all};
use tauri::{AppHandle, Manager};

use crate::covers;
use crate::tracking::{self, Tracking};

/// Returns at once, and does nothing if one is already running, or before the
/// player has read what Playprint looks at.
pub fn start(app: &AppHandle) {
    let asked_for = app
        .state::<Tracking>()
        .with(|tracker| tracker.may_look_for_games());
    if let Ok(Some(asked_for)) = asked_for {
        start_for(app, asked_for);
    }
}

/// The first time only, for the data that is there now, once the detection that
/// may be running for the data it replaced is over. "Actualiser" does it again
/// on demand.
pub fn start_once(app: &AppHandle) {
    // At once if it can, so that the page already knows.
    if let Some(asked_for) = not_looked_for(app)
        && !start_for(app, asked_for)
    {
        let app = app.clone();
        thread::spawn(move || {
            once_free(
                asked_for,
                || not_looked_for(&app),
                |data| start_for(&app, data),
            );
        });
    }
}

/// The data there now, if the stores were not read for it yet.
fn not_looked_for(app: &AppHandle) -> Option<u64> {
    let wanted = app.state::<Tracking>().with(|tracker| {
        let looked = tracker.has_looked_for_games();
        tracker.may_look_for_games().filter(|_| !looked)
    });
    wanted.ok().flatten()
}

/// `asked_for` is the data that it is for, by its `generation`: if another one
/// takes its place meanwhile, it gets nothing of this. The tracker is only held
/// to hand over the result, so an observation never waits for a disk. False if
/// one is already running.
fn start_for(app: &AppHandle, asked_for: u64) -> bool {
    let (reader, applier) = (app.clone(), app.clone());
    app.state::<Arc<Detection>>().start(
        || {
            let _ = app
                .state::<Tracking>()
                .follow(|tracker| tracker.start_detection(asked_for));
            tracking::refresh(app);
        },
        move || scan_all(&places(&reader)),
        move |detected| {
            let applied = applier.state::<Tracking>().with_same(asked_for, |tracker| {
                tracker.finish_detection(asked_for, detected)
            });
            if let Ok(Err(error)) = applied {
                eprintln!("The detected games were not saved ({error})");
            }
            tracking::refresh(&applier);
            covers::wake(&applier);
        },
    )
}

/// The test identity can be given invented stores. No other one listens.
fn places(app: &AppHandle) -> Places {
    invented_stores(app).map_or_else(Places::of_this_pc, |root| Places::under(&root))
}

pub fn invented_stores(app: &AppHandle) -> Option<PathBuf> {
    let root = std::env::var_os("PLAYPRINT_TEST_STORES").map(PathBuf::from);
    root.filter(|_| app.config().identifier.ends_with(".test"))
}
