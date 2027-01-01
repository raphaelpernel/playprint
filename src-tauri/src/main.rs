#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod alt;
mod clipboard;
mod closing;
mod commands;
mod covers;
mod data;
mod detection;
mod gate;
mod reach;
mod share;
mod snap;
mod startup;
mod tracking;
mod tray;
mod update;
mod window;

use std::sync::Arc;

use playprint_core::chosen::Checks;
use playprint_core::detection::Detection;
use playprint_core::store::FIRST_COVERS;
use playprint_core::vault::Vault;
use tauri::{Manager, RunEvent, WindowEvent};

use crate::closing::Closing;
use crate::data::Data;
use crate::share::Images;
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
        .plugin(tauri_plugin_updater::Builder::new().build())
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
            commands::save_data,
            commands::inspect_backup,
            commands::cancel_restore,
            commands::restore_data,
            commands::erase_data,
            commands::safety_copy,
            commands::unreadable_files,
            commands::update_state,
            commands::set_update_check,
            commands::check_update,
            commands::download_update,
            commands::cancel_update,
            commands::install_update,
            commands::postpone_update,
            commands::dismiss_update,
            commands::closing,
            commands::keep_open,
            commands::quit_anyway,
            share::rewind,
            share::open_card,
            share::share_figures,
            share::set_hidden_games,
            share::set_card_choice,
            share::copy_image,
            share::save_image,
            share::cancel_image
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
            app.manage(Arc::new(Images::new(data.clone())));
            let vault = Vault::new(data);
            let tracking = Tracking::open(&vault);
            let covers = tracking.with(|tracker| tracker.covers_folder());
            if let Ok(Ok(covers)) = &covers {
                vault.tidy(covers);
            }
            // Without readable data, there is no game to show a picture of.
            let covers = covers.ok().and_then(Result::ok);
            let pictures = vault.covers(covers.as_deref().unwrap_or(FIRST_COVERS));
            app.manage(tracking);
            app.manage(Closing::default());
            app.manage(Data::new(vault));
            app.manage(Checks::default());
            covers::prepare(app.handle(), pictures);
            app.manage(Startup::new(
                window::product_name(app.handle()),
                &std::env::current_exe()?,
                reach::entries(&app.config().identifier, || {
                    Box::new(Registry::of_this_user())
                }),
            ));
            update::prepare(app.handle());
            window::prepare(app.handle(), startup::is_hidden(std::env::args()))?;
            let tray = tray::create(app.handle())?;
            tracking::start(app.handle().clone(), tray);
            app.manage(Arc::new(Detection::default()));
            detection::start(app.handle());
            update::start(app.handle());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Playprint could not start");

    app.run(|app, event| {
        if let RunEvent::Exit = event {
            closing::end(app);
        }
    });
}
