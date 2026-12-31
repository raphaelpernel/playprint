//! A replacement of all the data (restore, erasure, recovery) is exclusive.
//!
//! Everything that writes in the database or among the pictures is inside the
//! gate while it does. A replacement closes it before its first step, waits for
//! those inside, and opens it once the new data is in place: a write is either
//! before all of it, so in the safety copy, or after all of it.
//!
//! What is slow (a drive the player chose, a store's cache, a server, a dialog)
//! stays outside, always: it may never answer, and cannot be stopped. Its
//! result enters after, and only if the data is still the same
//! (`Tracking::same`).
//!
//! Lock order, for the whole app. Each may be taken while holding those before
//! it, never the other way round:
//!
//! 1. `Data::checked`, one action on the data at a time. Only ever tried.
//! 2. The turns of `Images`, saving then copying: an update takes both before it
//!    closes the gate. Whoever has one enters nothing.
//! 3. This gate. Never entered twice by one thread, nor while holding what
//!    follows: a replacement would wait for it, and it for the replacement.
//! 4. `Gallery::showing`, while pictures and their rows change together.
//! 5. `Covers::writing`. No lock is held while a cover is looked for.
//! 6. The tracker.
//! 7. `Gallery::cancel`, `rows` and `asked`, for one line each.
//! 8. `Updates::state`, never held while something else is asked.
//!
//! The thread of the window and the tracking thread never enter: they would
//! wait for a whole replacement. The plan lists what they write, and why it is
//! safe.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};

#[derive(Default)]
struct State {
    is_closed: bool,
    inside: usize,
    /// At the gate.
    waiting: usize,
}

#[derive(Default)]
pub struct Gate {
    state: Mutex<State>,
    changed: Condvar,
}

/// Something is being written: the data cannot be replaced.
pub struct Inside<'a>(&'a Gate);

/// The data is being replaced: nothing else writes.
pub struct Closed<'a>(&'a Gate);

impl Gate {
    /// For what already did its slow part: waits for the end of a replacement.
    /// The data may then be another one.
    pub fn enter(&self) -> Inside<'_> {
        let mut state = self.state();
        state.waiting += 1;
        state = self.wait_while(state, |state| state.is_closed);
        state.waiting -= 1;
        state.inside += 1;
        Inside(self)
    }

    /// For what starts now: `None` during a replacement.
    pub fn try_enter(&self) -> Option<Inside<'_>> {
        let mut state = self.state();
        if state.is_closed {
            return None;
        }
        state.inside += 1;
        Some(Inside(self))
    }

    /// Nobody enters any more, then `stop` tells those who work outside that it
    /// is useless, then waits for the last one to leave. Those inside only write
    /// in Playprint's folder or in Windows' startup list, so it is short.
    pub fn close(&self, stop: impl FnOnce()) -> Closed<'_> {
        let mut state = self.wait_while(self.state(), |state| state.is_closed);
        state.is_closed = true;
        drop(state);
        // Opens it again, whatever happens from here.
        let closed = Closed(self);
        stop();
        drop(self.wait_while(self.state(), |state| state.inside > 0));
        closed
    }

    fn wait_while<'a>(
        &self,
        state: MutexGuard<'a, State>,
        wait: impl Fn(&State) -> bool,
    ) -> MutexGuard<'a, State> {
        self.changed
            .wait_while(state, |state| wait(state))
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// How many are at the closed gate, for a test to force an order.
    #[cfg(test)]
    pub fn waiting(&self) -> usize {
        self.state().waiting
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Inside<'_> {
    fn drop(&mut self) {
        self.0.state().inside -= 1;
        self.0.changed.notify_all();
    }
}

impl Drop for Closed<'_> {
    fn drop(&mut self) {
        self.0.state().is_closed = false;
        self.0.changed.notify_all();
    }
}
