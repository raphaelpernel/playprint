//! What the page may ask. `async` keeps every command off the main thread.

use std::path::Path;

use chrono::Local;
use playprint_core::engine::GameId;
use playprint_core::open_windows::{self, OpenWindows};
use playprint_core::rules::{Decision, decide};
use playprint_core::sources::folder;
use playprint_core::stats::{Period, PeriodStats};
use playprint_core::store::Theme;
use playprint_core::tracker::Overview;
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, State};

use crate::clipboard;
use crate::detection;
use crate::tracking::{self, Tracking};
use crate::window;

#[tauri::command(async)]
pub fn overview(tracking: State<'_, Tracking>) -> Result<Overview, String> {
    tracking
        .with(|tracker| tracker.overview(&Local))?
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn stats(tracking: State<'_, Tracking>, period: Period) -> Result<PeriodStats, String> {
    tracking
        .with(|tracker| tracker.stats(period, &Local))?
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn set_theme(
    app: AppHandle,
    tracking: State<'_, Tracking>,
    theme: Theme,
) -> Result<(), String> {
    tracking
        .with(|tracker| tracker.set_theme(theme))?
        .map_err(|error| error.to_string())?;
    window::set_theme(&app, theme);
    Ok(())
}

#[tauri::command(async)]
pub fn add_game(
    app: AppHandle,
    tracking: State<'_, Tracking>,
    name: String,
    path: String,
) -> Result<bool, String> {
    let added = tracking
        .with(|tracker| tracker.add_game(&name, Path::new(&path)))?
        .map_err(|error| error.to_string())?;
    tracking::refresh(&app);
    // True if the file answers for a game that was already detected.
    Ok(added.detected)
}

#[tauri::command(async)]
pub fn change_file(
    app: AppHandle,
    tracking: State<'_, Tracking>,
    game: GameId,
    path: String,
) -> Result<(), String> {
    tracking
        .with(|tracker| tracker.change_file(game, Path::new(&path)))?
        .map_err(|error| error.to_string())?;
    tracking::refresh(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn set_ignored(
    app: AppHandle,
    tracking: State<'_, Tracking>,
    game: GameId,
    ignored: bool,
) -> Result<(), String> {
    tracking
        .with(|tracker| tracker.set_ignored(game, ignored))?
        .map_err(|error| error.to_string())?;
    tracking::refresh(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn set_paused(
    app: AppHandle,
    tracking: State<'_, Tracking>,
    paused: bool,
) -> Result<(), String> {
    tracking.with(|tracker| tracker.set_paused(paused))?;
    tracking::refresh(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn refresh_games(app: AppHandle) {
    detection::start(&app);
}

/// The programs of a detected game among which the player chooses, the most
/// likely first. The folder is read again, without holding the tracker.
#[tauri::command(async)]
pub fn game_files(tracking: State<'_, Tracking>, game: GameId) -> Result<Vec<String>, String> {
    let (folder, hint) = tracking
        .with(|tracker| tracker.folder_of(game))?
        .map_err(|error| error.to_string())?;
    Ok(match decide(&folder::list(&folder), hint.as_deref()) {
        Decision::Game(file) => vec![file],
        Decision::Ask(files) => files,
    })
}

/// `file` is one of `game_files`, relative to the folder of the game.
#[tauri::command(async)]
pub fn choose_game_file(
    app: AppHandle,
    tracking: State<'_, Tracking>,
    game: GameId,
    file: String,
) -> Result<(), String> {
    tracking
        .with(|tracker| {
            let (folder, _) = tracker.folder_of(game)?;
            tracker.change_file(game, &folder.join(&file))
        })?
        .map_err(|error| error.to_string())?;
    tracking::refresh(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn open_windows() -> OpenWindows {
    open_windows::list()
}

#[tauri::command(async)]
pub fn copy_test_image(request: Request<'_>) -> Result<(), String> {
    match request.body() {
        InvokeBody::Raw(png) => clipboard::copy_png(png),
        InvokeBody::Json(_) => Err("L'image n'a pas été reçue.".into()),
    }
}
