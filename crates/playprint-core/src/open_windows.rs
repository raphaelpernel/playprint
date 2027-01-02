//! The windows open right now, only when the player asks for them.
//!
//! The list goes to the screen and nowhere else: it is not stored nor logged.
//! Titles are read here only, so that the player can tell two games apart.

use std::ffi::c_void;
use std::path::PathBuf;

use serde::Serialize;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GWL_EXSTYLE, GetWindow, GetWindowLongPtrW, GetWindowTextW,
    GetWindowThreadProcessId, IsWindowVisible, WS_EX_TOOLWINDOW,
};
use windows::core::BOOL;

use crate::observe::Foreground;
use crate::path::{is_inside, normalize};
use crate::rules::{is_helper, launcher_of};
use crate::windows::identify;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenWindow {
    pub title: String,
    pub path: String,
    /// A store, a launcher or a helper: probably not the game.
    pub helper: bool,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenWindows {
    pub windows: Vec<OpenWindow>,
    /// Windows whose program could not be identified, such as a protected game.
    pub refused: usize,
}

/// One entry per program, the front window first.
pub fn list() -> OpenWindows {
    let mut found: Vec<HWND> = Vec::new();
    // SAFETY: `found` outlives the call, and `collect` is its only user.
    let _ = unsafe { EnumWindows(Some(collect), LPARAM(&raw mut found as isize)) };

    let system = std::env::var_os("SystemRoot").map(|root| normalize(&root.to_string_lossy()));
    let mut list = OpenWindows::default();
    let mut seen = Vec::new();
    for window in found {
        let mut pid = 0;
        // SAFETY: `pid` outlives the call. A window destroyed meanwhile gives 0.
        unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
        let title = title(window);
        if pid == 0 || pid == std::process::id() || title.is_empty() {
            continue;
        }
        let path = match identify(pid) {
            Foreground::Process { path, .. } => path,
            Foreground::Denied => {
                list.refused += 1;
                continue;
            }
            Foreground::None => continue,
        };
        let key = normalize(&path);
        if seen.contains(&key) || is_left_out(&key, system.as_deref()) {
            continue;
        }
        list.windows.push(OpenWindow {
            title,
            helper: is_helper(&path),
            path,
        });
        seen.push(key);
    }
    list
}

/// Never offered: this app, Windows' own programs and those of the launchers.
fn is_left_out(key: &str, system: Option<&str>) -> bool {
    is_playprint(key)
        || launcher_of(&[key]).is_some()
        || system.is_some_and(|root| is_inside(key, root))
}

/// This app under any of its identities, and the program that draws its page.
fn is_playprint(key: &str) -> bool {
    let own = std::env::current_exe().map(|path: PathBuf| normalize(&path.to_string_lossy()));
    let file = key.rsplit('\\').next().unwrap_or_default();
    own.is_ok_and(|own| own == key)
        || [
            "playprint.exe",
            "playprint-dev.exe",
            "playprint-test.exe",
            "msedgewebview2.exe",
        ]
        .contains(&file)
}

/// What the player would call a window: visible, on its own, in the task bar.
extern "system" fn collect(window: HWND, list: LPARAM) -> BOOL {
    // SAFETY: plain questions about a window; `cloaked` outlives its call.
    let shown = unsafe {
        let mut cloaked = 0u32;
        let size = size_of_val(&cloaked) as u32;
        let target = (&raw mut cloaked).cast::<c_void>();
        // On failure it stays 0, and the window is shown rather than hidden.
        let _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, target, size);
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32;
        let owned = GetWindow(window, GW_OWNER).is_ok_and(|owner| !owner.is_invalid());
        IsWindowVisible(window).as_bool()
            && cloaked == 0
            && style & WS_EX_TOOLWINDOW.0 == 0
            && !owned
    };
    if shown {
        // SAFETY: `list` made this pointer from a vector that is still there.
        unsafe { (*(list.0 as *mut Vec<HWND>)).push(window) };
    }
    true.into()
}

fn title(window: HWND) -> String {
    let mut buffer = [0u16; 256];
    // SAFETY: Windows writes at most the length of the buffer. For another
    // process, it answers without waiting for it.
    let length = unsafe { GetWindowTextW(window, &mut buffer) };
    String::from_utf16_lossy(&buffer[..length.max(0) as usize])
        .trim()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playprint_is_recognised_under_every_name() {
        let own = std::env::current_exe().unwrap();
        assert!(is_playprint(&normalize(&own.to_string_lossy())));
        assert!(is_playprint(r"c:\apps\playprint\playprint.exe"));
        assert!(!is_playprint(r"c:\jeux\playprint-test-window.exe"));
    }

    #[test]
    fn a_launcher_is_not_offered_but_a_game_in_its_folder_is() {
        let offered = |key: &str| !is_left_out(key, Some(r"c:\windows"));
        assert!(!offered(r"c:\x\battle.net\battle.net.exe"));
        assert!(!offered(r"c:\x\steam\bin\cef\steamwebhelper.exe"));
        assert!(!offered(r"c:\windows\notepad.exe"));
        assert!(offered(r"c:\x\steam\steamapps\common\lune\lune.exe"));
        // Marked as probably not the game, but still offered.
        assert!(offered(r"c:\lune\launcher.exe"));
    }

    #[test]
    fn system_programs_and_doubles_are_left_out() {
        let list = list();
        let system = normalize(&std::env::var("SystemRoot").unwrap());
        let mut keys: Vec<_> = list.windows.iter().map(|w| normalize(&w.path)).collect();
        assert!(keys.iter().all(|key| !is_inside(key, &system)));
        assert!(list.windows.iter().all(|window| !window.title.is_empty()));
        let count = keys.len();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), count);
    }
}
