//! The notification icon: real state, Ouvrir, pause, Quitter.

use playprint_core::tracker::Status;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Runtime, Wry, include_image};

use crate::covers;
use crate::tracking::{self, State, Tracking};
use crate::window;

const ICON: &str = "playprint";
const OPEN: &str = "open";
const PAUSE: &str = "pause";
const QUIT: &str = "quit";

/// 16 pixels at 100 %, 20 at 125 %, 24 at 150 %, 32 at 200 % and above.
const SIZES: [u32; 4] = [16, 20, 24, 32];

/// Each state has its own shape, not only its own colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Look {
    Tracking,
    Inactive,
    Paused,
    Error,
}

pub struct Tray {
    name: String,
    /// Which of `SIZES` this screen needs.
    size: usize,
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
    let scale = app
        .primary_monitor()
        .ok()
        .flatten()
        .map_or(1.0, |monitor| monitor.scale_factor());
    let size = size_for(scale);
    let builder = TrayIconBuilder::with_id(ICON)
        .icon(image(Look::Tracking, size))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            OPEN => window::show(app),
            PAUSE => {
                let _ = app
                    .state::<Tracking>()
                    .follow(|tracker| tracker.set_paused(!tracker.is_paused()));
                tracking::refresh(app);
            }
            QUIT => {
                app.state::<Tracking>().stop();
                covers::stop(app);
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
    Ok(Tray {
        name: window::product_name(app).to_owned(),
        size,
        icon: builder.build(app)?,
        status_line,
        pause,
        shown: None,
    })
}

/// Out of sight while a setup takes the place of Playprint.
pub fn set_visible<R: Runtime>(app: &AppHandle<R>, visible: bool) {
    if let Some(icon) = app.tray_by_id(ICON) {
        let _ = icon.set_visible(visible);
    }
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
            .set_icon(Some(image(look(&state.status), self.size)))?;
        self.icon
            .set_tooltip(Some(format!("{} · {text}", self.name)))?;
        // In a menu, a single & underlines the next letter.
        self.status_line.set_text(text.replace('&', "&&"))?;
        self.pause
            .set_text(pause_label(state.paused == Some(true)))?;
        self.pause.set_enabled(state.paused.is_some())
    }
}

/// The first size that is not too small.
fn size_for(scale: f64) -> usize {
    let wanted = 16.0 * scale;
    let fits = SIZES.iter().position(|size| f64::from(*size) >= wanted);
    fits.unwrap_or(SIZES.len() - 1)
}

fn image(look: Look, size: usize) -> Image<'static> {
    let sizes = match look {
        Look::Tracking => [
            include_image!("icons/tray/tracking-16.png"),
            include_image!("icons/tray/tracking-20.png"),
            include_image!("icons/tray/tracking-24.png"),
            include_image!("icons/tray/tracking-32.png"),
        ],
        Look::Inactive => [
            include_image!("icons/tray/inactive-16.png"),
            include_image!("icons/tray/inactive-20.png"),
            include_image!("icons/tray/inactive-24.png"),
            include_image!("icons/tray/inactive-32.png"),
        ],
        Look::Paused => [
            include_image!("icons/tray/paused-16.png"),
            include_image!("icons/tray/paused-20.png"),
            include_image!("icons/tray/paused-24.png"),
            include_image!("icons/tray/paused-32.png"),
        ],
        Look::Error => [
            include_image!("icons/tray/error-16.png"),
            include_image!("icons/tray/error-20.png"),
            include_image!("icons/tray/error-24.png"),
            include_image!("icons/tray/error-32.png"),
        ],
    };
    sizes[size].clone()
}

/// A program that cannot be identified is not always a game: the text says it,
/// the icon does not raise an alarm.
fn look(status: &Status) -> Look {
    match status {
        Status::Waiting { .. } | Status::InGame { .. } | Status::Unidentified => Look::Tracking,
        Status::Inactive => Look::Inactive,
        Status::Paused | Status::Locked | Status::Asleep => Look::Paused,
        Status::Error { .. } => Look::Error,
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
        Status::Inactive => "Suivi non activé · ouvre Playprint pour l'activer".into(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_is_never_smaller_than_its_place() {
        let size = |scale| SIZES[size_for(scale)];
        assert_eq!([1.0, 1.25, 1.5, 1.75, 2.0].map(size), [16, 20, 24, 32, 32]);
        assert_eq!(size(3.0), 32);
        for look in [Look::Tracking, Look::Inactive, Look::Paused, Look::Error] {
            for (index, size) in SIZES.into_iter().enumerate() {
                let image = image(look, index);
                assert_eq!((image.width(), image.height()), (size, size), "{look:?}");
            }
        }
    }

    #[test]
    fn each_state_that_counts_nothing_has_its_own_icon() {
        let game = "Game".to_owned();
        assert_eq!(look(&Status::InGame { game }), Look::Tracking);
        assert_eq!(look(&Status::Paused), Look::Paused);
        assert_eq!(look(&Status::Inactive), Look::Inactive);
        assert!(!describe(&Status::Inactive).contains("pause"));
        let message = String::new();
        assert_eq!(look(&Status::Error { message }), Look::Error);
    }
}
