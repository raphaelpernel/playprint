//! Invented data in temporary folders. A crash is simulated: at each step, the
//! folder is copied as it is on the disk, and the copy is opened like at the
//! next start.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use chrono::Utc;
use image::ImageFormat;
use tempfile::TempDir;

use super::file::tests::{body, sealed};
use super::*;
use crate::chosen::GameFile;
use crate::covers::{Caches, Cancel, Failed, Reply, Transport};
use crate::detection::{Detection, once_free};
use crate::engine::Change;
use crate::observe::{Clock, Foreground, Moment, Observer, ProcessId};
use crate::sources::place::tests::junction;
use crate::stats::Period;
use crate::store::{CardChoice, Installing, Step as LaunchStep, Store, Theme};
use crate::tracker::{GameState, Status};

const NOW: i64 = 1_800_000_000_000;
const OPENING: u64 = 1;
const SAID: &str = "2027-01-15 09h00m00";

struct Pc {
    now: Moment,
    foreground: Option<String>,
    looks: usize,
}

#[derive(Clone)]
struct Computer(Arc<Mutex<Pc>>);

impl Clock for Computer {
    fn now(&self) -> Moment {
        self.0.lock().unwrap().now
    }
}

impl Observer for Computer {
    fn foreground(&mut self) -> Foreground {
        let mut pc = self.0.lock().unwrap();
        pc.looks += 1;
        pc.foreground
            .clone()
            .map_or(Foreground::None, |path| Foreground::Process {
                id: ProcessId { pid: 1, created: 1 },
                path,
            })
    }
    fn is_running(&mut self, _: ProcessId) -> bool {
        true
    }
    fn session_locked(&mut self) -> Option<bool> {
        self.0.lock().unwrap().looks += 1;
        Some(false)
    }
    fn programs(&mut self) -> Option<Vec<String>> {
        unreachable!()
    }
}

struct NoNetwork;

impl Transport for NoNetwork {
    fn get(&self, _: &str, _: usize, _: &Cancel) -> Result<Reply, Failed> {
        Err(Failed)
    }
}

/// One PC with Playprint on it.
struct Bench {
    folder: TempDir,
    computer: Computer,
    vault: Vault,
    covers: Covers,
    held: Held,
}

impl Bench {
    /// Playprint was just installed.
    fn new() -> Self {
        Self::on(TempDir::new().unwrap())
    }

    fn on(folder: TempDir) -> Self {
        let computer = Computer(Arc::new(Mutex::new(Pc {
            now: Moment {
                mono_ms: 0,
                utc_ms: NOW,
            },
            foreground: None,
            looks: 0,
        })));
        let vault = Vault::new(folder.path().join("data"));
        let tracker = vault.open(|database| open(database, &computer)).unwrap();
        let name = tracker.covers_folder().unwrap();
        vault.tidy(&name);
        let caches = Caches::under(folder.path());
        let covers = Covers::new(vault.covers(&name), caches, Box::new(NoNetwork));
        Self {
            computer,
            covers,
            held: Mutex::new(Ok(tracker)),
            vault,
            folder,
        }
    }

    /// Two games, one with the player's picture, and three sessions.
    fn player() -> Self {
        let bench = Self::new();
        bench.with(|tracker| tracker.finish_first_launch(true, None, None).unwrap());
        let (one, two) = (bench.add("Lune Rousse"), bench.add("Vieux Donjon"));
        bench.play(Some("Lune Rousse"), 600);
        bench.play(None, 200);
        bench.play(Some("Vieux Donjon"), 60);
        bench.play(None, 200);
        bench.play(Some("Lune Rousse"), 10);
        bench.play(None, 200);
        bench.with(|tracker| {
            tracker.set_nickname("Zoé").unwrap();
            tracker.set_theme(Theme::Dark).unwrap();
            tracker.set_ignored(two, true).unwrap();
            tracker.set_hidden_games(&[two].into()).unwrap();
            let choice = CardChoice {
                covers: false,
                with_nickname: true,
                nickname: Some("Zo".into()),
            };
            tracker.set_card_choice(choice).unwrap();
        });
        bench.draw(one, 30);
        bench
    }

    fn with<T>(&self, action: impl FnOnce(&mut Tracker) -> T) -> T {
        super::with(&self.held, action).unwrap()
    }

    fn exe(&self, name: &str) -> PathBuf {
        let path = self.folder.path().join("games").join(format!("{name}.exe"));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "").unwrap();
        path
    }

    fn add(&self, name: &str) -> GameId {
        let file = GameFile::check(&self.exe(name)).unwrap();
        self.with(|tracker| tracker.add_game(name, &file).unwrap().game)
    }

    fn play(&self, name: Option<&str>, seconds: u64) {
        self.play_file(name.map(|name| self.exe(name)), seconds);
    }

    fn play_file(&self, path: Option<PathBuf>, seconds: u64) {
        let path = path.map(|path| path.to_string_lossy().into_owned());
        self.computer.0.lock().unwrap().foreground = path;
        for _ in 0..seconds / 2 {
            let _ = super::with(&self.held, Tracker::tick);
            let now = &mut self.computer.0.lock().unwrap().now;
            now.mono_ms += 2_000;
            now.utc_ms += 2_000;
        }
    }

    fn draw(&self, game: GameId, width: u32) {
        let mut png = io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(width, 40, image::Rgb([1, 2, 3]))
            .write_to(&mut png, ImageFormat::Png)
            .unwrap();
        let image = PlayerImage::from_backup(&png.into_inner()).unwrap();
        self.covers.keep_player_image(game, &image).unwrap();
    }

    fn total_seconds(&self) -> u64 {
        self.with(|tracker| tracker.overview(&Utc).unwrap().total_ms / 1000)
    }

    fn looks(&self) -> usize {
        self.computer.0.lock().unwrap().looks
    }

    /// Outside of Playprint's folder, like where a player saves.
    fn elsewhere(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    fn save(&self, name: &str) -> PathBuf {
        let path = self.elsewhere(name);
        self.vault.save(&self.covers, &path, NOW).unwrap();
        path
    }

    fn restore(&self, source: &Path) -> Result<PathBuf, VaultError> {
        let staged = self.vault.inspect(source)?;
        self.vault
            .restore(&self.held, &self.covers, staged, (NOW, SAID), |commit| {
                let folder = commit()?;
                self.covers.use_folder(folder);
                Ok(())
            })
    }

    fn erase(&self) -> Result<(), VaultError> {
        self.vault.mark_erasing()?;
        self.vault
            .erase(&self.held, |database| open(database, &self.computer))?;
        self.covers.use_folder(self.vault.covers(FIRST_COVERS));
        Ok(())
    }

    fn picture_width(&self, game: GameId) -> Option<u32> {
        self.covers.kept(game).cover.map(|image| image.width)
    }

    fn state(&self) -> String {
        let name = self.with(|tracker| tracker.covers_folder().unwrap());
        assert_eq!(self.covers.folder(), self.vault.covers(&name));
        state(&self.vault, &self.covers)
    }

    fn data(&self) -> PathBuf {
        self.folder.path().join("data")
    }

    fn names(&self) -> Vec<String> {
        let entries = self.vault.entries().unwrap();
        let mut names: Vec<_> = entries.into_iter().map(|(name, _)| name).collect();
        names.sort();
        names
    }
}

fn open(database: &Path, computer: &Computer) -> Result<Tracker, String> {
    let store = Store::open(database).map_err(|error| error.to_string())?;
    let (clock, observer) = (computer.clone(), computer.clone());
    Tracker::new(store, Box::new(clock), Box::new(observer)).map_err(|error| error.to_string())
}

/// Every row that a backup holds, read without our code.
fn rows(database: &Path) -> String {
    let connection =
        Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let mut all = String::new();
    for query in [
        "SELECT concat_ws('|', id, name, path, created_utc_ms, ignored, confirmed, hidden) FROM games",
        "SELECT concat_ws('|', path_key, game_id) FROM rules",
        "SELECT concat_ws('|', source, source_id, game_id, folder, folder_key, file, known)
         FROM titles",
        "SELECT concat_ws('|', game_id, path_key) FROM title_files",
        "SELECT concat_ws('|', id, game_id) FROM sessions",
        "SELECT concat_ws('|', id, session_id, start_utc_ms, end_utc_ms, duration_ms)
         FROM segments",
        "SELECT concat_ws('|', key, value) FROM preferences
         WHERE key NOT IN ('tracking', 'first_launch', 'paused', 'covers_folder')",
        "SELECT concat_ws('|', name, seq) FROM sqlite_sequence",
    ] {
        let mut statement = connection.prepare(query).unwrap();
        let found = statement.query_map([], |row| row.get::<_, String>(0));
        let mut found: Vec<_> = found.unwrap().map(Result::unwrap).collect();
        found.sort();
        writeln!(all, "{}", found.join("\n")).unwrap();
    }
    all
}

/// The rows and the pictures together: what must be all old or all new.
fn state(vault: &Vault, covers: &Covers) -> String {
    let mut all = rows(&vault.database());
    for game in game_ids(&vault.database()).unwrap() {
        let art = covers.kept(game);
        writeln!(all, "{game} {:?}", art.cover.map(|image| image.width)).unwrap();
        assert!(!art.player_damaged);
    }
    all
}

/// The folder as a crash would leave it now.
fn crashed(data: &Path) -> TempDir {
    fn copy(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for file in from.read_dir().unwrap() {
            let file = file.unwrap();
            let (from, to) = (file.path(), to.join(file.file_name()));
            if file.file_type().unwrap().is_dir() {
                copy(&from, &to);
            // The index of the log is locked, and made again when missing.
            } else if !file.file_name().to_string_lossy().ends_with("-shm") {
                fs::copy(from, to).unwrap();
            }
        }
    }
    let folder = TempDir::new().unwrap();
    copy(data, &folder.path().join("data"));
    folder
}

/// Fails at `failing`, and keeps the disk as it is at every step.
type Disks = Arc<Mutex<Vec<(Step, TempDir)>>>;

fn watch(bench: &mut Bench, failing: Option<Step>) -> Disks {
    let disks = Disks::default();
    let (kept, data) = (disks.clone(), bench.data());
    bench.vault.probe = Box::new(move |step| {
        kept.lock().unwrap().push((step, crashed(&data)));
        if Some(step) == failing {
            Err(ErrorKind::StorageFull.into())
        } else {
            Ok(())
        }
    });
    disks
}

const SAVING_STEPS: [Step; 4] = [Step::Snapshot, Step::Write, Step::Pictures, Step::Place];

#[test]
fn a_restored_entry_of_a_launcher_keeps_its_hours_and_counts_no_more() {
    let old = Bench::new();
    old.with(|tracker| tracker.finish_first_launch(true, None, None).unwrap());
    // Accepted by an earlier version.
    let launcher = old.exe("Battle.net");
    let file = GameFile {
        keys: crate::path::keys_for(&launcher).unwrap(),
        path: launcher,
    };
    old.with(|tracker| {
        let game = tracker.add_game("Lune Rousse", &file).unwrap().game;
        let changes = [
            Change::Open { game },
            Change::StartSegment { start_utc_ms: NOW },
            Change::Extend {
                end_utc_ms: NOW + 60_000,
                duration_ms: 60_000,
            },
            Change::Close,
        ];
        tracker.apply_as_before(&changes);
    });
    let saved = old.save("mine.playprint");

    let new = Bench::new();
    new.restore(&saved).unwrap();
    new.with(|tracker| tracker.activate().unwrap());
    new.play(Some("Battle.net"), 120);
    assert_eq!(new.total_seconds(), 60);
    let state = new.with(|tracker| tracker.overview(&Utc).unwrap().games[0].state);
    assert_eq!(state, GameState::Launcher);
}

#[test]
fn a_backup_brings_everything_to_another_pc() {
    let old = Bench::player();
    let file = old.save("mine.playprint");
    let held = old.vault.inspect(&file).unwrap();
    // The 10 seconds of the third session do not count, as on the screens.
    let summary = Summary {
        made_utc_ms: NOW,
        games: 2,
        total_ms: 660_000,
        sessions: 2,
        last_utc_ms: held.summary.last_utc_ms,
    };
    assert_eq!(held.summary, summary);
    drop(held);
    assert_eq!(
        old.names(),
        [
            "covers",
            "playprint.db",
            "playprint.db-shm",
            "playprint.db-wal"
        ]
    );

    let new = Bench::new();
    new.with(|tracker| tracker.finish_first_launch(true, None, None).unwrap());
    let copy = new.restore(&file).unwrap();
    assert_eq!(new.state(), old.state());
    assert_eq!(new.total_seconds(), 660);
    assert_eq!(new.picture_width(1), Some(30));
    let overview = new.with(|tracker| tracker.overview(&Utc).unwrap());
    assert_eq!(overview.nickname.as_deref(), Some("Zoé"));
    assert_eq!(new.with(|tracker| tracker.theme().unwrap()), Theme::Dark);
    assert!(copy.starts_with(new.data().join(COPIES)) && copy.exists());
    assert_eq!(new.vault.last_copy(), Some(copy));

    // The same after a restart, and its games count at once.
    new.with(Tracker::stop);
    let Bench { folder, held, .. } = new;
    drop(held);
    let new = Bench::on(folder);
    assert_eq!(new.state(), old.state());
    let game = old.exe("Lune Rousse").to_string_lossy().into_owned();
    new.computer.0.lock().unwrap().foreground = Some(game);
    new.with(Tracker::tick);
    new.computer.0.lock().unwrap().now.mono_ms += 2_000;
    new.with(Tracker::tick);
    let status = new.with(|tracker| tracker.status());
    assert!(matches!(status, Status::InGame { game } if game == "Lune Rousse"));
}

#[test]
fn saving_in_the_middle_of_a_game_changes_nothing_to_its_time() {
    let mut bench = Bench::player();
    bench.play(Some("Lune Rousse"), 100);
    // The tracking keeps its rhythm at every step of the save.
    let ticks = Arc::new(AtomicUsize::new(0));
    let held = std::mem::replace(&mut bench.held, Mutex::new(Err(String::new())));
    let held = Arc::new(held);
    let (counted, tracker) = (ticks.clone(), held.clone());
    let computer = bench.computer.clone();
    bench.vault.probe = Box::new(move |_| {
        // Would wait for ever if the save held the tracker.
        for _ in 0..10 {
            lock(&tracker).as_mut().unwrap().tick();
            let now = &mut computer.0.lock().unwrap().now;
            now.mono_ms += 2_000;
            now.utc_ms += 2_000;
            counted.fetch_add(1, Ordering::Relaxed);
        }
        Ok(())
    });
    let file = bench.save("mine.playprint");
    assert_eq!(ticks.load(Ordering::Relaxed), 40);
    let staged = bench.vault.inspect(&file).unwrap();
    // One consistent moment: the last saved point, at most 15 seconds before.
    let running = staged.summary.total_ms / 1000 - 660;
    assert!((85..=120).contains(&running), "{running}");
    drop(staged);
    lock(&held).as_mut().unwrap().stop();
    let total = lock(&held)
        .as_mut()
        .unwrap()
        .overview(&Utc)
        .unwrap()
        .total_ms;
    assert_eq!(total / 1000, 660 + 100 + 80);
}

#[test]
fn a_save_that_fails_leaves_the_earlier_file_and_nothing_else() {
    let mut bench = Bench::player();
    let file = bench.save("mine.playprint");
    let before = fs::read(&file).unwrap();
    let data = bench.state();
    bench.play(None, 10);
    for step in SAVING_STEPS {
        let disks = watch(&mut bench, Some(step));
        let error = bench.vault.save(&bench.covers, &file, NOW + 1).unwrap_err();
        assert!(error.to_string().contains("assez de place"), "{error}");
        assert!(disks.lock().unwrap().iter().any(|(seen, _)| *seen == step));
        assert_eq!(fs::read(&file).unwrap(), before, "{step:?}");
        let mut left: Vec<_> = bench.folder.path().read_dir().unwrap().collect();
        left.retain(|entry| entry.as_ref().unwrap().file_type().unwrap().is_file());
        assert_eq!(left.len(), 1, "{step:?}: only the earlier file");
        assert_eq!(bench.state(), data);
        assert!(!bench.names().iter().any(|name| name.ends_with(".tmp")));
    }
    // Until the last moment, the file under its name is the earlier one.
    let disks = watch(&mut bench, None);
    bench.vault.save(&bench.covers, &file, NOW + 1).unwrap();
    assert_eq!(disks.lock().unwrap().len(), SAVING_STEPS.len());
    assert_ne!(fs::read(&file).unwrap(), before);
}

#[test]
fn a_refused_place_is_said_and_changes_nothing() {
    let bench = Bench::player();
    let before = bench.state();
    let save = |path: &Path| bench.vault.save(&bench.covers, path, NOW).unwrap_err();
    for own in ["playprint.db", "covers/1/mine.playprint", "mine.playprint"] {
        let error = save(&bench.data().join(own));
        assert!(matches!(error, VaultError::OwnFolder), "{own}: {error}");
    }
    let nowhere = save(&bench.elsewhere("nowhere/mine.playprint"));
    assert_eq!(nowhere.to_string(), "Ce dossier est introuvable.");
    // A folder has this name.
    fs::create_dir(bench.elsewhere("taken.playprint")).unwrap();
    save(&bench.elsewhere("taken.playprint"));
    assert_eq!(bench.state(), before);
}

/// The database of a backup, changed by `change`, in a well-formed file.
fn forged(bench: &Bench, change: impl FnOnce(&Connection)) -> Vec<u8> {
    let copy = bench.elsewhere("forged.db");
    let _ = fs::remove_file(&copy);
    snapshot(&bench.vault.database(), &copy).unwrap();
    let connection = Connection::open(&copy).unwrap();
    change(&connection);
    drop(connection);
    sealed(1, NOW, &body(&fs::read(&copy).unwrap(), &[]))
}

#[test]
fn a_file_that_is_not_right_is_refused_and_changes_nothing() {
    let bench = Bench::player();
    let good = fs::read(bench.save("good.playprint")).unwrap();
    let before = (bench.state(), bench.names());
    let source = bench.elsewhere("bad.playprint");
    let refused = |bytes: &[u8]| {
        fs::write(&source, bytes).unwrap();
        let error = bench.vault.inspect(&source).unwrap_err();
        assert_eq!((bench.state(), bench.names()), before);
        error
    };

    for other in [
        &b""[..],
        b"x",
        b"PK\x03\x04 a zip, long enough to be read by us",
        b"SQLite format 3\0",
    ] {
        assert!(matches!(refused(other), VaultError::NotABackup));
    }
    // Cut anywhere, one byte too many, or one bit changed anywhere.
    for part in 1..40 {
        let cut = refused(&good[..good.len() * part / 40]);
        assert!(matches!(cut, VaultError::Damaged), "{part}: {cut}");
    }
    assert!(matches!(
        refused(&good[..good.len() - 1]),
        VaultError::Damaged
    ));
    assert!(matches!(refused(&good[..17]), VaultError::Damaged));
    assert!(matches!(
        refused(&[&good[..], b"x"].concat()),
        VaultError::Damaged
    ));
    for part in 0..40 {
        let mut damaged = good.clone();
        damaged[20 + (good.len() - 21) * part / 39] ^= 4;
        assert!(matches!(refused(&damaged), VaultError::Damaged), "{part}");
    }

    assert!(matches!(
        refused(&sealed(2, NOW, b"anything")),
        VaultError::Newer
    ));
    let newer = forged(&bench, |db| {
        db.pragma_update(None, "user_version", 99).unwrap()
    });
    assert!(matches!(refused(&newer), VaultError::Newer));
    assert!(matches!(
        refused(&sealed(0, NOW, b"anything")),
        VaultError::Damaged
    ));

    let folder = bench.vault.inspect(bench.folder.path()).unwrap_err();
    assert!(matches!(folder, VaultError::NotABackup));
    let missing = bench
        .vault
        .inspect(&bench.elsewhere("missing"))
        .unwrap_err();
    assert!(matches!(missing, VaultError::Missing));

    // Far too large, told from its length alone.
    fs::write(&source, &good).unwrap();
    let large = File::options().write(true).open(&source).unwrap();
    large.set_len(file::MAX_FILE + 1).unwrap();
    drop(large);
    let error = bench.vault.inspect(&source).unwrap_err();
    assert!(matches!(error, VaultError::TooLarge));
    assert_eq!((bench.state(), bench.names()), before);
}

#[test]
fn a_well_formed_file_with_a_wrong_content_is_refused() {
    let bench = Bench::player();
    let before = (bench.state(), bench.names());
    let source = bench.elsewhere("forged.playprint");
    let inspect = |bytes: &[u8]| {
        fs::write(&source, bytes).unwrap();
        bench.vault.inspect(&source).map(drop)
    };
    assert!(inspect(&forged(&bench, |_| ())).is_ok());
    let name = "x".repeat(5000);
    for change in [
        "CREATE TRIGGER t AFTER INSERT ON games BEGIN DELETE FROM sessions; END",
        "CREATE VIEW v AS SELECT * FROM games",
        "CREATE TABLE more (id INTEGER)",
        "DROP TABLE rules",
        "ALTER TABLE games ADD COLUMN more TEXT",
        "PRAGMA user_version = 0",
        "PRAGMA user_version = 3",
        "PRAGMA user_version = -1",
        "UPDATE segments SET end_utc_ms = 9000000000000000",
        "UPDATE segments SET start_utc_ms = 0",
        "UPDATE segments SET start_utc_ms = -1",
        "UPDATE segments SET duration_ms = 9000000000000000000",
        // No clock goes back so far while a game is counted for ten minutes.
        "UPDATE segments SET end_utc_ms = start_utc_ms - 7200000",
        "UPDATE segments SET end_utc_ms = end_utc_ms + 86400000",
        // A second in ten minutes, or more than a year in one go.
        "UPDATE segments SET duration_ms = 1000",
        "UPDATE segments SET duration_ms = 40000000000,
                             end_utc_ms = start_utc_ms + 40000000000",
        // A session that goes on after the next one.
        "INSERT INTO segments (session_id, start_utc_ms, end_utc_ms, duration_ms)
         VALUES (1, 1800000900000, 1800000960000, 60000)",
        // More than a hundred years together.
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 102)
         INSERT INTO segments (session_id, start_utc_ms, end_utc_ms, duration_ms)
         SELECT 3, i, i + 31622400000, 31622400000 FROM n",
        "PRAGMA foreign_keys = OFF; UPDATE sessions SET game_id = 77",
        "PRAGMA foreign_keys = OFF; INSERT INTO games VALUES (-1, 'x', '', 0, 0, 0, 0)",
        "INSERT INTO games VALUES (5000000000, 'x', '', 0, 0, 0, 0)",
        "PRAGMA ignore_check_constraints = ON; UPDATE games SET ignored = 7",
        "UPDATE sqlite_sequence SET seq = 9223372036854775807",
        "UPDATE sqlite_sequence SET seq = 'x'",
        "UPDATE games SET name = CAST(x'ff' AS TEXT)",
        "INSERT OR REPLACE INTO preferences VALUES ('nickname', 'a name of more than thirty letters')",
        "INSERT OR REPLACE INTO preferences VALUES ('card_nickname', 'a name of more than thirty letters')",
        &format!("UPDATE games SET name = '{name}'"),
    ] {
        let error = inspect(&forged(&bench, |db| db.execute_batch(change).unwrap()));
        assert!(
            matches!(error, Err(VaultError::Damaged)),
            "{}: {error:?}",
            &change[..change.len().min(80)]
        );
        assert_eq!((bench.state(), bench.names()), before);
    }

    let copy = bench.elsewhere("plain.db");
    snapshot(&bench.vault.database(), &copy).unwrap();
    let database = fs::read(&copy).unwrap();
    let picture = bench.covers.player_picture(1).unwrap().unwrap();
    let with =
        |pictures: &[(GameId, Vec<u8>)]| inspect(&sealed(1, NOW, &body(&database, pictures)));
    assert!(with(&[(1, picture.clone()), (2, Vec::new())]).is_ok());
    // Another game, the same one twice, and something that is no picture.
    assert!(with(&[(3, picture.clone())]).is_err());
    assert!(with(&[(1, picture.clone()), (1, picture.clone())]).is_err());
    assert!(with(&[(1, b"<html>".to_vec())]).is_err());
    assert!(with(&[(1, picture[..picture.len() / 2].to_vec())]).is_err());
    let absurd = sealed(1, i64::MAX, &body(&database, &[]));
    assert!(inspect(&absurd).is_err());
    let not_a_database = sealed(1, NOW, &body(b"neither a database", &[]));
    assert!(inspect(&not_a_database).is_err());
    let more = [body(&database, &[]), b"more".to_vec()].concat();
    assert!(inspect(&sealed(1, NOW, &more)).is_err());
    assert_eq!((bench.state(), bench.names()), before);
}

impl Bench {
    /// The clock of Windows is set, by the player or by a synchronisation.
    fn set_clock(&self, by_ms: i64) {
        self.computer.0.lock().unwrap().now.utc_ms += by_ms;
    }
}

const HOUR: i64 = 3_600_000;

/// What the real engine writes when the clock of Windows moves is a good
/// backup, and its time is only what was played.
#[test]
fn a_backup_made_while_the_clock_moved_keeps_its_totals() {
    /// Between two halves of the same game, in milliseconds.
    const MOVES: [(&str, i64); 6] = [
        ("an hour back, as after another system", -HOUR),
        ("two hours forward", 2 * HOUR),
        ("back to before the first session", -400 * 24 * HOUR),
        ("ten years ahead", 3650 * 24 * HOUR),
        ("to 1965", -62 * 365 * 24 * HOUR),
        ("less than what ends a segment", -4_000),
    ];
    for (name, by) in MOVES {
        for put_right in [false, true] {
            let bench = Bench::player();
            bench.play(Some("Lune Rousse"), 300);
            bench.set_clock(by);
            bench.play(Some("Lune Rousse"), 300);
            bench.play(None, 200);
            if put_right {
                // This PC is right again: what it wrote is in its future or past.
                bench.set_clock(-by);
            }
            bench.play(Some("Vieux Donjon"), 60);
            bench.play(None, 200);
            // Vieux Donjon is ignored: only the 600 s count, but for the
            // moment around the change.
            let total = bench.total_seconds();
            assert!((660 + 590..=660 + 602).contains(&total), "{name}: {total}");
            same_everywhere(&bench, name);
        }
    }
}

#[test]
fn a_clock_that_drifts_inside_a_segment_is_a_good_backup() {
    // At the edge of what the engine takes for one segment, at each look.
    for (name, by) in [("back", -5_000), ("forward", 5_000)] {
        let bench = Bench::player();
        for _ in 0..200 {
            bench.play(Some("Lune Rousse"), 2);
            bench.set_clock(by);
        }
        bench.with(Tracker::stop);
        let database = Connection::open(bench.vault.database()).unwrap();
        let (span, duration): (i64, i64) = database
            .query_row(
                "SELECT end_utc_ms - start_utc_ms, duration_ms FROM segments
                 ORDER BY id DESC LIMIT 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        // One segment, whose dates say something else than its time.
        assert!(duration >= 398_000, "{name}: {duration}");
        assert_eq!(span < 0, by < 0, "{name}: {span}");
        assert!((span - duration).abs() > 900_000, "{name}: {span}");
        drop(database);
        same_everywhere(&bench, name);
    }
}

/// Saved, then restored twice on another PC.
fn same_everywhere(bench: &Bench, name: &str) {
    let total = bench.total_seconds();
    let source = bench.elsewhere("moved.playprint");
    let saved = bench.vault.save(&bench.covers, &source, NOW);
    let saved = saved.unwrap_or_else(|error| panic!("{name}: {error}"));
    assert_eq!(saved.total_ms / 1000, total, "{name}");
    let new = Bench::new();
    for _ in 0..2 {
        new.restore(&source).unwrap();
        assert_eq!(new.total_seconds(), total, "{name}");
        assert_eq!(new.state(), bench.state(), "{name}");
    }
}

#[test]
fn the_pictures_of_the_player_are_the_same_bytes_after_any_number_of_backups() {
    let bench = Bench::player();
    let noise = image::RgbImage::from_fn(61, 90, |x, y| {
        image::Rgb([(x * 97 + y * 31) as u8, (x * y * 13) as u8, (y * 171) as u8])
    });
    let see_through = image::RgbaImage::from_pixel(40, 60, image::Rgba([9, 8, 7, 100]));
    for (game, picture) in [
        (1, image::DynamicImage::ImageRgb8(noise)),
        (2, image::DynamicImage::ImageRgba8(see_through)),
    ] {
        let mut png = io::Cursor::new(Vec::new());
        picture.write_to(&mut png, ImageFormat::Png).unwrap();
        let path = bench.elsewhere("chosen.png");
        fs::write(&path, png.into_inner()).unwrap();
        let image = PlayerImage::read(&path).unwrap();
        bench.covers.keep_player_image(game, &image).unwrap();
    }
    let pictures = || [1, 2].map(|game| bench.covers.player_picture(game).unwrap().unwrap());
    let first = pictures();
    for cycle in 1..=3 {
        let file = bench.save("cycle.playprint");
        bench.restore(&file).unwrap();
        assert!(pictures() == first, "cycle {cycle}");
    }
}

#[test]
fn hundreds_of_hidden_games_are_still_a_good_backup() {
    let bench = Bench::new();
    let games: BTreeSet<_> = (0..400).map(|n| bench.add(&format!("Jeu {n}"))).collect();
    bench.with(|tracker| tracker.set_hidden_games(&games).unwrap());
    let source = bench.save("mine.playprint");
    bench.with(|tracker| {
        tracker.set_hidden_games(&BTreeSet::new()).unwrap();
        tracker.open_card(OPENING, Period::Week, &Utc).unwrap();
    });
    bench.restore(&source).unwrap();
    bench.with(|tracker| {
        let figures = tracker.share_figures(OPENING, Period::Week, &games, &Utc);
        assert!(figures.unwrap().is_none(), "the reading was of other data");
        let opened = tracker.open_card(OPENING + 1, Period::Week, &Utc);
        let opened = opened.unwrap().unwrap();
        assert_eq!(opened.hidden, games);
    });
}

/// Beside the target, nothing is left but what was there.
#[test]
fn an_image_is_saved_whole_or_not_at_all() {
    let bench = Bench::new();
    let folder = bench.elsewhere("pictures");
    fs::create_dir(&folder).unwrap();
    let target = folder.join("Playprint décembre 2026.png");
    let names = || folder.read_dir().unwrap().count();
    let save = |bytes: &[u8], wanted: bool| bench.vault.save_image(&target, bytes, true, || wanted);

    assert!(save(b"first", true).unwrap());
    assert_eq!(fs::read(&target).unwrap(), b"first");
    // A choice changed while it was written.
    assert!(!save(b"second", false).unwrap());
    assert_eq!((fs::read(&target).unwrap(), names()), (b"first".into(), 1));
    assert!(save(b"third", true).unwrap());
    assert_eq!((fs::read(&target).unwrap(), names()), (b"third".into(), 1));

    // Windows refuses to replace a file that must not change.
    let lock = |locked: bool| {
        let mut rights = target.metadata().unwrap().permissions();
        rights.set_readonly(locked);
        fs::set_permissions(&target, rights).unwrap();
    };
    lock(true);
    let refused = save(b"fourth", true);
    lock(false);
    if cfg!(windows) {
        assert!(refused.unwrap_err().to_string().contains("refuse"));
        assert_eq!((fs::read(&target).unwrap(), names()), (b"third".into(), 1));
    }

    let gone = bench.elsewhere("nowhere").join("a.png");
    let missing = bench
        .vault
        .save_image(&gone, b"x", true, || true)
        .unwrap_err();
    assert_eq!(missing.to_string(), "Ce dossier est introuvable.");
    let own = bench.data().join("a.png");
    let refused = bench.vault.save_image(&own, b"x", true, || true);
    assert!(matches!(refused, Err(VaultError::OwnFolder)));
    assert!(!own.exists());
}

/// `Playprint.png` in an empty folder.
fn picture(bench: &Bench) -> (PathBuf, PathBuf) {
    let folder = bench.elsewhere("pictures");
    fs::create_dir(&folder).unwrap();
    let target = folder.join("Playprint.png");
    (folder, target)
}

/// At each moment a choice may change, what the folder holds is empty or closed to
/// everyone else, and nothing is left after.
#[test]
fn an_image_dropped_at_any_moment_was_never_readable() {
    let bench = Bench::new();
    let (folder, target) = picture(&bench);
    let mut moments = Vec::new();
    let mut last_error = None;
    for dropped_at in 0.. {
        let asked = std::cell::Cell::new(0);
        let seen = std::cell::RefCell::new(Vec::new());
        let refusal = std::cell::Cell::new(None);
        let is_wanted = || {
            let files = folder.read_dir().unwrap().map(|one| one.unwrap());
            for file in files {
                let size = file.metadata().unwrap().len();
                seen.borrow_mut().push(size);
                if cfg!(windows) {
                    let refused = fs::read(file.path()).expect_err("another program reads it");
                    refusal.set(refused.raw_os_error());
                }
            }
            asked.set(asked.get() + 1);
            asked.get() <= dropped_at
        };
        let saved = bench.vault.save_image(&target, b"secret", true, is_wanted);
        if saved.unwrap() {
            last_error = refusal.get();
            break;
        }
        assert_eq!(folder.read_dir().unwrap().count(), 0);
        moments.push(seen.take());
    }
    // Before the file, before its content, once written, and before its name.
    assert_eq!(moments.len(), 4);
    assert!(moments[0].is_empty());
    assert_eq!(moments[1], [0]);
    if cfg!(windows) {
        // The last question comes once Windows would keep the file: it is in use (32),
        // no longer about to be deleted (5).
        assert_eq!(last_error, Some(32));
    }
    assert_eq!(fs::read(&target).unwrap(), b"secret");
}

#[test]
fn a_file_that_nobody_agreed_to_replace_stays() {
    let bench = Bench::new();
    let (folder, target) = picture(&bench);
    fs::write(&target, "mine").unwrap();
    let refused = bench.vault.save_image(&target, b"card", false, || true);
    let said = refused.unwrap_err().to_string();
    assert!(said.contains("« Playprint.png » existe déjà"), "{said}");
    assert_eq!(fs::read(&target).unwrap(), b"mine");

    // It comes while the image is written.
    for replace in [false, true] {
        fs::remove_file(&target).unwrap();
        let asked = std::cell::Cell::new(0);
        let comes = || {
            asked.set(asked.get() + 1);
            if asked.get() == 4 {
                fs::write(&target, "theirs").unwrap();
            }
            true
        };
        let refused = bench.vault.save_image(&target, b"card", replace, comes);
        assert!(matches!(refused, Err(VaultError::Taken(_))));
        assert_eq!(fs::read(&target).unwrap(), b"theirs");
        assert_eq!(folder.read_dir().unwrap().count(), 1);
    }
}

#[test]
fn a_draft_that_stays_is_tried_again_then_said() {
    let mut bench = Bench::new();
    let (folder, target) = picture(&bench);
    let tries = Arc::new(AtomicUsize::new(0));
    let failing = |times: usize| -> Probe {
        let tries = Arc::clone(&tries);
        tries.store(0, Ordering::Relaxed);
        Box::new(move |step| match step {
            Step::Place => Err(ErrorKind::StorageFull.into()),
            Step::Leave if tries.fetch_add(1, Ordering::Relaxed) < times => {
                Err(ErrorKind::PermissionDenied.into())
            }
            _ => Ok(()),
        })
    };
    bench.vault.probe = failing(3);
    let full = bench.vault.save_image(&target, b"card", true, || true);
    assert!(
        full.unwrap_err()
            .to_string()
            .contains("plus assez de place")
    );
    assert_eq!(tries.load(Ordering::Relaxed), 4);
    assert_eq!(folder.read_dir().unwrap().count(), 0);

    bench.vault.probe = failing(usize::MAX);
    let left = bench.vault.save_image(&target, b"card", true, || true);
    let said = left.unwrap_err().to_string();
    assert!(
        said.contains("Playprint.png.") && said.contains(".tmp »"),
        "{said}"
    );
}

/// The name of the draft, once free, may be taken by anyone.
#[test]
fn only_our_own_draft_is_deleted() {
    let mut bench = Bench::new();
    let (folder, target) = picture(&bench);
    let name = folder.join(format!("Playprint.png.{}-0.tmp", std::process::id()));
    let took = Arc::new(AtomicUsize::new(0));
    let (theirs, taken) = (name.clone(), Arc::clone(&took));
    bench.vault.probe = Box::new(move |step| match step {
        Step::Place => Err(ErrorKind::StorageFull.into()),
        Step::Leave => {
            if fs::write(&theirs, "theirs").is_ok() {
                taken.store(1, Ordering::Relaxed);
            }
            Ok(())
        }
        _ => Ok(()),
    });
    let full = bench.vault.save_image(&target, b"card", true, || true);
    assert!(full.is_err());
    assert_eq!(name.exists(), took.load(Ordering::Relaxed) == 1);
}

#[test]
fn a_disk_without_the_deletion_mark_still_saves_and_cleans_up() {
    let mut bench = Bench::new();
    let (folder, target) = picture(&bench);
    bench.vault.probe = Box::new(|step| match step {
        Step::Mark => Err(ErrorKind::Unsupported.into()),
        _ => Ok(()),
    });
    let asked = std::cell::Cell::new(0);
    let until_written = || {
        asked.set(asked.get() + 1);
        asked.get() < 3
    };
    let dropped = bench
        .vault
        .save_image(&target, b"card", true, until_written);
    assert!(!dropped.unwrap());
    assert_eq!(folder.read_dir().unwrap().count(), 0);
    assert!(
        bench
            .vault
            .save_image(&target, b"card", true, || true)
            .unwrap()
    );
    assert_eq!(fs::read(&target).unwrap(), b"card");
}

#[test]
fn no_path_of_a_backup_is_ever_opened() {
    let bench = Bench::player();
    let outside = bench.elsewhere("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("game.exe"), "").unwrap();
    let forged = forged(&bench, |db| {
        for (game, folder) in [(1, r"\\pc\share"), (2, outside.to_str().unwrap())] {
            db.execute(
                "INSERT INTO titles VALUES ('steam', ?1, ?2, ?3, ?3, NULL, 0, 1)",
                rusqlite::params![format!(r"..\..\{game}"), game, folder],
            )
            .unwrap();
        }
        db.execute_batch(
            r"INSERT OR REPLACE INTO preferences VALUES ('covers_folder', '..\outside')",
        )
        .unwrap();
    });
    let source = bench.elsewhere("forged.playprint");
    fs::write(&source, forged).unwrap();
    bench.restore(&source).unwrap();
    for game in [1, 2] {
        // Asking which file is the game would read the folder.
        assert!(bench.with(|tracker| tracker.folder_of(game)).is_err());
    }
    assert_eq!(bench.covers.folder(), bench.data().join("covers-1"));
    assert_eq!(outside.read_dir().unwrap().count(), 1);
}

#[test]
fn a_backup_of_an_older_version_keeps_its_totals() {
    let earlier: [(&[u8], u64); 5] = [
        (include_bytes!("../../tests/data/lot-1.db"), 5_444_123),
        (include_bytes!("../../tests/data/lot-2a.db"), 0),
        (include_bytes!("../../tests/data/lot-2b.db"), 0),
        (include_bytes!("../../tests/data/lot-2b-empty.db"), 0),
        (include_bytes!("../../tests/data/lot-3c.db"), 0),
    ];
    for (database, total) in earlier {
        // Opened by this version, on the PC where it was.
        let folder = TempDir::new().unwrap();
        fs::create_dir(folder.path().join("data")).unwrap();
        fs::write(folder.path().join("data").join(DATABASE), database).unwrap();
        let there = Bench::on(folder);
        // The same database, as it was, in a backup.
        let here = Bench::new();
        let source = here.elsewhere("old.playprint");
        fs::write(&source, sealed(1, NOW, &body(database, &[]))).unwrap();
        let staged = here.vault.inspect(&source).unwrap();
        assert_eq!(staged.summary.total_ms / 1000, there.total_seconds());
        assert!(total == 0 || staged.summary.total_ms == total);
        drop(staged);
        here.restore(&source).unwrap();
        assert_eq!(here.state(), there.state());
        // And one it makes after its real migrations comes back too.
        let again = there.save("again.playprint");
        here.restore(&again).unwrap();
        assert_eq!(here.state(), there.state());
    }
}

const RESTORING_STEPS: [Step; 8] = [
    Step::Hold,
    Step::Copy,
    Step::Snapshot,
    Step::Place,
    Step::Folder,
    Step::Replace,
    Step::Rows,
    Step::Clean,
];

/// Other data than `Bench::player`, with the same numbers for other games.
fn other() -> Bench {
    let bench = Bench::new();
    bench.with(|tracker| tracker.finish_first_launch(true, None, None).unwrap());
    for (name, width) in [
        ("Fort Cendré", 11),
        ("Marée Haute", 12),
        ("Dérive Nord", 13),
    ] {
        let game = bench.add(name);
        bench.play(Some(name), 300);
        bench.play(None, 200);
        bench.draw(game, width);
    }
    bench
}

#[test]
fn a_restore_that_stops_anywhere_leaves_all_the_old_data_or_all_the_new() {
    let source = other();
    let file = source.save("new.playprint");
    let new = source.state();
    for failing in RESTORING_STEPS {
        let mut bench = Bench::player();
        let old = bench.state();
        let disks = watch(&mut bench, Some(failing));
        let restored = bench.restore(&file);
        // Only what frees some room may fail after the replacement.
        assert_eq!(restored.is_ok(), failing == Step::Clean, "{failing:?}");
        let expected = if failing == Step::Clean { &new } else { &old };
        assert_eq!(&bench.state(), expected, "{failing:?}");
        if failing != Step::Clean {
            assert!(bench.vault.last_copy().is_none(), "{failing:?}");
            let left: Vec<_> = bench.names();
            assert!(
                !left
                    .iter()
                    .any(|name| name.ends_with(".tmp") || name.starts_with("covers-")),
                "{failing:?}: {left:?}"
            );
        }
        // The tracking goes on: the game of the old data counts, if it is there.
        let before = bench.total_seconds();
        bench.vault.probe = Box::new(|_| Ok(()));
        bench.play(Some("Lune Rousse"), 60);
        bench.with(Tracker::stop);
        let counted = if failing == Step::Clean { 0 } else { 60 };
        assert_eq!(bench.total_seconds(), before + counted, "{failing:?}");

        // The power went out at each step on the way.
        for (step, disk) in disks.lock().unwrap().drain(..) {
            let after = Bench::on(disk);
            let expected = if step == Step::Clean { &new } else { &old };
            assert_eq!(&after.state(), expected, "{failing:?}, crash at {step:?}");
            let left = after.names();
            assert!(!left.iter().any(|name| name.ends_with(".tmp")), "{left:?}");
            let folders = left.iter().filter(|name| name.starts_with("covers"));
            assert!(folders.count() <= 1, "{left:?}");
        }
    }
}

#[test]
fn the_same_file_twice_gives_the_same_totals_and_the_copy_brings_back_the_rest() {
    let file = other();
    let new = file.state();
    let file = file.save("new.playprint");
    let bench = Bench::player();
    let old = bench.state();
    let first = bench.restore(&file).unwrap();
    assert_eq!(bench.state(), new);
    let second = bench.restore(&file).unwrap();
    assert_eq!((bench.state(), bench.total_seconds()), (new, 900));
    // The copy of the first data is not covered by the second one.
    assert_ne!(first, second);
    bench.restore(&first).unwrap();
    assert_eq!((bench.state(), bench.total_seconds()), (old, 660));
    assert_eq!(bench.names()[..2], ["copies", "covers-3"]);
}

#[test]
fn the_running_session_ends_before_and_nothing_is_added_after() {
    let mut bench = Bench::player();
    let new = Bench::new();
    let empty = new.save("empty.playprint");
    bench.play(Some("Lune Rousse"), 100);
    let (computer, looks) = (bench.computer.clone(), Arc::new(Mutex::new(Vec::new())));
    let seen = looks.clone();
    // Minutes go by during the restore, with the game in front.
    bench.vault.probe = Box::new(move |_| {
        let mut pc = computer.0.lock().unwrap();
        pc.now.mono_ms += 60_000;
        pc.now.utc_ms += 60_000;
        seen.lock().unwrap().push(pc.looks);
        Ok(())
    });
    let copy = bench.restore(&empty).unwrap();
    let looks = looks.lock().unwrap().clone();
    assert!(looks.windows(2).all(|pair| pair[0] == pair[1]));
    bench.vault.probe = Box::new(|_| Ok(()));
    assert_eq!(bench.total_seconds(), 0);
    // The copy has the whole session, up to when the restore started.
    let staged = bench.vault.inspect(&copy).unwrap();
    let running = staged.summary.total_ms / 1000 - 660;
    assert!((98..=102).contains(&running), "{running}");
    assert_eq!(staged.summary.sessions, 3);
    drop(staged);
    bench.play(Some("Lune Rousse"), 60);
    assert_eq!(bench.total_seconds(), 0);
}

#[test]
fn what_belongs_to_this_pc_stays() {
    let active = Bench::player().save_elsewhere();
    // Installed, explored, never activated: a restore does not activate it.
    let bench = Bench::new();
    bench.with(|tracker| tracker.finish_first_launch(false, None, None).unwrap());
    bench.restore(active.path().join("file").as_path()).unwrap();
    let (is_active, step) = bench.with(|tracker| (tracker.is_active(), tracker.first_launch()));
    assert_eq!((is_active, step), (false, None));
    let looks = bench.looks();
    bench.play(Some("Lune Rousse"), 60);
    assert_eq!((bench.looks(), bench.total_seconds()), (looks, 660));
    let Bench { folder, held, .. } = bench;
    drop(held);
    let bench = Bench::on(folder);
    assert!(!bench.with(|tracker| tracker.is_active()));

    // Paused here, not in the file: still paused.
    let bench = Bench::player();
    bench.with(|tracker| tracker.set_paused(true));
    bench.restore(active.path().join("file").as_path()).unwrap();
    assert!(bench.with(|tracker| tracker.is_paused()));

    // Active here, not in the file: still active.
    let never = Bench::new().save_elsewhere();
    let bench = Bench::player();
    bench.restore(never.path().join("file").as_path()).unwrap();
    let (is_active, step) = bench.with(|tracker| (tracker.is_active(), tracker.first_launch()));
    assert_eq!((is_active, step), (true, None));
}

impl Bench {
    /// A backup that outlives this PC, named `file`.
    fn save_elsewhere(&self) -> TempDir {
        let folder = TempDir::new().unwrap();
        let path = folder.path().join("file");
        self.vault.save(&self.covers, &path, NOW).unwrap();
        folder
    }

    /// As after migrations, a restore, and someone else's file there.
    fn full() -> Self {
        let bench = Self::player();
        let file = bench.save("mine.playprint");
        bench.restore(&file).unwrap();
        fs::write(bench.data().join("playprint.v1.bak"), "copy").unwrap();
        fs::write(bench.data().join("playprint.v3.bak.tmp"), "copy").unwrap();
        fs::create_dir_all(bench.data().join(RESTORING)).unwrap();
        fs::create_dir_all(bench.data().join("EBWebView")).unwrap();
        fs::write(bench.data().join("notes.txt"), "not ours").unwrap();
        bench
    }

    fn is_new(&self) {
        let overview = self.with(|tracker| tracker.overview(&Utc).unwrap());
        assert_eq!(overview.first_launch, Some(LaunchStep::Welcome));
        assert_eq!(
            (overview.status, overview.active),
            (Status::Inactive, false)
        );
        assert!(overview.games.is_empty() && overview.nickname.is_none());
        assert_eq!(self.with(|tracker| tracker.theme().unwrap()), Theme::System);
        let left = self.names();
        let expected = ["EBWebView", "notes.txt", "playprint.db"];
        let left: Vec<_> = left.iter().filter(|name| !name.contains(".db-")).collect();
        assert_eq!(left, expected);
        let looks = self.looks();
        self.play(Some("Lune Rousse"), 60);
        assert_eq!((self.looks(), self.total_seconds()), (looks, 0));
    }
}

#[test]
fn erasing_leaves_nothing_and_comes_back_to_the_first_launch() {
    let bench = Bench::full();
    let saved = bench.elsewhere("mine.playprint");
    let before = fs::read(&saved).unwrap();
    bench.play(Some("Lune Rousse"), 100);
    bench.erase().unwrap();
    bench.is_new();
    assert_eq!(bench.picture_width(1), None);
    assert_eq!(bench.vault.last_copy(), None);
    // What the player saved elsewhere is still there, and still good.
    assert_eq!(fs::read(&saved).unwrap(), before);
    bench.restore(&saved).unwrap();
    assert_eq!(bench.total_seconds(), 660);
}

#[test]
fn an_erasure_that_stops_anywhere_is_finished_at_the_next_start() {
    let mut bench = Bench::full();
    let old = bench.state();
    let disks = watch(&mut bench, None);
    bench.erase().unwrap();
    let disks = std::mem::take(&mut *disks.lock().unwrap());
    // The mark, each thing to erase, and the mark again.
    assert_eq!(disks.len(), 8);
    for (step, disk) in disks {
        let after = Bench::on(disk);
        if step == Step::Mark {
            assert_eq!(after.state(), old, "nothing was promised yet");
        } else {
            after.is_new();
        }
    }
    // Once over, the next starts erase nothing.
    bench.with(|tracker| tracker.finish_first_launch(true, None, None).unwrap());
    bench.add("Lune Rousse");
    bench.play(Some("Lune Rousse"), 60);
    bench.with(Tracker::stop);
    let Bench { folder, held, .. } = bench;
    drop(held);
    assert_eq!(Bench::on(folder).total_seconds(), 60);
}

#[test]
fn an_erasure_that_cannot_start_erases_nothing() {
    let mut bench = Bench::full();
    let old = bench.state();
    watch(&mut bench, Some(Step::Mark));
    let error = bench.erase().unwrap_err();
    assert!(matches!(error, VaultError::NotErased(_)));
    assert_eq!(bench.state(), old);
    // A mark that was not entirely written is not a confirmation.
    fs::write(bench.data().join(ERASING), "era").unwrap();
    bench.with(Tracker::stop);
    let Bench { folder, held, .. } = bench;
    drop(held);
    assert_eq!(Bench::on(folder).state(), old);
}

#[test]
fn an_erasure_held_back_by_a_file_shows_nothing_and_can_go_on() {
    let mut bench = Bench::full();
    watch(&mut bench, Some(Step::Unmark));
    let error = bench.erase().unwrap_err();
    assert!(matches!(error, VaultError::Unfinished));
    let shown = lock(&bench.held).as_ref().err().cloned();
    assert_eq!(shown, Some(VaultError::Unfinished.to_string()));
    bench.vault.probe = Box::new(|_| Ok(()));
    bench.erase().unwrap();
    bench.is_new();
}

#[test]
fn a_detection_that_started_before_is_told_apart() {
    let bench = Bench::player();
    let before = bench.with(|tracker| tracker.generation());
    let file = bench.save("mine.playprint");
    assert_eq!(bench.with(|tracker| tracker.generation()), before);
    bench.restore(&file).unwrap();
    let restored = bench.with(|tracker| tracker.generation());
    assert_ne!(restored, before);
    bench.erase().unwrap();
    assert_ne!(bench.with(|tracker| tracker.generation()), restored);
}

#[test]
fn an_old_session_left_open_is_closed_at_its_last_point() {
    let bench = Bench::player();
    let forged = forged(&bench, |db| {
        db.execute_batch("UPDATE sessions SET closed = 0 WHERE id = 1")
            .unwrap();
    });
    let source = bench.elsewhere("open.playprint");
    fs::write(&source, forged).unwrap();
    bench.restore(&source).unwrap();
    assert_eq!(bench.total_seconds(), 660);
    // Another one can be opened at once.
    let database = bench.vault.database();
    drop(std::mem::replace(
        &mut *lock(&bench.held),
        Err(String::new()),
    ));
    let mut store = Store::open(&database).unwrap();
    store
        .apply(&[Change::Open { game: 1 }, Change::Close])
        .unwrap();
    assert_eq!(store.sessions().unwrap().len(), 3);
}

const GARBAGE: &[u8] = b"what is left of a database after a bad sector, or worse";

/// How the data of `Bench::player` cannot be read any more.
#[derive(Debug, Clone, Copy)]
enum Broken {
    /// Nothing opens at start.
    Whole,
    /// It opens, and what the screens ask for cannot be read.
    Sessions,
}

impl Bench {
    /// Playprint starts on data that broke since the last time.
    fn broken(how: Broken) -> Self {
        let mut bench = Self::player();
        bench.with(Tracker::stop);
        bench.held = Mutex::new(Err(String::new()));
        let database = bench.vault.database();
        match how {
            Broken::Whole => fs::write(&database, GARBAGE).unwrap(),
            Broken::Sessions => {
                let connection = Connection::open(&database).unwrap();
                let page: u32 = connection
                    .query_row(
                        "SELECT rootpage FROM sqlite_schema WHERE name = 'segments'",
                        [],
                        |row| row.get(0),
                    )
                    .unwrap();
                let size: u32 = connection
                    .query_row("PRAGMA page_size", [], |row| row.get(0))
                    .unwrap();
                drop(connection);
                let mut bytes = fs::read(&database).unwrap();
                bytes[((page - 1) * size) as usize..(page * size) as usize].fill(0xa5);
                fs::write(&database, bytes).unwrap();
            }
        }
        bench.held = Mutex::new(bench.reopen());
        bench
    }

    fn reopen(&self) -> Result<Tracker, String> {
        self.vault.open(|database| open(database, &self.computer))
    }

    fn is_readable(&self) -> Result<bool, VaultError> {
        self.vault
            .is_readable(&self.held, |database| open(database, &self.computer))
    }

    fn recover(&self, source: &Path) -> Result<PathBuf, VaultError> {
        let staged = self.vault.inspect(source)?;
        self.vault.recover(
            &self.held,
            staged,
            SAID,
            |database| open(database, &self.computer),
            |commit| {
                let folder = commit()?;
                self.covers.use_folder(folder);
                Ok(())
            },
        )
    }

    /// The data that broke, where a start looks for it, with its pictures.
    fn is_untouched(&self, before: &[u8], when: &str) {
        assert_eq!(fs::read(self.vault.database()).unwrap(), before, "{when}");
        assert!(self.data().join("covers/1/player.jpg").exists(), "{when}");
        let ready = self.vault.decided().unwrap();
        assert!(ready.is_empty(), "{when}");
    }
}

#[test]
fn data_that_cannot_be_read_is_replaced_and_kept_aside() {
    let source = other();
    let file = source.save("new.playprint");
    for how in [Broken::Whole, Broken::Sessions] {
        let bench = Bench::broken(how);
        assert_eq!(lock(&bench.held).is_err(), matches!(how, Broken::Whole));
        assert!(!bench.is_readable().unwrap(), "{how:?}");
        let before = fs::read(bench.vault.database()).unwrap();
        let aside = bench.recover(&file).unwrap();
        assert_eq!(aside, bench.data().join(UNREADABLE).join(SAID));
        assert_eq!(bench.vault.last_unreadable(), Some(aside.clone()));
        // Not a byte is lost, nor a picture.
        assert_eq!(fs::read(aside.join(DATABASE)).unwrap(), before, "{how:?}");
        assert!(aside.join("covers/1/player.jpg").exists());
        assert!(!aside.join(READY).exists());

        assert_eq!(
            (bench.state(), bench.total_seconds()),
            (source.state(), 900)
        );
        assert!(bench.is_readable().unwrap());
        // The consent was in what cannot be read: nothing is looked at.
        let is_passed = |bench: &Bench| {
            bench.with(|tracker| (tracker.is_active(), tracker.first_launch())) == (false, None)
        };
        assert!(is_passed(&bench));
        let looks = bench.looks();
        bench.play_file(Some(source.exe("Fort Cendré")), 60);
        assert_eq!((bench.looks(), bench.total_seconds()), (looks, 900));

        // The same after a restart, and once activated it counts.
        let Bench { folder, held, .. } = bench;
        drop(held);
        let bench = Bench::on(folder);
        assert_eq!(bench.state(), source.state());
        assert!(is_passed(&bench) && aside.join(DATABASE).exists());
        bench.with(|tracker| tracker.activate().unwrap());
        bench.play_file(Some(source.exe("Fort Cendré")), 60);
        bench.with(Tracker::stop);
        assert_eq!(bench.total_seconds(), 960);

        // A second time has its own folder, and an erasure takes them all.
        bench.close();
        fs::write(bench.vault.database(), GARBAGE).unwrap();
        bench.start();
        let again = bench.recover(&file).unwrap();
        assert_ne!(again, aside);
        assert!(again.join(DATABASE).exists() && aside.join(DATABASE).exists());
        bench.erase().unwrap();
        assert!(!bench.data().join(UNREADABLE).exists());
    }
}

const RECOVERING_STEPS: [Step; 5] = [
    Step::Rows,
    Step::Folder,
    Step::Ready,
    Step::Aside,
    Step::Switch,
];

#[test]
fn a_recovery_that_stops_anywhere_leaves_all_the_old_files_or_all_the_new_data() {
    let source = other();
    let file = source.save("new.playprint");
    let new = source.state();
    for failing in RECOVERING_STEPS {
        let mut bench = Bench::broken(Broken::Whole);
        let disks = watch(&mut bench, Some(failing));
        let error = bench.recover(&file).unwrap_err();
        assert!(!matches!(error, VaultError::Waiting), "{failing:?}");
        bench.is_untouched(GARBAGE, &format!("{failing:?}"));
        assert!(lock(&bench.held).is_err());
        let left = bench.names();
        assert!(
            !left
                .iter()
                .any(|name| name.starts_with("covers-") || name.ends_with(".tmp")),
            "{failing:?}: {left:?}"
        );
        // It can be asked again.
        bench.vault.probe = Box::new(|_| Ok(()));
        bench.recover(&file).unwrap();
        assert_eq!(bench.state(), new, "{failing:?}");

        // The power went out at each step on the way, putting back included.
        for (step, disk) in disks.lock().unwrap().drain(..) {
            let when = format!("{failing:?}, crash at {step:?}");
            let decided = matches!(step, Step::Aside | Step::Switch | Step::Back);
            if decided {
                let after = Bench::on(disk);
                assert_eq!(after.state(), new, "{when}");
                let aside = after.vault.last_unreadable().unwrap();
                assert_eq!(fs::read(aside.join(DATABASE)).unwrap(), GARBAGE, "{when}");
                assert!(aside.join("covers/1/player.jpg").exists(), "{when}");
            } else {
                let vault = Vault::new(disk.path().join("data"));
                let opened = vault.open(|database| open(database, &bench.computer));
                assert!(opened.is_err(), "{when}");
                assert_eq!(fs::read(vault.database()).unwrap(), GARBAGE, "{when}");
            }
        }
    }
}

#[test]
fn a_recovery_held_back_by_a_file_never_opens_an_empty_database() {
    let source = other();
    let file = source.save("new.playprint");
    let mut bench = Bench::broken(Broken::Whole);
    bench.vault.probe = Box::new(|step| match step {
        Step::Switch | Step::Back => Err(ErrorKind::PermissionDenied.into()),
        _ => Ok(()),
    });
    let error = bench.recover(&file).unwrap_err();
    assert!(matches!(error, VaultError::Waiting), "{error}");
    let shown = lock(&bench.held).as_ref().err().cloned();
    assert_eq!(shown, Some(VaultError::Waiting.to_string()));
    assert!(!bench.vault.database().exists());
    // Still held: neither replaced again, nor opened as a new one.
    assert!(matches!(bench.is_readable(), Err(VaultError::Closed(_))));
    assert!(!bench.vault.database().exists());
    bench.vault.probe = Box::new(|_| Ok(()));
    assert!(bench.is_readable().unwrap());
    let name = bench.with(|tracker| tracker.covers_folder().unwrap());
    bench.covers.use_folder(bench.vault.covers(&name));
    assert_eq!(bench.state(), source.state());
}

#[test]
fn only_data_that_really_cannot_be_read_is_put_aside() {
    // Good data is never told unreadable, even while it was held for a moment.
    let bench = Bench::player();
    assert!(bench.is_readable().unwrap());
    let before = bench.state();
    let held = std::mem::replace(&mut *lock(&bench.held), Err("tenu".into()));
    drop(held);
    assert!(bench.is_readable().unwrap());
    assert_eq!(bench.state(), before);

    // That of a newer Playprint is not lost: it is refused, and left alone.
    drop(std::mem::replace(
        &mut *lock(&bench.held),
        Err(String::new()),
    ));
    let database = Connection::open(bench.vault.database()).unwrap();
    database.pragma_update(None, "user_version", 99).unwrap();
    drop(database);
    let error = bench.is_readable().unwrap_err().to_string();
    assert!(error.contains("version plus récente"), "{error}");
}

/// How another program keeps the database for itself.
#[derive(Debug, Clone, Copy)]
enum Holding {
    /// Nobody else can open the file.
    File,
    /// It opens, and SQLite waits for its turn.
    Lock,
}

fn hold(database: &Path, how: Holding) -> Box<dyn std::any::Any> {
    match how {
        Holding::File => Box::new(only_me(database)),
        Holding::Lock => {
            let connection = Connection::open(database).unwrap();
            connection
                .execute_batch("PRAGMA locking_mode = EXCLUSIVE; BEGIN EXCLUSIVE")
                .unwrap();
            Box::new(connection)
        }
    }
}

/// Opened so that nobody else can read, write or delete it.
fn only_me(path: &Path) -> File {
    use std::os::windows::fs::OpenOptionsExt;
    let mut options = File::options();
    options.read(true).share_mode(0).open(path).unwrap()
}

impl Bench {
    /// Playprint is closed, as before a start.
    fn close(&self) {
        let _ = super::with(&self.held, Tracker::stop);
        *lock(&self.held) = Err(String::new());
    }

    fn start(&self) {
        let opened = self.reopen();
        *lock(&self.held) = opened;
    }

    fn change(&self, sql: &str) {
        let database = Connection::open(self.vault.database()).unwrap();
        database.execute_batch(sql).unwrap();
    }

    /// Nothing was moved, and nothing is waiting to be.
    fn is_in_place(&self, when: &str) {
        let left = self.names();
        assert!(
            !left.iter().any(|name| name == UNREADABLE
                || name.starts_with("covers-")
                || name.ends_with(".tmp")),
            "{when}: {left:?}"
        );
        assert!(self.data().join("covers/1/player.jpg").exists(), "{when}");
    }
}

#[test]
fn good_data_held_by_another_program_is_never_replaced() {
    let source = other();
    let file = source.save("new.playprint");
    for how in [Holding::File, Holding::Lock] {
        let bench = Bench::player();
        let before = bench.state();
        bench.close();
        // From the start of Playprint until the backup is chosen.
        let holding = hold(&bench.vault.database(), how);
        bench.start();
        assert!(lock(&bench.held).is_err(), "{how:?}");
        let answer = bench.is_readable();
        assert!(answer.is_err(), "{how:?}: {answer:?}");
        drop(holding);

        // Whatever was answered, it is looked at again before anything moves.
        bench.recover(&file).unwrap_err();
        bench.is_in_place(&format!("{how:?}"));
        assert!(bench.is_readable().unwrap());
        assert_eq!((bench.state(), bench.total_seconds()), (before, 660));
        // And replacing it is a restore like any other, with its copy.
        let copy = bench.restore(&file).unwrap();
        assert_eq!(bench.state(), source.state());
        assert_eq!(bench.vault.inspect(&copy).unwrap().summary.sessions, 2);
    }
}

#[test]
fn a_database_whose_version_is_newer_or_unknown_is_never_replaced() {
    let source = other();
    let file = source.save("new.playprint");
    // `None`: a header that SQLite refuses, and which still says its version.
    for how in [Some(Holding::File), Some(Holding::Lock), None] {
        let bench = Bench::player();
        bench.close();
        bench.change("PRAGMA user_version = 99");
        let database = bench.vault.database();
        if how.is_none() {
            let mut bytes = fs::read(&database).unwrap();
            bytes[16..18].fill(0xff);
            fs::write(&database, bytes).unwrap();
        }
        let before = fs::read(&database).unwrap();
        let holding = how.map(|how| hold(&database, how));
        bench.start();
        let answer = bench.is_readable();
        assert!(answer.is_err(), "{how:?}: {answer:?}");
        drop(holding);
        bench.recover(&file).unwrap_err();
        let error = bench.is_readable().unwrap_err().to_string();
        assert!(error.contains("version plus récente"), "{how:?}: {error}");
        bench.is_in_place(&format!("{how:?}"));
        assert_eq!(fs::read(&database).unwrap(), before, "{how:?}");
    }
}

#[test]
fn broken_data_that_is_also_held_waits_and_can_then_be_replaced() {
    let source = other();
    let file = source.save("new.playprint");
    for how in [Broken::Whole, Broken::Sessions] {
        let bench = Bench::broken(how);
        bench.close();
        let holding = hold(&bench.vault.database(), Holding::File);
        bench.start();
        assert!(bench.is_readable().is_err(), "{how:?}");
        drop(holding);
        assert!(!bench.is_readable().unwrap(), "{how:?}");
        bench.recover(&file).unwrap();
        assert_eq!(bench.state(), source.state(), "{how:?}");
    }
    // SQLite reads it, and what Playprint needs is not in it.
    for lost in [
        "PRAGMA foreign_keys = OFF; DROP TABLE segments",
        "PRAGMA ignore_check_constraints = ON; UPDATE games SET name = CAST(x'ff' AS TEXT)",
    ] {
        let bench = Bench::player();
        bench.close();
        bench.change(lost);
        bench.start();
        assert!(!bench.is_readable().unwrap(), "{lost}");
        bench.recover(&file).unwrap();
        assert_eq!(bench.state(), source.state(), "{lost}");
    }
}

/// Every file under `folder`, with its content.
fn files(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut all = Vec::new();
    for entry in folder.read_dir().unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            all.extend(files(&entry.path()));
        } else {
            all.push((entry.path(), fs::read(entry.path()).unwrap()));
        }
    }
    all.sort();
    all
}

#[test]
fn nothing_is_written_or_deleted_through_a_link() {
    let source = other();
    let file = source.save("new.playprint");
    for link in [
        "copies",
        "covers-7",
        "covers/2",
        "covers",
        "unreadable",
        "unreadable/2020",
        "unreadable/2020/covers",
        "backup.tmp",
        "check.tmp",
        "check.tmp/covers",
        "restore.tmp",
    ] {
        let bench = Bench::player();
        // Someone's folder, with the names that Playprint uses.
        let outside = bench.elsewhere("outside");
        for name in [
            "Avant restauration 2020.playprint",
            "Avant restauration 2020.playprint.12.tmp",
            "player.jpg",
            "cover.png",
            "1/player.jpg",
            "1/state.json",
            "2020/ready.db",
            "2020/playprint.db",
            "ready.db",
            "playprint.db",
            "covers/1/player.jpg",
        ] {
            let path = outside.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, name).unwrap();
        }
        let before = files(&outside);
        let place = bench.data().join(link);
        if link == "covers" {
            fs::remove_dir_all(&place).unwrap();
        }
        junction(&place, &format!(r"\??\{}", outside.display()));

        assert!(bench.vault.last_copy().is_none(), "{link}");
        let folder = bench.vault.last_unreadable();
        assert!(
            folder.is_none_or(|folder| !folder.is_symlink()),
            "{link}: shown"
        );
        assert!(bench.vault.decided().unwrap().is_empty(), "{link}");
        bench.vault.tidy(FIRST_COVERS);
        assert!(files(&outside) == before, "{link}: tidy");
        let restored = bench.restore(&file);
        assert!(files(&outside) == before, "{link}: restore, {restored:?}");
        // Without its copy, a restore does not start. What is in the place of
        // a picture there is none, and is not left out without a word.
        let refused = matches!(link, "copies" | "covers/2" | "covers");
        assert_eq!(restored.is_err(), refused, "{link}: {restored:?}");
        bench.erase().unwrap();
        assert!(files(&outside) == before, "{link}: erase");
        assert_eq!(bench.total_seconds(), 0);
        assert!(!bench.data().join(ERASING).exists(), "{link}");
        // The next start has nothing left to finish.
        bench.close();
        bench.start();
        assert!(lock(&bench.held).is_ok(), "{link}");
        assert!(files(&outside) == before, "{link}: start");
    }
}

#[test]
fn unreadable_data_is_not_put_aside_through_a_link() {
    let source = other();
    let file = source.save("new.playprint");
    let bench = Bench::broken(Broken::Whole);
    let outside = bench.elsewhere("outside");
    fs::create_dir(&outside).unwrap();
    let link = bench.data().join(UNREADABLE);
    junction(&link, &format!(r"\??\{}", outside.display()));
    let error = bench.recover(&file).unwrap_err().to_string();
    assert!(error.contains("« unreadable » est un lien"), "{error}");
    assert!(files(&outside).is_empty());
    bench.is_untouched(GARBAGE, "link");
}

#[test]
fn a_session_in_progress_can_be_saved_from_its_first_second() {
    for seconds in (2..=44).step_by(2) {
        let bench = Bench::player();
        bench.play(Some("Lune Rousse"), seconds);
        let path = bench.elsewhere("running.playprint");
        let saved = bench.vault.save(&bench.covers, &path, NOW);
        let saved = saved.unwrap_or_else(|error| panic!("{seconds} s: {error}"));
        // What a restore gives back is what the file says, and what a stop at
        // the last saved point would have kept.
        let new = Bench::new();
        new.restore(&path).unwrap();
        assert_eq!(new.total_seconds(), saved.total_ms / 1000, "{seconds} s");
        let more = saved.total_ms / 1000 - 660;
        assert!(more == 0 || (30..=seconds).contains(&more), "{seconds} s");
        assert_eq!(saved.sessions, if more == 0 { 2 } else { 3 });
        // The session goes on, and nothing of it is lost here.
        bench.play(Some("Lune Rousse"), 60);
        bench.play(None, 200);
        let total = bench.total_seconds();
        assert!(
            (720..=722 + seconds).contains(&total),
            "{seconds} s: {total}"
        );
        assert!(total >= 660 + 58 + seconds, "{seconds} s: {total}");
    }
}

#[test]
fn the_same_dates_twice_after_a_clock_change_are_two_real_segments() {
    let bench = Bench::player();
    // 1270 s went by. Set back by as much, the clock says the same again.
    bench.set_clock(-1_270_000);
    bench.play(Some("Lune Rousse"), 600);
    bench.play(None, 200);
    let twins = || {
        let database = Connection::open(bench.vault.database()).unwrap();
        database.query_row(
            "SELECT count(*) FROM segments a JOIN segments b
             USING (start_utc_ms, end_utc_ms, duration_ms) WHERE a.id < b.id",
            [],
            |row| row.get::<_, i64>(0),
        )
    };
    assert_eq!(twins().unwrap(), 1);
    assert_eq!(bench.total_seconds(), 1260);
    same_everywhere(&bench, "the same dates");
    // The safety copy of such a history too.
    let copy = bench.restore(&other().save_elsewhere().path().join("file"));
    let copy = copy.unwrap();
    assert_eq!(bench.total_seconds(), 900);
    bench.restore(&copy).unwrap();
    assert_eq!((twins().unwrap(), bench.total_seconds()), (1, 1260));
}

#[test]
fn a_picture_that_cannot_be_read_stops_the_replacement() {
    let source = other();
    let file = source.save("new.playprint");
    let picture = "covers/1/player.jpg";
    // Before the pictures are listed, or once they are.
    for taken in [Step::Write, Step::Pictures] {
        let mut bench = Bench::player();
        let (before, path) = (bench.state(), bench.data().join(picture));
        let (bytes, holding) = (fs::read(&path).unwrap(), Mutex::new(None));
        let place = path.clone();
        bench.vault.probe = Box::new(move |step| {
            if step == taken {
                *holding.lock().unwrap() = Some(only_me(&place));
            } else if matches!(step, Step::Place | Step::Clean) {
                *holding.lock().unwrap() = None;
            }
            Ok(())
        });
        let error = bench.restore(&file).unwrap_err().to_string();
        assert!(error.contains("« Lune Rousse »"), "{taken:?}: {error}");
        bench.vault.probe = Box::new(|_| Ok(()));
        assert_eq!(fs::read(&path).unwrap(), bytes, "{taken:?}");
        assert_eq!(bench.state(), before, "{taken:?}");
        assert!(bench.vault.last_copy().is_none(), "{taken:?}");
        // Once it can be read, everything goes on.
        bench.restore(&file).unwrap();
    }
    // Damaged since: it is not left out without a word either.
    let bench = Bench::player();
    let path = bench.data().join(picture);
    fs::write(&path, "what is left of it").unwrap();
    let target = bench.elsewhere("mine.playprint");
    let error = bench.vault.save(&bench.covers, &target, NOW).unwrap_err();
    assert!(error.to_string().contains("« Lune Rousse »"), "{error}");
    assert!(!target.exists());
    bench.restore(&file).unwrap_err();
    assert_eq!(fs::read(&path).unwrap(), b"what is left of it");
    // The player takes it back, which the page of the game offers.
    bench.covers.remove_player_image(1).unwrap();
    bench.restore(&file).unwrap();
}

#[test]
fn a_save_never_touches_a_file_it_did_not_make() {
    let mut bench = Bench::player();
    let target = bench.elsewhere("mine.playprint");
    let own = std::process::id();
    let others: Vec<_> = [format!("{own}"), format!("{own}-0"), format!("{own}-1")]
        .iter()
        .map(|number| bench.elsewhere(&format!("mine.playprint.{number}.tmp")))
        .collect();
    fs::create_dir(&others[2]).unwrap();
    for other in &others[..2] {
        fs::write(other, "not ours").unwrap();
    }
    let count = |bench: &Bench| bench.folder.path().read_dir().unwrap().count();
    let before = count(&bench);
    for step in SAVING_STEPS.map(Some).into_iter().chain([None]) {
        watch(&mut bench, step);
        let saved = bench.vault.save(&bench.covers, &target, NOW);
        assert_eq!(saved.is_ok(), step.is_none());
        for other in &others[..2] {
            assert_eq!(fs::read(other).unwrap(), b"not ours", "{step:?}");
        }
        let made = usize::from(step.is_none());
        assert_eq!(count(&bench), before + made, "{step:?}");
    }
}

#[test]
fn an_erasure_asked_again_never_forgets_the_one_that_started() {
    let mut bench = Bench::full();
    watch(&mut bench, Some(Step::Unmark));
    bench.erase().unwrap_err();
    watch(&mut bench, Some(Step::Mark));
    let _ = bench.vault.mark_erasing();
    let mark = fs::read(bench.data().join(ERASING)).unwrap();
    assert_eq!(mark, CONFIRMED);
    bench.vault.probe = Box::new(|_| Ok(()));
    bench.erase().unwrap();
    bench.is_new();
}

#[test]
fn a_detection_asked_before_an_erasure_never_starts_after_it() {
    let bench = Bench::player();
    let file = bench.save("mine.playprint");
    let detection = Arc::new(Detection::default());
    // One is running for the first data, on a drive that is slow to answer.
    let (release, blocked) = std::sync::mpsc::channel::<()>();
    let (over, end) = std::sync::mpsc::channel::<()>();
    let started = detection.start(
        || (),
        move || {
            blocked.recv().unwrap();
            Vec::new()
        },
        move |_| over.send(()).unwrap(),
    );
    assert!(started);
    // The restore asks for its own, which waits for its turn.
    bench.restore(&file).unwrap();
    let asked_for = bench.with(|tracker| tracker.generation());
    let started_for = Mutex::new(Vec::new());
    let current = || Some(bench.with(|tracker| tracker.generation()));
    std::thread::scope(|scope| {
        let waiting = scope.spawn(|| {
            once_free(asked_for, current, |asked| {
                let started = detection.start(|| (), Vec::new, |_| ());
                if started {
                    started_for.lock().unwrap().push(asked);
                }
                started
            });
        });
        std::thread::sleep(Duration::from_millis(250));
        assert!(started_for.lock().unwrap().is_empty());
        bench.erase().unwrap();
        release.send(()).unwrap();
        end.recv().unwrap();
        waiting.join().unwrap();
    });
    assert!(started_for.lock().unwrap().is_empty());
    assert_ne!(current(), Some(asked_for));
    // Nobody has read yet what Playprint looks at: no detection at all.
    assert_eq!(bench.with(|tracker| tracker.may_look_for_games()), None);
}

#[test]
fn a_copy_before_an_update_can_be_restored_and_the_last_two_are_kept() {
    let bench = Bench::new();
    let game = bench.add("Lune Rousse");
    bench.draw(game, 30);
    bench.play(Some("Lune Rousse"), 600);
    bench.with(|tracker| tracker.hold().unwrap());
    let total = bench.total_seconds();
    let copy = |said| {
        let copied = bench.vault.copy_before_update(&bench.covers, (NOW, said));
        copied.unwrap()
    };
    let first = copy("2027-01-01");
    // It is not the copy of a restore.
    assert_eq!(bench.vault.last_copy(), None);
    let staged = bench.vault.inspect(&first).unwrap();
    assert_eq!(staged.summary.total_ms / 1000, total);
    drop(staged);
    let second = copy("2027-01-02");
    let third = copy("2027-01-03");
    // None goes before the version it was made for has started.
    assert!([&first, &second, &third].iter().all(|path| path.exists()));
    bench.vault.forget_old_copies();
    assert_eq!(
        [&first, &second, &third].map(|path| path.exists()),
        [false, true, true]
    );

    bench.with(Tracker::release);
    let restored = bench.restore(&second).unwrap();
    assert_eq!(bench.vault.last_copy(), Some(restored));
    assert_eq!(
        (bench.total_seconds(), bench.picture_width(game)),
        (total, Some(30))
    );
    bench.erase().unwrap();
    assert!(!third.exists());
}

#[test]
fn a_copy_before_an_update_that_fails_leaves_nothing() {
    for failing in [Step::Copy, Step::Snapshot, Step::Write, Step::Place] {
        let mut bench = Bench::new();
        bench.vault.probe = Box::new(move |step| {
            if step == failing {
                return Err(ErrorKind::StorageFull.into());
            }
            Ok(())
        });
        let refused = bench.vault.copy_before_update(&bench.covers, (NOW, SAID));
        let said = refused.unwrap_err().to_string();
        assert!(said.contains("assez de place"), "{failing:?}: {said}");
        let copies = listed(&bench.data().join(COPIES)).unwrap_or_default();
        assert!(copies.is_empty(), "{failing:?}");
    }
}

#[test]
fn what_was_said_about_updates_belongs_to_this_pc() {
    let bench = Bench::new();
    bench.with(|tracker| {
        tracker.set_update_check(true).unwrap();
        tracker.set_update_checked(5).unwrap();
    });
    let saved = bench.save("mine.playprint");
    bench.with(|tracker| {
        tracker.set_update_check(false).unwrap();
        tracker.set_update_checked(9).unwrap();
    });
    bench.restore(&saved).unwrap();
    bench.with(|tracker| {
        assert_eq!(tracker.update_check().unwrap(), Some(false));
        assert_eq!(tracker.update_checked().unwrap(), Some(9));
    });
}

#[test]
fn a_restore_brings_the_hidden_games_and_leaves_the_updates() {
    let bench = Bench::player();
    let read = |bench: &Bench| bench.with(|tracker| tracker.open_card(99, Period::Week, &Utc));
    bench.with(|tracker| tracker.set_update_check(true).unwrap());
    let saved = bench.save("mine.playprint");
    let installing = Installing {
        version: "9.1.0".into(),
        from: "9.0.0".into(),
        copy: "one.playprint".into(),
    };
    bench.with(|tracker| {
        tracker.set_update_check(false).unwrap();
        tracker.set_update_installing(Some(&installing)).unwrap();
        tracker.set_hidden_games(&[1].into()).unwrap();
        let choice = CardChoice {
            covers: true,
            with_nickname: false,
            nickname: None,
        };
        tracker.set_card_choice(choice).unwrap();
    });
    bench.restore(&saved).unwrap();
    let card = read(&bench).unwrap().unwrap();
    assert_eq!(card.hidden, [2].into());
    assert_eq!(card.choice.nickname.as_deref(), Some("Zo"));
    assert!(!card.choice.covers && card.choice.with_nickname);
    bench.with(|tracker| {
        assert_eq!(tracker.update_check().unwrap(), Some(false));
        assert_eq!(tracker.update_installing().unwrap(), Some(installing));
    });
}

/// A damaged database refuses the hours: a recovery would drop the only place where
/// they are.
#[test]
fn a_recovery_never_drops_hours_that_only_playprint_holds() {
    let source = other();
    let file = source.save("new.playprint");
    let bench = Bench::broken(Broken::Sessions);
    let before = fs::read(bench.vault.database()).unwrap();
    bench.play(Some("Lune Rousse"), 90);
    let refused = bench.recover(&file).unwrap_err();
    assert!(matches!(refused, VaultError::Hours(90_000)), "{refused}");
    assert!(
        refused
            .to_string()
            .contains("enregistrer 1\u{a0}min 30\u{a0}s de jeu")
    );
    bench.is_untouched(&before, "refused");
    // The tracking goes on, and the hours are still there.
    bench.play(Some("Lune Rousse"), 10);
    assert_eq!(bench.with(|tracker| tracker.waiting_ms()), 100_000);

    // The player quits and accepts it: the next start holds nothing.
    assert!(bench.with(|tracker| tracker.leave_losing(100_000)));
    let Bench { folder, held, .. } = bench;
    drop(held);
    let bench = Bench::on(folder);
    bench.recover(&file).unwrap();
    assert_eq!(bench.state(), source.state());
}

#[test]
fn a_restore_is_refused_while_hours_wait_and_keeps_them() {
    let source = other();
    let file = source.save("new.playprint");
    let bench = Bench::player();
    let before = bench.total_seconds();
    let keeper = Connection::open(bench.vault.database()).unwrap();
    keeper.execute_batch("BEGIN IMMEDIATE").unwrap();
    bench.play(Some("Lune Rousse"), 60);
    let refused = bench.restore(&file).unwrap_err();
    assert!(matches!(refused, VaultError::Session(_)), "{refused}");
    drop(keeper);
    bench.play(None, 2);
    assert_eq!(bench.total_seconds(), before + 60);
    bench.restore(&file).unwrap();
    assert_eq!(bench.state(), source.state());
}

#[test]
fn a_time_is_said_as_on_the_screens() {
    for (ms, said) in [
        (400, "1 s"),
        (18_000, "18 s"),
        (42 * 60_000, "42 min"),
        (8_040_000, "2 h 14 min"),
        (3_600_000, "1 h"),
        (119_000, "1 min 59 s"),
        (3_659_000, "1 h 59 s"),
    ] {
        assert_eq!(duration_text(ms).replace('\u{a0}', " "), said);
    }
}
