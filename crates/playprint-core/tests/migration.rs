//! A database really created by lot 1 (`tests/data/lot-1.db`, written by the
//! code of commit 088b122 with fictional games) opened by the current version.

use std::path::{Path, PathBuf};

use chrono::Utc;
use playprint_core::engine::Change;
use playprint_core::observe::{Clock, Foreground, Moment, Observer, ProcessId};
use playprint_core::report::report;
use playprint_core::rules::Rules;
use playprint_core::store::{Step, Store, StoreError, Theme};
use playprint_core::tracker::{Status, Tracker};
use rusqlite::Connection;
use tempfile::TempDir;

const LOT_1: &[u8] = include_bytes!("data/lot-1.db");
/// Written by the code of commit 4cbc7ac, also with fictional games.
const LOT_2A: &[u8] = include_bytes!("data/lot-2a.db");
/// Written by the code of commit b7c3ae7, also with fictional games: two found by
/// Steam, one of them played, one added and played, one ignored.
const LOT_3C: &[u8] = include_bytes!("data/lot-3c.db");
/// Written by the code of commit c1503af (0.2.0), also with fictional games: one
/// found by Steam and played, one whose file and name the player gave, one never
/// played, one added by hand, one ignored after a session.
const LOT_2B: &[u8] = include_bytes!("data/lot-2b.db");
/// The same code, opened once and quit: neither a game nor a session.
const LOT_2B_EMPTY: &[u8] = include_bytes!("data/lot-2b-empty.db");
const CURRENT: i64 = 5;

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
    assert_eq!((version(&path), version(&copy)), (CURRENT, 1));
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
    assert_eq!((version(&path), version(&copy)), (CURRENT, 2));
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

#[test]
fn lot_3c_data_opens_with_the_same_games_sessions_and_choices() {
    let (folder, path) = saved(LOT_3C);
    assert_eq!(version(&path), 3);
    let before = rows(&path);
    assert_eq!(before.len(), 4 + 2 + 2 + 2);

    let store = Store::open(&path).unwrap();
    assert_eq!(store.theme().unwrap(), Theme::Dark);
    assert!(!store.cover_download().unwrap());
    assert_eq!(store.nickname().unwrap(), None);
    let games = store.games().unwrap();
    // Nobody confirmed anything there: a detected game is not asked of Steam.
    assert!(games.iter().all(|game| !game.confirmed));
    assert_eq!(games.iter().filter(|game| game.ignored).count(), 1);
    assert_eq!(games.iter().filter(|game| game.title.is_some()).count(), 2);
    let report = report(&store.sessions().unwrap(), &Utc);
    assert_eq!((report.total_ms, report.sessions), (2_554_321, 2));
    drop(store);
    let copy = folder.path().join("playprint.v3.bak");
    assert_eq!((version(&path), version(&copy)), (CURRENT, 3));
    assert_eq!((rows(&path), rows(&copy)), (before.clone(), before));
}

#[test]
fn without_a_copy_lot_3c_data_stays_as_it_was() {
    let (folder, path) = saved(LOT_3C);
    let before = rows(&path);
    std::fs::create_dir(folder.path().join("playprint.v3.bak.tmp")).unwrap();
    assert!(matches!(Store::open(&path), Err(StoreError::Backup(_))));
    assert_eq!((version(&path), rows(&path)), (3, before));
}

#[test]
fn version_0_2_0_data_opens_with_the_same_games_names_and_hours() {
    let (folder, path) = saved(LOT_2B);
    assert_eq!(version(&path), 3);
    let before = rows(&path);

    let store = Store::open(&path).unwrap();
    assert_eq!(store.first_launch().unwrap(), None);
    assert!(store.is_active().unwrap());
    assert!(!store.paused().unwrap());
    let games = store.games().unwrap();
    let named = |name: &str| games.iter().find(|game| game.name == name).unwrap();
    assert_eq!(games.len(), 5);
    assert!(named("Vieux Donjon").ignored);
    assert_eq!(games.iter().filter(|game| game.ignored).count(), 1);
    // The name the player gave, not the one of the store.
    let comet = named("Ma comète");
    assert_eq!(comet.title.as_ref().unwrap().id, "900002");

    let report = report(&store.sessions().unwrap(), &Utc);
    assert_eq!((report.total_ms, report.sessions), (15_300_821, 5));
    assert_eq!(
        report.by_game[&named("Lune Rousse").id].duration_ms,
        9_000_321
    );
    assert_eq!(report.by_game[&comet.id].duration_ms, 4_200_000);
    drop(store);
    let copy = folder.path().join("playprint.v3.bak");
    assert_eq!((rows(&path), rows(&copy)), (before.clone(), before));
}

#[test]
fn version_0_2_0_without_any_session_is_not_a_new_player() {
    let (_folder, path) = saved(LOT_2B_EMPTY);
    assert_eq!((version(&path), rows(&path).len()), (3, 0));
    let mut store = Store::open(&path).unwrap();
    assert_eq!(store.first_launch().unwrap(), None);
    assert!(store.is_active().unwrap());
    assert!(!store.paused().unwrap());
    let key = r"d:\jeux\potager\potager.exe".to_owned();
    store
        .add_game("Potager", r"D:\Jeux\Potager\potager.exe", &[key], 0)
        .unwrap();
    drop(store);
    let game = r"D:\Jeux\Potager\potager.exe";
    let (before, after, status) = play_a_minute(&path, game, false);
    assert_eq!((before, after), (0, 60_000));
    assert!(matches!(status, Status::InGame { .. }));
}

/// A PC where one program stays in front, two seconds later at each look.
struct Playing {
    now: std::sync::atomic::AtomicU64,
    path: &'static str,
}

struct Shared(std::sync::Arc<Playing>);

impl Clock for Shared {
    fn now(&self) -> Moment {
        let mono_ms = self.0.now.load(std::sync::atomic::Ordering::Relaxed);
        Moment {
            mono_ms,
            utc_ms: 1_800_000_000_000 + mono_ms as i64,
        }
    }
}

impl Observer for Shared {
    fn foreground(&mut self) -> Foreground {
        Foreground::Process {
            id: ProcessId { pid: 1, created: 1 },
            path: self.0.path.into(),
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

/// Total before, then after a minute of the game, and the status then.
fn play_a_minute(path: &Path, game: &'static str, resume: bool) -> (u64, u64, Status) {
    let pc = std::sync::Arc::new(Playing {
        now: 0.into(),
        path: game,
    });
    let mut tracker = Tracker::new(
        Store::open(path).unwrap(),
        Box::new(Shared(pc.clone())),
        Box::new(Shared(pc.clone())),
    )
    .unwrap();
    let overview = tracker.overview(&Utc).unwrap();
    assert!(overview.active, "an earlier version was already tracking");
    assert_eq!(overview.first_launch, None);
    if resume {
        tracker.set_paused(false);
    }
    for _ in 0..30 {
        tracker.tick();
        pc.now
            .fetch_add(2_000, std::sync::atomic::Ordering::Relaxed);
    }
    let status = tracker.status();
    tracker.stop();
    let after = tracker.overview(&Utc).unwrap().total_ms;
    (overview.total_ms, after, status)
}

#[test]
fn whoever_already_played_is_asked_nothing_and_keeps_counting() {
    for (database, game) in [
        (LOT_1, r"E:\Hollow Quest\hollow.exe"),
        (LOT_2B, r"D:\Jeux\Lune Rousse\lune.exe"),
        (LOT_3C, r"D:\Jeux\Potager\potager.exe"),
    ] {
        let (_folder, path) = saved(database);
        let (before, after, status) = play_a_minute(&path, game, false);
        assert_eq!(after - before, 60_000);
        assert!(matches!(status, Status::InGame { .. }));
    }
    // Paused before the update, paused after it, until the player resumes.
    let (_folder, path) = saved(LOT_2A);
    let etoile = r"D:\Jeux\Etoile\etoile.exe";
    let (before, after, status) = play_a_minute(&path, etoile, false);
    assert_eq!((after, status), (before, Status::Paused));
    let (before, after, status) = play_a_minute(&path, etoile, true);
    assert_eq!(after - before, 60_000);
    assert!(matches!(status, Status::InGame { .. }));
}

/// The updates came before the hidden games: what the old Playprint wrote right
/// before the setup is read after the change of schema.
#[test]
fn what_an_update_left_is_read_after_the_games_can_be_hidden() {
    let (folder, path) = saved(LOT_3C);
    // The fourth version, as it was released.
    let fourth = "ALTER TABLE games ADD COLUMN confirmed INTEGER NOT NULL DEFAULT 0 CHECK (confirmed IN (0, 1));
        PRAGMA user_version = 4;";
    let write = "INSERT INTO preferences VALUES ('update_check', '1'), ('update_checked', '5'),
        ('update_installing', ?1)";
    let mark = "9.1.0\n9.0.0\none.playprint";
    let connection = Connection::open(&path).unwrap();
    connection.execute_batch(fourth).unwrap();
    connection.execute(write, [mark]).unwrap();
    drop(connection);
    let before = rows(&path);
    let store = Store::open(&path).unwrap();
    assert_eq!(version(&path), CURRENT);
    assert!(folder.path().join("playprint.v4.bak").exists());
    let installing = store.update_installing().unwrap().unwrap();
    assert_eq!(
        (&*installing.version, &*installing.from),
        ("9.1.0", "9.0.0")
    );
    assert_eq!(store.update_check().unwrap(), Some(true));
    assert!(store.hidden_games().unwrap().is_empty());
    drop(store);
    assert_eq!(rows(&path), before);
}

#[test]
fn only_a_new_database_starts_with_the_first_launch() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("playprint.db");
    for _ in 0..2 {
        let store = Store::open(&path).unwrap();
        assert_eq!(store.first_launch().unwrap(), Some(Step::Welcome));
        assert!(!store.is_active().unwrap());
    }
    assert_eq!(version(&path), CURRENT);
}
