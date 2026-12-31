//! Invented data in temporary folders. A crash is simulated: at each step, the
//! folder is copied as it is on the disk, and the copy is opened like at the
//! next start.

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
use crate::engine::Change;
use crate::observe::{Clock, Foreground, Moment, Observer, ProcessId};
use crate::store::{Step as LaunchStep, Store, Theme};
use crate::tracker::Status;

const NOW: i64 = 1_800_000_000_000;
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
        vault.finish_erasing().unwrap();
        let tracker = open(&vault.database(), &computer).unwrap();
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
        bench.with(|tracker| tracker.finish_first_launch(true, None).unwrap());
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
        let path = name.map(|name| self.exe(name).to_string_lossy().into_owned());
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
        "SELECT concat_ws('|', id, name, path, created_utc_ms, ignored, confirmed) FROM games",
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
    new.with(|tracker| tracker.finish_first_launch(true, None).unwrap());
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
        "PRAGMA foreign_keys = OFF; UPDATE sessions SET game_id = 77",
        "PRAGMA foreign_keys = OFF; INSERT INTO games VALUES (-1, 'x', '', 0, 0, 0)",
        "INSERT INTO games VALUES (5000000000, 'x', '', 0, 0, 0)",
        "PRAGMA ignore_check_constraints = ON; UPDATE games SET ignored = 7",
        "UPDATE sqlite_sequence SET seq = 9223372036854775807",
        "UPDATE sqlite_sequence SET seq = 'x'",
        "UPDATE games SET name = CAST(x'ff' AS TEXT)",
        "INSERT OR REPLACE INTO preferences VALUES ('nickname', 'a name of more than thirty letters')",
        &format!("UPDATE games SET name = '{name}'"),
    ] {
        let error = inspect(&forged(&bench, |db| db.execute_batch(change).unwrap()));
        assert!(
            matches!(error, Err(VaultError::Damaged)),
            "{}: {error:?}",
            &change[..change.len().min(80)]
        );
    }

    let copy = bench.elsewhere("plain.db");
    snapshot(&bench.vault.database(), &copy).unwrap();
    let database = fs::read(&copy).unwrap();
    let picture = bench.covers.player_picture(1).unwrap();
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
    bench.with(|tracker| tracker.finish_first_launch(true, None).unwrap());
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
    bench.with(|tracker| tracker.finish_first_launch(false, None).unwrap());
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
    bench.with(|tracker| tracker.finish_first_launch(true, None).unwrap());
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
