//! What the database refused, kept in one small file beside it until it accepts
//! it, or until the next start takes it back.
//!
//! The file names the exact state of the database that it completes (`Mark`).
//! `Store::open` takes it back only if that state is still there, in the
//! transaction that changes it: applied once, the file does not match any more,
//! whatever became of it. That also holds for a write that SQLite said it had
//! refused and that did reach the disk.
//!
//! It holds game numbers and times: no name, no path, nothing of other programs.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::engine::Change;

/// After the name of the database, like the files of SQLite itself.
pub(crate) const SUFFIX: &str = "-waiting";
/// Where it is written first.
pub(crate) const UNFINISHED_SUFFIX: &str = "-waiting.tmp";
/// Thousands of sessions. More is not ours.
const MAX_BYTES: u64 = 1 << 20;
/// Another program, often an antivirus, may hold it for a moment.
const TRIES: u32 = 10;
const BETWEEN_TRIES: Duration = Duration::from_millis(if cfg!(test) { 5 } else { 100 });

/// Changes with every session, every segment and every pause written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Mark {
    /// The last numbers given, never given again.
    session: i64,
    segment: i64,
    /// The session that is not over.
    open: Option<i64>,
    /// The last segment: its start, its end, its duration.
    last: Option<(i64, i64, i64)>,
    paused: bool,
}

impl Mark {
    /// `paused` is the name of that preference.
    pub fn of(connection: &Connection, paused: &str) -> rusqlite::Result<Self> {
        let (session, segment, open, paused) = connection
            .prepare_cached(
                "SELECT
                    (SELECT seq FROM main.sqlite_sequence WHERE name = 'sessions'),
                    (SELECT seq FROM main.sqlite_sequence WHERE name = 'segments'),
                    (SELECT id FROM main.sessions WHERE closed = 0),
                    EXISTS (SELECT 1 FROM main.preferences WHERE key = ?1 AND value = '1')",
            )?
            .query_row([paused], |row| {
                let number = |place| {
                    row.get::<_, Option<i64>>(place)
                        .map(Option::unwrap_or_default)
                };
                Ok((number(0)?, number(1)?, row.get(2)?, row.get(3)?))
            })?;
        let last = connection
            .prepare_cached(
                "SELECT start_utc_ms, end_utc_ms, duration_ms FROM main.segments
                 ORDER BY id DESC LIMIT 1",
            )?
            .query_row([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .optional()?;
        Ok(Self {
            session,
            segment,
            open,
            last,
            paused,
        })
    }

    /// What is written of the last segment, the only one that can still grow.
    pub fn saved_ms(&self) -> u64 {
        let duration = self.last.map_or(0, |(_, _, duration)| duration);
        u64::try_from(duration).unwrap_or(0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Waiting {
    pub mark: Mark,
    /// In order. They end the session they leave open.
    pub changes: Vec<Change>,
    /// The pause that could not be written either.
    pub paused: Option<bool>,
}

impl Waiting {
    /// Whole at its place, or the earlier one stays.
    pub fn write(&self, database: &Path) -> io::Result<()> {
        let unfinished = beside(database, UNFINISHED_SUFFIX);
        let written = gone(fs::remove_file(&unfinished))
            .and_then(|()| File::create_new(&unfinished))
            .and_then(|mut file| {
                file.write_all(&serde_json::to_vec(self)?)?;
                file.sync_all()
            })
            .and_then(|()| fs::rename(&unfinished, beside(database, SUFFIX)));
        if written.is_err() {
            let _ = fs::remove_file(unfinished);
        }
        written
    }

    /// `None` if there is none, or if it is not one of ours. An error if it
    /// cannot be read now: what it holds may be good.
    pub fn read(database: &Path) -> io::Result<Option<Self>> {
        let path = beside(database, SUFFIX);
        let mut bytes = Vec::new();
        let read = patiently(|| {
            bytes.clear();
            File::open(&path)?
                .take(MAX_BYTES + 1)
                .read_to_end(&mut bytes)
        });
        match read {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            read => read?,
        };
        let waiting: Option<Self> = serde_json::from_slice(&bytes).ok();
        // Ending on anything else, it would leave a session open.
        let is_ours = |waiting: &Self| {
            bytes.len() as u64 <= MAX_BYTES
                && matches!(waiting.changes.last(), None | Some(Change::Close))
        };
        Ok(waiting.filter(is_ours))
    }

    /// Whether there is none any more.
    pub fn forget(database: &Path) -> bool {
        gone(fs::remove_file(beside(database, SUFFIX))).is_ok()
    }
}

fn beside(database: &Path, suffix: &str) -> PathBuf {
    let mut path = database.as_os_str().to_owned();
    path.push(suffix);
    path.into()
}

fn patiently<T>(mut action: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    for _ in 1..TRIES {
        match action() {
            Err(error) if error.kind() != ErrorKind::NotFound => thread::sleep(BETWEEN_TRIES),
            done => return done,
        }
    }
    action()
}

fn gone(removed: io::Result<()>) -> io::Result<()> {
    match removed {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}
