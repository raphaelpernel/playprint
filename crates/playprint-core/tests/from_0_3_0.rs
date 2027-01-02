//! The data folder that 0.3.0 leaves, opened as this version opens it.
//!
//! `tests/data/0.3.0/` was written by the code of commit f48ee53, the one the
//! installed 0.3.0 was built from, with invented games: a first launch, months of
//! play, a renamed game, ignored ones, pictures and settings. The app closed once,
//! ran again and was never closed after that: like 0.3.0, which leaves with its
//! database open, so the last sessions are only in `playprint.db-wal` and the last
//! one is still open. The figures below are those that the code of 0.3.0 itself
//! shows from these files. Never regenerate them.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use chrono::Utc;
use playprint_core::covers::{Caches, Cancel, Covers, Failed, Reply, Transport};
use playprint_core::observe::{Clock, Foreground, Moment, Observer, ProcessId};
use playprint_core::path::normalize;
use playprint_core::sources::SourceId;
use playprint_core::stats::Period;
use playprint_core::store::{FoundTitle, Store, Theme};
use playprint_core::tracker::{GameState, Tracker};
use playprint_core::vault::{Held, Vault};
use rusqlite::Connection;
use tempfile::TempDir;

const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/0.3.0");
const TOTAL_MS: u64 = 38_826_000;
const SESSIONS: usize = 65;
/// 2027-01-01, after everything in the data.
const TODAY: i64 = 1_798_761_600_000;

/// Number, name, ignored, time, sessions, last time, store, state, file.
type Game = (
    i64,
    &'static str,
    bool,
    u64,
    usize,
    Option<i64>,
    Option<&'static str>,
    GameState,
    &'static str,
);

#[rustfmt::skip]
const GAMES: [Game; 9] = [
    (1, "Étoile & Potager", true, 8_590_000, 12, Some(1_794_514_759_402), Some("steam"), GameState::Ready, r"E:\Magasin\Etoile et Potager\etoile.exe"),
    (2, "Pas Encore Joué", false, 0, 0, None, Some("steam"), GameState::Ready, r"E:\Magasin\Pas Encore Joue\pas.exe"),
    (3, "Laissé de Côté", true, 0, 0, None, Some("steam"), GameState::Ready, r"E:\Magasin\Laisse de Cote\cote.exe"),
    (4, "Lune Rousse", false, 7_574_000, 14, Some(1_796_148_060_000), Some("steam"), GameState::Ready, r"E:\Magasin\Lune Rousse\lune.exe"),
    (5, "À Confirmer", false, 0, 0, None, Some("steam"), GameState::Confirm, r"E:\Magasin\A Confirmer"),
    (6, "Ma comète", false, 7_568_000, 13, Some(1_796_234_480_000), Some("steam"), GameState::Ready, r"E:\Magasin\Hiver Pale\hiver.exe"),
    (7, "L'Île aux Merles", false, 6_944_000, 12, Some(1_788_292_474_835), Some("epic"), GameState::Ready, r"E:\Magasin\Ile aux Merles\merles.exe"),
    (8, "Hollow Quest", false, 8_092_000, 13, Some(1_796_320_900_000), None, GameState::Ready, r"D:\Jeux\Hollow Quest\hollow.exe"),
    (9, "Potager", false, 58_000, 1, Some(1_797_012_058_000), None, GameState::Ready, r"D:\Jeux\Potager\potager.exe"),
];

const PICTURES: [&str; 5] = [
    "4/cover.jpg",
    "4/wide.jpg",
    "4/state.json",
    "6/player.jpg",
    "8/player.jpg",
];

/// A PC with nothing in front, unless a game is given.
struct Pc {
    mono: u64,
    front: Option<&'static str>,
}

struct Shared(Arc<Mutex<Pc>>);

impl Clock for Shared {
    fn now(&self) -> Moment {
        let mono_ms = self.0.lock().unwrap().mono;
        Moment {
            mono_ms,
            utc_ms: TODAY + mono_ms as i64,
        }
    }
}

impl Observer for Shared {
    fn foreground(&mut self) -> Foreground {
        match self.0.lock().unwrap().front {
            Some(path) => Foreground::Process {
                id: ProcessId { pid: 1, created: 1 },
                path: path.into(),
            },
            None => Foreground::None,
        }
    }
    fn is_running(&mut self, _: ProcessId) -> bool {
        true
    }
    fn session_locked(&mut self) -> Option<bool> {
        Some(false)
    }
    fn programs(&mut self) -> Option<Vec<String>> {
        Some(Vec::new())
    }
}

struct NoNetwork;

impl Transport for NoNetwork {
    fn get(&self, _: &str, _: usize, _: &Cancel) -> Result<Reply, Failed> {
        Err(Failed)
    }
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        // SQLite's index of the WAL: locked while in use, and rebuilt.
        if entry.file_name() == "playprint.db-shm" {
            continue;
        }
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// The data folder as the setup of 0.4.0 finds it.
fn installed() -> (TempDir, PathBuf) {
    let folder = TempDir::new().unwrap();
    let data = folder.path().join("data");
    copy(Path::new(DATA), &data);
    (folder, data)
}

/// As the app does at its start.
fn start(data: &Path, pc: &Arc<Mutex<Pc>>) -> Result<Tracker, String> {
    Vault::new(data.to_path_buf()).open(|database| {
        let store = Store::open(database).map_err(|error| error.to_string())?;
        Tracker::new(
            store,
            Box::new(Shared(pc.clone())),
            Box::new(Shared(pc.clone())),
        )
        .map_err(|error| error.to_string())
    })
}

fn idle() -> Arc<Mutex<Pc>> {
    Arc::new(Mutex::new(Pc {
        mono: 0,
        front: None,
    }))
}

fn covers(data: &Path, tracker: &Tracker) -> Covers {
    Covers::new(
        data.join(tracker.covers_folder().unwrap()),
        // No store: only what is kept.
        Caches::under(&data.join("no-store")),
        Box::new(NoNetwork),
    )
}

/// Every row, read without our code. Closing and hiding came after 0.3.0 or at
/// the start, and are looked at apart.
fn rows(database: &Path) -> Vec<String> {
    let connection = Connection::open(database).unwrap();
    let mut rows = Vec::new();
    for query in [
        "SELECT concat_ws('|', 'game', id, name, path, created_utc_ms, ignored, confirmed)
         FROM games ORDER BY id",
        "SELECT concat_ws('|', 'rule', path_key, game_id) FROM rules ORDER BY path_key",
        "SELECT concat_ws('|', 'title', source, source_id, game_id, folder, folder_key, file,
             known, installed) FROM titles ORDER BY game_id",
        "SELECT concat_ws('|', 'file', game_id, path_key) FROM title_files ORDER BY 1",
        "SELECT concat_ws('|', 'session', id, game_id) FROM sessions ORDER BY id",
        "SELECT concat_ws('|', 'segment', id, session_id, start_utc_ms, end_utc_ms, duration_ms)
         FROM segments ORDER BY id",
        "SELECT concat_ws('|', 'preference', key, value) FROM preferences ORDER BY key",
    ] {
        let mut statement = connection.prepare(query).unwrap();
        let found = statement.query_map([], |row| row.get(0)).unwrap();
        rows.extend(found.map(Result::unwrap));
    }
    rows
}

fn number(database: &Path, query: &str) -> i64 {
    let connection = Connection::open(database).unwrap();
    connection.query_row(query, [], |row| row.get(0)).unwrap()
}

fn version(database: &Path) -> i64 {
    number(database, "PRAGMA user_version")
}

/// The rows of 0.3.0, from a copy that reading may change.
fn before() -> Vec<String> {
    let (_folder, data) = installed();
    rows(&data.join("playprint.db"))
}

fn picture_files(folder: &Path) -> Vec<Vec<u8>> {
    PICTURES
        .iter()
        .map(|name| fs::read(folder.join(name)).unwrap())
        .collect()
}

/// Everything the screens show of what 0.3.0 kept.
fn shows_the_same(tracker: &Tracker) {
    let overview = tracker.overview(&Utc).unwrap();
    assert_eq!(overview.total_ms, TOTAL_MS);
    let mut games: Vec<_> = overview.games.iter().collect();
    games.sort_by_key(|game| game.id);
    assert_eq!(games.len(), GAMES.len());
    for (game, expected) in games.into_iter().zip(GAMES) {
        let found = (
            game.id,
            game.name.as_str(),
            game.ignored,
            game.total_ms,
            game.sessions,
            game.last_played_utc_ms,
            game.source,
            game.state,
            game.path.as_str(),
        );
        assert_eq!(found, expected);
    }
    assert_eq!(
        overview
            .games
            .iter()
            .map(|game| game.sessions)
            .sum::<usize>(),
        SESSIONS
    );
    for (year, total_ms, sessions) in [(2025, 17_194_000, 30), (2026, 21_632_000, 35)] {
        let stats = tracker.stats(Period::Year { year }, &Utc).unwrap();
        assert_eq!((stats.total_ms, stats.sessions), (total_ms, sessions));
    }
    assert!(overview.active);
    assert!(!overview.paused);
    assert_eq!(overview.first_launch, None);
    assert_eq!(overview.nickname.as_deref(), Some("Joueuse d'essai"));
    assert_eq!(tracker.theme().unwrap(), Theme::Dark);
    assert!(!tracker.cover_download().unwrap());
}

/// The player's pictures and those found in Steam's cache are still shown.
fn shows_the_pictures(covers: &Covers) {
    for game in [6, 8] {
        let cover = covers.kept(game).cover.unwrap();
        assert!(cover.path.ends_with(format!("{game}/player.jpg")));
    }
    let found = covers.kept(4);
    assert!(found.cover.is_some() && found.wide.is_some());
}

#[test]
fn the_data_is_as_0_3_0_left_it() {
    let (folder, data) = installed();
    let database = data.join("playprint.db");
    // Without the WAL, the last sessions would be missing.
    let alone = folder.path().join("alone.db");
    fs::copy(&database, &alone).unwrap();
    let segments = "SELECT count(*) FROM segments";
    let whole = number(&database, segments);
    assert!(number(&alone, segments) < whole);
    assert_eq!(version(&database), 4);
    let open = "SELECT count(*) FROM sessions WHERE closed = 0";
    assert_eq!(number(&database, open), 1);
}

#[test]
fn the_hours_of_0_3_0_go_through_and_stay() {
    let (_folder, data) = installed();
    let database = data.join("playprint.db");
    let copy_made = data.join("playprint.v4.bak");
    let pictures = picture_files(&data.join("covers"));
    let before = before();

    let mut tracker = start(&data, &idle()).unwrap();
    shows_the_same(&tracker);
    assert_eq!(
        number(&database, "SELECT count(*) FROM games WHERE hidden"),
        0
    );
    shows_the_pictures(&covers(&data, &tracker));
    tracker.stop();
    drop(tracker);

    // Converted: one column more, and the open session closed where it was saved.
    assert_eq!(version(&database), 5);
    assert_eq!(rows(&database), before);
    assert_eq!(
        number(&database, "SELECT count(*) FROM games WHERE hidden"),
        0
    );
    assert_eq!(
        number(&database, "SELECT count(*) FROM sessions WHERE NOT closed"),
        0
    );
    assert_eq!(picture_files(&data.join("covers")), pictures);
    // The copy made before holds everything, what was in the WAL included.
    assert_eq!(version(&copy_made), 4);
    assert_eq!(rows(&copy_made), before);

    fs::remove_file(&copy_made).unwrap();
    let pc = idle();
    let mut tracker = start(&data, &pc).unwrap();
    shows_the_same(&tracker);
    shows_the_pictures(&covers(&data, &tracker));
    assert!(!copy_made.exists(), "nothing is converted twice");
    // And it goes on counting.
    pc.lock().unwrap().front = Some(r"E:\Magasin\Lune Rousse\lune.exe");
    for _ in 0..30 {
        tracker.tick();
        pc.lock().unwrap().mono += 2_000;
    }
    tracker.stop();
    let after = tracker.overview(&Utc).unwrap();
    assert_eq!(after.total_ms, TOTAL_MS + 60_000);
}

/// What the app finds in the stores at each start: the same games, under the
/// names of the stores.
fn detect(database: &Path) {
    let title = |id: &str, name: &str, folder: &str, file: Option<&str>| {
        let folder = format!(r"E:\Magasin\{folder}");
        let file = file.map(|file| format!(r"{folder}\{file}"));
        FoundTitle {
            id: id.into(),
            name: name.into(),
            folder_key: normalize(&folder),
            file_keys: file.iter().map(|file| normalize(file)).collect(),
            known: file.is_some(),
            programs: Vec::new(),
            folder,
            file,
        }
    };
    let steam = [
        title("900001", "Lune Rousse", "Lune Rousse", Some("lune.exe")),
        title("900002", "Hiver Pâle", "Hiver Pale", Some("hiver.exe")),
        title(
            "900003",
            "Étoile & Potager",
            "Etoile et Potager",
            Some("etoile.exe"),
        ),
        title(
            "900004",
            "Pas Encore Joué",
            "Pas Encore Joue",
            Some("pas.exe"),
        ),
        title(
            "900005",
            "Laissé de Côté",
            "Laisse de Cote",
            Some("cote.exe"),
        ),
        title("900006", "À Confirmer", "A Confirmer", None),
    ];
    let epic = [title(
        "ile-inventee",
        "L'Île aux Merles",
        "Ile aux Merles",
        Some("merles.exe"),
    )];
    let mut store = Store::open(database).unwrap();
    for (source, found) in [(SourceId::Steam, &steam[..]), (SourceId::Epic, &epic[..])] {
        store.apply_titles(source, found, true, TODAY).unwrap();
    }
}

/// The app looks for the games again at each start.
#[test]
fn finding_the_games_again_renames_and_doubles_nothing() {
    let (_folder, data) = installed();
    let database = data.join("playprint.db");
    drop(start(&data, &idle()).unwrap());
    let before = rows(&database);
    detect(&database);
    assert_eq!(rows(&database), before);
}

#[test]
fn a_cut_before_or_during_the_change_loses_nothing() {
    // While the copy is written: a partial file, and the data not yet touched.
    let (_folder, data) = installed();
    fs::write(data.join("playprint.v4.bak.tmp"), "half a copy").unwrap();
    shows_the_same(&start(&data, &idle()).unwrap());
    assert_eq!(rows(&data.join("playprint.v4.bak")), before());

    // No copy can be made: nothing changes.
    let (_folder, data) = installed();
    fs::create_dir(data.join("playprint.v4.bak.tmp")).unwrap();
    assert!(start(&data, &idle()).is_err());
    assert_eq!(version(&data.join("playprint.db")), 4);
    assert_eq!(rows(&data.join("playprint.db")), before());

    // During the change itself: the files as a power cut would leave them, with
    // pages of a change that was never committed.
    let (folder, data) = installed();
    let database = data.join("playprint.db");
    let wal = data.join("playprint.db-wal");
    let length = fs::metadata(&wal).unwrap().len();
    let connection = Connection::open(&database).unwrap();
    connection
        .execute_batch(
            "PRAGMA cache_size = 1;
             PRAGMA cache_spill = 1;
             BEGIN;
             ALTER TABLE games ADD COLUMN hidden INTEGER NOT NULL DEFAULT 0;
             UPDATE segments SET duration_ms = duration_ms + 1;
             CREATE TABLE more AS SELECT randomblob(4000000) AS filling;
             PRAGMA user_version = 5;",
        )
        .unwrap();
    assert!(fs::metadata(&wal).unwrap().len() > length);
    let cut = folder.path().join("cut");
    copy(&data, &cut);
    drop(connection);
    let tracker = start(&cut, &idle()).unwrap();
    shows_the_same(&tracker);
    drop(tracker);
    assert_eq!(version(&cut.join("playprint.db")), 5);
    assert_eq!(rows(&cut.join("playprint.db")), before());
}

/// The first thing asked of the player after the installation.
#[test]
fn a_backup_made_after_the_change_brings_everything_back() {
    let (folder, data) = installed();
    let vault = Vault::new(data.clone());
    let held: Held = Mutex::new(start(&data, &idle()));
    let covers = covers(&data, held.lock().unwrap().as_ref().unwrap());
    let backup = folder.path().join("essai.playprint");

    let summary = vault.save(&covers, &backup, TODAY).unwrap();
    assert_eq!(
        (summary.total_ms, summary.sessions, summary.games),
        (TOTAL_MS, SESSIONS, 6)
    );
    held.lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .set_nickname("Autre")
        .unwrap();

    let staged = vault.inspect(&backup).unwrap();
    assert_eq!(staged.summary, summary);
    vault
        .restore(&held, &covers, staged, (TODAY, "essai"), |commit| {
            covers.use_folder(commit()?);
            Ok(())
        })
        .unwrap();
    // Until the stores are read again, their games show as uninstalled.
    drop(held);
    detect(&data.join("playprint.db"));
    shows_the_same(&start(&data, &idle()).unwrap());
    // Downloaded pictures are not in a backup: only the player's own.
    for game in [6, 8] {
        let name = format!("{game}/player.jpg");
        assert_eq!(
            fs::read(covers.folder().join(&name)).unwrap(),
            fs::read(Path::new(DATA).join("covers").join(&name)).unwrap()
        );
    }
}
