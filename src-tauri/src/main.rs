#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod clipboard;
mod commands;
mod detection;
mod tracking;
mod tray;
mod window;

use std::sync::Arc;

use playprint_core::detection::Detection;
use tauri::{Manager, RunEvent, WindowEvent};

use crate::tracking::Tracking;

fn main() {
    let app = tauri::Builder::default()
        // First, so that a second launch stops before doing anything else.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            window::show(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            commands::overview,
            commands::add_game,
            commands::change_file,
            commands::set_ignored,
            commands::set_paused,
            commands::refresh_games,
            commands::game_files,
            commands::choose_game_file,
            commands::open_windows,
            commands::copy_test_image
        ])
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                window::hide(window);
            }
        })
        .setup(|app| {
            let database = app.path().app_local_data_dir()?.join("playprint.db");
            app.manage(Tracking::open(&database));
            window::prepare(app.handle())?;
            let tray = tray::create(app.handle())?;
            tracking::start(app.handle().clone(), tray);
            app.manage(Arc::new(Detection::default()));
            detection::start(app.handle());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Playprint could not start");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            app.state::<Tracking>().stop();
        }
    });
}
