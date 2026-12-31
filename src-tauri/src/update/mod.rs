//! New versions of Playprint: asked of GitHub, downloaded and installed only
//! when the player says so.
//!
//! - Playprint only asks by itself if the player was told, did not say no and
//!   activated the tracking (`Host::may_check`): after the start, then once a day,
//!   also while a version waits. That failure is silent, and a try that failed
//!   waits for its day like the others.
//! - Nothing is downloaded nor installed without a click, nor while a game
//!   runs. It is looked at again just before installing.
//! - Whatever fails, this Playprint goes on: `Host::replace` undoes what it did.
//! - What was asked for one player's data is not for the data that takes its
//!   place: `Updates::forget` ends it all, and an answer that comes after is
//!   dropped (`State::era`), without a date (`Host::checked`) nor a setup
//!   (`Host::replace`).
//!
//! This file knows neither Tauri nor the network: see `github.rs` for the source
//! and `shell.rs` for the rest of the app.

mod github;
mod held;
mod shell;

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Waker};
use std::time::{Duration, Instant};

use playprint_core::store::Installing;
use serde::Serialize;

#[cfg(test)]
pub use shell::note_check;
pub use shell::{Shown, ask, choose, open_game, prepare, start, view};

const DAY: Duration = Duration::from_hours(24);
/// What is shown of the notes of a version.
const MAX_NOTES: usize = 6;
const MAX_NOTE_CHARS: usize = 160;
/// What is read of them, before anything else is done with it.
const MAX_READ_CHARS: usize = 2_000;

/// Why there is no new version, in the player's words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    Offline,
    /// GitHub answered something else than a file.
    Unavailable,
    Unreadable,
    Cut,
    /// Not signed with our key, or signed for another version.
    Forged,
    Full,
    /// Windows did not start the setup.
    Refused,
    /// This build has no address to ask.
    NoSource,
    /// The setup ended before it changed anything, or was never ready.
    Stopped,
    /// The setup was refused, and Windows could not end it.
    Lingers,
    /// The setup says that this folder is another program's.
    Elsewhere,
    Game(String),
    /// Windows does not say which programs run: a game may be open.
    Unsure,
    /// The player's data did not allow it.
    Data(String),
}

impl fmt::Display for Problem {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::Offline => {
                "GitHub ne répond pas. Vérifie ta connexion Internet, puis réessaie."
            }
            Self::Unavailable => {
                "GitHub ne donne pas la nouvelle version pour l'instant. Réessaie plus tard."
            }
            Self::Unreadable => "La réponse de GitHub n'est pas lisible. Réessaie plus tard.",
            Self::Cut => "Le téléchargement s'est interrompu. Réessaie dans un instant.",
            Self::Forged => {
                "Le fichier reçu n'est pas une version authentique de Playprint. Il n'a pas été gardé."
            }
            Self::Full => "Il n'y a plus assez de place sur ce disque.",
            Self::Refused => "Windows n'a pas lancé l'installation. Réessaie dans un instant.",
            Self::NoSource => "Cette version de développement ne se met pas à jour.",
            Self::Stopped => {
                "L'installation s'est arrêtée avant de commencer. Rien n'a changé, réessaie dans un instant."
            }
            Self::Lingers => {
                "L'installateur n'a pas pu être arrêté. Rien n'a changé : ferme-le avant de réessayer."
            }
            Self::Elsewhere => {
                "Le dossier de Playprint contient aussi un autre programme. La mise à jour n'a rien changé."
            }
            Self::Unsure => {
                "Windows ne dit pas si un jeu est ouvert, la mise à jour attend. Ferme tes jeux, puis réessaie."
            }
            Self::Game(game) => {
                return write!(
                    out,
                    "{game} était ouvert, la mise à jour n'a pas été lancée. Ferme ton jeu, puis réessaie."
                );
            }
            Self::Data(reason) => return out.write_str(reason),
        })
    }
}

/// Said by the player during a download, and heard at once.
#[derive(Clone, Default)]
pub struct Cancel(Arc<Mutex<(bool, Option<Waker>)>>);

impl Cancel {
    fn cancel(&self) {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        state.0 = true;
        if let Some(waker) = state.1.take() {
            waker.wake();
        }
    }

    fn is_cancelled(&self) -> bool {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).0
    }

    /// The same, and wakes this task if it comes later.
    fn is_cancelled_or_wakes(&self, task: &Context<'_>) -> bool {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        state.1 = Some(task.waker().clone());
        state.0
    }
}

/// Where new versions come from.
pub trait Source: Send + Sync {
    /// Only a higher version that is not a trial one.
    fn check(&self) -> Result<Option<Arc<dyn Release>>, Problem>;
}

pub trait Release: Send + Sync {
    fn version(&self) -> &str;
    fn notes(&self) -> &str;
    /// The setup, already verified. `progress` gets what was received so far and
    /// the size, when it is known.
    fn download(
        &self,
        progress: &(dyn Fn(u64, Option<u64>) + Sync),
        cancel: &Cancel,
    ) -> Result<Vec<u8>, Problem>;
    /// Whether this file, kept since its download, is the one of this version.
    fn is_of(&self, setup: &[u8]) -> bool;
    /// Verifies the setup again, starts it and waits until it is ready, which may
    /// take a minute: nothing is held meanwhile.
    fn prepare(&self, setup: &[u8]) -> Result<Box<dyn Setup + '_>, Problem>;
}

/// A setup that is ready, and changes nothing before it is authorized.
pub trait Setup {
    /// Authorizes it and ends this Playprint: it only comes back if the setup
    /// changes nothing. Nothing is observed since `held`: refused if that lasted.
    fn authorize(&mut self, held: Instant) -> Problem;
    /// Ends it, with all that it started.
    fn end(&mut self) -> Result<(), Problem>;
}

#[cfg(test)]
impl<F: FnMut() -> Problem> Setup for F {
    fn authorize(&mut self, _: Instant) -> Problem {
        self()
    }
    fn end(&mut self) -> Result<(), Problem> {
        Ok(())
    }
}

/// The rest of the app.
pub trait Host: Send + Sync {
    /// Whether Playprint may ask by itself, read again each time.
    fn may_check(&self) -> bool;
    /// Among the games already seen.
    fn running_game(&self) -> Option<String>;
    /// Among all that runs: for what the player pressed.
    fn open_game(&self) -> Result<Option<String>, Problem>;
    /// Names the player's data, before a wait. `None` if there is none to read.
    fn data(&self) -> Option<u64>;
    /// GitHub answered. False, and nothing is written, if `data` is no longer
    /// the player's.
    fn checked(&self, data: Option<u64>) -> bool;
    /// Copies the data, looks at everything again, then authorizes `setup`. Refused if
    /// `data` is no longer the player's. Only comes back if this Playprint stays, with
    /// everything as it was.
    fn replace(&self, data: Option<u64>, version: &str, setup: &mut dyn Setup) -> Problem;
    /// The page has something else to show.
    fn changed(&self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Phase {
    Idle,
    UpToDate,
    Available,
    Downloading {
        received: u64,
        total: Option<u64>,
    },
    /// Downloaded and verified, waiting for a click.
    Ready,
    Installing,
}

/// What became of the setup started by the run before.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Outcome {
    Updated { version: String },
    NotInstalled { version: String },
}

impl Outcome {
    /// `has_failed` is what the setup says, once authorized. Without a word of it
    /// and without the new version, the player never saw it begin.
    pub fn of(installing: &Installing, current: &str, has_failed: bool) -> Option<Self> {
        let version = installing.version.clone();
        if version == current {
            Some(Self::Updated { version })
        } else {
            has_failed.then_some(Self::NotInstalled { version })
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    version: String,
    /// One thing by line, without any formatting.
    notes: Vec<String>,
}

/// What the page shows of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    phase: Phase,
    /// The player asked, and waits for the answer.
    checking: bool,
    offer: Option<Offer>,
    /// "Plus tard" was said about this version.
    postponed: bool,
    /// The player stopped the last download.
    cancelled: bool,
    failure: Option<String>,
    outcome: Option<Outcome>,
}

struct State {
    /// Another one each time the player's data is replaced: what began before
    /// changes nothing any more.
    era: u64,
    phase: Phase,
    /// A check is running: whether the player waits for it.
    check: Option<bool>,
    tried: Option<Instant>,
    offer: Option<Arc<dyn Release>>,
    setup: Option<Vec<u8>>,
    cancel: Cancel,
    postponed: Option<String>,
    cancelled: bool,
    failure: Option<Problem>,
    outcome: Option<Outcome>,
}

pub struct Updates {
    source: Box<dyn Source>,
    host: Box<dyn Host>,
    state: Mutex<State>,
}

impl Updates {
    pub fn new(source: Box<dyn Source>, host: Box<dyn Host>, outcome: Option<Outcome>) -> Self {
        Self {
            source,
            host,
            state: Mutex::new(State {
                outcome,
                ..State::new(0, None)
            }),
        }
    }

    /// The player's data was erased, restored or recovered: the offer, the
    /// download and the file that waits were for the data before. To be called
    /// while nothing else writes. This PC asked GitHub all the same: the next
    /// time by itself stays a day later.
    pub fn forget(&self) {
        self.change(|state| {
            state.cancel.cancel();
            *state = State::new(state.era + 1, state.tried);
        });
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes something, then tells the page.
    fn change<T>(&self, change: impl FnOnce(&mut State) -> T) -> T {
        let changed = change(&mut self.state());
        self.host.changed();
        changed
    }

    pub fn view(&self) -> View {
        let state = self.state();
        let offer = state.offer.as_ref().map(|release| Offer {
            version: release.version().to_owned(),
            notes: plain(release.notes()),
        });
        View {
            phase: state.phase,
            checking: state.check == Some(true),
            postponed: offer.is_some()
                && state.postponed.as_deref() == offer.as_ref().map(|offer| &*offer.version),
            offer,
            cancelled: state.cancelled,
            failure: state.failure.as_ref().map(ToString::to_string),
            outcome: state.outcome.clone(),
        }
    }

    /// Asks by itself if it is time to and allowed.
    pub fn tick(&self, now: Instant) {
        let tried = self.state().tried;
        let is_due = tried.is_none_or(|tried| now.saturating_duration_since(tried) >= DAY);
        if is_due && self.host.running_game().is_none() && self.host.may_check() {
            self.check(false, now);
        }
    }

    /// `asked` by the player, who then wants to know whatever the answer is.
    pub fn check(&self, asked: bool, now: Instant) {
        // Before the era: data that changes in between is then refused.
        let data = self.host.data();
        let started = self.change(|state| {
            if asked {
                (state.failure, state.cancelled) = (None, false);
            }
            if let Some(waited) = &mut state.check {
                *waited |= asked;
                return None;
            }
            if !state.phase.may_change() {
                return None;
            }
            (state.check, state.tried) = (Some(asked), Some(now));
            Some(state.era)
        });
        let Some(era) = started else {
            return;
        };
        if !(asked || self.is_still_allowed(era)) {
            return;
        }
        let found = self.source.check();
        let still_allowed = self.host.may_check();
        // A click from here on starts another check.
        let is_wanted = self.change(|state| {
            let is_wanted = state.era == era && (state.check == Some(true) || still_allowed);
            if state.era == era && !is_wanted {
                state.check = None;
            }
            is_wanted
        });
        if !is_wanted {
            return;
        }
        let is_same = found.is_err() || self.host.checked(data);
        self.change(|state| {
            if state.era != era {
                return;
            }
            let asked = state.check.take() == Some(true);
            if !is_same || !state.phase.may_change() {
                return;
            }
            match found {
                // The file already there is good for this answer too.
                Ok(Some(same)) if state.keeps_its_setup(&*same) => state.offer = Some(same),
                Ok(offer) => {
                    if state.setup.take().is_some() {
                        state.failure = None;
                    }
                    state.phase = match offer {
                        Some(_) => Phase::Available,
                        None => Phase::UpToDate,
                    };
                    state.offer = offer;
                }
                Err(problem) if asked => {
                    if state.phase == Phase::UpToDate {
                        state.phase = Phase::Idle;
                    }
                    state.failure = Some(problem);
                }
                Err(_) => {}
            }
        });
    }

    /// Read again right before the request. A click meanwhile takes it over.
    fn is_still_allowed(&self, era: u64) -> bool {
        self.host.may_check()
            || self.change(|state| {
                if state.era != era {
                    return false;
                }
                if state.check == Some(false) {
                    (state.check, state.tried) = (None, None);
                }
                state.check.is_some()
            })
    }

    /// Downloads the version on offer, then installs it.
    pub fn download(&self) {
        let data = self.host.data();
        let started = self.change(|state| {
            let release = state.offer.clone()?;
            if state.phase != Phase::Available {
                return None;
            }
            state.phase = Phase::Downloading {
                received: 0,
                total: None,
            };
            state.cancel = Cancel::default();
            (state.failure, state.cancelled) = (None, false);
            Some((release, state.cancel.clone(), state.era))
        });
        let Some((release, cancel, era)) = started else {
            return;
        };
        let progress = |received, total| self.progress(era, received, total);
        let downloaded = match self.no_game() {
            Err(problem) => Err(problem),
            Ok(()) => release.download(&progress, &cancel),
        };
        let is_there = self.change(|state| {
            if state.era != era {
                return false;
            }
            state.phase = Phase::Available;
            if cancel.is_cancelled() {
                state.cancelled = true;
                return false;
            }
            match downloaded {
                Ok(setup) => {
                    state.setup = Some(setup);
                    state.phase = Phase::Ready;
                    true
                }
                Err(problem) => {
                    state.failure = Some(problem);
                    false
                }
            }
        });
        if is_there {
            self.install_for(data);
        }
    }

    /// Looked at on its own: "cannot tell" is not "no game".
    fn no_game(&self) -> Result<(), Problem> {
        self.host
            .open_game()?
            .map_or(Ok(()), |game| Err(Problem::Game(game)))
    }

    /// Only tells the page when it would show another number.
    fn progress(&self, era: u64, received: u64, total: Option<u64>) {
        let shown = |received: u64| match total {
            Some(total) if total > 0 => received * 100 / total,
            _ => received >> 20,
        };
        let mut state = self.state();
        let Phase::Downloading {
            received: before, ..
        } = state.phase
        else {
            return;
        };
        if state.era == era && (before == 0 || shown(before) != shown(received)) {
            state.phase = Phase::Downloading { received, total };
            drop(state);
            self.host.changed();
        }
    }

    pub fn cancel(&self) {
        let state = self.state();
        if matches!(state.phase, Phase::Downloading { .. }) {
            state.cancel.cancel();
        }
    }

    /// Installs what was downloaded. This Playprint ends, or says why not.
    pub fn install(&self) {
        self.install_for(self.host.data());
    }

    fn install_for(&self, data: Option<u64>) {
        let started = self.change(|state| {
            let release = state.offer.clone()?;
            if state.phase != Phase::Ready {
                return None;
            }
            let setup = state.setup.take()?;
            state.phase = Phase::Installing;
            state.failure = None;
            Some((release, setup, state.era))
        });
        let Some((release, setup, era)) = started else {
            return;
        };
        let ready = self.no_game().and_then(|()| release.prepare(&setup));
        let problem = match ready {
            Ok(mut ready) => {
                let refused = self.host.replace(data, release.version(), &mut *ready);
                ready.end().err().unwrap_or(refused)
            }
            Err(problem) => problem,
        };
        self.change(|state| {
            if state.era != era {
                return;
            }
            // What is not authentic is dropped: another download may be.
            if problem == Problem::Forged {
                state.phase = Phase::Available;
            } else {
                state.phase = Phase::Ready;
                state.setup = Some(setup);
            }
            state.failure = Some(problem);
        });
    }

    /// Until the next version or the next start.
    pub fn postpone(&self) {
        self.change(|state| {
            let offer = state.offer.as_ref();
            state.postponed = offer.map(|release| release.version().to_owned());
            (state.failure, state.cancelled) = (None, false);
        });
    }

    /// The player read what became of the last setup, or why something failed.
    pub fn dismiss(&self) {
        self.change(|state| (state.outcome, state.failure) = (None, None));
    }
}

impl Phase {
    /// Another answer of GitHub may take its place.
    fn may_change(self) -> bool {
        matches!(
            self,
            Self::Idle | Self::UpToDate | Self::Available | Self::Ready
        )
    }
}

impl State {
    fn new(era: u64, tried: Option<Instant>) -> Self {
        Self {
            era,
            phase: Phase::Idle,
            check: None,
            tried,
            offer: None,
            setup: None,
            cancel: Cancel::default(),
            postponed: None,
            cancelled: false,
            failure: None,
            outcome: None,
        }
    }

    fn keeps_its_setup(&self, release: &dyn Release) -> bool {
        let is_same = |offer: &Arc<dyn Release>| offer.version() == release.version();
        self.phase == Phase::Ready
            && self.offer.as_ref().is_some_and(is_same)
            && self
                .setup
                .as_ref()
                .is_some_and(|setup| release.is_of(setup))
    }
}

/// The notes come from a file on the network: short lines of plain text.
fn plain(notes: &str) -> Vec<String> {
    let read = notes.char_indices().nth(MAX_READ_CHARS);
    notes[..read.map_or(notes.len(), |(end, _)| end)]
        .lines()
        .map(|line| {
            let line: String = line.chars().filter(|c| !c.is_control()).collect();
            let line = line.trim_start_matches(['-', '*', '#', ' ']).trim();
            if line.chars().count() <= MAX_NOTE_CHARS {
                return line.to_owned();
            }
            let cut: String = line.chars().take(MAX_NOTE_CHARS - 1).collect();
            format!("{}…", cut.trim_end())
        })
        .filter(|line| !line.is_empty())
        .take(MAX_NOTES)
        .collect()
}

#[cfg(test)]
mod tests;
