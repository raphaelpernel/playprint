//! Playprint's tracking core. It knows nothing about the window or the web page.

pub mod chosen;
pub mod covers;
pub mod detection;
pub mod engine;
pub mod history;
pub mod observe;
#[cfg(windows)]
pub mod open_windows;
pub mod path;
#[cfg(windows)]
mod registry;
pub mod report;
pub mod rules;
pub mod share;
pub mod sources;
pub mod stats;
pub mod store;
pub mod tracker;
pub mod vault;
mod waiting;
#[cfg(windows)]
pub mod windows;
#[cfg(windows)]
pub mod windows_events;
