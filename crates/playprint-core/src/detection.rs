//! Runs one detection at a time, on a thread of its own.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use crate::sources::Scan;
use crate::tracker::Detected;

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
