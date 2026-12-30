//! A plain window that stands for a game during the real Windows validation.
//! It reads nothing, writes nothing, and closes itself after ten minutes.
//! With `--refuse`, it stands for a protected game that Windows will not identify.
#![windows_subsystem = "windows"]

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{COLOR_WINDOW, HBRUSH};
use windows::Win32::Security::Authorization::{SE_KERNEL_OBJECT, SetSecurityInfo};
use windows::Win32::Security::{ACL, ACL_REVISION, DACL_SECURITY_INFORMATION, InitializeAcl};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentProcess;
use windows::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, MSG,
    PostQuitMessage, RegisterClassW, SetTimer, WINDOW_EX_STYLE, WM_DESTROY, WM_TIMER, WNDCLASSW,
    WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};
use windows::core::{Result, w};

const LIFETIME_MS: u32 = 600_000;

fn main() -> Result<()> {
    if std::env::args().any(|argument| argument == "--refuse") {
        refuse_access()?;
    }
    let class = w!("PlayprintTestWindow");
    // SAFETY: a standard message loop; every pointer outlives its call.
    unsafe {
        let instance = GetModuleHandleW(None)?.into();
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: instance,
            lpszClassName: class,
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as *mut _),
            ..Default::default()
        });
        let window = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            w!("Fenêtre de test Playprint"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            480,
            200,
            None,
            None,
            Some(instance),
            None,
        )?;
        SetTimer(Some(window), 1, LIFETIME_MS, None);
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            DispatchMessageW(&message);
        }
    }
    Ok(())
}

/// An empty access list on this process only: nobody may open it any more.
/// It can still be closed through its window.
fn refuse_access() -> Result<()> {
    let mut nobody = ACL::default();
    // SAFETY: an empty list is only its header, and outlives both calls.
    unsafe {
        InitializeAcl(&mut nobody, size_of::<ACL>() as u32, ACL_REVISION)?;
        SetSecurityInfo(
            GetCurrentProcess(),
            SE_KERNEL_OBJECT,
            DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(&nobody),
            None,
        )
        .ok()
    }
}

extern "system" fn on_message(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: called by Windows with a valid window.
    unsafe {
        match message {
            WM_DESTROY | WM_TIMER => PostQuitMessage(0),
            _ => return DefWindowProcW(window, message, w, l),
        }
    }
    LRESULT(0)
}
