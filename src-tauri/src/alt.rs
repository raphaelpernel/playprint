//! Alt pressed alone, or F10, does nothing.
//!
//! When the window itself has the keyboard, as it does for a moment when it
//! opens, Windows then goes to the menu of the window. It has none to show: it
//! waits for the next key in silence, and the page no longer gets any answer.
//! Alt+Space still opens the menu that moves and closes the window.

use std::ffi::c_void;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{SC_KEYMENU, WM_SYSCOMMAND};
use windows::core::{Error, Result};

/// Call it on the thread of the window.
pub fn ignore_alone(window: *mut c_void) -> Result<()> {
    // SAFETY: Windows refuses a window that is gone or that belongs to another
    // thread, and forgets the function with the window.
    unsafe { SetWindowSubclass(HWND(window), Some(on_message), 1, 0) }
        .ok()
        .map_err(|_| Error::from_thread())
}

fn is_alone(message: u32, wparam: WPARAM, lparam: LPARAM) -> bool {
    // Windows uses the last four bits for itself. The other value is the letter
    // pressed with Alt.
    message == WM_SYSCOMMAND && wparam.0 & 0xFFF0 == SC_KEYMENU as usize && lparam.0 == 0
}

unsafe extern "system" fn on_message(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if is_alone(message, wparam, lparam) {
        return LRESULT(0);
    }
    // SAFETY: the values Windows just gave, unchanged.
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::{PCWSTR, w};

    use super::*;

    thread_local!(static REACHED: RefCell<Vec<(usize, isize)>> = const { RefCell::new(Vec::new()) });

    /// Stands for Tauri's own window, which leaves these commands to Windows.
    unsafe extern "system" fn window_of_tauri(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if message == WM_SYSCOMMAND {
            REACHED.with_borrow_mut(|reached| reached.push((wparam.0, lparam.0)));
            return LRESULT(0);
        }
        unsafe { DefWindowProcW(window, message, wparam, lparam) }
    }

    /// With a window that is never shown.
    #[test]
    fn only_alt_alone_is_ignored() {
        unsafe {
            let class = w!("PlayprintAltTest");
            RegisterClassExW(&WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(window_of_tauri),
                lpszClassName: class,
                ..Default::default()
            });
            let window = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                class,
                PCWSTR::null(),
                WS_POPUP,
                0,
                0,
                100,
                100,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            let send = |command: u32, key: isize| {
                let (command, key) = (WPARAM(command as usize), LPARAM(key));
                SendMessageW(window, WM_SYSCOMMAND, Some(command), Some(key));
                REACHED.take()
            };
            let alt = SC_KEYMENU as usize;
            assert_eq!(send(SC_KEYMENU, 0), [(alt, 0)]);

            ignore_alone(window.0).unwrap();
            assert_eq!(send(SC_KEYMENU, 0), []);
            // Alt+Space, then the commands of the window bar.
            let space = b' ' as isize;
            assert_eq!(send(SC_KEYMENU, space), [(alt, space)]);
            for command in [SC_MAXIMIZE, SC_MINIMIZE, SC_CLOSE] {
                assert_eq!(send(command, 0), [(command as usize, 0)]);
            }
            DestroyWindow(window).unwrap();
        }
    }
}
