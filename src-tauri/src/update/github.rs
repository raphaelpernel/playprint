//! The releases of Playprint's public repository, through Tauri's updater.
//!
//! Nothing here says anything about the player: the address is always the same,
//! and carries not even the version. The plugin verifies the signature, and the
//! version written in it. What is added here is where a file may come from, how
//! long a silence may last, and how the setup is started.

use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::task::Poll;
use std::time::Duration;

use reqwest::redirect::Policy;
use tauri::{AppHandle, Runtime, Url, async_runtime};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

use super::{Cancel, Problem, Release, Source};
use crate::tray;

const HOST: &str = "github.com";
/// Where GitHub keeps the files of the releases.
const FILES: &str = ".githubusercontent.com";
const RELEASES: &str = "/raphaelpernel/playprint/releases/download/";
const MAX_REDIRECTS: usize = 5;
/// For the whole answer about the last version.
const CHECK_PATIENCE: Duration = Duration::from_secs(30);
const CONNECT_PATIENCE: Duration = Duration::from_secs(10);
/// Between two parts of the setup.
const SILENCE: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 30 });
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
                let host = url.host_str().unwrap_or_default();
                is_plain_https(url) && (host == HOST || host.ends_with(FILES))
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
        let trust = Trust::of(&self.endpoint().ok_or(Problem::NoSource)?);
        let (hops, app) = (trust.clone(), self.0.clone());
        let updater = self
            .0
            .updater_builder()
            .timeout(CHECK_PATIENCE)
            .version_comparator(|current, release| {
                release.version.pre.is_empty() && release.version.cmp_precedence(&current).is_gt()
            })
            .configure_client(move |client| {
                let hops = hops.clone();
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
            })
            // The arguments of this start would come back with the app, and
            // "--hidden" would hide the window that the player waits for.
            .restart_after_install(false)
            .installer_arg("/R")
            // Else it stays near the clock until the mouse goes over it.
            .on_before_exit(move || tray::set_visible(&app, false))
            .build()
            .map_err(|error| of_check(&error))?;
        let update = async_runtime::block_on(updater.check()).map_err(|error| of_check(&error))?;
        let Some(update) = update else {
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

    fn install(&self, setup: &[u8]) -> Problem {
        // Ends the app if the setup started.
        let done = self.update.install(setup);
        tray::set_visible(&self.app, true);
        done.map_or_else(|error| of_install(&error), |()| Problem::Refused)
    }
}

fn of_check(error: &Error) -> Problem {
    match error {
        Error::Reqwest(error) if error.is_decode() && !error.is_timeout() => Problem::Unreadable,
        Error::Reqwest(_) => Problem::Offline,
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
        error => of_install(error),
    }
}

fn of_install(error: &Error) -> Problem {
    use std::io::ErrorKind;
    match error {
        Error::Minisign(_)
        | Error::Base64(_)
        | Error::SignatureUtf8(_)
        | Error::SignedVersionMismatch { .. }
        | Error::MissingSignedVersion
        | Error::InvalidUpdaterFormat => Problem::Forged,
        Error::Io(error)
            if matches!(
                error.kind(),
                ErrorKind::StorageFull | ErrorKind::QuotaExceeded
            ) =>
        {
            Problem::Full
        }
        _ => Problem::Refused,
    }
}

#[cfg(test)]
mod tests;
