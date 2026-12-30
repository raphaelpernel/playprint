//! The notification icon: real state, Ouvrir, Quitter.

use playprint_core::tracker::Status;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::tracking::Tracking;
use crate::window;

const OPEN: &str = "open";
const QUIT: &str = "quit";

pub struct Tray {
    name: String,
    icon: TrayIcon,
    status_line: MenuItem<Wry>,
    shown: Option<String>,
}

pub fn create(app: &AppHandle) -> tauri::Result<Tray> {
    let status_line = MenuItem::new(app, "Démarrage", false, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &status_line,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, OPEN, "Ouvrir", true, None::<&str>)?,
            &MenuItem::with_id(app, QUIT, "Quitter", true, None::<&str>)?,
        ],
    )?;
    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            OPEN => window::show(app),
            QUIT => {
                app.state::<Tracking>().stop();
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|icon, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                window::show(icon.app_handle());
            }
        });
    if let Some(image) = app.default_window_icon() {
        builder = builder.icon(image.clone());
    }
    Ok(Tray {
        name: window::product_name(app).to_owned(),
        icon: builder.build(app)?,
        status_line,
        shown: None,
    })
}

impl Tray {
    pub fn show_status(&mut self, status: &Status) {
        let text = describe(status);
        if self.shown.as_ref() == Some(&text) {
            return;
        }
        let tooltip = format!("{} · {text}", self.name);
        // In a menu, a single & underlines the next letter.
        let updated = self.icon.set_tooltip(Some(tooltip)).is_ok()
            && self.status_line.set_text(text.replace('&', "&&")).is_ok();
        // On failure, the next observation tries again.
        self.shown = updated.then_some(text);
    }
}

fn describe(status: &Status) -> String {
    match status {
        Status::Waiting { suspended: None } => "En attente d'un jeu".into(),
        Status::Waiting {
            suspended: Some(game),
        } => format!("En attente · {game} suspendu"),
        Status::InGame { game } => format!("En jeu · {game}"),
        Status::Error { .. } => "Erreur · ouvre Playprint pour en savoir plus".into(),
    }
}
