//! The only window. Closing it hides it; tracking does not depend on it.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Emitter, Manager, Window};

const LABEL: &str = "main";
const CHANGED: &str = "overview-changed";

/// Lets the tracking thread leave the page alone while it is hidden.
struct Shown(AtomicBool);

pub fn prepare(app: &AppHandle) -> tauri::Result<()> {
    app.manage(Shown(AtomicBool::new(true)));
    if let Some(window) = app.get_webview_window(LABEL) {
        window.set_title(product_name(app))?;
    }
    Ok(())
}

pub fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        // Best effort: Windows may refuse the focus, the window is still shown.
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
        app.state::<Shown>().0.store(true, Ordering::Relaxed);
        notify(app);
    }
}

pub fn hide(window: &Window) {
    if window.hide().is_ok() {
        window.state::<Shown>().0.store(false, Ordering::Relaxed);
    }
}

/// Tells the page to read the overview again, if someone can see it.
pub fn notify(app: &AppHandle) {
    if app.state::<Shown>().0.load(Ordering::Relaxed) {
        let _ = app.emit(CHANGED, ());
    }
}

pub fn product_name(app: &AppHandle) -> &str {
    app.config().product_name.as_deref().unwrap_or("Playprint")
}
