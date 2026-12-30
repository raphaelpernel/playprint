//! Playprint's tracking core. It knows nothing about the window or the web page.

pub mod observe;
pub mod path;
#[cfg(windows)]
pub mod windows;
