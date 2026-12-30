//! Playprint's tracking core. It knows nothing about the window or the web page.

pub mod engine;
pub mod observe;
pub mod path;
pub mod report;
pub mod rules;
pub mod store;
pub mod tracker;
#[cfg(windows)]
pub mod windows;
#[cfg(windows)]
pub mod windows_events;
