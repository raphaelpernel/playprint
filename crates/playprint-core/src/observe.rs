//! What the tracker needs from the outside world, so tests can simulate it.

use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// One instant, read on both clocks. Durations only ever use `mono_ms`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    pub mono_ms: u64,
    pub utc_ms: i64,
}

pub trait Clock: Send {
    fn now(&self) -> Moment;
}

pub struct SystemClock {
    origin: Instant,
}

impl SystemClock {
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
        }
    }
}

impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for SystemClock {
    fn now(&self) -> Moment {
        let utc_ms = match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(after) => after.as_millis() as i64,
            Err(before) => -(before.duration().as_millis() as i64),
        };
        Moment {
            mono_ms: self.origin.elapsed().as_millis() as u64,
            utc_ms,
        }
    }
}

/// Windows reuses process ids, so the creation time is part of the identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessId {
    pub pid: u32,
    pub created: u64,
}

pub enum Foreground {
    /// No foreground window, or its process ended while being read.
    None,
    /// Windows refused to identify the process.
    Denied,
    Process {
        id: ProcessId,
        path: String,
    },
}

pub trait Observer: Send {
    fn foreground(&mut self) -> Foreground;
    fn is_running(&mut self, id: ProcessId) -> bool;
    /// Whether the player's session is locked right now, if Windows can tell.
    fn session_locked(&mut self) -> Option<bool>;
    /// The file of every program that runs, but those Windows hides. Only for a
    /// question that the observations cannot answer: see `Tracker::open_game`.
    /// `None` if Windows does not say which programs run.
    fn programs(&mut self) -> Option<Vec<String>>;
}

/// What Windows announces about the PC. The same event may come twice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemEvent {
    Locked,
    Unlocked,
    Suspending,
    Resumed,
}
