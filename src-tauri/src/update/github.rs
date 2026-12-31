//! The releases of Playprint's public repository, through Tauri's updater.
//!
//! Nothing here says anything about the player: the address is always the same,
//! and carries not even the version. The plugin compares the versions, downloads
//! and verifies the signature, with the version written in it. What is done here:
//! the request about the last version, whose answer is limited, where a file may
//! come from, how long a silence may last, and how the setup is started.

use std::future::Future;
use std::io::{self, ErrorKind};
use std::pin::pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, mpsc};
use std::task::Poll;
use std::thread;
use std::time::{Duration, Instant};

use reqwest::header::ACCEPT;
use reqwest::redirect::Policy;
use reqwest::{Client, ClientBuilder};
use serde_json::Value;
use tauri::{AppHandle, Runtime, Url, async_runtime};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

use super::held::{self, Held, Running, Signals, Stop};
use super::{Cancel, Problem, Release, Setup, Source};
use crate::tray;

const HOST: &str = "github.com";
/// Where GitHub sends for the files of the releases: see the plan of lot 4B.
const FILES: [&str; 2] = [
    "release-assets.githubusercontent.com",
    "objects.githubusercontent.com",
];
const RELEASES: &str = "/raphaelpernel/playprint/releases/download/";
const LATEST: &str = "/raphaelpernel/playprint/releases/latest/download/";
const MAX_REDIRECTS: usize = 5;
/// A version, six short notes, an address and a signature weigh about 1 KB.
const MAX_ANSWER: usize = 64 << 10;
/// Installs without a question, says that it is an update, and opens Playprint
/// again. The arguments of this start stay out: "--hidden" would hide the window
/// that the player waits for.
const ARGUMENTS: &str = "/P /UPDATE /R";
/// Each followed by one of the `Signals`: see `installer/hooks.nsh`, which ends
/// with one of these codes when it refuses.
const READY: &str = "/WAITED=";
const DECISION: &str = "/DECISION=";
const ENDING: &str = "/ENDING=";
const NO_ROOM: u32 = 3;
const NOT_OURS: u32 = 4;
/// Until the setup is ready. Windows may look at the whole file before it lets it
/// start. The tracking goes on meanwhile.
const READY_PATIENCE: Duration = Duration::from_mins(1);
/// For the icon near the clock to go. The page may be waiting for us.
const ICON_PATIENCE: Duration = Duration::from_secs(2);
/// For the whole answer about the last version.
const CHECK_PATIENCE: Duration = Duration::from_secs(30);
const CONNECT_PATIENCE: Duration = Duration::from_secs(10);
/// Between two parts of the setup.
const SILENCE: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 30 });
/// How every program of Windows starts.
const PROGRAM: &[u8] = b"MZ";
/// Far more than a setup weighs.
const MAX_BYTES: u64 = if cfg!(test) { 4_096 } else { 200 << 20 };

/// Where the files may come from.
#[derive(Clone)]
enum Trust {
    GitHub,
    /// Another endpoint, in the test configuration: that place and no other.
    Only(Url),
}

impl Trust {
    fn of(endpoint: &Url) -> Self {
        if endpoint.host_str() == Some(HOST) {
            Self::GitHub
        } else {
            Self::Only(endpoint.clone())
        }
    }

    /// The address of a setup, as the answer gives it.
    fn has_file(&self, url: &Url) -> bool {
        match self {
            Self::GitHub => {
                is_plain_https(url)
                    && url.host_str() == Some(HOST)
                    && url.path().starts_with(RELEASES)
            }
            Self::Only(endpoint) => url.origin() == endpoint.origin(),
        }
    }

    fn follows(&self, url: &Url) -> bool {
        match self {
            Self::GitHub => {
                let is_ours = || {
                    [RELEASES, LATEST]
                        .iter()
                        .any(|at| url.path().starts_with(at))
                };
                let host = url.host_str().unwrap_or_default();
                is_plain_https(url) && (FILES.contains(&host) || host == HOST && is_ours())
            }
            Self::Only(endpoint) => url.origin() == endpoint.origin(),
        }
    }
}

fn is_plain_https(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
}

pub struct GitHub<R: Runtime>(pub AppHandle<R>);

impl<R: Runtime> GitHub<R> {
    /// The only address asked. None in a development build.
    fn endpoint(&self) -> Option<Url> {
        let updater = self.0.config().plugins.0.get("updater")?;
        updater["endpoints"][0].as_str()?.parse().ok()
    }
}

impl<R: Runtime> Source for GitHub<R> {
    fn check(&self) -> Result<Option<Arc<dyn Release>>, Problem> {
        let endpoint = self.endpoint().ok_or(Problem::NoSource)?;
        let trust = Trust::of(&endpoint);
        let hops = trust.clone();
        let updater = self
            .0
            .updater_builder()
            .version_comparator(|current, release| {
                let version = &release.version;
                version.pre.is_empty() && version.build.is_empty() && *version > current
            })
            .configure_client(move |client| within(client, &hops))
            .build()
            .map_err(|error| of_check(&error))?;
        let answer = async_runtime::block_on(answer_of(endpoint, &trust))?;
        // The same comparison and choice as the plugin's own request.
        let update = updater.restore_update(answer);
        let Some(update) = update.map_err(|error| of_check(&error))? else {
            return Ok(None);
        };
        if !trust.has_file(&update.download_url) {
            return Err(Problem::Unreadable);
        }
        Ok(Some(Arc::new(Found {
            update,
            app: self.0.clone(),
        })))
    }
}

/// For every request: no long silence, and nowhere else.
fn within(client: ClientBuilder, trust: &Trust) -> ClientBuilder {
    let hops = trust.clone();
    client
        .connect_timeout(CONNECT_PATIENCE)
        .read_timeout(SILENCE)
        .redirect(Policy::custom(move |hop| {
            if hop.previous().len() <= MAX_REDIRECTS && hops.follows(hop.url()) {
                hop.follow()
            } else {
                hop.stop()
            }
        }))
}

/// `latest.json`. The plugin would read an answer of any size.
async fn answer_of(endpoint: Url, trust: &Trust) -> Result<Value, Problem> {
    let client = within(Client::builder(), trust)
        .user_agent("Playprint")
        .timeout(CHECK_PATIENCE)
        .build();
    let request = client
        .map_err(|_| Problem::Offline)?
        .get(endpoint)
        .header(ACCEPT, "application/json");
    let mut answer = request.send().await.map_err(|_| Problem::Offline)?;
    if !answer.status().is_success() {
        return Err(Problem::Unavailable);
    }
    // Announced or not, never more than this is kept.
    if answer.content_length() > Some(MAX_ANSWER as u64) {
        return Err(Problem::Unreadable);
    }
    let mut body = Vec::new();
    while let Some(part) = answer.chunk().await.map_err(|_| Problem::Offline)? {
        if body.len() + part.len() > MAX_ANSWER {
            return Err(Problem::Unreadable);
        }
        body.extend_from_slice(&part);
    }
    serde_json::from_slice(&body).map_err(|_| Problem::Unreadable)
}

struct Found<R: Runtime> {
    update: Update,
    app: AppHandle<R>,
}

impl<R: Runtime> Release for Found<R> {
    fn version(&self) -> &str {
        &self.update.version
    }

    fn notes(&self) -> &str {
        self.update.body.as_deref().unwrap_or_default()
    }

    fn download(
        &self,
        progress: &(dyn Fn(u64, Option<u64>) + Sync),
        cancel: &Cancel,
    ) -> Result<Vec<u8>, Problem> {
        let received = AtomicU64::new(0);
        let count = |part: usize, total: Option<u64>| {
            let before = received.fetch_add(part as u64, Ordering::Relaxed);
            progress(before + part as u64, total);
        };
        let mut download = pin!(self.update.download(count, || ()));
        async_runtime::block_on(std::future::poll_fn(|task| {
            if cancel.is_cancelled_or_wakes(task) {
                return Poll::Ready(Err(Problem::Cut));
            }
            let done = download.as_mut().poll(task);
            if received.load(Ordering::Relaxed) > MAX_BYTES {
                return Poll::Ready(Err(Problem::Forged));
            }
            done.map(|done| done.map_err(|error| of_download(&error)))
        }))
    }

    fn is_of(&self, setup: &[u8]) -> bool {
        self.update.verify(setup).is_ok()
    }

    fn prepare(&self, setup: &[u8]) -> Result<Box<dyn Setup + '_>, Problem> {
        let name = format!("Playprint-{}-setup.exe", self.version());
        let held = Held::write(&name, setup).map_err(|error| of_disk(&error))?;
        // Verified where it is, now that nobody can change it.
        let written = held.read().map_err(|error| of_disk(&error))?;
        let verified = self.update.verify(&written);
        verified.map_err(|error| of_download(&error))?;
        if !written.starts_with(PROGRAM) {
            return Err(Problem::Forged);
        }
        let started = held::own_process().and_then(|own| held.start(&own, arguments));
        let mut setup = Started {
            running: started.map_err(|error| of_disk(&error))?,
            app: &self.app,
        };
        match setup.running.wait_until_ready(READY_PATIENCE) {
            Ok(()) => Ok(Box::new(setup)),
            Err(stop) => Err(setup.end().err().unwrap_or_else(|| of_stop(&stop))),
        }
    }
}

struct Started<'a, R: Runtime> {
    running: Running,
    app: &'a AppHandle<R>,
}

impl<R: Runtime> Setup for Started<'_, R> {
    fn authorize(&mut self, held: Instant) -> Problem {
        let decided = self.running.authorize(held, || hide_icon(self.app));
        let Err(stop) = decided else { held::end_now() };
        // Without waiting: it is asked after the icon was, of the same thread.
        let app = self.app.clone();
        thread::spawn(move || tray::set_visible(&app, true));
        of_stop(&stop)
    }

    fn end(&mut self) -> Result<(), Problem> {
        self.running.end().map_err(|_| Problem::Lingers)
    }
}

fn of_check(error: &Error) -> Problem {
    match error {
        Error::Serialization(_)
        | Error::Semver(_)
        | Error::UrlParse(_)
        | Error::TargetNotFound(_)
        | Error::TargetsNotFound(_) => Problem::Unreadable,
        _ => Problem::Unavailable,
    }
}

fn of_download(error: &Error) -> Problem {
    match error {
        Error::Reqwest(error) if error.is_connect() => Problem::Offline,
        Error::Reqwest(_) => Problem::Cut,
        Error::Network(_) => Problem::Unavailable,
        Error::Minisign(_)
        | Error::Base64(_)
        | Error::SignatureUtf8(_)
        | Error::SignedVersionMismatch { .. }
        | Error::MissingSignedVersion => Problem::Forged,
        _ => Problem::Cut,
    }
}

pub(super) fn arguments(signals: &Signals) -> String {
    let Signals {
        ready,
        decision,
        ending,
    } = signals;
    format!("{ARGUMENTS} {READY}{ready} {DECISION}{decision} {ENDING}{ending}")
}

/// Else it stays near the clock until the mouse goes over it, once Playprint ended.
fn hide_icon<R: Runtime>(app: &AppHandle<R>) {
    let (hidden, is_hidden) = mpsc::channel();
    let app = app.clone();
    // Asked of the thread of the window, which may be waiting for the end of this.
    thread::spawn(move || {
        tray::set_visible(&app, false);
        let _ = hidden.send(());
    });
    let _ = is_hidden.recv_timeout(ICON_PATIENCE);
}

/// Why this Playprint stays.
fn of_stop(stop: &Stop) -> Problem {
    match stop {
        Stop::Ended(NO_ROOM) => Problem::Full,
        Stop::Ended(NOT_OURS) => Problem::Elsewhere,
        _ => Problem::Stopped,
    }
}

fn of_disk(error: &io::Error) -> Problem {
    match error.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => Problem::Full,
        _ => Problem::Refused,
    }
}

#[cfg(test)]
mod tests;
