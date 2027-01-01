//! What the page may ask. `async` keeps every command off the main thread.

use std::path::Path;
use std::time::Instant;

use chrono::Local;
use playprint_core::chosen::{Checks, GameFile};
use playprint_core::engine::GameId;
use playprint_core::history::{History, Span};
use playprint_core::open_windows::{self, OpenWindows};
use playprint_core::rules::{Decision, decide};
use playprint_core::sources::folder;
use playprint_core::stats::{Period, PeriodStats};
use playprint_core::store::{GamesChoice, Step, Theme};
use playprint_core::tracker::Overview;
use playprint_core::vault::Summary;
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::closing::{self, Question};
use crate::covers::{self, Gallery, Row};
use crate::data::{self, Data, Inspected};
use crate::detection;
use crate::startup::{self, Startup};
use crate::tracking::{self, Tracking};
use crate::update::{self, Updates};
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
        .change(|tracker| tracker.set_theme(theme))?
        .map_err(|error| error.to_string())?;
    window::set_theme(&app, theme);
    Ok(())
}

/// Asks the drive outside the tracker: it may never answer.
fn checked(checks: &Checks, path: &Path) -> Result<GameFile, String> {
    checks.game_file(path).map_err(|error| error.to_string())
}

/// Tells about a file as soon as it is chosen, before its game has a name.
#[tauri::command(async)]
pub fn check_file(checks: State<'_, Checks>, path: String) -> Result<(), String> {
    checked(&checks, Path::new(&path)).map(|_| ())
}

#[tauri::command(async)]
pub fn add_game(
    app: AppHandle,
    tracking: State<'_, Tracking>,
    checks: State<'_, Checks>,
    name: String,
    path: String,
) -> Result<bool, String> {
    let data = tracking.data()?;
    let file = checked(&checks, Path::new(&path))?;
    let added = tracking
        .with_same(data, |tracker| tracker.add_game(&name, &file))?
        .map_err(|error| error.to_string())?;
    tracking::refresh(&app);
    covers::wake(&app);
    // True if the file answers for a game that was already detected.
    Ok(added.detected)
}

#[tauri::command(async)]
pub fn change_file(
    app: AppHandle,
    tracking: State<'_, Tracking>,
    checks: State<'_, Checks>,
    game: GameId,
    path: String,
) -> Result<(), String> {
    let data = tracking.data()?;
    change_to(&app, &tracking, &checks, (data, game), Path::new(&path))
}

/// `data` is where the player chose this game.
fn change_to(
    app: &AppHandle,
    tracking: &Tracking,
    checks: &Checks,
    (data, game): (u64, GameId),
    path: &Path,
) -> Result<(), String> {
    let file = checked(checks, path)?;
    tracking
        .with_same(data, |tracker| tracker.change_file(game, &file))?
        .map_err(|error| error.to_string())?;
    tracking::refresh(app);
    covers::wake(app);
    Ok(())
}

#[tauri::command(async)]
pub fn rename_game(
    app: AppHandle,
    tracking: State<'_, Tracking>,
    game: GameId,
    name: String,
) -> Result<(), String> {
    tracking
        .change(|tracker| tracker.rename(game, &name))?
        .map_err(|error| error.to_string())?;
    tracking::refresh(&app);
    covers::permission_changed(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn history(
    tracking: State<'_, Tracking>,
    game: GameId,
    span: Span,
    offset: usize,
    limit: usize,
) -> Result<History, String> {
    tracking
        .with(|tracker| tracker.history(game, span, offset, limit, &Local))?
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn delete_session(
    app: AppHandle,
    tracking: State<'_, Tracking>,
    session: i64,
) -> Result<(), String> {
    tracking
        .change(|tracker| tracker.delete_session(session))?
        .map_err(|error| error.to_string())?;
    tracking::refresh(&app);
    // Perhaps the only one that confirmed the game.
    covers::permission_changed(&app);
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
        .change(|tracker| tracker.set_ignored(game, ignored))?
        .map_err(|error| error.to_string())?;
    tracking::refresh(&app);
    covers::permission_changed(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn set_paused(
    app: AppHandle,
    tracking: State<'_, Tracking>,
    paused: bool,
) -> Result<(), String> {
    tracking.follow(|tracker| tracker.set_paused(paused))?;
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
    checks: State<'_, Checks>,
    game: GameId,
    file: String,
) -> Result<(), String> {
    let data = tracking.data()?;
    let (folder, _) = tracking
        .with(|tracker| tracker.folder_of(game))?
        .map_err(|error| error.to_string())?;
    change_to(&app, &tracking, &checks, (data, game), &folder.join(&file))
}

#[tauri::command(async)]
pub fn covers(gallery: State<'_, Gallery>) -> Vec<Row> {
    gallery.rows()
}

#[tauri::command(async)]
pub fn set_cover(
    app: AppHandle,
    tracking: State<'_, Tracking>,
    gallery: State<'_, Gallery>,
    checks: State<'_, Checks>,
    game: GameId,
    path: String,
) -> Result<(), String> {
    gallery.set(&tracking, &checks, game, Path::new(&path))?;
    window::tell_covers(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn remove_cover(
    app: AppHandle,
    tracking: State<'_, Tracking>,
    gallery: State<'_, Gallery>,
    game: GameId,
) -> Result<(), String> {
    gallery.remove(&tracking, game)?;
    window::tell_covers(&app);
    covers::wake(&app);
    Ok(())
}

/// The choices of the settings screen that the overview does not carry.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    theme: Theme,
    cover_download: bool,
    version: String,
}

#[tauri::command(async)]
pub fn settings(app: AppHandle, tracking: State<'_, Tracking>) -> Result<Settings, String> {
    tracking.with(|tracker| {
        let read = || {
            Ok(Settings {
                theme: tracker.theme()?,
                cover_download: tracker.cover_download()?,
                version: app.package_info().version.to_string(),
            })
        };
        read().map_err(|error: playprint_core::store::StoreError| error.to_string())
    })?
}

#[tauri::command(async)]
pub fn startup(startup: State<'_, Startup>) -> Result<startup::State, String> {
    startup.state()
}

#[tauri::command(async)]
pub fn set_startup(
    tracking: State<'_, Tracking>,
    startup: State<'_, Startup>,
    on: bool,
) -> Result<(), String> {
    // An erasure removes the entry: none may come in the middle.
    let _inside = tracking.enter()?;
    startup.set(on)
}

#[tauri::command(async)]
pub fn set_nickname(
    app: AppHandle,
    tracking: State<'_, Tracking>,
    name: String,
) -> Result<(), String> {
    tracking
        .change(|tracker| tracker.set_nickname(&name))?
        .map_err(|error| error.to_string())?;
    tracking::refresh(&app);
    Ok(())
}

/// The player agrees to the tracking, after having explored without it.
#[tauri::command(async)]
pub fn activate(app: AppHandle, tracking: State<'_, Tracking>) -> Result<(), String> {
    tracking
        .change(|tracker| tracker.activate())?
        .map_err(|error| error.to_string())?;
    tracking::refresh(&app);
    Ok(())
}

/// Goes to a step without recording anything else.
#[tauri::command(async)]
pub fn first_launch_step(
    app: AppHandle,
    tracking: State<'_, Tracking>,
    step: Step,
) -> Result<(), String> {
    tracking
        .change(|tracker| tracker.set_step(step))?
        .map_err(|error| error.to_string())?;
    after_first_launch_step(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn first_launch_games(
    app: AppHandle,
    tracking: State<'_, Tracking>,
    choice: GamesChoice,
) -> Result<(), String> {
    tracking
        .change(|tracker| tracker.keep_games(&choice))?
        .map_err(|error| error.to_string())?;
    after_first_launch_step(&app);
    Ok(())
}

/// Windows is asked first: if it refuses, nothing is recorded and the player
/// is still on the last step.
#[tauri::command(async)]
pub fn finish_first_launch(
    app: AppHandle,
    tracking: State<'_, Tracking>,
    startup: State<'_, Startup>,
    activate: bool,
    open_with_windows: Option<bool>,
    choice: Option<GamesChoice>,
    check_updates: Option<bool>,
) -> Result<(), String> {
    let record = || {
        tracking
            .follow(|tracker| {
                tracker.finish_first_launch(activate, choice.as_ref(), check_updates)
            })?
            .map_err(|error| error.to_string())
    };
    {
        // Both are written before an erasure, or neither.
        let _inside = tracking.enter()?;
        match open_with_windows {
            Some(on) => startup.set_with(on, record)?,
            None => record()?,
        }
    }
    after_first_launch_step(&app);
    window::tell_update(&app);
    Ok(())
}

fn after_first_launch_step(app: &AppHandle) {
    tracking::refresh(app);
    covers::permission_changed(app);
    detection::start_once(app);
}

#[tauri::command(async)]
pub fn delete_covers(
    app: AppHandle,
    tracking: State<'_, Tracking>,
    gallery: State<'_, Gallery>,
) -> Result<(), String> {
    let deleted = gallery.delete_all(&tracking);
    window::tell_covers(&app);
    covers::wake(&app);
    deleted
}

#[tauri::command(async)]
pub fn set_cover_download(
    app: AppHandle,
    tracking: State<'_, Tracking>,
    allowed: bool,
) -> Result<(), String> {
    tracking
        .change(|tracker| tracker.set_cover_download(allowed))?
        .map_err(|error| error.to_string())?;
    covers::permission_changed(&app);
    Ok(())
}

/// `path` was chosen in the window Windows opens to save a file.
#[tauri::command(async)]
pub fn save_data(app: AppHandle, path: String) -> Result<Summary, String> {
    data::save(&app, Path::new(&path))
}

/// Checks a file and says what it holds. Nothing changes yet.
#[tauri::command(async)]
pub fn inspect_backup(app: AppHandle, path: String) -> Result<Inspected, String> {
    data::inspect(&app, Path::new(&path))
}

/// The player saw what the file holds, and does not want it.
#[tauri::command(async)]
pub fn cancel_restore(data: State<'_, Data>) {
    data.forget();
}

/// Puts what `inspect_backup` checked in place of everything. Returns where the
/// data it replaces was copied, or its files moved if they cannot be read.
#[tauri::command(async)]
pub fn restore_data(app: AppHandle) -> Result<String, String> {
    data::restore(&app)
}

#[tauri::command(async)]
pub fn erase_data(app: AppHandle) -> Result<(), String> {
    data::erase(&app)
}

/// Where the data replaced by the last restore is.
#[tauri::command(async)]
pub fn safety_copy(data: State<'_, Data>) -> Option<String> {
    data.last_copy()
}

/// Where the last files that could not be read are.
#[tauri::command(async)]
pub fn unreadable_files(data: State<'_, Data>) -> Option<String> {
    data.last_unreadable()
}

#[tauri::command(async)]
pub fn update_state(app: AppHandle) -> Result<update::Shown, String> {
    update::view(&app)
}

/// Whether Playprint may ask by itself. Also how the notice is answered.
#[tauri::command(async)]
pub fn set_update_check(app: AppHandle, automatic: bool) -> Result<(), String> {
    update::choose(&app, automatic)
}

/// These answer at once: what comes of them is in `update_state`.
#[tauri::command(async)]
pub fn check_update(app: AppHandle) {
    update::ask(&app, |updates| updates.check(true, Instant::now()));
}

#[tauri::command(async)]
pub fn download_update(app: AppHandle) {
    update::ask(&app, Updates::download);
}

#[tauri::command(async)]
pub fn cancel_update(app: AppHandle) {
    update::ask(&app, Updates::cancel);
}

#[tauri::command(async)]
pub fn install_update(app: AppHandle) {
    update::ask(&app, Updates::install);
}

#[tauri::command(async)]
pub fn postpone_update(app: AppHandle) {
    update::ask(&app, Updates::postpone);
}

#[tauri::command(async)]
pub fn dismiss_update(app: AppHandle) {
    update::ask(&app, Updates::dismiss);
}

/// What the player has to decide before Playprint closes, if anything.
#[tauri::command(async)]
pub fn closing(app: AppHandle) -> Option<Question> {
    closing::question(&app)
}

#[tauri::command(async)]
pub fn keep_open(app: AppHandle) {
    closing::keep_open(&app);
}

#[tauri::command(async)]
pub fn quit_anyway(app: AppHandle, number: u64, shown_ms: u64) {
    closing::quit_anyway(&app, number, shown_ms);
}

#[tauri::command(async)]
pub fn open_windows() -> OpenWindows {
    open_windows::list()
}
