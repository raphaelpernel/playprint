//! The snap layouts of Windows 11 on a maximise button drawn by the page.
//!
//! Windows opens them over whatever answers `HTMAXBUTTON` when it asks what is
//! under the mouse, which a page cannot do. A child window that draws nothing
//! covers the button and answers it. It then receives the mouse in place of
//! the page: it reports the hover and does the click itself. The button of the
//! page stays there for the keyboard and for assistive tools.

use std::ffi::c_void;
use std::mem::size_of;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, w};

const CLASS: PCWSTR = w!("PlayprintMaximizeZone");
/// The window Tauri puts along the top edge for resizing. It stays above.
const EDGES: PCWSTR = w!("TAURI_DRAG_RESIZE_BORDERS");

/// Of one button of the window bar, in `src/styles/shell.css`, in logical
/// pixels. The maximise button is the second one from the right.
const BUTTON_WIDTH: i32 = 46;
const BUTTON_HEIGHT: i32 = 34;

/// The handle, as a number so that it can be kept in the app's state.
pub struct MaximizeZone(isize);

struct Zone {
    on_hover: Box<dyn Fn(bool)>,
    hovered: bool,
    pressed: bool,
}

impl MaximizeZone {
    /// Call it on the thread of the window `parent`, which owns the zone.
    pub fn create(parent: *mut c_void, on_hover: impl Fn(bool) + 'static) -> Result<Self> {
        let parent = HWND(parent);
        let zone = Box::into_raw(Box::new(Zone {
            on_hover: Box::new(on_hover),
            hovered: false,
            pressed: false,
        }));
        unsafe {
            let instance = HINSTANCE(GetModuleHandleW(None)?.0);
            // Fails the second time, when the class is already there.
            RegisterClassExW(&WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(on_message),
                hInstance: instance,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                lpszClassName: CLASS,
                ..Default::default()
            });
            // From here, WM_NCDESTROY frees the zone, even if this call fails.
            let window = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                CLASS,
                PCWSTR::null(),
                WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS,
                0,
                0,
                0,
                0,
                Some(parent),
                None,
                Some(instance),
                Some(zone.cast()),
            )?;
            // Above the page, under the edge that resizes.
            let edges = FindWindowExW(Some(parent), None, EDGES, None).ok();
            SetWindowPos(
                window,
                Some(edges.unwrap_or(HWND_TOP)),
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
            )?;
            let zone = Self(window.0 as isize);
            zone.place();
            Ok(zone)
        }
    }

    /// Back over the button, after any change of size or scale.
    pub fn place(&self) {
        let window = HWND(self.0 as *mut c_void);
        unsafe {
            let mut client = RECT::default();
            if let Ok(parent) = GetParent(window)
                && GetClientRect(parent, &mut client).is_ok()
            {
                let dpi = GetDpiForWindow(parent);
                let area = button(client.right, dpi);
                let _ = SetWindowPos(
                    window,
                    None,
                    area.left,
                    area.top,
                    area.right - area.left,
                    area.bottom - area.top,
                    SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER,
                );
            }
        }
    }
}

fn button(width: i32, dpi: u32) -> RECT {
    let scaled = |logical: i32| (logical * dpi as i32 + 48) / 96;
    RECT {
        left: width - scaled(2 * BUTTON_WIDTH),
        top: 0,
        right: width - scaled(BUTTON_WIDTH),
        bottom: scaled(BUTTON_HEIGHT),
    }
}

unsafe extern "system" fn on_message(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        if message == WM_NCCREATE {
            let creation = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(window, GWLP_USERDATA, creation.lpCreateParams as isize);
        }
        let data = GetWindowLongPtrW(window, GWLP_USERDATA) as *mut Zone;
        if data.is_null() {
            return DefWindowProcW(window, message, wparam, lparam);
        }
        match message {
            WM_NCHITTEST => return LRESULT(HTMAXBUTTON as isize),
            WM_NCMOUSEMOVE => {
                if !(*data).hovered {
                    let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE | TME_NONCLIENT,
                        hwndTrack: window,
                        dwHoverTime: 0,
                    });
                    hover(data, true);
                }
                return LRESULT(0);
            }
            WM_NCMOUSELEAVE | WM_MOUSELEAVE => {
                (*data).pressed = false;
                hover(data, false);
                return LRESULT(0);
            }
            // Left to Windows, this would start its own old button.
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK => {
                (*data).pressed = true;
                return LRESULT(0);
            }
            WM_NCLBUTTONUP => {
                if std::mem::take(&mut (*data).pressed)
                    && let Ok(parent) = GetParent(window)
                {
                    let command = if IsZoomed(parent).as_bool() {
                        SC_RESTORE
                    } else {
                        SC_MAXIMIZE
                    };
                    let _ = PostMessageW(
                        Some(parent),
                        WM_SYSCOMMAND,
                        WPARAM(command as usize),
                        LPARAM(0),
                    );
                }
                return LRESULT(0);
            }
            WM_NCDESTROY => {
                SetWindowLongPtrW(window, GWLP_USERDATA, 0);
                drop(Box::from_raw(data));
            }
            _ => {}
        }
        DefWindowProcW(window, message, wparam, lparam)
    }
}

unsafe fn hover(data: *mut Zone, hovered: bool) {
    unsafe {
        if (*data).hovered != hovered {
            (*data).hovered = hovered;
            ((*data).on_hover)(hovered);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    #[test]
    fn the_zone_covers_the_second_button_at_any_scale() {
        let area = |width, dpi| {
            let area = button(width, dpi);
            (area.left, area.top, area.right, area.bottom)
        };
        assert_eq!(area(1280, 96), (1188, 0, 1234, 34));
        assert_eq!(area(1920, 144), (1782, 0, 1851, 51));
    }

    /// With a window that is never shown.
    #[test]
    fn the_zone_answers_as_a_maximize_button_and_tells_the_hover() {
        unsafe {
            let parent = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                PCWSTR::null(),
                WS_POPUP,
                0,
                0,
                1280,
                800,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            let hovers = Rc::new(RefCell::new(Vec::new()));
            let seen = hovers.clone();
            let zone =
                MaximizeZone::create(parent.0, move |on| seen.borrow_mut().push(on)).unwrap();
            let window = HWND(zone.0 as *mut c_void);
            let send = |message| SendMessageW(window, message, None, None).0;
            assert_eq!(send(WM_NCHITTEST), HTMAXBUTTON as isize);

            for message in [WM_NCMOUSEMOVE, WM_NCMOUSEMOVE, WM_NCMOUSELEAVE] {
                send(message);
            }
            assert_eq!(*hovers.borrow(), [true, false]);

            let left = || {
                let mut area = RECT::default();
                GetWindowRect(window, &mut area).unwrap();
                area.left
            };
            let before = left();
            SetWindowPos(parent, None, 0, 0, 1380, 800, SWP_NOACTIVATE | SWP_NOMOVE).unwrap();
            zone.place();
            assert_eq!(left() - before, 100);

            // The release alone, pressed elsewhere, does nothing.
            let mut posted = MSG::default();
            send(WM_NCLBUTTONUP);
            let waiting = |posted: &mut MSG| {
                PeekMessageW(
                    posted,
                    Some(parent),
                    WM_SYSCOMMAND,
                    WM_SYSCOMMAND,
                    PM_REMOVE,
                )
                .as_bool()
            };
            assert!(!waiting(&mut posted));
            send(WM_NCLBUTTONDOWN);
            send(WM_NCLBUTTONUP);
            assert!(waiting(&mut posted));
            assert_eq!(posted.wParam.0, SC_MAXIMIZE as usize);
            DestroyWindow(parent).unwrap();
        }
    }
}
