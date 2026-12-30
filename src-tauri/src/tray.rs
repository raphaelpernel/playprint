//! The notification icon: real state, Ouvrir, pause, Quitter.

use playprint_core::tracker::Status;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::tracking::{self, State, Tracking};
use crate::window;

const OPEN: &str = "open";
const PAUSE: &str = "pause";
const QUIT: &str = "quit";

pub struct Tray {
    name: String,
    icon: TrayIcon,
    status_line: MenuItem<Wry>,
    pause: MenuItem<Wry>,
    shown: Option<State>,
}

pub fn create(app: &AppHandle) -> tauri::Result<Tray> {
    let status_line = MenuItem::new(app, "Démarrage", false, None::<&str>)?;
    let pause = MenuItem::with_id(app, PAUSE, pause_label(false), false, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &status_line,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, OPEN, "Ouvrir", true, None::<&str>)?,
            &pause,
            &MenuItem::with_id(app, QUIT, "Quitter", true, None::<&str>)?,
        ],
    )?;
    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            OPEN => window::show(app),
            PAUSE => {
                let _ = app
                    .state::<Tracking>()
                    .with(|tracker| tracker.set_paused(!tracker.is_paused()));
                tracking::refresh(app);
            }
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
        pause,
        shown: None,
    })
}

impl Tray {
    pub fn show(&mut self, state: State) {
        if self.shown.as_ref() == Some(&state) {
            return;
        }
        // On failure, the next observation tries again.
        self.shown = self.update(&state).is_ok().then_some(state);
    }

    fn update(&self, state: &State) -> tauri::Result<()> {
        let text = describe(&state.status);
        self.icon
            .set_tooltip(Some(format!("{} · {text}", self.name)))?;
        // In a menu, a single & underlines the next letter.
        self.status_line.set_text(text.replace('&', "&&"))?;
        self.pause
            .set_text(pause_label(state.paused == Some(true)))?;
        self.pause.set_enabled(state.paused.is_some())
    }
}

fn pause_label(paused: bool) -> &'static str {
    if paused {
        "Reprendre"
    } else {
        "Mettre en pause"
    }
}

fn describe(status: &Status) -> String {
    match status {
        Status::Waiting { suspended: None } => "En attente d'un jeu".into(),
        Status::Waiting {
            suspended: Some(game),
        } => format!("En attente · {game} suspendu"),
        Status::InGame { game } => format!("En jeu · {game}"),
        Status::Paused => "En pause · rien n'est compté".into(),
        Status::Locked => "Suivi arrêté · session verrouillée".into(),
        Status::Asleep => "Suivi arrêté · PC en veille".into(),
        Status::Unidentified => "Jeu non identifiable · vérifie son association".into(),
        Status::Error { .. } => "Erreur · ouvre Playprint pour en savoir plus".into(),
    }
}
