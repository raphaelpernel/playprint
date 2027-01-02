//! Joins observation, engine and store. Runs without any window.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use chrono::{Datelike, NaiveDate, TimeZone};
use serde::Serialize;
use unicode_segmentation::UnicodeSegmentation;

use crate::chosen::GameFile;
use crate::engine::{Change, Engine, EngineState, GameId, Seen, is_discontinuous};
use crate::history::{History, Span, history};
use crate::observe::{Clock, Foreground, Moment, Observer, SystemEvent};
use crate::path::{keys_for, normalize};
use crate::report::{SessionRecord, local_day, report};
use crate::rules::{Decision, Rules, decide};
use crate::share::{OpenCard, Reading, Rewind, ShareFigures, share_figures};
use crate::sources::{Files, Scan, SourceId, SourceState, Title};
use crate::stats::{Period, PeriodStats, days_of, period_stats};
use crate::store::{
    Added, CardChoice, FoundTitle, Game, GamesChoice, Installing, Step, Store, StoreError, Theme,
};

const RECENT_SESSIONS: usize = 10;
const MAX_NAME_CHARS: usize = 80;
/// What the eye counts: a flag or a family is one. Also in `src/nickname.ts`.
const MAX_NICKNAME: usize = 30;
/// What it is made of, so that thirty letters cannot hide a whole text.
const MAX_NICKNAME_CHARS: usize = 200;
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
    /// The player has not agreed to the tracking yet: nothing is looked at.
    Inactive,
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
    /// File that counts, or the folder of the game while it is not known.
    pub path: String,
    pub ignored: bool,
    pub total_ms: u64,
    pub sessions: usize,
    /// End of the last session that counts.
    pub last_played_utc_ms: Option<i64>,
    /// Store that has this game, or none if it was only added by hand.
    pub source: Option<&'static str>,
    /// The store's own identifier: the AppID for Steam.
    pub source_id: Option<String>,
    pub state: GameState,
    /// Whose program the file of the game is, when `state` is `Launcher`.
    pub launcher: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum GameState {
    /// Its file is known: it counts when it is played.
    Ready,
    /// The player has to say which file of its folder is the game.
    Confirm,
    /// Its file also belongs to another detected game.
    Shared,
    /// Its store no longer has it on this PC. Its hours stay.
    Uninstalled,
    /// Its file is a launcher's: nothing counts any more. Its hours stay.
    Launcher,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceRow {
    pub source: &'static str,
    pub state: &'static str,
    /// Installed games found.
    pub found: usize,
    /// Entries that could not be read.
    pub unread: usize,
    /// Libraries or games on the network, which were not opened.
    pub network: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionRow {
    pub id: i64,
    pub game_id: GameId,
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
    /// The local day, so that the page needs no clock to say "today".
    pub today: NaiveDate,
    /// The player agreed to the tracking. Also set when `status` is an error.
    pub active: bool,
    /// The step to show, until the first launch is over.
    pub first_launch: Option<Step>,
    pub nickname: Option<String>,
    /// Also set when `status` is an error.
    pub paused: bool,
    /// Last time Windows refused to identify the foreground application.
    pub denied_utc_ms: Option<i64>,
    pub total_ms: u64,
    pub games: Vec<GameRow>,
    /// What the last detection found. Empty before the first one.
    pub sources: Vec<SourceRow>,
    pub detecting: bool,
    pub recent: Vec<SessionRow>,
    /// A game that still runs, even in the background with its session over.
    pub running: Option<String>,
}

/// The time counted right now, for the timer on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionNow {
    pub game_id: GameId,
    pub duration_ms: u64,
}

/// What the covers need to know about a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverGame {
    pub id: GameId,
    pub name: String,
    pub source: Option<(SourceId, String)>,
    /// The player added it, answered for it, played it or kept it in the first
    /// launch, and follows it: only
    /// then may its name or number leave this PC.
    pub confirmed: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum GameError {
    #[error("Donne un nom à ce jeu.")]
    EmptyName,
    #[error("Ce nom est trop long (80 caractères au maximum).")]
    LongName,
    #[error("Ce pseudo est trop long (30 caractères au maximum).")]
    LongNickname,
    #[error("Choisis un fichier .exe.")]
    NotAnExe,
    #[error("{0} est un launcher, pas un jeu : Playprint compte les jeux que tu lances avec.")]
    Launcher(&'static str),
    #[error("Ce fichier est introuvable.")]
    Missing,
    #[error(
        "Le disque de ce fichier ne répond pas. S'il est sur le réseau, vérifie qu'il est allumé et connecté, puis réessaie."
    )]
    Unreachable,
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// Windows does not say which programs run: a game may be open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CannotTell;

pub struct Tracker {
    store: Store,
    engine: Engine,
    clock: Box<dyn Clock>,
    observer: Box<dyn Observer>,
    rules: Rules,
    sources: Vec<SourceRow>,
    /// Program started by the store, by source and identifier.
    hints: HashMap<(&'static str, String), String>,
    detecting: bool,
    names: HashMap<GameId, String>,
    /// Processes of games that were seen in the foreground and still run.
    running: Vec<Seen>,
    /// Changes the store refused so far, in order.
    unsaved: Vec<Change>,
    save_error: Option<String>,
    /// How much of the last segment the store holds.
    saved_ms: u64,
    denied: bool,
    denied_utc_ms: Option<i64>,
    /// Nothing is observed until the player agrees.
    active: bool,
    first_launch: Option<Step>,
    nickname: Option<String>,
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
    /// Nothing is looked at while the data is being replaced.
    held: bool,
    /// Changes when the data is no longer the same.
    generation: u64,
    /// Of the shared card the player is choosing.
    card: Option<Reading>,
    /// The highest number that `open_card` answered, whatever became of it.
    last_opening: u64,
}

/// Never the same twice while the app runs.
fn next_generation() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

impl Tracker {
    pub fn new(
        store: Store,
        clock: Box<dyn Clock>,
        observer: Box<dyn Observer>,
    ) -> Result<Self, StoreError> {
        let paused = store.paused()?;
        let mut tracker = Self {
            active: store.is_active()?,
            first_launch: store.first_launch()?,
            nickname: store.nickname()?,
            store,
            engine: Engine::default(),
            clock,
            observer,
            rules: Rules::default(),
            sources: Vec::new(),
            hints: HashMap::new(),
            detecting: false,
            names: HashMap::new(),
            running: Vec::new(),
            unsaved: Vec::new(),
            save_error: None,
            saved_ms: 0,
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
            held: false,
            generation: next_generation(),
            card: None,
            last_opening: 0,
        };
        tracker.load_games()?;
        Ok(tracker)
    }

    /// One observation. Call it every `engine::OBSERVE_EVERY_MS`.
    pub fn tick(&mut self) {
        if self.stopped || self.held {
            return;
        }
        if !self.active {
            // Neither the foreground nor anything else of this PC is looked at.
            self.save(Vec::new());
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
        self.forget_closed(seen);
        if let Some(seen) = seen {
            self.running.push(seen);
        }
        self.save(changes);
    }

    /// `seen` was just observed: Windows is not asked about it again.
    fn forget_closed(&mut self, seen: Option<Seen>) {
        let observer = &mut self.observer;
        self.running.retain(|known| {
            seen.map(|seen| seen.process) != Some(known.process)
                && observer.is_running(known.process)
        });
    }

    /// A game seen earlier whose process still runs, whatever became of its
    /// session. Asks Windows about those processes only.
    pub fn running_game(&mut self) -> Option<String> {
        self.forget_closed(None);
        self.last_running()
    }

    /// A game open right now, even one never seen: during a pause, or while the
    /// tracking is held. Looks at the programs that run and keeps nothing of
    /// them. Before the player agreed to the tracking, looks at nothing.
    pub fn open_game(&mut self) -> Result<Option<String>, CannotTell> {
        if !self.active {
            return Ok(None);
        }
        if let Some(game) = self.running_game() {
            return Ok(Some(game));
        }
        let programs = self.observer.programs().ok_or(CannotTell)?;
        let mut keys = programs.iter().map(|path| normalize(path));
        let game = keys.find_map(|key| self.rules.find(&key));
        Ok(game.map(|game| self.name(game)))
    }

    fn last_running(&self) -> Option<String> {
        self.running.last().map(|seen| self.name(seen.game))
    }

    /// Ends the session and the tracking for good. Whether all is written: called
    /// again, tries again what was refused.
    pub fn stop(&mut self) -> bool {
        self.stopped = true;
        self.end_session();
        self.save_error.is_none()
    }

    /// The same, or nothing: if the end is refused, the session goes on as if nobody
    /// had asked. The end is only tried on a copy, so that there is nothing to put
    /// back: what was written once must never be written again.
    pub fn leave(&mut self) -> bool {
        if self.stopped {
            return self.stop();
        }
        let (engine, changes) = self.if_over();
        if let Err(error) = self.write(&changes) {
            self.save_error = Some(error.to_string());
            // What was not due yet is refused too, and waits with the rest. Else the
            // next write, of nothing, would say that all is well.
            if let Some(live) = self.engine.live() {
                self.add_unsaved(vec![Change::Extend {
                    end_utc_ms: live.end_utc_ms,
                    duration_ms: live.duration_ms,
                }]);
            }
            return false;
        }
        (self.engine, self.stopped) = (engine, true);
        (self.denied, self.save_error) = (false, None);
        true
    }

    /// Ends the tracking even if that loses hours, but no more than the player
    /// accepted. Nothing ends if it would.
    pub fn leave_losing(&mut self, at_most_ms: u64) -> bool {
        if self.waiting_ms() > at_most_ms {
            return false;
        }
        self.stop();
        true
    }

    /// Whether the database still refuses something, after another try.
    pub fn has_waiting(&mut self) -> bool {
        self.save(Vec::new());
        self.save_error.is_some()
    }

    /// The play time that only this run knows, since the database refuses it.
    /// Nothing while it accepts what it is given.
    pub fn waiting_ms(&self) -> u64 {
        if self.save_error.is_none() {
            return 0;
        }
        // The first segment may be in the database, in part.
        let (mut total, mut last, mut saved) = (0, 0, self.saved_ms);
        for change in self.if_over().1 {
            match change {
                Change::Extend { duration_ms, .. } => last = duration_ms.saturating_sub(saved),
                Change::StartSegment { .. } => {
                    total += last;
                    (last, saved) = (0, 0);
                }
                Change::Open { .. } | Change::Close => {}
            }
        }
        total + last
    }

    /// Ends the session and looks at nothing until `release`. Refused when the
    /// session cannot be saved: it would be in no copy.
    pub fn hold(&mut self) -> Result<(), String> {
        self.end_session();
        if let Some(error) = &self.save_error {
            return Err(error.clone());
        }
        self.held = true;
        Ok(())
    }

    /// The next observations count again, in a new session.
    pub fn release(&mut self) {
        self.held = false;
    }

    /// Everything comes from `staged`, or nothing changes. What it holds is
    /// read before: once written, nothing can fail any more.
    pub(crate) fn replace_with(
        &mut self,
        staged: &Path,
        covers: &str,
        between: &mut dyn FnMut() -> std::io::Result<()>,
    ) -> Result<(), StoreError> {
        let next = Store::staged(staged)?;
        let (rules, names, nickname) = (rules_of(&next)?, names_of(&next)?, next.nickname()?);
        drop(next);
        self.store.replace_with(staged, covers, between)?;
        (self.rules, self.names, self.nickname) = (rules, names, nickname);
        (self.engine, self.saved_ms) = (Engine::default(), 0);
        self.sources.clear();
        self.hints.clear();
        self.running.clear();
        (self.denied, self.denied_utc_ms) = (false, None);
        self.generation = next_generation();
        self.card = None;
        // The one that may be running is for the earlier data.
        self.detecting = false;
        Ok(())
    }

    /// Names this data. What was asked or read for other data must neither
    /// start nor be applied here.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// The data to read the stores for: not before the player has read what
    /// Playprint looks at.
    pub fn may_look_for_games(&self) -> Option<u64> {
        (self.first_launch != Some(Step::Welcome)).then_some(self.generation)
    }

    pub fn covers_folder(&self) -> Result<String, StoreError> {
        self.store.covers_folder()
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    /// The player agrees to the tracking. Not recorded, it stays inactive.
    pub fn activate(&mut self) -> Result<(), StoreError> {
        self.store.activate()?;
        self.active = true;
        Ok(())
    }

    pub fn first_launch(&self) -> Option<Step> {
        self.first_launch
    }

    /// Once over, the first launch never comes back.
    pub fn set_step(&mut self, step: Step) -> Result<(), StoreError> {
        if self.first_launch.is_some() {
            self.store.set_step(step)?;
            self.first_launch = Some(step);
        }
        Ok(())
    }

    /// The games step is validated: what it says is recorded in one go.
    pub fn keep_games(&mut self, choice: &GamesChoice) -> Result<(), StoreError> {
        if self.first_launch.is_some() {
            self.store.keep_games(choice)?;
            self.first_launch = Some(Step::Background);
            self.load_games()?;
        }
        Ok(())
    }

    /// `choice` is what was ticked when the player leaves from the games step.
    pub fn finish_first_launch(
        &mut self,
        activate: bool,
        choice: Option<&GamesChoice>,
        updates: Option<bool>,
    ) -> Result<(), StoreError> {
        if self.first_launch.is_some() {
            self.store.finish_first_launch(activate, choice, updates)?;
            self.first_launch = None;
            self.active |= activate;
            self.load_games()?;
        }
        Ok(())
    }

    /// Whether the stores were read since the app started.
    pub fn has_looked_for_games(&self) -> bool {
        self.detecting || !self.sources.is_empty()
    }

    /// Empty, or without anything to see, means none.
    pub fn set_nickname(&mut self, name: &str) -> Result<(), GameError> {
        let name = checked_nickname(name)?;
        self.store.set_nickname(name.as_deref())?;
        self.nickname = name;
        Ok(())
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// The pause is remembered until the player resumes, even after a restart.
    pub fn set_paused(&mut self, paused: bool) {
        if self.stopped || !self.active || self.paused == paused {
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

    /// The file answers for the detected game it belongs to, if there is one
    /// that waits for it. Otherwise it is a new game.
    pub fn add_game(&mut self, name: &str, file: &GameFile) -> Result<Added, GameError> {
        let name = checked_name(name)?;
        let now = self.clock.now().utc_ms;
        let added = self
            .store
            .add_game(name, &file.path.to_string_lossy(), &file.keys, now)?;
        self.denied_utc_ms = None;
        self.load_games()?;
        Ok(added)
    }

    /// The start of a detection for the data `asked_for`, if it is this one.
    pub fn start_detection(&mut self, asked_for: u64) {
        self.detecting |= asked_for == self.generation;
    }

    /// The end of a detection that was asked for the data `asked_for`. Nothing
    /// of it goes into the data that took its place.
    pub fn finish_detection(
        &mut self,
        asked_for: u64,
        detected: Vec<Detected>,
    ) -> Result<(), GameError> {
        if asked_for != self.generation {
            return Ok(());
        }
        self.detecting = false;
        self.apply_detection(detected)
    }

    /// Records what the stores have. It never creates time: only the next
    /// observations do. A source that fails does not stop the others.
    fn apply_detection(&mut self, detected: Vec<Detected>) -> Result<(), GameError> {
        let now = self.clock.now().utc_ms;
        let mut result = Ok(());
        self.sources.clear();
        for mut source in detected {
            let applied =
                self.store
                    .apply_titles(source.source, &source.found, source.complete, now);
            if let Err(error) = applied {
                result = Err(error.into());
                source.row.state = "unsaved";
            }
            self.hints.extend(source.hints);
            self.sources.push(source.row);
        }
        self.load_games()?;
        result
    }

    /// Where to look for the file of a detected game, and the program its
    /// store starts, relative to that folder.
    pub fn folder_of(&self, game: GameId) -> Result<(PathBuf, Option<String>), GameError> {
        let games = self.store.games()?;
        let title = games
            .into_iter()
            .find(|known| known.id == game)
            .and_then(|known| known.title)
            // The folder of a title this PC does not have is only words.
            .filter(|title| title.installed)
            .ok_or(StoreError::UnknownGame)?;
        let hint = self.hints.get(&(title.source.key(), title.id)).cloned();
        Ok((PathBuf::from(title.folder), hint))
    }

    /// The game was moved, or the wrong file was chosen. Its name and its
    /// hours stay; what was running through the old file ends now.
    pub fn change_file(&mut self, game: GameId, file: &GameFile) -> Result<(), GameError> {
        let changed = self
            .store
            .change_file(game, &file.path.to_string_lossy(), &file.keys)?;
        if changed {
            self.forget(game);
        }
        // The player followed the hint: it comes back if Windows refuses again.
        self.denied_utc_ms = None;
        self.load_games()?;
        Ok(())
    }

    /// Only the name shown: the file, the hours and the store title stay.
    pub fn rename(&mut self, game: GameId, name: &str) -> Result<(), GameError> {
        self.store.rename(game, checked_name(name)?)?;
        self.load_games()?;
        Ok(())
    }

    /// Every total is calculated from what is left. A session that is running,
    /// or whose end is not written yet, is refused.
    pub fn delete_session(&mut self, session: i64) -> Result<(), StoreError> {
        self.store.delete_session(session)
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
        if !self.active {
            return Status::Inactive;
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
                let title = game.title.as_ref();
                // The clients of a known game go on counting beside that file.
                let launcher = (self.rules.launchers.get(&game.id).copied())
                    .filter(|_| !self.rules.known.values().any(|known| *known == game.id));
                let state = match title {
                    _ if launcher.is_some() => GameState::Launcher,
                    Some(title) if !title.installed => GameState::Uninstalled,
                    Some(_) if self.rules.shared.contains(&game.id) => GameState::Shared,
                    Some(title) if title.file.is_none() && game.path.is_empty() => {
                        GameState::Confirm
                    }
                    _ => GameState::Ready,
                };
                let path = match title {
                    Some(title) if game.path.is_empty() => {
                        title.file.clone().unwrap_or_else(|| title.folder.clone())
                    }
                    _ => game.path,
                };
                GameRow {
                    id: game.id,
                    name: game.name,
                    path,
                    ignored: game.ignored,
                    total_ms: total.duration_ms,
                    sessions: total.sessions,
                    last_played_utc_ms: total.last_utc_ms,
                    source: title.map(|title| title.source.key()),
                    source_id: title.map(|title| title.id.clone()),
                    state,
                    launcher,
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
            today: self.today(timezone),
            active: self.active,
            first_launch: self.first_launch,
            nickname: self.nickname.clone(),
            paused: self.paused,
            denied_utc_ms: self.denied_utc_ms,
            total_ms: report.total_ms,
            games,
            sources: self.sources.clone(),
            detecting: self.detecting,
            recent,
            // Not looked at during a pause: nothing is said rather than guessed.
            running: (!self.paused).then(|| self.last_running()).flatten(),
        })
    }

    /// The finished sessions of a game, the last one first.
    pub fn history<Tz: TimeZone>(
        &self,
        game: GameId,
        span: Span,
        offset: usize,
        limit: usize,
        timezone: &Tz,
    ) -> Result<History, StoreError> {
        let sessions = self.store.sessions_of(game)?;
        let today = self.today(timezone);
        Ok(history(&sessions, span, today, offset, limit, timezone))
    }

    /// What the running session would count if it ended now, `None` when no
    /// game is counting. Reads nothing but memory.
    pub fn session_now(&self) -> Option<SessionNow> {
        let EngineState::InGame { game } = self.engine.state() else {
            return None;
        };
        Some(SessionNow {
            game_id: game,
            duration_ms: self.engine.session_ms_at(self.clock.now())?,
        })
    }

    /// The last played first, which is the order to look for covers. Nobody is
    /// confirmed until the games step of the first launch is passed.
    pub fn cover_games(&self) -> Result<Vec<CoverGame>, StoreError> {
        let report = report(&self.store.sessions()?, &chrono::Utc);
        let last = |game: &Game| report.by_game.get(&game.id).map(|total| total.last_utc_ms);
        let asking = matches!(self.first_launch, Some(Step::Welcome | Step::Games));
        let mut games = self.store.games()?;
        games.sort_by_key(|game| std::cmp::Reverse(last(game)));
        let covers = games.into_iter().map(|game| CoverGame {
            id: game.id,
            confirmed: !asking
                && !game.ignored
                && (game.confirmed || !game.path.is_empty() || last(&game).is_some()),
            name: game.name,
            source: game.title.map(|title| (title.source, title.id)),
        });
        Ok(covers.collect())
    }

    pub fn cover_download(&self) -> Result<bool, StoreError> {
        self.store.cover_download()
    }

    pub fn set_cover_download(&mut self, allowed: bool) -> Result<(), StoreError> {
        self.store.set_cover_download(allowed)
    }

    /// What the player said about asking for new versions, `None` if they were
    /// not told yet.
    pub fn update_check(&self) -> Result<Option<bool>, StoreError> {
        self.store.update_check()
    }

    pub fn set_update_check(&mut self, allowed: bool) -> Result<(), StoreError> {
        self.store.set_update_check(allowed)
    }

    /// Playprint may ask by itself: never during the first launch, nor before
    /// the player activated the tracking. An answer of GitHub before that can
    /// only come from their click on "Vérifier maintenant".
    pub fn may_check_updates(&self) -> Result<bool, StoreError> {
        Ok(self.first_launch.is_none()
            && self.update_check()? == Some(true)
            && (self.active || self.update_checked()?.is_some()))
    }

    pub fn update_checked(&self) -> Result<Option<i64>, StoreError> {
        self.store.update_checked()
    }

    pub fn set_update_checked(&mut self, utc_ms: i64) -> Result<(), StoreError> {
        self.store.set_update_checked(utc_ms)
    }

    pub fn set_update_installing(
        &mut self,
        installing: Option<&Installing>,
    ) -> Result<(), StoreError> {
        self.store.set_update_installing(installing)
    }

    pub fn update_installing(&self) -> Result<Option<Installing>, StoreError> {
        self.store.update_installing()
    }

    /// The figures of one period, from the same calculation as `overview`.
    pub fn stats<Tz: TimeZone>(
        &self,
        period: Period,
        timezone: &Tz,
    ) -> Result<PeriodStats, StoreError> {
        let mut sessions = self.store.sessions()?;
        self.include_unsaved_time(&mut sessions);
        let since = self.store.tracking_since()?;
        Ok(period_stats(
            &sessions,
            period,
            self.today(timezone),
            since.map(|first| local_day(first, timezone)),
            timezone,
            |game| self.name(game),
        ))
    }

    /// Reads what the shared card is made from, up to now. It stays as it is until
    /// the next call, or until other data comes: a call that fails changes nothing.
    /// `opening` is above the one of the call before. `None` when a later one was
    /// already answered: they may come in any order.
    pub fn open_card<Tz: TimeZone>(
        &mut self,
        opening: u64,
        period: Period,
        timezone: &Tz,
    ) -> Result<Option<OpenCard>, StoreError> {
        if opening <= self.last_opening {
            return Ok(None);
        }
        let taken_utc_ms = self.clock.now().utc_ms;
        let today = local_day(taken_utc_ms, timezone);
        let mut sessions = self.store.sessions()?;
        self.include_unsaved_time(&mut sessions);
        let days = days_of(period, today);
        let is_running = |session: &&SessionRecord| {
            let end = session.end_utc_ms().map(|end| local_day(end, timezone));
            !session.closed && end.is_some_and(|end| days.contains(&end))
        };
        let running = sessions.iter().find(is_running).map(|one| one.game);
        let total_ms = report(&sessions, timezone).total_ms;
        let reading = Reading {
            opening,
            sessions,
            names: self.names.clone(),
            today,
        };
        let nothing = BTreeSet::new();
        let games = self.figures_of(&reading, period, &nothing, timezone)?.games;
        let opened = OpenCard {
            taken_utc_ms,
            total_ms,
            running,
            games,
            hidden: self.store.hidden_games()?,
            choice: self.store.card_choice()?,
        };
        self.card = Some(reading);
        self.last_opening = opening;
        Ok(Some(opened))
    }

    /// The figures of the card without the hidden games, from the reading of
    /// `opening`. `None` when it is not there any more: opened again since, or other
    /// data came.
    pub fn share_figures<Tz: TimeZone>(
        &self,
        opening: u64,
        period: Period,
        hidden: &BTreeSet<GameId>,
        timezone: &Tz,
    ) -> Result<Option<ShareFigures>, StoreError> {
        let reading = self.card.as_ref().filter(|card| card.opening == opening);
        reading
            .map(|reading| self.figures_of(reading, period, hidden, timezone))
            .transpose()
    }

    /// Every year that has some play, from one reading: the page keeps it while the
    /// player watches. A year after today is not one that Aperçu can show: the clock
    /// of Windows went back.
    pub fn rewind<Tz: TimeZone>(&self, timezone: &Tz) -> Result<Rewind, StoreError> {
        let today = self.today(timezone);
        let mut sessions = self.store.sessions()?;
        self.include_unsaved_time(&mut sessions);
        let all = report(&sessions, timezone);
        let played: BTreeSet<i32> = all.by_month.keys().map(|(year, _)| *year).collect();
        let reading = Reading {
            opening: 0,
            sessions,
            names: self.names.clone(),
            today,
        };
        let nothing = BTreeSet::new();
        let years = played.range(..=today.year()).map(|year| {
            let period = Period::Year { year: *year };
            self.figures_of(&reading, period, &nothing, timezone)
        });
        Ok(Rewind {
            today,
            total_ms: all.total_ms,
            years: years.collect::<Result<_, _>>()?,
            hidden: self.store.hidden_games()?,
            choice: self.store.card_choice()?,
        })
    }

    fn figures_of<Tz: TimeZone>(
        &self,
        reading: &Reading,
        period: Period,
        hidden: &BTreeSet<GameId>,
        timezone: &Tz,
    ) -> Result<ShareFigures, StoreError> {
        let since = self.store.tracking_since_without(hidden)?;
        Ok(share_figures(
            &reading.sessions,
            hidden,
            period,
            reading.today,
            since.map(|first| local_day(first, timezone)),
            timezone,
            |game| reading.names.get(&game).cloned().unwrap_or_default(),
        ))
    }

    /// For every later card: `hidden` is all of them.
    pub fn set_hidden_games(&mut self, hidden: &BTreeSet<GameId>) -> Result<(), StoreError> {
        self.store.set_hidden_games(hidden)
    }

    pub fn set_card_choice(&mut self, mut choice: CardChoice) -> Result<(), GameError> {
        if let Some(name) = choice.nickname {
            choice.nickname = Some(checked_nickname(&name)?.unwrap_or_default());
        }
        Ok(self.store.set_card_choice(&choice)?)
    }

    fn today<Tz: TimeZone>(&self, timezone: &Tz) -> NaiveDate {
        local_day(self.clock.now().utc_ms, timezone)
    }

    pub fn theme(&self) -> Result<Theme, StoreError> {
        self.store.theme()
    }

    pub fn set_theme(&mut self, theme: Theme) -> Result<(), StoreError> {
        self.store.set_theme(theme)
    }

    fn session_row(&self, session: &SessionRecord) -> SessionRow {
        SessionRow {
            id: session.id,
            game_id: session.game,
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
        self.add_unsaved(changes);
        let unsaved = std::mem::take(&mut self.unsaved);
        self.save_error = self.write(&unsaved).err().map(|error| error.to_string());
        if self.save_error.is_some() {
            self.unsaved = unsaved;
        }
    }

    fn add_unsaved(&mut self, changes: Vec<Change>) {
        add_changes(&mut self.unsaved, changes);
    }

    /// If the session ended now: the engine after it, and all that the database does
    /// not hold.
    fn if_over(&self) -> (Engine, Vec<Change>) {
        let (mut engine, mut changes) = (self.engine.clone(), self.unsaved.clone());
        add_changes(&mut changes, engine.stop(self.clock.now()));
        (engine, changes)
    }

    /// `changes` are all those that the store does not hold. With the pause, it
    /// accepts all of it or nothing.
    fn write(&mut self, changes: &[Change]) -> Result<(), StoreError> {
        let paused = self.pause_unsaved.then_some(self.paused);
        self.store.apply_with_pause(changes, paused)?;
        self.pause_unsaved = false;
        self.unsaved.clear();
        for change in changes {
            match *change {
                Change::StartSegment { .. } => self.saved_ms = 0,
                Change::Extend { duration_ms, .. } => self.saved_ms = duration_ms,
                Change::Open { .. } | Change::Close => {}
            }
        }
        Ok(())
    }

    fn load_games(&mut self) -> Result<(), StoreError> {
        self.rules = rules_of(&self.store)?;
        self.names = names_of(&self.store)?;
        Ok(())
    }

    fn name(&self, game: GameId) -> String {
        self.names.get(&game).cloned().unwrap_or_default()
    }
}

fn add_changes(all: &mut Vec<Change>, changes: Vec<Change>) {
    for change in changes {
        // Two extensions in a row: only the last one matters.
        if matches!(change, Change::Extend { .. })
            && matches!(all.last(), Some(Change::Extend { .. }))
        {
            all.pop();
        }
        all.push(change);
    }
}

fn rules_of(store: &Store) -> Result<Rules, StoreError> {
    Ok(Rules::build(&store.claims()?))
}

fn names_of(store: &Store) -> Result<HashMap<GameId, String>, StoreError> {
    let games = store.games()?.into_iter();
    Ok(games.map(|game| (game.id, game.name)).collect())
}

/// What one source has, once the rules were applied and its folders resolved.
pub struct Detected {
    source: SourceId,
    found: Vec<FoundTitle>,
    complete: bool,
    hints: Vec<((&'static str, String), String)>,
    row: SourceRow,
}

impl Detected {
    /// Reads the disk, so call it without holding the tracker: a drive that
    /// wakes up must not delay an observation.
    pub fn from_scan(scan: &Scan) -> Self {
        let mut unread = match scan.state {
            SourceState::Partial { unread } => unread,
            _ => 0,
        };
        let mut found = Vec::new();
        let mut hints = Vec::new();
        for title in &scan.titles {
            if let Some(hint) = &title.hint {
                hints.push(((scan.source.key(), title.id.clone()), hint.clone()));
            }
            match found_title(title) {
                Some(title) => found.push(title),
                None => unread += 1,
            }
        }
        Self {
            source: scan.source,
            complete: scan.is_complete() && unread == 0,
            hints,
            row: SourceRow {
                source: scan.source.key(),
                state: match scan.state {
                    SourceState::Missing => "missing",
                    SourceState::Unreadable => "unreadable",
                    _ if unread > 0 => "partial",
                    _ => "ready",
                },
                found: found.len(),
                unread,
                network: scan.network,
            },
            found,
        }
    }
}

/// Applies the rules to one title. `None` if its folder just disappeared.
fn found_title(title: &Title) -> Option<FoundTitle> {
    let folder_keys = keys_for(&title.folder).ok()?;
    let (file, file_keys, known, programs) = match &title.files {
        Files::Known(files) => {
            let keys = files.iter().filter_map(|file| keys_for(file).ok());
            let first = files.first()?.to_string_lossy().into_owned();
            (Some(first), keys.flatten().collect(), true, Vec::new())
        }
        Files::Folder(listing) => {
            let programs = listing.files.iter().map(|file| file.path.clone()).collect();
            match decide(listing, title.hint.as_deref()) {
                Decision::Ask(_) => (None, Vec::new(), false, programs),
                Decision::Game(file) => {
                    let relative = file.to_lowercase();
                    let keys = folder_keys.iter().map(|key| format!("{key}\\{relative}"));
                    let shown = title.folder.join(&file).to_string_lossy().into_owned();
                    (Some(shown), keys.collect(), false, programs)
                }
            }
        }
    };
    Some(FoundTitle {
        id: title.id.clone(),
        name: title.name.clone(),
        folder: title.folder.to_string_lossy().into_owned(),
        folder_key: folder_keys.into_iter().next()?,
        file,
        file_keys,
        known,
        programs,
    })
}

fn checked_name(name: &str) -> Result<&str, GameError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(GameError::EmptyName);
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(GameError::LongName);
    }
    Ok(name)
}

pub(crate) fn checked_nickname(name: &str) -> Result<Option<String>, GameError> {
    let shown: String = name.chars().filter(|c| !c.is_control()).collect();
    // Direction marks and joiners alone draw nothing.
    let is_blank = |c: char| {
        c.is_whitespace() || matches!(c, '\u{200B}'..='\u{200F}' | '\u{2060}' | '\u{FEFF}')
    };
    if shown.chars().all(is_blank) {
        return Ok(None);
    }
    let shown = shown.trim();
    if shown.graphemes(true).count() > MAX_NICKNAME || shown.chars().count() > MAX_NICKNAME_CHARS {
        return Err(GameError::LongNickname);
    }
    Ok(Some(shown.to_owned()))
}

/// What an earlier version wrote and this one no longer can.
#[cfg(test)]
impl Tracker {
    pub(crate) fn apply_as_before(&mut self, changes: &[Change]) {
        self.store.apply(changes).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};

    use chrono::Utc;
    use tempfile::TempDir;

    use super::*;
    use crate::detection::Detection;
    use crate::observe::ProcessId;
    use crate::rules::launcher_of;
    use crate::sources::place::tests::junction;
    use crate::sources::{Places, scan_all};

    /// The simulated computer, shared by the clock, the observer and the test.
    #[derive(Clone)]
    struct Computer(Arc<Mutex<Pc>>);

    struct Pc {
        now: Moment,
        foreground: Option<String>,
        denied: bool,
        locked: Option<bool>,
        /// What was started and closed since.
        closed: bool,
        /// Every program that runs, seen or not.
        /// `None` when Windows does not say.
        programs: Option<Vec<String>>,
        /// How many times this PC was looked at, in any way.
        looks: usize,
    }

    impl Clock for Computer {
        fn now(&self) -> Moment {
            self.0.lock().unwrap().now
        }
    }

    impl Observer for Computer {
        fn foreground(&mut self) -> Foreground {
            let mut state = self.0.lock().unwrap();
            state.looks += 1;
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
            let mut state = self.0.lock().unwrap();
            state.looks += 1;
            !state.closed
        }
        fn session_locked(&mut self) -> Option<bool> {
            let mut state = self.0.lock().unwrap();
            state.looks += 1;
            state.locked
        }
        fn programs(&mut self) -> Option<Vec<String>> {
            let mut state = self.0.lock().unwrap();
            state.looks += 1;
            state.programs.clone()
        }
    }

    struct Bench {
        folder: TempDir,
        computer: Computer,
        tracker: Tracker,
    }

    impl Bench {
        /// Someone who went through the first launch.
        fn new() -> Self {
            let mut bench = Self::first_launch();
            bench.tracker.finish_first_launch(true, None, None).unwrap();
            bench
        }

        /// Playprint was just installed.
        fn first_launch() -> Self {
            let folder = TempDir::new().unwrap();
            let computer = Computer(Arc::new(Mutex::new(Pc {
                now: Moment {
                    mono_ms: 0,
                    utc_ms: 1_800_000_000_000,
                },
                foreground: None,
                denied: false,
                locked: Some(false),
                closed: false,
                programs: Some(Vec::new()),
                looks: 0,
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

        fn add(&mut self, name: &str, path: &Path) -> GameId {
            self.tracker.add_path(name, path).unwrap().game
        }

        /// What Windows answers when asked about the lock.
        fn answer(&mut self, locked: Option<bool>) {
            self.computer.0.lock().unwrap().locked = locked;
        }

        /// Associates a game and plays it for a minute.
        fn playing() -> (Self, PathBuf) {
            let mut bench = Self::new();
            let game = bench.exe("game.exe");
            bench.tracker.add_path("Game", &game).unwrap();
            bench.show(Some(&game), 60);
            (bench, game)
        }

        fn database(&self) -> PathBuf {
            self.folder.path().join("db").join("playprint.db")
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

    /// The two steps of the app, one after the other.
    impl Tracker {
        fn add_path(&mut self, name: &str, path: &Path) -> Result<Added, GameError> {
            self.add_game(name, &GameFile::check(path)?)
        }

        fn change_path(&mut self, game: GameId, path: &Path) -> Result<(), GameError> {
            self.change_file(game, &GameFile::check(path)?)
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
    fn the_card_stays_as_it_was_read_until_it_is_opened_again() {
        let mut bench = Bench::new();
        let (one, two) = (bench.exe("one.exe"), bench.exe("two.exe"));
        let first = bench.add("Lune Rousse", &one);
        bench.show(Some(&one), 100);
        bench.show(None, 200);
        let second = bench.add("Vieux Donjon", &two);
        bench.show(Some(&two), 60);

        let nothing = BTreeSet::new();
        assert!(
            bench
                .tracker
                .share_figures(1, Period::Week, &nothing, &Utc)
                .unwrap()
                .is_none()
        );
        let opened = bench
            .tracker
            .open_card(1, Period::Week, &Utc)
            .unwrap()
            .unwrap();
        assert_eq!(opened.running, Some(second));
        let of = |bench: &Bench, opening: u64, hidden: &[GameId]| {
            let hidden = hidden.iter().copied().collect();
            let figures = bench
                .tracker
                .share_figures(opening, Period::Week, &hidden, &Utc);
            figures.unwrap()
        };
        let read = |bench: &Bench, hidden: &[GameId]| of(bench, 1, hidden).unwrap();
        let before = read(&bench, &[]);
        assert_eq!(before.total_ms, opened.total_ms);
        assert_eq!(before.games, opened.games);

        // The session goes on, the week too, and the game gets another name.
        bench.show(Some(&two), 60);
        bench.sleep(9 * 24 * 3_600);
        bench.tracker.rename(second, "Autre nom").unwrap();
        assert_eq!(read(&bench, &[]), before);
        let alone = read(&bench, &[second]);
        assert_eq!(alone.total_ms, before.games[0].duration_ms);
        assert_eq!(alone.games[0].id, first);
        assert_eq!((alone.from, alone.to), (before.from, before.to));

        let again = bench
            .tracker
            .open_card(2, Period::Week, &Utc)
            .unwrap()
            .unwrap();
        assert!(again.taken_utc_ms > opened.taken_utc_ms);
        assert!(again.total_ms > opened.total_ms);
        let after = of(&bench, 2, &[]).unwrap();
        assert_ne!(after.from, before.from);
        assert_eq!(
            of(&bench, 1, &[]),
            None,
            "never the figures of another card"
        );

        // An opening that was slow to come changes nothing.
        let late = bench.tracker.open_card(1, Period::Week, &Utc).unwrap();
        assert_eq!(late, None);
        assert_eq!(of(&bench, 2, &[]).unwrap(), after);
        // Neither does one that fails at its very end.
        let database = bench.folder.path().join("db").join("playprint.db");
        rusqlite::Connection::open(database)
            .unwrap()
            .execute_batch("DROP TABLE preferences")
            .unwrap();
        bench.sleep(9 * 24 * 3_600);
        assert!(bench.tracker.open_card(3, Period::Week, &Utc).is_err());
        assert_eq!(of(&bench, 2, &[]).unwrap(), after);
    }

    #[test]
    fn the_rewind_says_what_apercu_says_of_each_year() {
        let mut bench = Bench::new();
        assert_eq!(bench.tracker.rewind(&Utc).unwrap().years, []);
        let one = bench.exe("one.exe");
        let game = bench.add("Lune Rousse", &one);
        bench.show(Some(&one), 100);
        bench.show(None, 200);
        // A year without any play, then a session that is still going on.
        bench.sleep(2 * 366 * 24 * 3_600);
        bench.show(Some(&one), 60);
        bench.tracker.set_hidden_games(&[game].into()).unwrap();

        let rewind = bench.tracker.rewind(&Utc).unwrap();
        assert_eq!(rewind.today, bench.tracker.today(&Utc));
        assert_eq!(rewind.hidden, BTreeSet::from([game]));
        let first = &rewind.years[0];
        let last = &rewind.years[1];
        assert_eq!(rewind.years.len(), 2);
        assert!(last.from.year() - first.from.year() >= 2);
        for shown in &rewind.years {
            let year = shown.from.year();
            let stats = bench.tracker.stats(Period::Year { year }, &Utc).unwrap();
            assert_eq!(
                (shown.total_ms, shown.sessions, shown.tracking_since),
                (stats.total_ms, stats.sessions, stats.tracking_since)
            );
            assert_eq!(shown.games[0].percent, stats.top[0].percent);
            // Hidden from the cards, not from the player.
            assert_eq!((shown.games.len(), shown.empty), (1, None));
        }
        assert!(last.total_ms > 0, "the session in progress counts");
        let sent = serde_json::to_value(&rewind).unwrap();
        assert_eq!(sent["years"][0]["games"][0]["name"], "Lune Rousse");
        assert_eq!(sent["choice"]["withNickname"], true);
    }

    #[test]
    fn hours_of_a_year_to_come_are_counted_but_not_shown() {
        let mut bench = Bench::new();
        assert_eq!(bench.tracker.rewind(&Utc).unwrap().total_ms, 0);
        let one = bench.exe("one.exe");
        bench.add("Lune Rousse", &one);
        bench.show(Some(&one), 100);
        bench.show(None, 200);
        // The clock of Windows is corrected, more than a year back.
        bench.computer.0.lock().unwrap().now.utc_ms -= 2 * 366 * 24 * 3_600_000;
        bench.show(None, 60);
        let rewind = bench.tracker.rewind(&Utc).unwrap();
        assert_eq!(rewind.years, []);
        let total = bench.tracker.overview(&Utc).unwrap().total_ms;
        assert!(total > 0);
        assert_eq!(rewind.total_ms, total);
        // Played since, at the corrected date.
        bench.show(Some(&one), 100);
        let rewind = bench.tracker.rewind(&Utc).unwrap();
        assert_eq!(rewind.years.len(), 1);
        assert!(rewind.total_ms > total);
    }

    #[test]
    fn the_card_only_names_a_running_game_that_it_counts() {
        let (mut bench, game) = Bench::playing();
        let running = |bench: &mut Bench, opening: u64, period: Period| {
            let opened = bench.tracker.open_card(opening, period, &Utc);
            opened.unwrap().unwrap().running
        };
        assert_eq!(running(&mut bench, 1, Period::Week), Some(1));
        let year = bench.tracker.today(&Utc).year() - 1;
        assert_eq!(running(&mut bench, 2, Period::Year { year }), None);
        bench.show(None, 200);
        assert_eq!(running(&mut bench, 3, Period::Week), None);
        // Played again, after the reading.
        bench.show(Some(&game), 60);
        assert_eq!(running(&mut bench, 4, Period::Week), Some(1));
    }

    #[test]
    fn hiding_a_game_only_changes_the_card() {
        let (mut bench, _) = Bench::playing();
        let hidden = BTreeSet::from([1, 999]);
        let seen = |bench: &Bench| {
            let tracker = &bench.tracker;
            let overview = tracker.overview(&Utc).unwrap();
            let history = tracker.history(1, Span::All, 0, 9, &Utc).unwrap();
            (
                serde_json::to_string(&overview).unwrap(),
                serde_json::to_string(&history).unwrap(),
                tracker.stats(Period::Week, &Utc).unwrap(),
            )
        };
        let before = seen(&bench);
        bench.tracker.set_hidden_games(&hidden).unwrap();
        assert_eq!(seen(&bench), before);

        bench.restart();
        let opened = bench
            .tracker
            .open_card(3, Period::Week, &Utc)
            .unwrap()
            .unwrap();
        // The one that does not exist is not kept.
        assert_eq!(opened.hidden, BTreeSet::from([1]));
        assert_eq!(opened.games.len(), 1, "it can be shown again");
        bench.tracker.set_hidden_games(&BTreeSet::new()).unwrap();
        let opened = bench
            .tracker
            .open_card(4, Period::Week, &Utc)
            .unwrap()
            .unwrap();
        assert!(opened.hidden.is_empty());
    }

    #[test]
    fn the_choices_of_the_card_are_kept() {
        let mut bench = Bench::new();
        let mut kept = |choice: Option<CardChoice>| {
            if let Some(choice) = choice {
                bench.tracker.set_card_choice(choice).unwrap();
            }
            bench.restart();
            bench
                .tracker
                .open_card(5, Period::Week, &Utc)
                .unwrap()
                .unwrap()
                .choice
        };
        let choice = |on: bool, nickname: Option<&str>| CardChoice {
            covers: on,
            with_nickname: on,
            nickname: nickname.map(Into::into),
        };
        assert_eq!(kept(None), choice(true, None));
        assert_eq!(
            kept(Some(choice(false, Some("  Zoé ")))),
            choice(false, Some("Zoé"))
        );
        // Nothing on the card is not the nickname of the settings.
        assert_eq!(kept(Some(choice(true, Some("  ")))), choice(true, Some("")));
        assert_eq!(kept(Some(choice(true, None))), choice(true, None));
        let long = choice(false, Some(&"é".repeat(31)));
        assert!(matches!(
            bench.tracker.set_card_choice(long),
            Err(GameError::LongNickname)
        ));
    }

    #[test]
    fn nothing_is_looked_at_while_the_tracking_is_held() {
        let (mut bench, game) = Bench::playing();
        bench.tracker.hold().unwrap();
        assert_eq!(bench.sessions(), (vec![60], false));
        let looks = bench.computer.0.lock().unwrap().looks;
        bench.show(Some(&game), 600);
        assert_eq!(bench.computer.0.lock().unwrap().looks, looks);
        assert_eq!(bench.total(), 60);
        // Nothing of what was not seen is added after.
        bench.tracker.release();
        bench.show(Some(&game), 30);
        bench.tracker.stop();
        assert_eq!(bench.sessions(), (vec![60, 30], false));
    }

    #[test]
    fn a_session_that_cannot_be_saved_refuses_the_hold() {
        let (mut bench, game) = Bench::playing();
        let database = bench.folder.path().join("db").join("playprint.db");
        let lock = rusqlite::Connection::open(database).unwrap();
        lock.execute_batch("BEGIN IMMEDIATE").unwrap();
        assert!(bench.tracker.hold().is_err());
        lock.execute_batch("ROLLBACK").unwrap();
        // The tracking goes on, and the end of the session is not lost.
        bench.show(Some(&game), 30);
        bench.tracker.stop();
        assert_eq!(bench.sessions(), (vec![60, 30], false));
    }

    #[test]
    fn same_file_name_in_another_folder_does_not_count() {
        let mut bench = Bench::new();
        let (game, other) = (bench.exe(r"One\game.exe"), bench.exe(r"Two\game.exe"));
        bench.tracker.add_path("One", &game).unwrap();
        bench.show(Some(&other), 60);
        assert_eq!(bench.total(), 0);
        bench.show(Some(&game), 60);
        bench.tracker.stop();
        assert_eq!(bench.total(), 60);
    }

    #[test]
    fn the_figures_of_a_period_follow_the_running_session() {
        let (mut bench, game) = Bench::playing();
        for _ in 0..5 {
            // Between two saves too: every screen shows the same time.
            bench.show(Some(&game), 4);
            let overview = bench.tracker.overview(&Utc).unwrap();
            let week = bench.tracker.stats(Period::Week, &Utc).unwrap();
            assert_eq!(week.total_ms, overview.total_ms);
            assert_eq!(week.total_ms, overview.recent[0].duration_ms);
            assert_eq!(week.top[0].name, "Game");
            assert_eq!(week.sessions, 1);
            assert_eq!(week.bars[6].total_ms, week.total_ms);
            assert_eq!(week.tracking_since, Some(week.to));
        }
    }

    #[test]
    fn unknown_applications_leave_no_trace() {
        let mut bench = Bench::new();
        let game = bench.exe("game.exe");
        bench.tracker.add_path("Game", &game).unwrap();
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
        bench.tracker.add_path("Game", &game).unwrap();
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
        bench.tracker.change_path(id, &game).unwrap();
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

    /// Another program keeps the database: nothing can be written until `free`.
    struct Keeper(rusqlite::Connection);

    impl Keeper {
        fn of(bench: &Bench) -> Self {
            let keeper = rusqlite::Connection::open(bench.database()).unwrap();
            keeper.execute_batch("BEGIN IMMEDIATE").unwrap();
            Self(keeper)
        }

        fn free(self) {
            self.0.execute_batch("ROLLBACK").unwrap();
        }
    }

    impl Bench {
        /// Playprint is killed: nothing of it runs any more, not even an end.
        fn kill(&mut self) {
            self.restart();
        }

        /// All of them, even those too old for `sessions`.
        fn every_session(&self) -> Vec<(u64, bool)> {
            let all = self.tracker.store.sessions().unwrap();
            all.iter()
                .map(|session| (session.duration_ms() / 1000, session.closed))
                .collect()
        }
    }

    /// Hours and pause are accepted together or not at all.
    #[test]
    fn a_pause_refused_alone_never_writes_a_session_twice() {
        let (mut bench, game) = Bench::playing();
        bench.tracker.set_paused(true);
        let other = rusqlite::Connection::open(bench.database()).unwrap();
        other
            .execute_batch(
                "CREATE TRIGGER no_pause BEFORE INSERT ON preferences WHEN new.key = 'paused'
                 BEGIN SELECT RAISE(ABORT, 'refused'); END;",
            )
            .unwrap();
        bench.tracker.set_paused(false);
        let keeper = Keeper::of(&bench);
        bench.show(Some(&game), 60);
        keeper.free();
        for _ in 0..2 {
            assert!(!bench.tracker.leave());
        }
        other.execute_batch("DROP TRIGGER no_pause").unwrap();
        bench.show(Some(&game), 20);
        assert!(bench.tracker.leave());
        bench.restart();
        assert_eq!(bench.sessions(), (vec![60, 80], false));
        assert!(!bench.tracker.is_paused());
    }

    /// The lock leaves at each possible moment: the hours are whole, and written once.
    #[test]
    fn hours_are_whole_whenever_the_lock_leaves() {
        for freed in ["while playing", "before the last try", "after it"] {
            let (mut bench, game) = Bench::playing();
            let mut keeper = Some(Keeper::of(&bench));
            let mut free = |when: &str| {
                if when == freed {
                    keeper.take().unwrap().free();
                }
            };
            bench.show(Some(&game), 30);
            free("while playing");
            bench.show(Some(&game), 30);
            // Another game, then this one again: several sessions wait.
            bench.show(None, 124);
            bench.show(Some(&game), 40);
            assert_eq!(bench.tracker.leave(), freed == "while playing");
            free("before the last try");
            assert_eq!(bench.tracker.leave(), freed != "after it", "{freed}");
            free("after it");
            assert!(bench.tracker.leave(), "{freed}");
            for _ in 0..2 {
                bench.restart();
                assert_eq!(bench.sessions(), (vec![120, 40], false), "{freed}");
            }
        }
    }

    #[test]
    fn an_attempt_to_leave_that_fails_cuts_nothing() {
        let (mut bench, game) = Bench::playing();
        let keeper = Keeper::of(&bench);
        for _ in 0..5 {
            assert!(!bench.tracker.leave());
            bench.show(Some(&game), 10);
        }
        // Also what the database had not been asked yet.
        assert_eq!(bench.tracker.waiting_ms(), 52_000);
        keeper.free();
        bench.show(Some(&game), 10);
        assert_eq!(bench.tracker.waiting_ms(), 0);
        assert!(bench.tracker.leave());
        bench.restart();
        assert_eq!(bench.sessions(), (vec![120], false));
    }

    #[test]
    fn a_first_refusal_when_leaving_is_still_said_after() {
        let (mut bench, game) = Bench::playing();
        bench.show(Some(&game), 6);
        let keeper = Keeper::of(&bench);
        assert!(!bench.tracker.leave());
        let waiting = bench.tracker.waiting_ms();
        assert!((1_000..=17_000).contains(&waiting), "{waiting}");
        bench.show(Some(&game), 2);
        assert!(bench.tracker.waiting_ms() >= waiting);
        keeper.free();
        bench.show(Some(&game), 2);
        assert_eq!(bench.tracker.waiting_ms(), 0);
    }

    #[test]
    fn the_time_that_would_be_lost_is_the_time_that_is_lost() {
        let (mut bench, game) = Bench::playing();
        let keeper = Keeper::of(&bench);
        bench.show(Some(&game), 80);
        bench.show(None, 124);
        bench.show(Some(&game), 40);
        let waiting = bench.tracker.waiting_ms();
        assert!(!bench.tracker.leave_losing(waiting - 1));
        bench.show(Some(&game), 2);
        assert_eq!(bench.tracker.waiting_ms(), waiting + 2_000, "it goes on");
        assert!(bench.tracker.leave_losing(waiting + 2_000));
        keeper.free();
        bench.restart();
        assert_eq!(bench.total() + waiting / 1000, 60 + 80 + 40);
    }

    #[test]
    fn a_full_disk_loses_nothing_once_there_is_room() {
        let (mut bench, game) = Bench::playing();
        bench.show(None, 200);
        bench.tracker.store.fill_disk(1);
        let before = bench.every_session();
        bench.show(Some(&game), 600);
        let Status::Error { message } = bench.tracker.status() else {
            panic!("{:?}", bench.tracker.status());
        };
        assert_eq!(
            message,
            "Les données locales ne sont pas accessibles (le disque est plein)."
        );
        assert_eq!(bench.tracker.waiting_ms(), 600_000);
        assert!(!bench.tracker.leave());
        bench.show(Some(&game), 60);
        bench.tracker.store.free_disk();
        assert!(bench.tracker.leave());
        bench.restart();
        let mut after = before;
        after.push((660, true));
        assert_eq!(bench.every_session(), after);
    }

    /// Out of reach: documented, and no worse than what was said.
    #[test]
    fn a_kill_during_a_refusal_loses_what_waited_and_invents_nothing() {
        let (mut bench, game) = Bench::playing();
        let keeper = Keeper::of(&bench);
        bench.show(Some(&game), 60);
        let waiting = bench.tracker.waiting_ms() / 1000;
        keeper.free();
        bench.kill();
        assert_eq!(bench.total() + waiting, 120);
        assert_eq!(bench.every_session().len(), 1);
    }

    #[test]
    fn a_session_deleted_before_a_refusal_changes_nothing_to_what_waits() {
        let (mut bench, game) = Bench::playing();
        bench.show(None, 200);
        let session = bench.tracker.overview(&Utc).unwrap().recent[0].id;
        bench.tracker.delete_session(session).unwrap();
        let keeper = Keeper::of(&bench);
        bench.show(Some(&game), 60);
        assert_eq!(bench.tracker.waiting_ms(), 60_000);
        keeper.free();
        assert!(bench.tracker.leave());
        bench.restart();
        assert_eq!(bench.sessions(), (vec![60], false));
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
            bench.tracker.add_path("Game", &game).unwrap();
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
        bench.tracker.add_path("Game", &game).unwrap();
        bench.show(Some(&game), 12);
        assert_eq!(bench.total(), 10);
        let overview = bench.tracker.overview(&Utc).unwrap();
        assert_eq!(overview.games[0].total_ms, 10_000);
        assert_eq!(overview.recent[0].duration_ms, 10_000);
    }

    #[test]
    fn the_timer_is_the_time_of_the_whole_session() {
        let (mut bench, game) = Bench::playing();
        // The bench ends 2 s after its last observation.
        let now = |bench: &Bench| bench.tracker.session_now().map(|now| now.duration_ms);
        assert_eq!(now(&bench), Some(60_000));
        bench.show(None, 30);
        assert_eq!(now(&bench), None, "suspended: the overview has the time");
        bench.show(Some(&game), 4);
        // 60 s, the 2 s until the loss was seen excluded, then 4 s.
        assert_eq!(now(&bench), Some(64_000));
        let shown = now(&bench).unwrap();
        bench.tracker.set_paused(true);
        assert_eq!(now(&bench), None);
        let recent = bench.tracker.overview(&Utc).unwrap().recent;
        assert_eq!((recent.len(), recent[0].duration_ms), (1, shown));
    }

    #[test]
    fn a_deleted_session_leaves_every_figure_at_once() {
        let (mut bench, game) = Bench::playing();
        bench.tracker.set_paused(true);
        bench.tracker.set_paused(false);
        bench.show(Some(&game), 90);
        let id = bench.tracker.overview(&Utc).unwrap().games[0].id;
        let history = |bench: &Bench| bench.tracker.history(id, Span::All, 0, 4, &Utc).unwrap();
        let before = history(&bench);
        assert_eq!(before.total, 1, "the running session is not in it");
        let running = bench.tracker.overview(&Utc).unwrap().recent[0].id;
        assert!(matches!(
            bench.tracker.delete_session(running),
            Err(StoreError::SessionRunning)
        ));

        bench.tracker.delete_session(before.rows[0].id).unwrap();
        assert_eq!(history(&bench).total, 0);
        let overview = bench.tracker.overview(&Utc).unwrap();
        let week = bench.tracker.stats(Period::Week, &Utc).unwrap();
        assert_eq!((overview.recent.len(), overview.games[0].sessions), (1, 1));
        for total in [
            overview.total_ms,
            overview.games[0].total_ms,
            week.total_ms,
            week.top[0].duration_ms,
            week.bars[6].total_ms,
        ] {
            assert_eq!(total, 88_000);
        }
        // The running one goes on, and can be deleted once it is over.
        bench.show(Some(&game), 10);
        bench.tracker.stop();
        assert_eq!(bench.total(), 100);
        bench.tracker.delete_session(running).unwrap();
        let empty = bench.tracker.overview(&Utc).unwrap();
        assert_eq!(
            (empty.total_ms, empty.games[0].last_played_utc_ms),
            (0, None)
        );
    }

    #[test]
    fn a_session_whose_end_is_not_written_is_not_deleted() {
        let (mut bench, _) = Bench::playing();
        let database = bench.folder.path().join("db").join("playprint.db");
        let blocker = rusqlite::Connection::open(database).unwrap();
        blocker.execute_batch("BEGIN IMMEDIATE").unwrap();
        bench.tracker.set_paused(true);
        let session = bench.tracker.overview(&Utc).unwrap().recent[0].id;
        assert!(bench.tracker.delete_session(session).is_err());
        blocker.execute_batch("COMMIT").unwrap();
        assert!(bench.tracker.delete_session(session).is_err());
        bench.show(None, 2);
        assert_eq!(bench.total(), 60);
        bench.tracker.delete_session(session).unwrap();
        assert_eq!(bench.total(), 0);
    }

    #[test]
    fn five_thousand_sessions_stay_quick() {
        let mut bench = Bench::new();
        let game = bench.exe("game.exe");
        let id = bench.add("Game", &game);
        let mut changes = Vec::new();
        for session in 0..5_000 {
            let start = 1_700_000_000_000 + session * 7_200_000;
            changes.push(Change::Open { game: id });
            for part in 0..3 {
                let start_utc_ms = start + part * 1_800_000;
                changes.push(Change::StartSegment { start_utc_ms });
                changes.push(Change::Extend {
                    end_utc_ms: start_utc_ms + 1_200_000,
                    duration_ms: 1_200_000,
                });
            }
            changes.push(Change::Close);
        }
        bench.tracker.store.apply(&changes).unwrap();
        let started = std::time::Instant::now();
        let page = bench.tracker.history(id, Span::All, 2_500, 20, &Utc);
        let history = started.elapsed();
        let page = page.unwrap();
        assert_eq!((page.total, page.rows.len()), (5_000, 20));
        assert_eq!(page.rows[0].segments.len(), 3);
        let year = Span::Year { year: 2024 };
        let year = bench.tracker.history(id, year, 0, 20, &Utc).unwrap();
        assert!(year.total > 4_000 && year.total < 5_000);
        let overview = bench.tracker.overview(&Utc).unwrap();
        let both = started.elapsed();
        assert_eq!(overview.total_ms, 5_000 * 3_600_000);
        eprintln!("history {history:?}, with a year and the overview {both:?}");
        // Without optimisation, on any machine that runs the tests.
        assert!(both.as_secs() < 5, "{both:?}");
    }

    #[test]
    fn a_game_is_confirmed_once_added_answered_or_played() {
        let mut bench = Bench::new();
        let files = bench.install(10, "Played", "Played", &["played.exe"]);
        bench.install(20, "Asked", "Asked", &["one.exe", "two.exe"]);
        bench.install(30, "Only found", "Found", &["found.exe"]);
        bench.refresh();
        let manual = bench.exe("manual.exe");
        let manual = bench.add("Manual", &manual);
        let confirmed = |bench: &Bench| -> Vec<String> {
            let games = bench.tracker.cover_games().unwrap();
            let confirmed = games.into_iter().filter(|game| game.confirmed);
            confirmed.map(|game| game.name).collect()
        };
        assert_eq!(confirmed(&bench), ["Manual"]);
        bench.show(Some(&files[0]), 60);
        bench.tracker.stop();
        assert_eq!(confirmed(&bench), ["Played", "Manual"]);
        let asked = bench.games().into_iter().find(|game| game.name == "Asked");
        let asked = asked.unwrap();
        let one = Path::new(&asked.path).join("one.exe");
        bench.tracker.change_path(asked.id, &one).unwrap();
        assert_eq!(confirmed(&bench).len(), 3);
        // An ignored game asks nothing any more.
        bench.tracker.set_ignored(manual, true).unwrap();
        assert!(!confirmed(&bench).contains(&"Manual".to_owned()));
    }

    #[test]
    fn a_chosen_name_survives_a_refresh() {
        let mut bench = Bench::new();
        let files = bench.install(10, "HOLLOW_quest", "Hollow", &["hollow.exe"]);
        bench.refresh();
        let id = bench.games()[0].id;
        bench.tracker.rename(id, "  Hollow Quest ").unwrap();
        bench.refresh();
        bench.show(Some(&files[0]), 60);
        assert_eq!(bench.games()[0].name, "Hollow Quest");
        assert_eq!(
            bench.tracker.status(),
            Status::InGame {
                game: "Hollow Quest".into()
            }
        );
        assert!(matches!(
            bench.tracker.rename(id, " "),
            Err(GameError::EmptyName)
        ));
        let long = "x".repeat(81);
        assert!(matches!(
            bench.tracker.rename(id, &long),
            Err(GameError::LongName)
        ));
        assert!(bench.tracker.rename(99, "Nobody").is_err());
        assert_eq!(bench.sessions().0, [58]);
    }

    /// Item 270: a file on a drive that does not answer.
    #[test]
    fn an_unreachable_file_delays_neither_counting_nor_pause_nor_stop() {
        use std::sync::mpsc;
        use std::time::{Duration, Instant};

        use crate::chosen::Checks;

        let (bench, game) = Bench::playing();
        let Bench {
            folder: _folder,
            computer,
            tracker,
        } = bench;
        let tracker = Arc::new(Mutex::new(tracker));
        let checks = Arc::new(Checks::default());
        let (drive, answer) = mpsc::channel::<()>();
        let asking = {
            let (tracker, checks) = (Arc::clone(&tracker), Arc::clone(&checks));
            std::thread::spawn(move || {
                let file = checks.within(Duration::from_millis(500), move || {
                    let _ = answer.recv();
                    GameFile::check(&game)
                });
                let file = file.unwrap_or(Err(GameError::Unreachable))?;
                tracker.lock().unwrap().add_game("Far", &file).map(|_| ())
            })
        };
        let started = Instant::now();
        for _ in 0..30 {
            tracker.lock().unwrap().tick();
            let moment = &mut computer.0.lock().unwrap().now;
            moment.mono_ms += 2_000;
            moment.utc_ms += 2_000;
        }
        let total = |tracker: &Tracker| tracker.overview(&Utc).unwrap().total_ms;
        assert_eq!(total(&tracker.lock().unwrap()), 118_000);
        tracker.lock().unwrap().set_paused(true);
        tracker.lock().unwrap().stop();
        assert!(!asking.is_finished() || started.elapsed() > Duration::from_millis(400));
        let refused = asking.join().unwrap().unwrap_err();
        assert!(refused.to_string().contains("ne répond pas"));
        assert_eq!(total(&tracker.lock().unwrap()), 120_000);
        assert_eq!(
            tracker.lock().unwrap().overview(&Utc).unwrap().games.len(),
            1
        );
        drop(drive);
    }

    #[test]
    fn nothing_counts_after_stop() {
        let mut bench = Bench::new();
        let game = bench.exe("game.exe");
        bench.tracker.add_path("Game", &game).unwrap();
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
        let mut add = |name: &str, path: &Path| bench.tracker.add_path(name, path);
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
        let game = bench.add("Game", &old);
        bench.show(Some(&old), 60);
        bench.tracker.change_path(game, &new).unwrap();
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
        let game = bench.add("Game", &old);
        bench.show(Some(&old), 2);
        bench.tracker.change_path(game, &new).unwrap();
        bench.show(Some(&new), 2);
        assert!(bench.tracker.overview(&Utc).unwrap().recent.is_empty());
    }

    #[test]
    fn a_file_of_another_game_is_refused_and_nothing_changes() {
        let mut bench = Bench::new();
        let (a, b) = (bench.exe("a.exe"), bench.exe("b.exe"));
        let game = bench.add("A", &a);
        let other = bench.add("B", &b);
        bench.show(Some(&a), 30);
        let mut refused = |path: &Path| {
            let error = bench.tracker.change_path(game, path).unwrap_err();
            error.to_string()
        };
        assert_eq!(refused(&b), "Ce fichier est déjà associé à « B ».");
        assert_eq!(
            refused(Path::new(r"C:\missing-playprint.exe")),
            "Ce fichier est introuvable."
        );
        bench.tracker.set_ignored(other, true).unwrap();
        let error = bench.tracker.change_path(game, &b).unwrap_err();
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
        let game = bench.add("Game", &file);
        bench.show(Some(&file), 30);
        bench.tracker.change_path(game, &file).unwrap();
        bench.show(Some(&file), 30);
        bench.tracker.stop();
        let overview = bench.tracker.overview(&Utc).unwrap();
        assert_eq!((overview.recent.len(), overview.total_ms), (1, 60_000));
    }

    #[test]
    fn an_ignored_game_stops_counting_and_can_be_restored() {
        let mut bench = Bench::new();
        let (file, other) = (bench.exe("game.exe"), bench.exe("other.exe"));
        let game = bench.add("Game", &file);
        bench.tracker.add_path("Other", &other).unwrap();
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
        assert!(bench.tracker.change_path(9, &file).is_err());
        // The refused change left no rule behind.
        bench.tracker.add_path("Game", &file).unwrap();
    }

    /// Invented stores in the folder of the bench.
    impl Bench {
        fn steam(&self) -> PathBuf {
            let steam = self.folder.path().join("Steam");
            let list = steam.join(r"steamapps\libraryfolders.vdf");
            if !list.exists() {
                std::fs::create_dir_all(list.parent().unwrap()).unwrap();
                std::fs::write(list, "\"libraryfolders\" { }").unwrap();
            }
            steam
        }

        fn manifest(&self, id: u32) -> PathBuf {
            let name = format!(r"steamapps\appmanifest_{id}.acf");
            self.steam().join(name)
        }

        fn install(&self, id: u32, name: &str, folder: &str, files: &[&str]) -> Vec<PathBuf> {
            let text = format!(
                "\"AppState\" {{ \"appid\" \"{id}\" \"name\" \"{name}\" \"StateFlags\" \"4\" \"installdir\" \"{folder}\" }}"
            );
            std::fs::write(self.manifest(id), text).unwrap();
            let files = files.iter();
            files
                .map(|file| self.exe(&format!(r"Steam\steamapps\common\{folder}\{file}")))
                .collect()
        }

        fn refresh(&mut self) {
            self.steam();
            let scans = scan_all(&Places::under(self.folder.path()));
            let detected = scans.iter().map(Detected::from_scan).collect();
            self.tracker.apply_detection(detected).unwrap();
        }

        fn games(&self) -> Vec<GameRow> {
            self.tracker.overview(&Utc).unwrap().games
        }
    }

    #[test]
    fn a_detected_game_counts_and_detecting_it_does_not() {
        let mut bench = Bench::new();
        let game = bench.install(10, "Étoile", "Etoile", &["Etoile.exe", "Launcher.exe"]);
        bench.refresh();
        let overview = bench.tracker.overview(&Utc).unwrap();
        assert_eq!((overview.total_ms, overview.recent.len()), (0, 0));
        assert_eq!(overview.games[0].state, GameState::Ready);
        assert_eq!(overview.games[0].source, Some("steam"));
        assert_eq!(overview.games[0].source_id.as_deref(), Some("10"));

        // Its launcher and the store itself, in front for ten minutes.
        bench.show(Some(&game[1]), 600);
        let store = bench.steam().join("steam.exe");
        bench.show(Some(&store), 600);
        assert!(bench.tracker.overview(&Utc).unwrap().recent.is_empty());

        bench.show(Some(&game[0]), 60);
        bench.tracker.stop();
        assert_eq!(bench.sessions(), (vec![60], false));
    }

    #[test]
    fn a_detection_gives_nothing_to_the_data_that_took_the_place_of_its_own() {
        let mut bench = Bench::new();
        bench.install(10, "Étoile", "Etoile", &["Etoile.exe"]);
        bench.steam();
        let scans = scan_all(&Places::under(bench.folder.path()));
        let detected = || scans.iter().map(Detected::from_scan).collect::<Vec<_>>();
        let asked_for = bench.tracker.may_look_for_games().unwrap();
        bench.tracker.start_detection(asked_for);
        assert!(bench.tracker.has_looked_for_games());

        // Other data comes while the disk is read.
        let staged = bench.folder.path().join("staged.db");
        drop(Store::open(&staged).unwrap());
        let tracker = &mut bench.tracker;
        tracker
            .replace_with(&staged, "covers", &mut || Ok(()))
            .unwrap();
        // It waits for a detection of its own, not for that one.
        assert!(!tracker.has_looked_for_games());
        tracker.start_detection(asked_for);
        tracker.finish_detection(asked_for, detected()).unwrap();
        assert!(!tracker.has_looked_for_games());
        assert!(bench.games().is_empty());

        let asked_for = bench.tracker.may_look_for_games().unwrap();
        bench.tracker.start_detection(asked_for);
        bench
            .tracker
            .finish_detection(asked_for, detected())
            .unwrap();
        assert_eq!(bench.games().len(), 1);
    }

    #[test]
    fn a_refresh_changes_nothing_for_a_game_in_progress() {
        let mut bench = Bench::new();
        let game = bench.install(10, "Étoile", "Etoile", &["Etoile.exe"]);
        bench.refresh();
        let before = bench.games()[0].id;
        for _ in 0..10 {
            bench.show(Some(&game[0]), 20);
            bench.refresh();
        }
        bench.tracker.stop();
        assert_eq!(bench.sessions(), (vec![200], false));
        assert_eq!(bench.games().len(), 1);
        assert_eq!(bench.games()[0].id, before);
    }

    #[test]
    fn a_game_associated_by_hand_then_detected_is_one_game() {
        let mut bench = Bench::new();
        // The store would have asked: two programs are plausible.
        let files = bench.install(
            10,
            "Étoile & Épée",
            "Etoile",
            &["etoile.exe", "etoile_gl.exe"],
        );
        let game = bench.add("Mon étoile", &files[1]);
        bench.show(Some(&files[1]), 60);
        for _ in 0..3 {
            bench.refresh();
            bench.show(Some(&files[1]), 60);
            bench.restart();
        }
        let games = bench.games();
        let [row] = &games[..] else {
            panic!("one game expected: {games:?}");
        };
        assert_eq!((row.id, row.name.as_str()), (game, "Mon étoile"));
        assert_eq!((row.source, row.state), (Some("steam"), GameState::Ready));
        assert_eq!(row.path, files[1].to_string_lossy());
        assert!(row.total_ms >= 200_000);
        // The other program does not count: the player chose.
        let total = bench.total();
        bench.show(Some(&files[0]), 60);
        assert_eq!(bench.total(), total);
    }

    #[test]
    fn a_question_is_answered_once() {
        let mut bench = Bench::new();
        let files = bench.install(10, "Étoile", "Etoile", &["a.exe", "b.exe"]);
        bench.refresh();
        assert_eq!(bench.games()[0].state, GameState::Confirm);
        bench.show(Some(&files[0]), 60);
        bench.show(Some(&files[1]), 60);
        assert!(bench.sessions().0.is_empty());

        let game = bench.games()[0].id;
        bench.tracker.change_path(game, &files[1]).unwrap();
        bench.refresh();
        bench.restart();
        bench.refresh();
        assert_eq!(bench.games()[0].state, GameState::Ready);
        bench.show(Some(&files[1]), 60);
        bench.show(Some(&files[0]), 60);
        bench.tracker.stop();
        assert_eq!(bench.sessions(), (vec![60], false));
    }

    #[test]
    fn an_ignored_game_stays_ignored() {
        let mut bench = Bench::new();
        let files = bench.install(10, "Étoile", "Etoile", &["a.exe"]);
        bench.refresh();
        let game = bench.games()[0].id;
        bench.show(Some(&files[0]), 60);
        bench.tracker.set_ignored(game, true).unwrap();
        for _ in 0..3 {
            bench.refresh();
            bench.show(Some(&files[0]), 60);
            bench.restart();
        }
        assert_eq!(bench.games().len(), 1);
        assert!(bench.games()[0].ignored);
        assert_eq!(bench.total(), 60);
        // By hand, it is refused with the reason, as for any ignored game.
        let error = bench.tracker.add_path("Autre", &files[0]).unwrap_err();
        assert!(error.to_string().contains("que tu ignores"));
        bench.tracker.set_ignored(game, false).unwrap();
        bench.show(Some(&files[0]), 60);
        assert!(bench.total() > 60);
    }

    #[test]
    fn an_uninstalled_game_keeps_its_hours_and_comes_back() {
        let mut bench = Bench::new();
        let files = bench.install(10, "Étoile", "Etoile", &["a.exe"]);
        bench.refresh();
        let game = bench.games()[0].id;
        bench.show(Some(&files[0]), 60);
        bench.show(None, 200);
        std::fs::remove_file(bench.manifest(10)).unwrap();
        bench.refresh();
        let row = &bench.games()[0];
        assert_eq!((row.id, row.state), (game, GameState::Uninstalled));
        assert_eq!((row.total_ms, row.sessions), (60_000, 1));

        bench.install(10, "Étoile, nouveau nom", "Etoile", &["a.exe"]);
        bench.refresh();
        bench.show(Some(&files[0]), 60);
        bench.tracker.stop();
        let row = &bench.games()[0];
        assert_eq!((row.id, row.name.as_str()), (game, "Étoile"));
        assert_eq!((row.total_ms, row.sessions), (120_000, 2));
        assert_eq!(bench.games().len(), 1);
    }

    #[test]
    fn a_damaged_file_does_not_uninstall_anything() {
        let mut bench = Bench::new();
        let files = bench.install(10, "Étoile", "Etoile", &["a.exe"]);
        bench.install(20, "Lune", "Lune", &["b.exe"]);
        bench.refresh();
        // Steam is writing this file at that moment.
        std::fs::write(bench.manifest(10), "\"AppState\" { \"app").unwrap();
        bench.refresh();
        bench.restart();
        bench.refresh();
        let overview = bench.tracker.overview(&Utc).unwrap();
        assert!(
            overview
                .games
                .iter()
                .all(|game| game.state == GameState::Ready)
        );
        let steam = &overview.sources[0];
        assert_eq!((steam.state, steam.found, steam.unread), ("partial", 1, 1));
        bench.show(Some(&files[0]), 60);
        bench.tracker.stop();
        assert_eq!(bench.sessions(), (vec![60], false));
    }

    #[test]
    fn a_detection_that_cannot_be_saved_is_told() {
        let mut bench = Bench::new();
        bench.install(10, "Étoile", "Etoile", &["a.exe"]);
        let database = bench.folder.path().join("db").join("playprint.db");
        let blocker = rusqlite::Connection::open(database).unwrap();
        blocker.execute_batch("BEGIN IMMEDIATE").unwrap();
        let scans = scan_all(&Places::under(bench.folder.path()));
        let detected = scans.iter().map(Detected::from_scan).collect();
        assert!(bench.tracker.apply_detection(detected).is_err());
        let overview = bench.tracker.overview(&Utc).unwrap();
        assert_eq!(
            (overview.sources[0].state, overview.games.len()),
            ("unsaved", 0)
        );
        blocker.execute_batch("COMMIT").unwrap();
        bench.refresh();
        assert_eq!(bench.games().len(), 1);
    }

    #[test]
    fn a_file_added_by_hand_answers_for_the_detected_game() {
        let mut bench = Bench::new();
        let files = bench.install(10, "Étoile", "Etoile", &["a.exe", "b.exe", "Launcher.exe"]);
        bench.refresh();
        let game = bench.games()[0].id;
        // Even a file that is never counted by itself.
        let added = bench.tracker.add_path("Mon étoile", &files[2]).unwrap();
        assert_eq!(
            added,
            Added {
                game,
                detected: true
            }
        );
        bench.show(Some(&files[2]), 60);
        assert_eq!(bench.games()[0].name, "Mon étoile");
        // Already answered: another file is another game.
        let added = bench.tracker.add_path("Éditeur", &files[0]).unwrap();
        assert!(!added.detected && added.game != game);
        bench.refresh();
        assert_eq!(bench.games().len(), 2);
        assert_eq!(bench.total(), 58);
    }

    #[test]
    fn two_titles_in_one_folder_wait_for_an_answer() {
        let mut bench = Bench::new();
        let files = bench.install(10, "Étoile", "Commun", &["a.exe"]);
        bench.install(20, "Lune", "Commun", &["a.exe"]);
        bench.refresh();
        assert!(
            bench
                .games()
                .iter()
                .all(|game| game.state == GameState::Shared)
        );
        bench.show(Some(&files[0]), 60);
        assert!(bench.sessions().0.is_empty());
        let error = bench.tracker.add_path("Autre", &files[0]).unwrap_err();
        assert!(error.to_string().contains("plusieurs jeux"));

        let moon = bench.games()[0].id;
        bench.tracker.change_path(moon, &files[0]).unwrap();
        bench.show(Some(&files[0]), 60);
        bench.tracker.stop();
        assert_eq!(bench.sessions(), (vec![60], false));
        assert_eq!(
            bench
                .games()
                .iter()
                .find(|g| g.id == moon)
                .unwrap()
                .total_ms,
            60_000
        );
    }

    #[test]
    fn a_game_moved_by_its_store_keeps_the_answer() {
        let mut bench = Bench::new();
        let files = bench.install(10, "Étoile", "Avant", &["a.exe", r"Bin\B.exe"]);
        bench.refresh();
        let game = bench.games()[0].id;
        bench.tracker.change_path(game, &files[1]).unwrap();
        std::fs::remove_dir_all(files[0].parent().unwrap()).unwrap();
        let moved = bench.install(10, "Étoile", "Après", &["a.exe", r"Bin\B.exe"]);
        bench.refresh();
        assert_eq!(bench.games()[0].path, moved[1].to_string_lossy());
        bench.show(Some(&moved[1]), 60);
        bench.show(Some(&moved[0]), 4);
        bench.tracker.stop();
        assert_eq!(bench.sessions(), (vec![60], false));
    }

    #[test]
    fn a_file_that_already_counts_for_a_detected_game_is_refused_to_another() {
        let mut bench = Bench::new();
        let files = bench.install(10, "Étoile", "Etoile", &["a.exe"]);
        let own = bench.exe("own.exe");
        bench.refresh();
        let other = bench.add("Autre", &own);
        let error = bench.tracker.change_path(other, &files[0]).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Ce fichier est déjà associé à « Étoile »."
        );
    }

    #[test]
    fn world_of_warcraft_counts_in_every_flavour_even_after_a_choice() {
        let mut bench = Bench::new();
        let retail = bench.exe(r"Programs\World of Warcraft\_retail_\Wow.exe");
        let classic = bench.exe(r"Programs\World of Warcraft\_classic_\WowClassic.exe");
        let elsewhere = bench.exe(r"Copie\Wow.exe");
        bench.refresh();
        bench.add("WoW", &retail);
        bench.refresh();
        bench.show(Some(&retail), 60);
        bench.show(Some(&classic), 60);
        bench.show(Some(&elsewhere), 60);
        bench.tracker.stop();
        assert_eq!(bench.games().len(), 1);
        assert_eq!(bench.total(), 120);
    }

    #[test]
    fn a_known_game_that_moves_to_the_network_keeps_everything() {
        let mut bench = Bench::new();
        let manifest = r"ProgramData\Epic\EpicGamesLauncher\Data\Manifests\one.item";
        let files = bench.exe(r"Etoile\etoile.exe");
        let manifest = bench.exe(manifest);
        let install = |folder: &str| {
            let item = serde_json::json!({
                "AppName": "Star", "DisplayName": "Étoile", "InstallLocation": folder,
            });
            std::fs::write(&manifest, item.to_string()).unwrap();
        };
        install(&files.parent().unwrap().to_string_lossy());
        let steam = bench.install(10, "Lune", "Lune", &["lune.exe"]);
        bench.refresh();
        bench.show(Some(&files), 60);
        bench.show(None, 200);
        let game = |bench: &Bench| {
            let games = bench.games();
            let row = games.iter().find(|row| row.name == "Étoile").unwrap();
            assert_eq!(games.len(), 2);
            (row.id, row.total_ms, row.sessions, row.ignored, row.state)
        };
        let before = game(&bench);
        assert_eq!((before.1, before.4), (60_000, GameState::Ready));

        for ignored in [false, true] {
            bench.tracker.set_ignored(before.0, ignored).unwrap();
            for folder in [r"\\nas\jeux\Etoile", "//?/UNC/nas/jeux/Etoile"] {
                install(folder);
                bench.refresh();
                bench.restart();
                bench.refresh();
                let expected = (before.0, before.1, before.2, ignored, GameState::Ready);
                assert_eq!(game(&bench), expected);
                let sources = bench.tracker.overview(&Utc).unwrap().sources;
                let rows: Vec<_> = sources
                    .iter()
                    .map(|row| (row.state, row.found, row.unread, row.network))
                    .collect();
                assert_eq!(rows[..2], [("ready", 1, 0, 0), ("ready", 0, 0, 1)]);
            }
        }
        // The game of the other store still counts.
        bench.show(Some(&steam[0]), 60);
        bench.show(None, 200);
        assert_eq!(bench.total(), 120);
    }

    #[test]
    fn a_detection_that_never_ends_stops_nothing() {
        let bench = Bench::new();
        let file = bench.exe("game.exe");
        let Bench {
            folder,
            computer,
            mut tracker,
        } = bench;
        tracker.add_path("Game", &file).unwrap();
        let tracker = Arc::new(Mutex::new(tracker));
        let detection = Arc::new(Detection::default());
        let reads = Arc::new(Mutex::new(0));
        let (release, blocked) = std::sync::mpsc::channel::<()>();
        let (finished, end) = std::sync::mpsc::channel();
        let blocked = Arc::new(Mutex::new(blocked));
        let refresh = || {
            let (reads, blocked) = (Arc::clone(&reads), Arc::clone(&blocked));
            let (told, held, finished) =
                (Arc::clone(&tracker), Arc::clone(&tracker), finished.clone());
            let root = folder.path().to_path_buf();
            let asked_for = tracker.lock().unwrap().generation();
            detection.start(
                move || told.lock().unwrap().start_detection(asked_for),
                move || {
                    *reads.lock().unwrap() += 1;
                    // The folder that does not answer.
                    blocked.lock().unwrap().recv().unwrap();
                    scan_all(&Places::under(&root))
                },
                move |detected| {
                    let mut tracker = held.lock().unwrap();
                    tracker.finish_detection(asked_for, detected).unwrap();
                    finished.send(()).unwrap();
                },
            )
        };
        let play = |seconds: u64| {
            for _ in 0..seconds / 2 {
                tracker.lock().unwrap().tick();
                let moment = &mut computer.0.lock().unwrap().now;
                moment.mono_ms += 2_000;
                moment.utc_ms += 2_000;
            }
        };
        let overview = || tracker.lock().unwrap().overview(&Utc).unwrap();
        computer.0.lock().unwrap().foreground = Some(file.to_string_lossy().into());

        assert!(refresh());
        // It counts, and asking again adds nothing.
        play(60);
        assert!((0..20).all(|_| !refresh()));
        assert!(overview().detecting);
        assert!(overview().total_ms >= 58_000);
        // Pause.
        tracker.lock().unwrap().set_paused(true);
        let paused = overview().total_ms;
        play(60);
        assert_eq!(overview().total_ms, paused);
        assert!(matches!(overview().status, Status::Paused));
        tracker.lock().unwrap().set_paused(false);
        play(40);
        // Quitter: the session is closed and saved.
        tracker.lock().unwrap().stop();
        assert!(overview().recent.iter().all(|session| !session.open));
        assert!(overview().total_ms > paused);
        assert_eq!(*reads.lock().unwrap(), 1);

        // Once the folder answers, everything is as usual.
        release.send(()).unwrap();
        end.recv().unwrap();
        assert!(!overview().detecting);
        while !refresh() {
            std::thread::yield_now();
        }
        release.send(()).unwrap();
        end.recv().unwrap();
        assert_eq!(*reads.lock().unwrap(), 2);
    }

    fn looks(bench: &Bench) -> usize {
        bench.computer.0.lock().unwrap().looks
    }

    fn choice(kept: &[GameId], left_out: &[GameId], pictures: bool) -> GamesChoice {
        GamesChoice {
            kept: kept.to_vec(),
            left_out: left_out.to_vec(),
            pictures,
        }
    }

    fn confirmed(bench: &Bench) -> Vec<GameId> {
        let mut games = bench.tracker.cover_games().unwrap();
        games.retain(|game| game.confirmed);
        let mut ids: Vec<_> = games.iter().map(|game| game.id).collect();
        ids.sort();
        ids
    }

    #[test]
    fn nothing_is_looked_at_before_the_player_agrees() {
        let mut bench = Bench::first_launch();
        let path = bench.exe("game.exe");
        let game = bench.add("Game", &path);
        for step in [Step::Welcome, Step::Games, Step::Background] {
            bench.tracker.set_step(step).unwrap();
            bench.show(Some(&path), 60);
            for event in [
                SystemEvent::Locked,
                SystemEvent::Unlocked,
                SystemEvent::Suspending,
                SystemEvent::Resumed,
            ] {
                bench.tracker.on_system_event(event);
                bench.show(Some(&path), 10);
            }
            // Pausing what is not running does not start it.
            bench.tracker.set_paused(true);
            bench.tracker.set_paused(false);
            bench.tracker.set_ignored(game, true).unwrap();
            bench.tracker.set_ignored(game, false).unwrap();
            bench.show(Some(&path), 10);
            assert_eq!(bench.tracker.status(), Status::Inactive);
            bench.restart();
            assert_eq!(bench.tracker.first_launch(), Some(step));
        }
        // Explored without agreeing, now and after a restart.
        bench
            .tracker
            .finish_first_launch(false, None, None)
            .unwrap();
        bench.show(Some(&path), 60);
        bench.restart();
        bench.show(Some(&path), 60);
        assert_eq!(looks(&bench), 0);
        let overview = bench.tracker.overview(&Utc).unwrap();
        assert!(!overview.active && !overview.paused && overview.first_launch.is_none());
        assert_eq!((overview.total_ms, overview.recent.len()), (0, 0));

        // Then agreed to: it counts from now, not from before.
        bench.tracker.activate().unwrap();
        bench.show(Some(&path), 60);
        bench.tracker.stop();
        assert!(looks(&bench) > 0);
        assert_eq!(bench.total(), 60);
        bench.restart();
        assert!(bench.tracker.is_active());
    }

    #[test]
    fn an_agreement_that_is_not_recorded_is_not_one() {
        let mut bench = Bench::first_launch();
        let path = bench.exe("game.exe");
        let game = bench.add("Game", &path);
        bench.tracker.set_step(Step::Games).unwrap();
        let database = bench.folder.path().join("db").join("playprint.db");
        let blocker = rusqlite::Connection::open(database).unwrap();
        blocker.execute_batch("BEGIN IMMEDIATE").unwrap();
        let left = choice(&[], &[game], false);
        assert!(
            bench
                .tracker
                .finish_first_launch(true, Some(&left), None)
                .is_err()
        );
        assert!(bench.tracker.activate().is_err());
        assert!(bench.tracker.keep_games(&left).is_err());
        blocker.execute_batch("COMMIT").unwrap();
        bench.show(Some(&path), 20);
        assert_eq!(looks(&bench), 0);
        bench.restart();
        // Nothing half recorded either.
        let overview = bench.tracker.overview(&Utc).unwrap();
        assert_eq!(overview.first_launch, Some(Step::Games));
        assert!(!overview.active && !overview.games[0].ignored);
        assert!(bench.tracker.cover_download().unwrap());
    }

    #[test]
    fn the_games_kept_are_confirmed_once_the_step_is_passed() {
        let mut bench = Bench::first_launch();
        let paths = ["a.exe", "b.exe", "c.exe"].map(|name| bench.exe(name));
        let [kept, left, late] = [0, 1, 2].map(|at| bench.add(&at.to_string(), &paths[at]));
        // As if a store had found them: no file chosen by the player.
        bench.tracker.set_step(Step::Games).unwrap();
        assert!(confirmed(&bench).is_empty(), "not even one added by hand");
        rusqlite::Connection::open(bench.folder.path().join("db").join("playprint.db"))
            .unwrap()
            .execute("UPDATE games SET path = ''", [])
            .unwrap();
        bench
            .tracker
            .keep_games(&choice(&[kept], &[left], true))
            .unwrap();
        // The last one was found after the list was shown.
        assert_eq!(confirmed(&bench), [kept]);
        assert_eq!(bench.tracker.first_launch(), Some(Step::Background));

        // Going back asks again; another answer replaces the first one.
        bench.tracker.set_step(Step::Games).unwrap();
        assert!(confirmed(&bench).is_empty());
        bench
            .tracker
            .keep_games(&choice(&[left, late], &[kept], false))
            .unwrap();
        assert_eq!(confirmed(&bench), [left, late]);
        assert!(!bench.tracker.cover_download().unwrap());
        bench.tracker.finish_first_launch(true, None, None).unwrap();
        bench.show(Some(&paths[0]), 60);
        assert_eq!(bench.total(), 0, "a game left out does not count");
        bench.show(Some(&paths[1]), 60);
        bench.tracker.stop();
        assert_eq!(bench.total(), 60);

        // Over is over.
        bench.tracker.set_step(Step::Welcome).unwrap();
        bench
            .tracker
            .keep_games(&choice(&[kept], &[], true))
            .unwrap();
        bench.restart();
        assert_eq!(bench.tracker.first_launch(), None);
        assert_eq!(confirmed(&bench), [left, late]);
    }

    #[test]
    fn a_nickname_can_be_written_in_any_script() {
        let mut bench = Bench::new();
        let family = "👨‍👩‍👧‍👦";
        let long = family.repeat(30);
        for (typed, kept) in [
            ("  Zoé  ", Some("Zoé")),
            ("زهرة", Some("زهرة")),
            ("名前", Some("名前")),
            (family, Some(family)),
            ("a\nb\u{7}", Some("ab")),
            ("   ", None),
            ("\u{200D}\u{FEFF}", None),
            ("", None),
        ] {
            bench.tracker.set_nickname(typed).unwrap();
            bench.restart();
            let nickname = bench.tracker.overview(&Utc).unwrap().nickname;
            assert_eq!(nickname.as_deref(), kept, "{typed:?}");
        }
        bench.tracker.set_nickname(&"é".repeat(30)).unwrap();
        for refused in [
            "é".repeat(31),
            "x".repeat(5_000),
            long,
            format!("e{}", "\u{301}".repeat(300)),
        ] {
            assert!(matches!(
                bench.tracker.set_nickname(&refused),
                Err(GameError::LongNickname)
            ));
        }
        let nickname = bench.tracker.overview(&Utc).unwrap().nickname.unwrap();
        assert_eq!(nickname, "é".repeat(30), "the one it had stays");
    }

    #[test]
    fn a_game_in_the_background_still_runs_after_its_session() {
        let mut bench = Bench::new();
        let exe = bench.exe("lune.exe");
        let file = GameFile::check(&exe).unwrap();
        bench.tracker.add_game("Lune Rousse", &file).unwrap();
        assert_eq!(bench.tracker.running_game(), None);
        bench.show(Some(&exe), 60);
        bench.show(None, 300);
        let overview = bench.tracker.overview(&Utc).unwrap();
        assert_eq!(overview.status, Status::Waiting { suspended: None });
        assert_eq!(overview.running.as_deref(), Some("Lune Rousse"));
        let running = bench.tracker.running_game();
        assert_eq!(running.as_deref(), Some("Lune Rousse"));

        // The pause looks at no program, so the screen says nothing about it.
        // Only the lock of the session is still read, once for each tick.
        bench.tracker.set_paused(true);
        let looks = bench.computer.0.lock().unwrap().looks;
        bench.show(None, 10);
        assert_eq!(bench.tracker.overview(&Utc).unwrap().running, None);
        assert_eq!(bench.computer.0.lock().unwrap().looks, looks + 5);
        assert!(bench.tracker.running_game().is_some());

        bench.computer.0.lock().unwrap().closed = true;
        assert_eq!(bench.tracker.running_game(), None);
    }

    #[test]
    fn a_game_never_seen_is_found_among_the_programs_and_nothing_is_recorded() {
        let mut bench = Bench::new();
        let exe = bench.exe("lune.exe");
        bench.add("Lune Rousse", &exe);
        let open = |bench: &mut Bench, paths: &[&Path]| {
            let paths = paths.iter().map(|path| path.to_string_lossy().into());
            bench.computer.0.lock().unwrap().programs = Some(paths.collect());
            bench.tracker.open_game().unwrap()
        };
        let other = bench.exe("autre.exe");
        assert_eq!(open(&mut bench, &[&other]), None);
        for prepare in [
            (|_| ()) as fn(&mut Tracker),
            |tracker| tracker.set_paused(true),
            |tracker| tracker.hold().unwrap(),
        ] {
            prepare(&mut bench.tracker);
            let found = open(&mut bench, &[&other, &exe]);
            assert_eq!(found.as_deref(), Some("Lune Rousse"));
        }
        let overview = bench.tracker.overview(&Utc).unwrap();
        assert_eq!((overview.running, overview.recent.len()), (None, 0));

        // An ignored game is no longer one.
        bench.tracker.set_ignored(1, true).unwrap();
        assert_eq!(open(&mut bench, &[&exe]), None);

        // Without the list, nobody can say that no game is open.
        bench.computer.0.lock().unwrap().programs = None;
        assert_eq!(bench.tracker.open_game(), Err(CannotTell));

        // Before the player agreed, no program is looked at.
        let mut bench = Bench::first_launch();
        let exe = bench.exe("lune.exe");
        bench.add("Lune Rousse", &exe);
        let looks = bench.computer.0.lock().unwrap().looks;
        assert_eq!(open(&mut bench, &[&exe]), None);
        assert_eq!(bench.computer.0.lock().unwrap().looks, looks);
    }

    /// Every program of the three launchers that may stay open without a game.
    const LAUNCHERS: [&str; 9] = [
        "Steam/steam.exe",
        "Steam/bin/cef/steamwebhelper.exe",
        "Common Files/Steam/steamservice.exe",
        "Battle.net/Battle.net.exe",
        "Battle.net/Agent/Agent.1234/Agent.exe",
        "Epic Games/Launcher/Portal/Binaries/Win64/EpicGamesLauncher.exe",
        "Epic Games/Launcher/Engine/Binaries/Win64/EpicWebHelper.exe",
        "Epic Games/Launcher/Engine/Binaries/Win64/CrashReportClient.exe",
        "Epic Games/Epic Online Services/EpicOnlineServicesHost.exe",
    ];

    /// Games with a file or a folder that looks like a launcher's.
    const NOT_LAUNCHERS: [&str; 5] = [
        "Steam/steamapps/common/Lune Rousse/lune.exe",
        "Epic Games/Lune Rousse/Binaries/Win64/CrashReportClient.exe",
        "Battle.net/lune.exe",
        "Lune Rousse/Agent.exe",
        "Lune Rousse/Steam Tycoon.exe",
    ];

    /// What `open_game` answers when these programs run.
    fn open_among(bench: &mut Bench, paths: &[&Path]) -> Option<String> {
        let paths = paths.iter().map(|path| path.to_string_lossy().into());
        bench.computer.0.lock().unwrap().programs = Some(paths.collect());
        bench.tracker.open_game().unwrap()
    }

    /// An entry that an earlier version accepted: written as it wrote it.
    fn added_before(bench: &mut Bench, name: &str, path: &Path) -> GameId {
        let file = GameFile {
            path: path.to_path_buf(),
            keys: crate::path::keys_for(path).unwrap(),
        };
        bench.tracker.add_game(name, &file).unwrap().game
    }

    #[test]
    fn a_launcher_added_before_is_never_a_game_again() {
        let mut bench = Bench::new();
        let programs = LAUNCHERS.map(|relative| bench.exe(relative));
        for (number, program) in programs.iter().enumerate() {
            added_before(&mut bench, &format!("Invented {number}"), program);
        }
        for program in &programs {
            bench.show(Some(program), 10);
            let overview = bench.tracker.overview(&Utc).unwrap();
            assert_eq!((overview.running, overview.recent.len()), (None, 0));
            assert_eq!(bench.tracker.running_game(), None, "{program:?}");
            assert_eq!(open_among(&mut bench, &[program]), None, "{program:?}");
        }
        let all: Vec<&Path> = programs.iter().map(PathBuf::as_path).collect();
        assert_eq!(open_among(&mut bench, &all), None);
        let games = bench.games();
        assert!(games.iter().all(|game| game.state == GameState::Launcher));
        let names: Vec<_> = games.iter().filter_map(|game| game.launcher).collect();
        assert_eq!(names.len(), LAUNCHERS.len());
        assert!(names.contains(&"Steam") && names.contains(&"Battle.net"));
        assert!(names.contains(&"Epic Games"));
    }

    #[test]
    fn the_hours_of_a_launcher_stay_and_its_open_session_ends_as_recorded() {
        let mut bench = Bench::new();
        let launcher = bench.exe("Battle.net/Battle.net.exe");
        let game = added_before(&mut bench, "Lune Rousse", &launcher);
        // What the earlier version left when it was replaced, mid session.
        let now = bench.computer.0.lock().unwrap().now.utc_ms;
        bench.tracker.apply_as_before(&[
            Change::Open { game },
            Change::StartSegment {
                start_utc_ms: now - 90_000,
            },
            Change::Extend {
                end_utc_ms: now - 30_000,
                duration_ms: 60_000,
            },
        ]);
        bench.restart();
        assert_eq!(bench.sessions(), (vec![60], false));
        bench.show(Some(&launcher), 300);
        assert_eq!(bench.sessions(), (vec![60], false));
        assert_eq!((bench.total(), bench.games()[0].total_ms), (60, 60_000));

        // With the program of a real game, it counts again.
        let real = bench.exe("lune.exe");
        bench.tracker.change_path(game, &real).unwrap();
        assert_eq!(bench.games()[0].state, GameState::Ready);
        assert_eq!(bench.games()[0].launcher, None);
        bench.show(Some(&real), 62);
        assert_eq!(bench.total(), 120);
    }

    /// Another spelling of the folder, through a link.
    fn linked(bench: &Bench, folder: &Path) -> PathBuf {
        let link = bench.folder.path().join("Raccourci");
        // A junction wants the target with backslashes only.
        let folder: PathBuf = folder.components().collect();
        junction(&link, &format!(r"\??\{}", folder.display()));
        link
    }

    /// Another spelling of the folder, with the 8.3 names of Windows. `None` when
    /// it has none: a disk that makes none, or names that are short already.
    fn shortened(folder: &Path) -> Option<PathBuf> {
        use std::os::windows::ffi::{OsStrExt, OsStringExt};
        use windows::Win32::Storage::FileSystem::GetShortPathNameW;
        use windows::core::PCWSTR;

        let long: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
        let mut short = [0; 1024];
        // SAFETY: `long` ends with a zero and both outlive the call.
        let length = unsafe { GetShortPathNameW(PCWSTR(long.as_ptr()), Some(&mut short)) };
        assert!((1..short.len()).contains(&(length as usize)));
        let short = PathBuf::from(std::ffi::OsString::from_wide(&short[..length as usize]));
        (short != folder).then_some(short)
    }

    /// Programs known by the folder of their launcher only, and that folder.
    const BY_THEIR_FOLDER: [(&str, &str); 2] = [
        (
            "Epic Games/Launcher",
            "Engine/Binaries/Win64/CrashReportClient.exe",
        ),
        ("Battle.net/Agent", "Agent.1234/Agent.exe"),
    ];

    /// An entry stored under another spelling that does not name the launcher's
    /// folder: counted by nothing, and every screen must know why.
    fn assert_a_launcher_under_any_spelling(respell: fn(&Bench, &Path) -> Option<PathBuf>) {
        for (folder, program) in BY_THEIR_FOLDER {
            let mut bench = Bench::new();
            let real = bench.exe(&format!("{folder}/{program}"));
            let other = respell(&bench, &bench.folder.path().join(folder));
            // "Battle.net" is a short name already.
            let Some(stored) = other.map(|other| other.join(program)) else {
                continue;
            };
            if launcher_of(&[stored.to_string_lossy()]).is_some() {
                continue;
            }
            added_before(&mut bench, "Invented", &stored);

            let check = |bench: &mut Bench| {
                for seen in [&real, &stored] {
                    bench.show(Some(seen), 10);
                    assert_eq!(bench.tracker.running_game(), None, "{seen:?}");
                    assert_eq!(open_among(bench, &[seen]), None, "{seen:?}");
                }
                let game = &bench.games()[0];
                assert_eq!(game.state, GameState::Launcher, "{stored:?}");
                assert!(game.launcher.is_some());
                assert_eq!(bench.sessions(), (vec![], false));
            };
            check(&mut bench);

            // Uninstalled, or its disk is away: the same answers.
            std::fs::remove_dir_all(bench.folder.path().join(folder)).unwrap();
            bench.restart();
            check(&mut bench);
        }
    }

    #[test]
    fn a_launcher_stored_through_a_link_says_so() {
        assert_a_launcher_under_any_spelling(|bench, folder| Some(linked(bench, folder)));
    }

    #[test]
    fn a_launcher_stored_under_a_short_path_says_so() {
        assert_a_launcher_under_any_spelling(|_, folder| shortened(folder));
    }

    #[test]
    fn a_launcher_is_refused_as_a_file_of_a_game() {
        let mut bench = Bench::new();
        for relative in LAUNCHERS {
            let program = bench.exe(relative);
            let refused = bench.tracker.add_path("Lune Rousse", &program);
            assert!(matches!(refused, Err(GameError::Launcher(_))), "{relative}");
        }
        assert!(bench.games().is_empty());
        let real = bench.exe("lune.exe");
        let game = bench.add("Lune Rousse", &real);
        let launcher = bench.exe("Battle.net/Battle.net.exe");
        let refused = bench.tracker.change_path(game, &launcher).unwrap_err();
        assert_eq!(
            refused.to_string(),
            "Battle.net est un launcher, pas un jeu : Playprint compte les jeux que tu lances avec."
        );
        bench.show(Some(&real), 62);
        assert_eq!(bench.total(), 60);
    }

    #[test]
    fn a_game_that_looks_like_a_launcher_is_accepted_and_counted() {
        for relative in NOT_LAUNCHERS {
            let mut bench = Bench::new();
            let launcher = bench.exe("Steam/steam.exe");
            let game = bench.exe(relative);
            added_before(&mut bench, "Boutique", &launcher);
            bench.add("Lune Rousse", &game);
            bench.show(Some(&game), 10);
            bench.show(Some(&launcher), 10);
            let running = bench.tracker.running_game();
            assert_eq!(running.as_deref(), Some("Lune Rousse"), "{relative}");
            bench.computer.0.lock().unwrap().closed = true;
            let open = open_among(&mut bench, &[&launcher, &game]);
            assert_eq!(open.as_deref(), Some("Lune Rousse"), "{relative}");
            assert_eq!(bench.total(), 10, "{relative}");
        }
    }

    #[test]
    fn nothing_is_asked_about_new_versions_before_the_tracking_or_a_click() {
        let may = |bench: &Bench| bench.tracker.may_check_updates().unwrap();
        // "Explorer sans activer", with the setting left on.
        let explorer = || {
            let mut bench = Bench::first_launch();
            let on = Some(true);
            bench.tracker.finish_first_launch(false, None, on).unwrap();
            assert!(!may(&bench));
            bench.restart();
            assert!(!may(&bench));
            bench
        };
        // The tracking is activated later. A pause changes nothing.
        let mut bench = explorer();
        bench.tracker.activate().unwrap();
        assert!(may(&bench));
        bench.tracker.set_paused(true);
        assert!(may(&bench));
        // GitHub answered to "Vérifier maintenant".
        let mut bench = explorer();
        bench.tracker.set_update_checked(5).unwrap();
        assert!(may(&bench));
        bench.tracker.set_update_check(false).unwrap();
        assert!(!may(&bench));
    }

    #[test]
    fn nothing_is_asked_about_new_versions_before_the_player_is_told() {
        let mut bench = Bench::first_launch();
        let may = |bench: &Bench| bench.tracker.may_check_updates().unwrap();
        // An answer does not count before the end of the first launch.
        bench.tracker.set_update_check(true).unwrap();
        bench.tracker.activate().unwrap();
        assert!(!may(&bench));
        bench
            .tracker
            .finish_first_launch(false, None, None)
            .unwrap();
        assert!(may(&bench));

        // Left before the question: told later, by the notice.
        let mut bench = Bench::first_launch();
        bench
            .tracker
            .finish_first_launch(false, None, None)
            .unwrap();
        assert_eq!(bench.tracker.update_check().unwrap(), None);
        assert!(!may(&bench));
        for allowed in [true, false] {
            let mut bench = Bench::first_launch();
            let choice = Some(allowed);
            bench
                .tracker
                .finish_first_launch(true, None, choice)
                .unwrap();
            assert_eq!(may(&bench), allowed);
        }
    }

    #[test]
    fn the_setup_about_to_run_is_known_at_the_next_start() {
        let mut bench = Bench::new();
        assert_eq!(bench.tracker.update_installing().unwrap(), None);
        let installing = Installing {
            version: "9.9.0".into(),
            from: "9.8.0".into(),
            copy: "Avant mise à jour 1.playprint".into(),
        };
        let set = bench.tracker.set_update_installing(Some(&installing));
        set.unwrap();
        bench.tracker = start(&bench.folder, &bench.computer);
        assert_eq!(bench.tracker.update_installing().unwrap(), Some(installing));
        bench.tracker.set_update_installing(None).unwrap();
        assert_eq!(bench.tracker.update_installing().unwrap(), None);
    }
}
