//! Joins observation, engine and store. Runs without any window.

use std::collections::HashMap;
use std::path::Path;

use chrono::TimeZone;
use serde::Serialize;

use crate::engine::{Change, Engine, EngineState, GameId, Seen, is_discontinuous};
use crate::observe::{Clock, Foreground, Moment, Observer, SystemEvent};
use crate::path::{keys_for, normalize};
use crate::report::{SessionRecord, report};
use crate::rules::Rules;
use crate::store::{Store, StoreError};

const RECENT_SESSIONS: usize = 10;
const MAX_NAME_CHARS: usize = 80;
/// The answer about the lock may trail the event for a moment.
const UNLOCKED_ANSWERS: u32 = 2;
/// A PC that sleeps cannot keep the rhythm of the observations for so long.
const AWAKE_AFTER_MS: u64 = 30_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Status {
    Waiting {
        /// Game that continues its session if it comes back in time.
        suspended: Option<String>,
    },
    InGame {
        game: String,
    },
    /// The player paused the tracking, until they resume it.
    Paused,
    /// The session is locked: nothing counts until it is open again.
    Locked,
    /// Windows announced a sleep, and nothing shows yet that it is over.
    Asleep,
    /// Windows refuses to say which program is in the foreground.
    Unidentified,
    Error {
        message: String,
    },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameRow {
    pub id: GameId,
    pub name: String,
    pub path: String,
    pub ignored: bool,
    pub total_ms: u64,
    pub sessions: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionRow {
    pub id: i64,
    pub game: String,
    pub start_utc_ms: i64,
    pub end_utc_ms: i64,
    pub duration_ms: u64,
    pub open: bool,
    pub counted: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub status: Status,
    /// Also set when `status` is an error.
    pub paused: bool,
    /// Last time Windows refused to identify the foreground application.
    pub denied_utc_ms: Option<i64>,
    pub total_ms: u64,
    pub games: Vec<GameRow>,
    pub recent: Vec<SessionRow>,
}

#[derive(Debug, thiserror::Error)]
pub enum GameError {
    #[error("Donne un nom à ce jeu.")]
    EmptyName,
    #[error("Ce nom est trop long (80 caractères au maximum).")]
    LongName,
    #[error("Choisis un fichier .exe.")]
    NotAnExe,
    #[error("Ce fichier est introuvable.")]
    Missing,
    #[error(transparent)]
    Store(#[from] StoreError),
}

pub struct Tracker {
    store: Store,
    engine: Engine,
    clock: Box<dyn Clock>,
    observer: Box<dyn Observer>,
    rules: Rules,
    names: HashMap<GameId, String>,
    /// Changes the store refused so far, in order.
    unsaved: Vec<Change>,
    save_error: Option<String>,
    denied: bool,
    denied_utc_ms: Option<i64>,
    paused: bool,
    /// The store does not hold the current `paused` yet.
    pause_unsaved: bool,
    locked: bool,
    /// Times in a row Windows contradicted `locked`.
    unlocked_answers: u32,
    asleep: bool,
    /// Last tick, whether or not it looked at the foreground.
    beat: Option<Moment>,
    /// Ticks have kept their rhythm since then.
    steady_since: Option<Moment>,
    stopped: bool,
}

impl Tracker {
    pub fn new(
        store: Store,
        clock: Box<dyn Clock>,
        observer: Box<dyn Observer>,
    ) -> Result<Self, StoreError> {
        let paused = store.paused()?;
        let mut tracker = Self {
            store,
            engine: Engine::default(),
            clock,
            observer,
            rules: Rules::default(),
            names: HashMap::new(),
            unsaved: Vec::new(),
            save_error: None,
            denied: false,
            denied_utc_ms: None,
            paused,
            pause_unsaved: false,
            locked: false,
            unlocked_answers: 0,
            asleep: false,
            beat: None,
            steady_since: None,
            stopped: false,
        };
        tracker.load_games()?;
        Ok(tracker)
    }

    /// One observation. Call it every `engine::OBSERVE_EVERY_MS`.
    pub fn tick(&mut self) {
        if self.stopped {
            return;
        }
        self.check_pc();
        if self.paused || self.locked || self.asleep {
            // Nothing is looked at, but a refused write is still tried again.
            self.save(Vec::new());
            return;
        }
        let foreground = self.observer.foreground();
        let now = self.clock.now();
        // An unknown path is dropped here and goes nowhere else.
        self.denied = matches!(foreground, Foreground::Denied);
        let seen = match foreground {
            Foreground::None => None,
            Foreground::Denied => {
                self.denied_utc_ms = Some(now.utc_ms);
                None
            }
            Foreground::Process { id, path } => self
                .rules
                .find(&normalize(&path))
                .map(|game| Seen { game, process: id }),
        };
        let observer = &mut self.observer;
        let changes = self.engine.tick(now, seen, |id| observer.is_running(id));
        self.save(changes);
    }

    /// Ends the session and the tracking for good.
    pub fn stop(&mut self) {
        if !self.stopped {
            self.stopped = true;
            self.end_session();
        }
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// The pause is remembered until the player resumes, even after a restart.
    pub fn set_paused(&mut self, paused: bool) {
        if self.stopped || self.paused == paused {
            return;
        }
        self.paused = paused;
        self.pause_unsaved = true;
        self.end_session();
    }

    /// Lock and sleep end the session now. Coming back only lets the next
    /// observations count. Lock and sleep overlap: both must be over.
    pub fn on_system_event(&mut self, event: SystemEvent) {
        if self.stopped {
            return;
        }
        match event {
            SystemEvent::Locked => (self.locked, self.unlocked_answers) = (true, 0),
            SystemEvent::Suspending => (self.asleep, self.beat) = (true, None),
            SystemEvent::Resumed => self.asleep = false,
            // Nobody unlocks a PC that sleeps.
            SystemEvent::Unlocked => (self.locked, self.asleep) = (false, false),
        }
        self.end_session();
    }

    /// Events can be missed. What they said is checked against the PC itself,
    /// so that a lost one neither stops the tracking for good nor lets a
    /// locked session count. Coming back never touches the player's pause.
    fn check_pc(&mut self) {
        match self.observer.session_locked() {
            Some(true) => {
                self.unlocked_answers = 0;
                if !self.locked {
                    self.locked = true;
                    // It was locked at some point since the last observation.
                    self.denied = false;
                    let changes = self.engine.stop_at_last_observation();
                    self.save(changes);
                }
            }
            Some(false) if self.locked => {
                self.unlocked_answers += 1;
                self.locked = self.unlocked_answers < UNLOCKED_ANSWERS;
            }
            _ => self.unlocked_answers = 0,
        }

        let now = self.clock.now();
        let steady = self
            .beat
            .replace(now)
            .is_some_and(|beat| !is_discontinuous(beat, now));
        let since = match self.steady_since {
            Some(since) if steady => since,
            _ => *self.steady_since.insert(now),
        };
        if now.mono_ms - since.mono_ms >= AWAKE_AFTER_MS {
            self.asleep = false;
        }
    }

    pub fn add_game(&mut self, name: &str, path: &Path) -> Result<GameId, GameError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(GameError::EmptyName);
        }
        if name.chars().count() > MAX_NAME_CHARS {
            return Err(GameError::LongName);
        }
        let keys = keys_of_exe(path)?;
        let now = self.clock.now().utc_ms;
        let id = self
            .store
            .add_game(name, &path.to_string_lossy(), &keys, now)?;
        self.denied_utc_ms = None;
        self.load_games()?;
        Ok(id)
    }

    /// The game was moved, or the wrong file was chosen. Its name and its
    /// hours stay; what was running through the old file ends now.
    pub fn change_file(&mut self, game: GameId, path: &Path) -> Result<(), GameError> {
        let keys = keys_of_exe(path)?;
        let changed = self
            .store
            .change_file(game, &path.to_string_lossy(), &keys)?;
        if changed {
            self.forget(game);
        }
        // The player followed the hint: it comes back if Windows refuses again.
        self.denied_utc_ms = None;
        self.load_games()?;
        Ok(())
    }

    /// An ignored game stops counting now and keeps its history.
    pub fn set_ignored(&mut self, game: GameId, ignored: bool) -> Result<(), GameError> {
        self.store.set_ignored(game, ignored)?;
        self.forget(game);
        self.load_games()?;
        Ok(())
    }

    pub fn status(&self) -> Status {
        if let Some(message) = &self.save_error {
            return Status::Error {
                message: message.clone(),
            };
        }
        if self.paused {
            return Status::Paused;
        }
        if self.locked {
            return Status::Locked;
        }
        if self.asleep {
            return Status::Asleep;
        }
        if self.denied {
            return Status::Unidentified;
        }
        match self.engine.state() {
            EngineState::Idle => Status::Waiting { suspended: None },
            EngineState::Suspended { game } => Status::Waiting {
                suspended: Some(self.name(game)),
            },
            EngineState::InGame { game } => Status::InGame {
                game: self.name(game),
            },
        }
    }

    pub fn overview<Tz: TimeZone>(&self, timezone: &Tz) -> Result<Overview, StoreError> {
        let mut sessions = self.store.sessions()?;
        self.include_unsaved_time(&mut sessions);
        let report = report(&sessions, timezone);
        let games = self
            .store
            .games()?
            .into_iter()
            .map(|game| {
                let total = report.by_game.get(&game.id).copied().unwrap_or_default();
                GameRow {
                    id: game.id,
                    name: game.name,
                    path: game.path,
                    ignored: game.ignored,
                    total_ms: total.duration_ms,
                    sessions: total.sessions,
                }
            })
            .collect();
        let recent = sessions
            .iter()
            .rev()
            .take(RECENT_SESSIONS)
            .map(|session| self.session_row(session))
            .collect();
        Ok(Overview {
            status: self.status(),
            paused: self.paused,
            denied_utc_ms: self.denied_utc_ms,
            total_ms: report.total_ms,
            games,
            recent,
        })
    }

    fn session_row(&self, session: &SessionRecord) -> SessionRow {
        SessionRow {
            id: session.id,
            game: self.name(session.game),
            start_utc_ms: session
                .segments
                .first()
                .map_or(0, |first| first.start_utc_ms),
            end_utc_ms: session.segments.last().map_or(0, |last| last.end_utc_ms),
            duration_ms: session.duration_ms(),
            open: !session.closed,
            counted: session.is_counted(),
        }
    }

    /// The running segment is saved every 15 s only; the screen shows it all.
    fn include_unsaved_time(&self, sessions: &mut [SessionRecord]) {
        if self.unsaved.is_empty()
            && let Some(live) = self.engine.live()
            && let Some(session) = sessions.last_mut().filter(|session| !session.closed)
            && let Some(segment) = session.segments.last_mut()
        {
            segment.end_utc_ms = live.end_utc_ms;
            segment.duration_ms = live.duration_ms;
        }
    }

    /// A new session needs new observations.
    fn end_session(&mut self) {
        self.denied = false;
        let changes = self.engine.stop(self.clock.now());
        self.save(changes);
    }

    fn forget(&mut self, game: GameId) {
        let changes = self.engine.forget(game, self.clock.now());
        self.save(changes);
    }

    /// Refused changes stay in memory and are tried again, in order.
    fn save(&mut self, changes: Vec<Change>) {
        for change in changes {
            // Two extensions in a row: only the last one matters.
            if matches!(change, Change::Extend { .. })
                && matches!(self.unsaved.last(), Some(Change::Extend { .. }))
            {
                self.unsaved.pop();
            }
            self.unsaved.push(change);
        }
        self.save_error = self.write().err().map(|error| error.to_string());
    }

    fn write(&mut self) -> Result<(), StoreError> {
        self.store.apply(&self.unsaved)?;
        self.unsaved.clear();
        if self.pause_unsaved {
            self.store.set_paused(self.paused)?;
            self.pause_unsaved = false;
        }
        Ok(())
    }

    fn load_games(&mut self) -> Result<(), StoreError> {
        self.rules = self.store.rules()?;
        self.names = self
            .store
            .games()?
            .into_iter()
            .map(|game| (game.id, game.name))
            .collect();
        Ok(())
    }

    fn name(&self, game: GameId) -> String {
        self.names.get(&game).cloned().unwrap_or_default()
    }
}

fn keys_of_exe(path: &Path) -> Result<Vec<String>, GameError> {
    if !path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"))
    {
        return Err(GameError::NotAnExe);
    }
    if !path.is_file() {
        return Err(GameError::Missing);
    }
    Ok(keys_for(path).map_err(StoreError::from)?)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

    use chrono::Utc;
    use tempfile::TempDir;

    use super::*;
    use crate::observe::ProcessId;

    /// The simulated computer, shared by the clock, the observer and the test.
    #[derive(Clone)]
    struct Computer(Arc<Mutex<Pc>>);

    struct Pc {
        now: Moment,
        foreground: Option<String>,
        denied: bool,
        locked: Option<bool>,
    }

    impl Clock for Computer {
        fn now(&self) -> Moment {
            self.0.lock().unwrap().now
        }
    }

    impl Observer for Computer {
        fn foreground(&mut self) -> Foreground {
            let state = self.0.lock().unwrap();
            match &state.foreground {
                _ if state.denied => Foreground::Denied,
                None => Foreground::None,
                Some(path) => Foreground::Process {
                    id: ProcessId { pid: 1, created: 1 },
                    path: path.clone(),
                },
            }
        }
        fn is_running(&mut self, _: ProcessId) -> bool {
            true
        }
        fn session_locked(&mut self) -> Option<bool> {
            self.0.lock().unwrap().locked
        }
    }

    struct Bench {
        folder: TempDir,
        computer: Computer,
        tracker: Tracker,
    }

    impl Bench {
        fn new() -> Self {
            let folder = TempDir::new().unwrap();
            let computer = Computer(Arc::new(Mutex::new(Pc {
                now: Moment {
                    mono_ms: 0,
                    utc_ms: 1_800_000_000_000,
                },
                foreground: None,
                denied: false,
                locked: Some(false),
            })));
            let tracker = start(&folder, &computer);
            Self {
                folder,
                computer,
                tracker,
            }
        }

        fn exe(&self, relative: &str) -> PathBuf {
            let path = self.folder.path().join(relative);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, "").unwrap();
            path
        }

        fn show(&mut self, path: Option<&Path>, seconds: u64) {
            self.computer.0.lock().unwrap().foreground =
                path.map(|path| path.to_string_lossy().into());
            for _ in 0..seconds / 2 {
                self.tracker.tick();
                let moment = &mut self.computer.0.lock().unwrap().now;
                moment.mono_ms += 2_000;
                moment.utc_ms += 2_000;
            }
        }

        /// Time goes by without any observation.
        fn sleep(&mut self, seconds: u64) {
            let moment = &mut self.computer.0.lock().unwrap().now;
            moment.mono_ms += seconds * 1_000;
            moment.utc_ms += seconds as i64 * 1_000;
        }

        /// What Windows answers when asked about the lock.
        fn answer(&mut self, locked: Option<bool>) {
            self.computer.0.lock().unwrap().locked = locked;
        }

        /// Associates a game and plays it for a minute.
        fn playing() -> (Self, PathBuf) {
            let mut bench = Self::new();
            let game = bench.exe("game.exe");
            bench.tracker.add_game("Game", &game).unwrap();
            bench.show(Some(&game), 60);
            (bench, game)
        }

        fn restart(&mut self) {
            self.tracker = start(&self.folder, &self.computer);
        }

        /// Durations in seconds, oldest first, and whether one is open.
        fn sessions(&self) -> (Vec<u64>, bool) {
            let recent = self.tracker.overview(&Utc).unwrap().recent;
            let open = recent.iter().any(|session| session.open);
            let durations = recent.iter().rev();
            (durations.map(|s| s.duration_ms / 1000).collect(), open)
        }

        fn total(&self) -> u64 {
            self.tracker.overview(&Utc).unwrap().total_ms / 1000
        }
    }

    fn start(folder: &TempDir, computer: &Computer) -> Tracker {
        let store = Store::open(&folder.path().join("db").join("playprint.db")).unwrap();
        Tracker::new(
            store,
            Box::new(computer.clone()),
            Box::new(computer.clone()),
        )
        .unwrap()
    }

    #[test]
    fn same_file_name_in_another_folder_does_not_count() {
        let mut bench = Bench::new();
        let (game, other) = (bench.exe(r"One\game.exe"), bench.exe(r"Two\game.exe"));
        bench.tracker.add_game("One", &game).unwrap();
        bench.show(Some(&other), 60);
        assert_eq!(bench.total(), 0);
        bench.show(Some(&game), 60);
        bench.tracker.stop();
        assert_eq!(bench.total(), 60);
    }

    #[test]
    fn unknown_applications_leave_no_trace() {
        let mut bench = Bench::new();
        let game = bench.exe("game.exe");
        bench.tracker.add_game("Game", &game).unwrap();
        bench.show(Some(Path::new(r"C:\Secret\unknown-app.exe")), 60);
        bench.show(Some(&game), 60);
        bench.show(Some(Path::new(r"C:\Secret\unknown-app.exe")), 200);
        bench.tracker.stop();
        assert_eq!(bench.tracker.overview(&Utc).unwrap().recent.len(), 1);
        // Database, write-ahead log and shared memory files.
        let files = std::fs::read_dir(bench.folder.path().join("db")).unwrap();
        let mut read = 0;
        for file in files {
            let bytes = std::fs::read(file.unwrap().path()).unwrap();
            let text = String::from_utf8_lossy(&bytes).to_lowercase();
            assert!(!text.contains("unknown-app") && !text.contains("secret"));
            read += 1;
        }
        assert!(read >= 1);
    }

    #[test]
    fn a_write_failure_is_shown_then_caught_up() {
        let mut bench = Bench::new();
        let game = bench.exe("game.exe");
        bench.tracker.add_game("Game", &game).unwrap();
        let database = bench.folder.path().join("db").join("playprint.db");
        let blocker = rusqlite::Connection::open(database).unwrap();
        blocker.execute_batch("BEGIN IMMEDIATE").unwrap();
        bench.show(Some(&game), 20);
        assert!(matches!(bench.tracker.status(), Status::Error { .. }));
        blocker.execute_batch("COMMIT").unwrap();
        bench.show(Some(&game), 60);
        assert_eq!(
            bench.tracker.status(),
            Status::InGame {
                game: "Game".into()
            }
        );
        bench.tracker.stop();
        let overview = bench.tracker.overview(&Utc).unwrap();
        assert_eq!((overview.total_ms, overview.recent.len()), (80_000, 1));
    }

    #[test]
    fn a_denied_application_is_told_and_counts_nothing() {
        let (mut bench, game) = Bench::playing();
        bench.computer.0.lock().unwrap().denied = true;
        bench.show(Some(Path::new(r"C:\Secret\protected.exe")), 60);
        assert_eq!(bench.tracker.status(), Status::Unidentified);
        let overview = bench.tracker.overview(&Utc).unwrap();
        assert!(overview.denied_utc_ms.is_some());
        assert_eq!(overview.recent.len(), 1);

        // The other game is not affected: same session, back within 2 min.
        bench.computer.0.lock().unwrap().denied = false;
        bench.show(Some(&game), 60);
        let in_game = Status::InGame {
            game: "Game".into(),
        };
        assert_eq!(bench.tracker.status(), in_game);
        bench.tracker.stop();
        assert_eq!(bench.sessions(), (vec![120], false));

        // The hint goes once the player corrected an association.
        assert!(
            bench
                .tracker
                .overview(&Utc)
                .unwrap()
                .denied_utc_ms
                .is_some()
        );
        let id = bench.tracker.overview(&Utc).unwrap().games[0].id;
        bench.tracker.change_file(id, &game).unwrap();
        assert!(
            bench
                .tracker
                .overview(&Utc)
                .unwrap()
                .denied_utc_ms
                .is_none()
        );
    }

    #[test]
    fn a_pause_ends_the_session_and_nothing_counts_until_resumed() {
        let (mut bench, game) = Bench::playing();
        bench.tracker.set_paused(true);
        assert_eq!(bench.sessions(), (vec![60], false));
        assert_eq!(bench.tracker.status(), Status::Paused);
        bench.show(Some(&game), 60);
        assert_eq!(bench.sessions(), (vec![60], false));

        // Well within the two minutes, and still another session.
        bench.tracker.set_paused(false);
        assert_eq!(bench.tracker.status(), Status::Waiting { suspended: None });
        bench.show(Some(&game), 2);
        assert_eq!(bench.sessions().0, [60], "one observation is not enough");
        bench.show(Some(&game), 58);
        bench.tracker.stop();
        assert_eq!(bench.sessions(), (vec![60, 60], false));
    }

    #[test]
    fn a_pause_survives_quit_and_kill() {
        let (mut bench, game) = Bench::playing();
        bench.tracker.set_paused(true);
        bench.tracker.stop();
        bench.restart();
        bench.show(Some(&game), 60);
        assert_eq!(bench.tracker.status(), Status::Paused);
        // No `stop`: the app was killed.
        bench.restart();
        bench.show(Some(&game), 60);
        assert!(bench.tracker.overview(&Utc).unwrap().paused);
        assert_eq!(bench.sessions(), (vec![60], false));

        bench.tracker.set_paused(false);
        bench.restart();
        bench.show(Some(&game), 60);
        bench.tracker.stop();
        assert_eq!(bench.sessions(), (vec![60, 60], false));
    }

    #[test]
    fn a_pause_that_cannot_be_written_applies_and_is_written_later() {
        let (mut bench, game) = Bench::playing();
        let database = bench.folder.path().join("db").join("playprint.db");
        let blocker = rusqlite::Connection::open(database).unwrap();
        blocker.execute_batch("BEGIN IMMEDIATE").unwrap();
        bench.tracker.set_paused(true);
        bench.show(Some(&game), 6);
        let overview = bench.tracker.overview(&Utc).unwrap();
        assert!(matches!(overview.status, Status::Error { .. }));
        assert!(overview.paused);
        blocker.execute_batch("COMMIT").unwrap();
        bench.show(Some(&game), 2);
        assert_eq!(bench.tracker.status(), Status::Paused);
        bench.restart();
        assert!(bench.tracker.is_paused());
        assert_eq!(bench.sessions(), (vec![60], false));
    }

    #[test]
    fn lock_and_sleep_add_nothing_however_long() {
        use SystemEvent::{Locked, Resumed, Suspending, Unlocked};
        for (away, back, ticks) in [(Locked, Unlocked, 8 * 3600), (Suspending, Resumed, 4)] {
            for seconds in [4, 60, 8 * 3600] {
                let (mut bench, game) = Bench::playing();
                bench.answer(Some(away == Locked));
                bench.tracker.on_system_event(away);
                assert_eq!(bench.sessions(), (vec![60], false), "ends at the event");
                // The observations go on, as if the game were still in front.
                bench.show(Some(&game), seconds.min(ticks));
                bench.sleep(seconds);
                bench.tracker.on_system_event(away);
                bench.answer(Some(false));
                bench.tracker.on_system_event(back);
                bench.show(Some(&game), 2);
                assert_eq!(bench.sessions(), (vec![60], false), "{away:?} {seconds}");
                bench.show(Some(&game), 58);
                bench.tracker.stop();
                assert_eq!(bench.sessions(), (vec![60, 60], false));
            }
        }
    }

    #[test]
    fn a_pc_that_sleeps_and_locks_counts_once_both_are_over() {
        let (mut bench, game) = Bench::playing();
        bench.tracker.on_system_event(SystemEvent::Suspending);
        bench.sleep(3_600);
        bench.answer(Some(true));
        bench.tracker.on_system_event(SystemEvent::Locked);
        bench.tracker.on_system_event(SystemEvent::Resumed);
        bench.show(Some(&game), 60);
        assert_eq!(bench.sessions(), (vec![60], false));
        bench.answer(Some(false));
        bench.tracker.on_system_event(SystemEvent::Unlocked);
        bench.show(Some(&game), 60);
        bench.tracker.stop();
        assert_eq!(bench.sessions(), (vec![60, 60], false));
    }

    #[test]
    fn a_late_event_ends_at_the_last_observation() {
        let (mut bench, _) = Bench::playing();
        // The last observation was at 58 s; the event is read after the sleep.
        bench.sleep(3_600);
        bench.tracker.on_system_event(SystemEvent::Suspending);
        bench.tracker.on_system_event(SystemEvent::Resumed);
        assert_eq!(bench.sessions(), (vec![58], false));
    }

    #[test]
    fn a_sleep_without_any_event_adds_nothing() {
        let (mut bench, game) = Bench::playing();
        bench.sleep(3_600);
        bench.show(Some(&game), 60);
        bench.tracker.stop();
        assert_eq!(bench.sessions(), (vec![58, 60], false));
    }

    #[test]
    fn a_pause_set_before_the_lock_is_still_there_after() {
        let (mut bench, game) = Bench::playing();
        bench.tracker.set_paused(true);
        bench.tracker.on_system_event(SystemEvent::Locked);
        bench.sleep(600);
        bench.tracker.on_system_event(SystemEvent::Unlocked);
        bench.show(Some(&game), 60);
        assert_eq!(bench.tracker.status(), Status::Paused);
        assert_eq!(bench.sessions(), (vec![60], false));
    }

    #[test]
    fn a_missed_unlock_is_found_out() {
        let (mut bench, game) = Bench::playing();
        bench.answer(Some(true));
        bench.tracker.on_system_event(SystemEvent::Locked);
        bench.show(Some(&game), 3_600);
        assert_eq!(bench.tracker.status(), Status::Locked);
        assert_eq!(bench.sessions(), (vec![60], false));

        // Open again, and no event ever says so.
        bench.answer(Some(false));
        bench.show(Some(&game), 2);
        assert_eq!(bench.tracker.status(), Status::Locked, "one answer");
        bench.show(Some(&game), 2);
        assert_ne!(bench.tracker.status(), Status::Locked);
        assert_eq!(bench.sessions().0, [60], "one observation is not enough");
        bench.show(Some(&game), 60);
        bench.tracker.stop();
        assert_eq!(bench.sessions(), (vec![60, 62], false));
    }

    #[test]
    fn a_missed_resume_is_found_out() {
        let (mut bench, game) = Bench::playing();
        bench.tracker.on_system_event(SystemEvent::Suspending);
        bench.show(Some(&game), 4);
        bench.sleep(8 * 3_600);
        // Awake: thirty seconds of regular ticks prove it, not less.
        bench.show(Some(&game), 30);
        assert_eq!(bench.tracker.status(), Status::Asleep);
        assert_eq!(bench.sessions(), (vec![60], false));
        bench.show(Some(&game), 62);
        bench.tracker.stop();
        assert_eq!(bench.sessions(), (vec![60, 62], false));
    }

    #[test]
    fn short_bursts_during_a_sleep_do_not_prove_the_pc_is_awake() {
        let (mut bench, game) = Bench::playing();
        bench.tracker.on_system_event(SystemEvent::Suspending);
        for _ in 0..50 {
            bench.show(Some(&game), 28);
            bench.sleep(20);
        }
        assert_eq!(bench.tracker.status(), Status::Asleep);
        assert_eq!(bench.sessions(), (vec![60], false));
    }

    #[test]
    fn a_missed_unlock_and_a_missed_resume_are_found_out() {
        let (mut bench, game) = Bench::playing();
        bench.answer(Some(true));
        bench.tracker.on_system_event(SystemEvent::Locked);
        bench.tracker.on_system_event(SystemEvent::Suspending);
        bench.sleep(3_600);
        // Awake for long, still locked.
        bench.show(Some(&game), 600);
        assert_eq!(bench.tracker.status(), Status::Locked);
        assert_eq!(bench.sessions(), (vec![60], false));
        bench.answer(Some(false));
        bench.show(Some(&game), 62);
        bench.tracker.stop();
        assert_eq!(bench.sessions(), (vec![60, 60], false));
    }

    #[test]
    fn without_any_event_a_lock_is_still_seen() {
        // The registration failed: Windows never announces anything.
        let (mut bench, game) = Bench::playing();
        bench.answer(Some(true));
        // Short enough to have continued the session, had it gone unseen.
        bench.show(Some(&game), 60);
        assert_eq!(bench.tracker.status(), Status::Locked);
        assert_eq!(bench.sessions(), (vec![58], false), "last observation");
        bench.answer(Some(false));
        bench.show(Some(&game), 62);
        bench.sleep(3_600);
        bench.show(Some(&game), 60);
        bench.tracker.stop();
        assert_eq!(bench.sessions(), (vec![58, 58, 60], false));
    }

    #[test]
    fn a_pause_is_never_lifted_by_the_recovery() {
        let (mut bench, game) = Bench::playing();
        bench.tracker.set_paused(true);
        bench.answer(Some(true));
        bench.tracker.on_system_event(SystemEvent::Locked);
        bench.tracker.on_system_event(SystemEvent::Suspending);
        bench.sleep(600);
        bench.answer(Some(false));
        bench.show(Some(&game), 120);
        assert_eq!(bench.tracker.status(), Status::Paused);
        assert_eq!(bench.sessions(), (vec![60], false));
        // The lock was found out meanwhile: only the pause was left.
        bench.tracker.set_paused(false);
        bench.show(Some(&game), 60);
        bench.tracker.stop();
        assert_eq!(bench.sessions(), (vec![60, 60], false));
    }

    #[test]
    fn without_an_answer_the_events_decide() {
        let (mut bench, game) = Bench::playing();
        bench.answer(None);
        bench.tracker.on_system_event(SystemEvent::Locked);
        bench.show(Some(&game), 600);
        assert_eq!(bench.tracker.status(), Status::Locked);
        bench.tracker.on_system_event(SystemEvent::Unlocked);
        bench.show(Some(&game), 60);
        bench.tracker.stop();
        assert_eq!(bench.sessions(), (vec![60, 60], false));
    }

    #[test]
    fn nothing_restarts_the_tracking_after_stop() {
        let (mut bench, game) = Bench::playing();
        bench.tracker.stop();
        bench.tracker.set_paused(true);
        bench.tracker.on_system_event(SystemEvent::Unlocked);
        bench.show(Some(&game), 60);
        assert!(!bench.tracker.is_paused());
        assert_eq!(bench.sessions(), (vec![60], false));
    }

    #[test]
    fn a_forced_kill_loses_at_most_fifteen_seconds() {
        for played in [60, 62, 64, 66, 68, 70, 72, 74] {
            let mut bench = Bench::new();
            let game = bench.exe("game.exe");
            bench.tracker.add_game("Game", &game).unwrap();
            bench.show(Some(&game), played);
            // Replaced without `stop`: what a kill leaves is what is on disk.
            bench.tracker = start(&bench.folder, &bench.computer);
            let overview = bench.tracker.overview(&Utc).unwrap();
            assert!(!overview.recent[0].open);
            assert!(overview.total_ms / 1000 <= played);
            assert!(played * 1000 - overview.total_ms <= 15_000);
        }
    }

    #[test]
    fn the_screen_includes_the_time_not_saved_yet() {
        let mut bench = Bench::new();
        let game = bench.exe("game.exe");
        bench.tracker.add_game("Game", &game).unwrap();
        bench.show(Some(&game), 12);
        assert_eq!(bench.total(), 10);
        let overview = bench.tracker.overview(&Utc).unwrap();
        assert_eq!(overview.games[0].total_ms, 10_000);
        assert_eq!(overview.recent[0].duration_ms, 10_000);
    }

    #[test]
    fn nothing_counts_after_stop() {
        let mut bench = Bench::new();
        let game = bench.exe("game.exe");
        bench.tracker.add_game("Game", &game).unwrap();
        bench.show(Some(&game), 60);
        bench.tracker.stop();
        bench.show(Some(&game), 60);
        assert_eq!(bench.total(), 60);
    }

    #[test]
    fn associations_are_checked() {
        let mut bench = Bench::new();
        let game = bench.exe("game.exe");
        let text = bench.exe("notes.txt");
        let missing = bench.folder.path().join("missing.exe");
        let mut add = |name: &str, path: &Path| bench.tracker.add_game(name, path);
        assert!(matches!(add("  ", &game), Err(GameError::EmptyName)));
        assert!(matches!(
            add(&"x".repeat(81), &game),
            Err(GameError::LongName)
        ));
        assert!(matches!(add("T", &text), Err(GameError::NotAnExe)));
        assert!(matches!(add("M", &missing), Err(GameError::Missing)));
        add(" Game ", &game).unwrap();
        let again = PathBuf::from(game.to_string_lossy().to_uppercase());
        assert!(matches!(
            add("Again", &again),
            Err(GameError::Store(StoreError::AlreadyAssociated(name))) if name == "Game"
        ));
    }

    #[test]
    fn a_corrected_file_keeps_the_game_and_its_hours() {
        let mut bench = Bench::new();
        let (old, new) = (bench.exe(r"Old\game.exe"), bench.exe(r"New\game.exe"));
        let game = bench.tracker.add_game("Game", &old).unwrap();
        bench.show(Some(&old), 60);
        bench.tracker.change_file(game, &new).unwrap();
        assert!(!bench.tracker.overview(&Utc).unwrap().recent[0].open);
        bench.show(Some(&old), 60);
        assert_eq!(bench.total(), 60, "the old file no longer counts");
        bench.show(Some(&new), 60);
        bench.tracker.stop();
        let overview = bench.tracker.overview(&Utc).unwrap();
        let [row] = &overview.games[..] else {
            panic!("one game expected");
        };
        assert_eq!((row.id, row.name.as_str()), (game, "Game"));
        assert_eq!(row.path, new.to_string_lossy());
        assert_eq!((row.total_ms, row.sessions), (120_000, 2));
    }

    #[test]
    fn an_observation_through_the_old_file_does_not_count() {
        let mut bench = Bench::new();
        let (old, new) = (bench.exe(r"Old\game.exe"), bench.exe(r"New\game.exe"));
        let game = bench.tracker.add_game("Game", &old).unwrap();
        bench.show(Some(&old), 2);
        bench.tracker.change_file(game, &new).unwrap();
        bench.show(Some(&new), 2);
        assert!(bench.tracker.overview(&Utc).unwrap().recent.is_empty());
    }

    #[test]
    fn a_file_of_another_game_is_refused_and_nothing_changes() {
        let mut bench = Bench::new();
        let (a, b) = (bench.exe("a.exe"), bench.exe("b.exe"));
        let game = bench.tracker.add_game("A", &a).unwrap();
        let other = bench.tracker.add_game("B", &b).unwrap();
        bench.show(Some(&a), 30);
        let mut refused = |path: &Path| {
            let error = bench.tracker.change_file(game, path).unwrap_err();
            error.to_string()
        };
        assert_eq!(refused(&b), "Ce fichier est déjà associé à « B ».");
        assert_eq!(
            refused(Path::new(r"C:\missing-playprint.exe")),
            "Ce fichier est introuvable."
        );
        bench.tracker.set_ignored(other, true).unwrap();
        let error = bench.tracker.change_file(game, &b).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Ce fichier est déjà associé à « B », un jeu que tu ignores."
        );
        bench.show(Some(&a), 30);
        bench.tracker.stop();
        let overview = bench.tracker.overview(&Utc).unwrap();
        assert_eq!((overview.recent.len(), overview.total_ms), (1, 60_000));
        assert_eq!(overview.games[0].path, a.to_string_lossy());
    }

    #[test]
    fn choosing_the_same_file_keeps_the_session() {
        let mut bench = Bench::new();
        let file = bench.exe("game.exe");
        let game = bench.tracker.add_game("Game", &file).unwrap();
        bench.show(Some(&file), 30);
        bench.tracker.change_file(game, &file).unwrap();
        bench.show(Some(&file), 30);
        bench.tracker.stop();
        let overview = bench.tracker.overview(&Utc).unwrap();
        assert_eq!((overview.recent.len(), overview.total_ms), (1, 60_000));
    }

    #[test]
    fn an_ignored_game_stops_counting_and_can_be_restored() {
        let mut bench = Bench::new();
        let (file, other) = (bench.exe("game.exe"), bench.exe("other.exe"));
        let game = bench.tracker.add_game("Game", &file).unwrap();
        bench.tracker.add_game("Other", &other).unwrap();
        bench.show(Some(&file), 60);
        bench.tracker.set_ignored(game, true).unwrap();
        let overview = bench.tracker.overview(&Utc).unwrap();
        assert!(!overview.recent[0].open);
        assert!(overview.games[0].ignored);
        bench.show(Some(&file), 60);
        assert_eq!(bench.total(), 60, "history kept, nothing added");
        bench.show(Some(&other), 60);
        bench.show(None, 2);
        assert_eq!(bench.total(), 120, "other games still count");

        // Still ignored in the next run.
        bench.tracker.stop();
        bench.tracker = start(&bench.folder, &bench.computer);
        bench.show(Some(&file), 60);
        assert_eq!(bench.total(), 120);
        bench.tracker.set_ignored(game, false).unwrap();
        bench.show(Some(&file), 60);
        bench.tracker.stop();
        let overview = bench.tracker.overview(&Utc).unwrap();
        assert_eq!(overview.games[0].total_ms, 120_000);
        assert_eq!(overview.games[0].sessions, 2);
    }

    #[test]
    fn an_unknown_game_cannot_be_changed() {
        let mut bench = Bench::new();
        let file = bench.exe("game.exe");
        assert!(bench.tracker.set_ignored(9, true).is_err());
        assert!(bench.tracker.change_file(9, &file).is_err());
        // The refused change left no rule behind.
        bench.tracker.add_game("Game", &file).unwrap();
    }
}
