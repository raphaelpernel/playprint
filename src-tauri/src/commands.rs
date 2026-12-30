//! What the page may ask. `async` keeps every command off the main thread.

use std::path::Path;

use chrono::Local;
use playprint_core::engine::GameId;
use playprint_core::tracker::Overview;
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, State};

use crate::clipboard;
use crate::tracking::{self, Tracking};

#[tauri::command(async)]
pub fn overview(tracking: State<'_, Tracking>) -> Result<Overview, String> {
    tracking
        .with(|tracker| tracker.overview(&Local))?
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn add_game(
    app: AppHandle,
    tracking: State<'_, Tracking>,
    name: String,
    path: String,
) -> Result<(), String> {
    tracking
        .with(|tracker| tracker.add_game(&name, Path::new(&path)))?
        .map_err(|error| error.to_string())?;
    tracking::refresh(&app);
    Ok(())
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
pub fn copy_test_image(request: Request<'_>) -> Result<(), String> {
    match request.body() {
        InvokeBody::Raw(png) => clipboard::copy_png(png),
        InvokeBody::Json(_) => Err("L'image n'a pas été reçue.".into()),
    }
}
