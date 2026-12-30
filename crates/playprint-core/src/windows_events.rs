//! Lock and sleep, as Windows announces them.
//!
//! The events come to a hidden window. It is an ordinary top-level window,
//! because message-only windows do not receive broadcasts.

use std::cell::OnceCell;

use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::RegisterSuspendResumeNotification;
use windows::Win32::System::RemoteDesktop::{
    NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DEVICE_NOTIFY_WINDOW_HANDLE, DefWindowProcW, DispatchMessageW, GetMessageW,
    KillTimer, MSG, PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMESUSPEND, PBT_APMSUSPEND, RegisterClassW,
    SetTimer, WINDOW_EX_STYLE, WINDOW_STYLE, WM_POWERBROADCAST, WM_TIMER, WM_WTSSESSION_CHANGE,
    WNDCLASSW, WTS_SESSION_LOCK, WTS_SESSION_UNLOCK,
};
use windows::core::{PCWSTR, Result, w};

use crate::observe::SystemEvent;

/// Name by which the validation script finds the window.
const CLASS: PCWSTR = w!("PlayprintSystemEvents");
const RETRY_TIMER: usize = 1;
const RETRY_EVERY_MS: u32 = 5_000;

type Sink = Box<dyn Fn(SystemEvent)>;

thread_local! {
    static SINK: OnceCell<Sink> = const { OnceCell::new() };
}

/// Calls `sink` for every event, on this thread, which it never gives back
/// unless the window cannot be created. The sink runs before Windows goes on,
/// so that a session is saved before the PC sleeps.
pub fn listen(sink: impl Fn(SystemEvent) + 'static) -> Result<()> {
    SINK.with(|cell| {
        // Only the first sink of a thread is kept, and a thread listens once.
        let _ = cell.set(Box::new(sink));
    });
    // SAFETY: a standard message loop; every pointer outlives its call.
    unsafe {
        let instance = GetModuleHandleW(None)?.into();
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: instance,
            lpszClassName: CLASS,
            ..Default::default()
        });
        let window = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            CLASS,
            PCWSTR::null(),
            WINDOW_STYLE::default(),
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )?;
        // PCs with modern standby only tell windows that asked. If this fails,
        // the broadcast and the abnormal gap rule remain.
        let _ = RegisterSuspendResumeNotification(HANDLE(window.0), DEVICE_NOTIFY_WINDOW_HANDLE);
        if !follow_session(window) {
            SetTimer(Some(window), RETRY_TIMER, RETRY_EVERY_MS, None);
        }
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            DispatchMessageW(&message);
        }
    }
    Ok(())
}

/// Fails when Windows has just started and is not ready yet.
fn follow_session(window: HWND) -> bool {
    // SAFETY: the window belongs to this thread.
    unsafe { WTSRegisterSessionNotification(window, NOTIFY_FOR_THIS_SESSION) }.is_ok()
}

fn event_of(message: u32, detail: u32) -> Option<SystemEvent> {
    match (message, detail) {
        (WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK) => Some(SystemEvent::Locked),
        (WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK) => Some(SystemEvent::Unlocked),
        (WM_POWERBROADCAST, PBT_APMSUSPEND) => Some(SystemEvent::Suspending),
        (WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND) => {
            Some(SystemEvent::Resumed)
        }
        _ => None,
    }
}

extern "system" fn on_message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if let Some(event) = event_of(message, w.0 as u32) {
        SINK.with(|cell| {
            if let Some(sink) = cell.get() {
                sink(event);
            }
        });
    }
    if message == WM_TIMER && w.0 == RETRY_TIMER && follow_session(window) {
        // SAFETY: the timer belongs to this window.
        let _ = unsafe { KillTimer(Some(window), RETRY_TIMER) };
    }
    // SAFETY: called by Windows with a valid window.
    unsafe { DefWindowProcW(window, message, w, l) }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::thread;
    use std::time::{Duration, Instant};

    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowExW, GetWindowThreadProcessId, SendMessageW, WM_NULL,
    };

    use super::*;

    /// This process's own window, never the one of a running Playprint.
    fn own_window() -> HWND {
        let limit = Instant::now() + Duration::from_secs(10);
        while Instant::now() < limit {
            let mut after = None;
            // SAFETY: plain values; the loop ends when no window is left.
            while let Ok(window) = unsafe { FindWindowExW(None, after, CLASS, None) } {
                let mut pid = 0;
                // SAFETY: `pid` outlives the call.
                unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
                if pid == std::process::id() {
                    return window;
                }
                after = Some(window);
            }
            thread::sleep(Duration::from_millis(20));
        }
        panic!("the hidden window did not appear");
    }

    #[test]
    fn the_hidden_window_hands_over_lock_and_sleep() {
        let (sender, events) = mpsc::channel();
        thread::spawn(move || listen(move |event| sender.send(event).unwrap()).unwrap());
        let window = own_window();
        for (message, detail) in [
            (WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK),
            (WM_NULL, WTS_SESSION_LOCK),
            (WM_WTSSESSION_CHANGE, 1), // console connected
            (WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK),
            (WM_POWERBROADCAST, PBT_APMSUSPEND),
            (WM_POWERBROADCAST, 10), // battery status
            (WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC),
            (WM_POWERBROADCAST, PBT_APMRESUMESUSPEND),
        ] {
            // SAFETY: the window belongs to this process; no pointer is sent.
            unsafe { SendMessageW(window, message, Some(WPARAM(detail as usize)), None) };
        }
        // `SendMessageW` returns once the sink has run.
        assert_eq!(
            events.try_iter().collect::<Vec<_>>(),
            [
                SystemEvent::Locked,
                SystemEvent::Unlocked,
                SystemEvent::Suspending,
                SystemEvent::Resumed,
                SystemEvent::Resumed,
            ]
        );
    }
}
