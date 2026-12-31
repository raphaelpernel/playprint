//! New versions of Playprint: asked of GitHub, downloaded and installed only
//! when the player says so.
//!
//! - Playprint only asks by itself if the player was told and did not say no
//!   (`Host::may_check`), once after the start, then once a day. That failure is
//!   silent, and a try that failed waits for its day like the others.
//! - Nothing is downloaded nor installed without a click, nor while a game
//!   runs. It is looked at again just before installing.
//! - Whatever fails, this Playprint goes on: `Host::replace` undoes what it did.
//!
//! This file knows neither Tauri nor the network: see `github.rs` for the source
//! and `shell.rs` for the rest of the app.

mod github;
mod shell;

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Waker};
use std::time::{Duration, Instant};

use serde::Serialize;

pub use shell::{Shown, ask, choose, prepare, start, view};

const DAY: Duration = Duration::from_hours(24);
/// What is shown of the notes of a version.
const MAX_NOTES: usize = 6;
const MAX_NOTE_CHARS: usize = 160;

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
    Game(String),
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
    /// Starts the setup and ends this Playprint: only comes back if it failed.
    fn install(&self, setup: &[u8]) -> Problem;
}

/// The rest of the app.
pub trait Host: Send + Sync {
    /// Whether Playprint may ask by itself, read again each time.
    fn may_check(&self) -> bool;
    fn running_game(&self) -> Option<String>;
    /// GitHub answered.
    fn checked(&self);
    /// Makes everything ready, then calls `launch`. Only comes back if this
    /// Playprint stays, with everything as it was.
    fn replace(&self, version: &str, launch: &mut dyn FnMut() -> Problem) -> Problem;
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
    /// `installing` is the version the setup was for.
    fn of(installing: String, current: &str) -> Self {
        if installing == current {
            Self::Updated {
                version: installing,
            }
        } else {
            Self::NotInstalled {
                version: installing,
            }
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
                phase: Phase::Idle,
                check: None,
                tried: None,
                offer: None,
                setup: None,
                cancel: Cancel::default(),
                postponed: None,
                cancelled: false,
                failure: None,
                outcome,
            }),
        }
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
        if is_due && self.host.may_check() && self.host.running_game().is_none() {
            self.check(false, now);
        }
    }

    /// `asked` by the player, who then wants to know whatever the answer is.
    pub fn check(&self, asked: bool, now: Instant) {
        let starts = self.change(|state| {
            if asked {
                (state.failure, state.cancelled) = (None, false);
            }
            if let Some(waited) = &mut state.check {
                *waited |= asked;
                return false;
            }
            if !state.phase.may_change() {
                return false;
            }
            (state.check, state.tried) = (Some(asked), Some(now));
            true
        });
        if !starts {
            return;
        }
        let found = self.source.check();
        if found.is_ok() {
            self.host.checked();
        }
        let still_allowed = self.host.may_check();
        self.change(|state| {
            let asked = state.check.take() == Some(true);
            if !state.phase.may_change() || !(asked || still_allowed) {
                return;
            }
            match found {
                Ok(offer) => {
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

    /// Downloads the version on offer, then installs it.
    pub fn download(&self) {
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
            Some((release, state.cancel.clone()))
        });
        let Some((release, cancel)) = started else {
            return;
        };
        let downloaded = match self.host.running_game() {
            Some(game) => Err(Problem::Game(game)),
            None => release.download(&|received, total| self.progress(received, total), &cancel),
        };
        let is_there = self.change(|state| {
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
            self.install();
        }
    }

    /// Only tells the page when it would show another number.
    fn progress(&self, received: u64, total: Option<u64>) {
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
        if before == 0 || shown(before) != shown(received) {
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
        let started = self.change(|state| {
            let release = state.offer.clone()?;
            if state.phase != Phase::Ready {
                return None;
            }
            let setup = state.setup.take()?;
            state.phase = Phase::Installing;
            state.failure = None;
            Some((release, setup))
        });
        let Some((release, setup)) = started else {
            return;
        };
        let problem = match self.host.running_game() {
            Some(game) => Problem::Game(game),
            None => self
                .host
                .replace(release.version(), &mut || release.install(&setup)),
        };
        self.change(|state| {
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
        matches!(self, Self::Idle | Self::UpToDate | Self::Available)
    }
}

/// The notes come from a file on the network: short lines of plain text.
fn plain(notes: &str) -> Vec<String> {
    notes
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
