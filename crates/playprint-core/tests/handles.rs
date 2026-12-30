//! Alone in its own process: the handle count covers the whole process.
#![cfg(windows)]

use playprint_core::observe::{Observer, ProcessId};
use playprint_core::open_windows;
use playprint_core::windows::WindowsObserver;
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessHandleCount};

#[test]
fn every_handle_is_closed() {
    let count = || {
        let mut count = 0;
        // SAFETY: the pseudo handle is always valid.
        unsafe { GetProcessHandleCount(GetCurrentProcess(), &mut count) }.unwrap();
        count
    };
    let own = ProcessId {
        pid: std::process::id(),
        created: 0,
    };
    let mut observer = WindowsObserver;
    let mut observe = || {
        observer.foreground();
        observer.session_locked();
        open_windows::list();
        assert!(!observer.is_running(own));
    };
    observe();
    let before = count();
    (0..200).for_each(|_| observe());
    assert!(count() <= before + 5, "{before} then {}", count());
}
