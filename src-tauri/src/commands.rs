//! What the page may ask. `async` keeps every command off the main thread.

use std::path::Path;

use chrono::Local;
use playprint_core::tracker::Overview;
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, State};

use crate::tracking::Tracking;
use crate::{clipboard, window};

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
    window::notify(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn copy_test_image(request: Request<'_>) -> Result<(), String> {
    match request.body() {
        InvokeBody::Raw(png) => clipboard::copy_png(png),
        InvokeBody::Json(_) => Err("L'image n'a pas été reçue.".into()),
    }
}
