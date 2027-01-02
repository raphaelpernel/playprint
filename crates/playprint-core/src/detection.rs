//! Runs one detection at a time, on a thread of its own.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use crate::sources::Scan;
use crate::tracker::Detected;

/// A minute: a drive that wakes up takes less.
const TRIES: u32 = 600;
const BETWEEN_TRIES: Duration = Duration::from_millis(100);

#[derive(Default)]
pub struct Detection(AtomicBool);

impl Detection {
    /// Returns at once. Everything that reads a disk happens in `read` or right
    /// after it, before `done` is called: only `done` may hold the tracker.
    ///
    /// While one is running, even stuck, another call does nothing and returns
    /// false: `started` is not called and no thread is added.
    pub fn start(
        self: &Arc<Self>,
        started: impl FnOnce(),
        read: impl FnOnce() -> Vec<Scan> + Send + 'static,
        done: impl FnOnce(Vec<Detected>) + Send + 'static,
    ) -> bool {
        if self.0.swap(true, Ordering::AcqRel) {
            return false;
        }
        started();
        let own = Arc::clone(self);
        thread::spawn(move || {
            done(read().iter().map(Detected::from_scan).collect());
            own.0.store(false, Ordering::Release);
        });
        true
    }
}

/// Tries again until `start` could, once the detection that runs is over. It
/// is for the data `asked_for` only: gives up as soon as `wanted` answers
/// something else, because that data was replaced or erased, or was looked at.
pub fn once_free(asked_for: u64, wanted: impl Fn() -> Option<u64>, start: impl Fn(u64) -> bool) {
    for _ in 0..TRIES {
        if wanted() != Some(asked_for) || start(asked_for) {
            return;
        }
        thread::sleep(BETWEEN_TRIES);
    }
}
