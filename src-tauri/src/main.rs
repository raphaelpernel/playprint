#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod clipboard;
mod commands;
mod tracking;
mod tray;
mod window;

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
