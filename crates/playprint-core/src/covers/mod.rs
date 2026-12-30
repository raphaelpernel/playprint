//! The covers of the games, found, checked and kept on this PC.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

mod local;
mod online;
mod picture;
#[cfg(windows)]
mod winhttp;

pub use local::Caches;
pub use online::{Failed, Reply, Transport};
#[cfg(windows)]
pub use winhttp::WinHttp;

/// The cover, or the optional wide image of a Steam game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Cover,
    Wide,
}

/// Stops the calls that share it, when the app closes.
#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}
