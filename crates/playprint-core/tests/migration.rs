//! A database really created by lot 1 (`tests/data/lot-1.db`, written by the
//! code of commit 088b122 with fictional games) opened by the current version.

use std::path::{Path, PathBuf};

use chrono::Utc;
use playprint_core::engine::Change;
use playprint_core::report::report;
use playprint_core::rules::Rules;
use playprint_core::store::{Store, StoreError};
use rusqlite::Connection;
use tempfile::TempDir;

const LOT_1: &[u8] = include_bytes!("data/lot-1.db");
/// Written by the code of commit 4cbc7ac, also with fictional games.
const LOT_2A: &[u8] = include_bytes!("data/lot-2a.db");

fn lot_1() -> (TempDir, PathBuf) {
    saved(LOT_1)
}

fn saved(database: &[u8]) -> (TempDir, PathBuf) {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("playprint.db");
    std::fs::write(&path, database).unwrap();
    (folder, path)
}

fn version(path: &Path) -> i64 {
    let connection = Connection::open(path).unwrap();
    connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap()
}

/// Every lot 1 row, read without our code.
fn rows(path: &Path) -> Vec<String> {
    let connection = Connection::open(path).unwrap();
    let mut rows = Vec::new();
    for query in [
        "SELECT concat_ws('|', id, name, path, created_utc_ms) FROM games ORDER BY id",
        "SELECT concat_ws('|', path_key, game_id) FROM rules ORDER BY path_key",
        "SELECT concat_ws('|', id, game_id) FROM sessions ORDER BY id",
        "SELECT concat_ws('|', id, session_id, start_utc_ms, end_utc_ms, duration_ms)
         FROM segments ORDER BY id",
    ] {
        let mut statement = connection.prepare(query).unwrap();
        let found = statement.query_map([], |row| row.get(0)).unwrap();
        rows.extend(found.map(Result::unwrap));
    }
    rows
}

#[test]
fn lot_1_data_opens_with_the_same_games_sessions_and_totals() {
    let (_folder, path) = lot_1();
    assert_eq!(version(&path), 1);
    let before = rows(&path);
    assert_eq!(before.len(), 3 + 4 + 4 + 5);

    let store = Store::open(&path).unwrap();
    let games = store.games().unwrap();
    let names: Vec<_> = games.iter().map(|game| game.name.as_str()).collect();
    assert_eq!(names, ["Hollow Quest", "Jamais lancé", "Étoile & Épée"]);
    assert!(games.iter().all(|game| !game.ignored));
    assert!(!store.paused().unwrap());

    // The session lot 1 left open is closed at its last saved point.
    let sessions = store.sessions().unwrap();
    assert!(sessions.iter().all(|session| session.closed));
    let durations: Vec<_> = sessions
        .iter()
        .map(|session| session.duration_ms())
        .collect();
    assert_eq!(durations, [1_800_000, 3_600_123, 12_000, 44_000]);
    let report = report(&sessions, &Utc);
    assert_eq!((report.total_ms, report.sessions), (5_444_123, 3));
    assert_eq!(report.by_game[&1].duration_ms, 1_844_000);
    assert_eq!(report.by_game[&2].duration_ms, 3_600_123);

    // It still counts, and opening it again changes nothing.
    let rules = Rules::build(&store.claims().unwrap());
    assert_eq!(rules.find(r"e:\hollow quest\hollow.exe"), Some(1));
    drop(store);
    assert_eq!(rows(&path), before);
    let mut store = Store::open(&path).unwrap();
    let open = Change::Open { game: 1 };
    store.apply(&[open, Change::Close]).unwrap();
}

#[test]
fn the_database_is_copied_before_its_schema_changes() {
    let (folder, path) = lot_1();
    let before = rows(&path);
    // What an interrupted attempt could have left.
    let copy = folder.path().join("playprint.v1.bak");
    let partial = folder.path().join("playprint.v1.bak.tmp");
    std::fs::write(&copy, "older copy").unwrap();
    std::fs::write(&partial, "half a copy").unwrap();

    drop(Store::open(&path).unwrap());
    assert_eq!((version(&path), version(&copy)), (3, 1));
    assert_eq!(rows(&copy), before);
    assert!(!partial.exists());

    // Only a schema change makes a copy.
    std::fs::remove_file(&copy).unwrap();
    drop(Store::open(&path).unwrap());
    assert!(!copy.exists());
}

#[test]
fn without_a_copy_the_database_stays_as_it_was() {
    let (folder, path) = lot_1();
    let before = rows(&path);
    let obstacle = folder.path().join("playprint.v1.bak.tmp");
    std::fs::create_dir(&obstacle).unwrap();
    assert!(matches!(Store::open(&path), Err(StoreError::Backup(_))));
    assert_eq!((version(&path), rows(&path)), (1, before));
    std::fs::remove_dir(&obstacle).unwrap();
    Store::open(&path).unwrap();
}

#[test]
fn a_new_database_needs_no_copy() {
    let folder = TempDir::new().unwrap();
    drop(Store::open(&folder.path().join("playprint.db")).unwrap());
    let files = std::fs::read_dir(folder.path()).unwrap();
    for file in files {
        let name = file.unwrap().file_name();
        assert!(!name.to_string_lossy().contains("bak"), "{name:?}");
    }
}

#[test]
fn lot_2a_data_opens_with_the_same_games_sessions_pause_and_ignored_games() {
    let (folder, path) = saved(LOT_2A);
    assert_eq!(version(&path), 2);
    let before = rows(&path);
    assert_eq!(before.len(), 4 + 4 + 5 + 6);

    let store = Store::open(&path).unwrap();
    assert!(store.paused().unwrap());
    let games = store.games().unwrap();
    let ignored: Vec<_> = games.iter().filter(|game| game.ignored).collect();
    assert_eq!(games.len(), 4);
    assert_eq!(
        (ignored.len(), ignored[0].name.as_str()),
        (1, "Vieux Donjon")
    );
    assert!(games.iter().all(|game| game.title.is_none()));

    let sessions = store.sessions().unwrap();
    assert!(sessions.iter().all(|session| session.closed));
    let report = report(&sessions, &Utc);
    assert_eq!((report.total_ms, report.sessions), (6_944_123, 4));
    assert_eq!(report.by_game[&2].duration_ms, 4_244_123);
    assert_eq!(report.by_game[&3].duration_ms, 900_000);

    let rules = Rules::build(&store.claims().unwrap());
    assert_eq!(rules.find(r"d:\jeux\etoile\etoile.exe"), Some(1));
    assert_eq!(rules.find(r"d:\jeux\donjon\donjon.exe"), None);
    drop(store);
    let copy = folder.path().join("playprint.v2.bak");
    assert_eq!((version(&path), version(&copy)), (3, 2));
    assert_eq!((rows(&path), rows(&copy)), (before.clone(), before));
}

#[test]
fn without_a_copy_lot_2a_data_stays_as_it_was() {
    let (folder, path) = saved(LOT_2A);
    let before = rows(&path);
    std::fs::create_dir(folder.path().join("playprint.v2.bak.tmp")).unwrap();
    assert!(matches!(Store::open(&path), Err(StoreError::Backup(_))));
    assert_eq!((version(&path), rows(&path)), (2, before));
}
