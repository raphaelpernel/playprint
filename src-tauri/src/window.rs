//! The only window. Closing it hides it; tracking does not depend on it.

use std::sync::atomic::{AtomicBool, Ordering};

use playprint_core::store::Theme;
use playprint_core::tracker::SessionNow;
use tauri::webview::Color;
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalRect, WebviewWindow,
    WebviewWindowBuilder, Window,
};

use crate::alt;
use crate::covers;
use crate::snap::MaximizeZone;
use crate::tracking::Tracking;

const LABEL: &str = "main";
const CHANGED: &str = "overview-changed";
const MAXIMIZE_HOVERED: &str = "maximize-hovered";
const SESSION_TIME: &str = "session-time";
const COVERS_CHANGED: &str = "covers-changed";
const UPDATE_CHANGED: &str = "update-changed";
const CLOSING_CHANGED: &str = "closing-changed";

/// `--canvas` in `src/styles/tokens.css`: what is seen before the page.
const LIGHT: Color = Color(0xF7, 0xF9, 0xFD, 0xFF);
const DARK: Color = Color(0x09, 0x0B, 0x11, 0xFF);

/// Lets the other threads leave the page alone while nobody can see it.
struct Shown {
    open: AtomicBool,
    minimized: AtomicBool,
}

/// Creates the window hidden, so that it is only ever seen with its theme and
/// entirely on the screen. `stays_hidden` when Windows started Playprint: the
/// window then waits for the player, and takes the focus from nobody.
pub fn prepare(app: &AppHandle, stays_hidden: bool) -> tauri::Result<()> {
    app.manage(Shown {
        open: AtomicBool::new(!stays_hidden),
        minimized: AtomicBool::new(false),
    });
    let Some(config) = app.config().app.windows.first() else {
        return Ok(());
    };
    // Without readable data, the window that says so follows Windows.
    let theme = app.state::<Tracking>().with(|tracker| tracker.theme());
    let window = WebviewWindowBuilder::from_config(app, config)?
        .title(product_name(app))
        .focused(!stays_hidden)
        .theme(forced(theme.ok().and_then(Result::ok).unwrap_or_default()))
        .build()?;
    window.set_background_color(Some(background(window.theme()?)))?;
    let wanted = Sizes {
        size: (config.width, config.height),
        min: (
            config.min_width.unwrap_or_default(),
            config.min_height.unwrap_or_default(),
        ),
    };
    fit_on_screen(&window, wanted)?;
    // Without it Playprint still works, only Alt can hold the page.
    if let Err(error) = alt::ignore_alone(window.hwnd()?.0) {
        eprintln!("Alt alone is not ignored ({:#010x})", error.code().0);
    }

    let page = app.clone();
    match MaximizeZone::create(window.hwnd()?.0, move |hovered| {
        let _ = page.emit(MAXIMIZE_HOVERED, hovered);
    }) {
        Ok(zone) => {
            app.manage(zone);
        }
        // The button of the page still works, only without the snap layouts.
        Err(error) => eprintln!("No snap layouts ({:#010x})", error.code().0),
    }
    if stays_hidden {
        return Ok(());
    }
    window.show()
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Sizes {
    size: (f64, f64),
    min: (f64, f64),
}

/// Cuts the sizes down to the free area of the screen, all in logical pixels.
fn fit(wanted: Sizes, free: (f64, f64)) -> Sizes {
    let cut = |(width, height): (f64, f64)| (width.min(free.0), height.min(free.1));
    Sizes {
        size: cut(wanted.size),
        min: cut(wanted.min),
    }
}

fn fit_on_screen(window: &WebviewWindow, wanted: Sizes) -> tauri::Result<()> {
    let Some(monitor) = window.primary_monitor()? else {
        return Ok(());
    };
    let free = monitor.work_area();
    let scale = monitor.scale_factor();
    let sizes = fit(
        wanted,
        (
            f64::from(free.size.width) / scale,
            f64::from(free.size.height) / scale,
        ),
    );
    window.set_min_size(Some(LogicalSize::new(sizes.min.0, sizes.min.1)))?;
    window.set_size(LogicalSize::new(sizes.size.0, sizes.size.1))?;
    let size = window.inner_size()?;
    let (outer, inner) = (window.outer_position()?, window.inner_position()?);
    let centered = center(free, (size.width, size.height));
    // Invisible borders are part of the window: what is centred is what shows.
    window.set_position(PhysicalPosition::new(
        centered.0 - (inner.x - outer.x),
        centered.1 - (inner.y - outer.y),
    ))
}

fn center(free: &PhysicalRect<i32, u32>, size: (u32, u32)) -> (i32, i32) {
    let middle = |start: i32, room: u32, size: u32| start + (room as i32 - size as i32).max(0) / 2;
    (
        middle(free.position.x, free.size.width, size.0),
        middle(free.position.y, free.size.height, size.1),
    )
}

/// WebView2 passes the theme of the window on to `prefers-color-scheme`.
pub fn set_theme(app: &AppHandle, theme: Theme) {
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.set_theme(forced(theme));
    }
}

fn forced(theme: Theme) -> Option<tauri::Theme> {
    match theme {
        Theme::System => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    }
}

/// Seen for a moment when the window grows faster than the page draws.
pub fn paint_background(window: &Window, theme: tauri::Theme) {
    if let Some(window) = window.get_webview_window(LABEL) {
        let _ = window.set_background_color(Some(background(theme)));
    }
}

fn background(theme: tauri::Theme) -> Color {
    match theme {
        tauri::Theme::Dark => DARK,
        _ => LIGHT,
    }
}

pub fn place_maximize(window: &Window) {
    if let Some(zone) = window.try_state::<MaximizeZone>() {
        zone.place();
    }
}

pub fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        // Best effort: Windows may refuse the focus, the window is still shown.
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
        let shown = app.state::<Shown>();
        shown.open.store(true, Ordering::Relaxed);
        shown.minimized.store(false, Ordering::Relaxed);
        seen_again(app);
    }
}

pub fn hide(window: &Window) {
    if window.hide().is_ok() {
        window.state::<Shown>().open.store(false, Ordering::Relaxed);
    }
}

/// Called when the size or the focus changes, which is how Windows tells that
/// the window goes to the taskbar and comes back.
pub fn check_minimized(window: &Window) {
    let Some(shown) = window.try_state::<Shown>() else {
        return;
    };
    let minimized = window.is_minimized().unwrap_or(false);
    let before = shown.minimized.swap(minimized, Ordering::Relaxed);
    if before && !minimized {
        seen_again(window.app_handle());
    }
}

fn seen_again(app: &AppHandle) {
    notify(app);
    covers::wake(app);
}

/// Whether the player can see the page: neither hidden nor in the taskbar.
pub fn is_seen(app: &AppHandle) -> bool {
    let shown = app.state::<Shown>();
    shown.open.load(Ordering::Relaxed) && !shown.minimized.load(Ordering::Relaxed)
}

/// Tells the page to read the overview again, if someone can see it.
pub fn notify(app: &AppHandle) {
    if is_seen(app) {
        let _ = app.emit(CHANGED, ());
    }
}

pub fn tell_time(app: &AppHandle, now: SessionNow) {
    let _ = app.emit(SESSION_TIME, now);
}

/// The page keeps its pictures while hidden, so this is always told.
pub fn tell_covers(app: &AppHandle) {
    let _ = app.emit(COVERS_CHANGED, ());
}

/// Only the page says anything about a new version: never Windows, and a hidden
/// window stays hidden.
pub fn tell_update(app: &AppHandle) {
    let _ = app.emit(UPDATE_CHANGED, ());
}

/// There is a question about closing Playprint, or not any more.
pub fn tell_closing(app: &AppHandle) {
    let _ = app.emit(CLOSING_CHANGED, ());
}

/// WebView2 may keep pictures it has shown. Best effort: they are not listed
/// anywhere, and Playprint does not read them back.
pub fn forget_page(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.clear_all_browsing_data();
    }
}

pub fn product_name(app: &AppHandle) -> &str {
    app.config().product_name.as_deref().unwrap_or("Playprint")
}

#[cfg(test)]
mod tests {
    use tauri::PhysicalSize;

    use super::*;

    const WANTED: Sizes = Sizes {
        size: (1280.0, 800.0),
        min: (1024.0, 680.0),
    };

    #[test]
    fn the_window_never_opens_larger_than_the_free_area() {
        assert_eq!(fit(WANTED, (1920.0, 1032.0)), WANTED);
        // 1920 x 1080 at 150 %, with a taskbar of 48.
        let small = fit(WANTED, (1280.0, 672.0));
        assert_eq!((small.size, small.min), ((1280.0, 672.0), (1024.0, 672.0)));
        // 1366 x 768 at 125 %.
        let tiny = fit(WANTED, (1092.8, 566.4));
        assert_eq!((tiny.size, tiny.min), ((1092.8, 566.4), (1024.0, 566.4)));
    }

    #[test]
    fn the_window_is_centred_beside_the_taskbar() {
        let free = |x, y, width, height| PhysicalRect {
            position: PhysicalPosition::new(x, y),
            size: PhysicalSize::new(width, height),
        };
        assert_eq!(center(&free(0, 0, 1920, 1032), (1280, 800)), (320, 116));
        assert_eq!(center(&free(0, 0, 1920, 1008), (1920, 1008)), (0, 0));
        assert_eq!(center(&free(60, 0, 1860, 1080), (1900, 800)), (60, 140));
    }
}
