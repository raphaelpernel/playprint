#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod alt;
mod clipboard;
mod commands;
mod covers;
mod detection;
mod snap;
mod startup;
mod tracking;
mod tray;
mod window;

use std::sync::Arc;

use playprint_core::chosen::Checks;
use playprint_core::detection::Detection;
use playprint_core::store::Step;
use tauri::{Manager, RunEvent, WindowEvent};

use crate::startup::{Registry, Startup};
use crate::tracking::Tracking;

fn main() {
    let app = tauri::Builder::default()
        // First, so that a second launch stops before doing anything else.
        .plugin(tauri_plugin_single_instance::init(|app, arguments, _| {
            // Windows starting it at the wrong moment asks for no window.
            if !startup::is_hidden(arguments.into_iter()) {
                window::show(app);
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            commands::overview,
            commands::stats,
            commands::set_theme,
            commands::add_game,
            commands::change_file,
            commands::set_ignored,
            commands::set_paused,
            commands::refresh_games,
            commands::game_files,
            commands::choose_game_file,
            commands::open_windows,
            commands::check_file,
            commands::rename_game,
            commands::history,
            commands::delete_session,
            commands::covers,
            commands::set_cover,
            commands::remove_cover,
            commands::set_cover_download,
            commands::delete_covers,
            commands::first_launch_step,
            commands::first_launch_games,
            commands::finish_first_launch,
            commands::activate,
            commands::settings,
            commands::startup,
            commands::set_startup,
            commands::set_nickname,
            commands::copy_test_image
        ])
        .register_asynchronous_uri_scheme_protocol(covers::SCHEME, covers::answer)
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                window::hide(window);
            }
            WindowEvent::ThemeChanged(theme) => window::paint_background(window, *theme),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                window::place_maximize(window);
                window::check_minimized(window);
            }
            WindowEvent::Focused(_) => window::check_minimized(window),
            _ => {}
        })
        .setup(|app| {
            let data = app.path().app_local_data_dir()?;
            app.manage(Tracking::open(&data.join("playprint.db")));
            app.manage(Checks::default());
            covers::prepare(app.handle(), data.join("covers"));
            app.manage(Startup::new(
                window::product_name(app.handle()),
                &std::env::current_exe()?,
                Box::new(Registry::of_this_user()),
            ));
            window::prepare(app.handle(), startup::is_hidden(std::env::args()))?;
            let tray = tray::create(app.handle())?;
            tracking::start(app.handle().clone(), tray);
            app.manage(Arc::new(Detection::default()));
            // A new player first reads what Playprint looks at.
            let first = app
                .state::<Tracking>()
                .with(|tracker| tracker.first_launch());
            if first != Ok(Some(Step::Welcome)) {
                detection::start(app.handle());
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Playprint could not start");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            app.state::<Tracking>().stop();
            covers::stop(app);
        }
    });
}
