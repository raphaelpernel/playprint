//! Whether the database of a backup can be trusted, before anything uses it.

use std::path::Path;

use chrono::Utc;
use rusqlite::config::DbConfig;
use rusqlite::{Connection, ErrorCode, OpenFlags};

use super::{Summary, VaultError};
use crate::report::{SessionRecord, report};
use crate::rules::Rules;
use crate::store::{
    Store, StoreError, VERSION, migrate, read_sessions, schema, schema_of, version,
};
use crate::tracker::checked_nickname;

/// The last day of the year 9999: the page and the calendar stop there.
const LAST_UTC_MS: i64 = 253_402_300_799_999;
/// Nobody keeps a game in front longer without closing it once. A report shares
/// a segment day by day, so an absurd one would never end.
const LONGEST_MS: i64 = 366 * 24 * 60 * 60 * 1000;
const MOST_SEGMENTS: i64 = 2_000_000;

/// Each says how many rows are wrong. `length` counts characters.
const WRONG: [&str; 9] = [
    "SELECT count(*) FROM games WHERE id NOT BETWEEN 1 AND 4294967295
         OR length(name) > 4096 OR length(path) > 40000
         OR created_utc_ms NOT BETWEEN 0 AND 253402300799999",
    "SELECT count(*) FROM rules WHERE length(path_key) > 40000",
    "SELECT count(*) FROM titles WHERE length(source) > 100 OR length(source_id) > 4096
         OR length(folder) > 40000 OR length(folder_key) > 40000 OR length(file) > 40000",
    "SELECT count(*) FROM title_files WHERE length(path_key) > 40000",
    "SELECT count(*) FROM sessions WHERE id NOT BETWEEN 1 AND 9007199254740991",
    "SELECT count(*) FROM segments WHERE id NOT BETWEEN 1 AND 9007199254740991",
    "SELECT count(*) FROM preferences WHERE length(key) > 1000 OR length(value) > 1000",
    // A number close to the largest one would refuse the next session.
    "SELECT count(*) FROM sqlite_sequence WHERE typeof(seq) <> 'integer'
         OR seq NOT BETWEEN 0 AND 9007199254740991",
    "SELECT count(*) FROM games JOIN titles ON game_id = id
         WHERE instr(source_id, char(0)) > 0 OR instr(folder, char(0)) > 0",
];

impl From<rusqlite::Error> for VaultError {
    /// Of a file that is not the player's own data: it is the file that is
    /// wrong, unless the disk is.
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(ErrorCode::DiskFull) => Self::NotSaved(std::io::ErrorKind::StorageFull.into()),
            _ => Self::Damaged,
        }
    }
}

/// Checks the database at `path`, brings it to the current version, and makes
/// it ready to replace the current one. Only call it on a copy of ours.
pub(super) fn database(path: &Path, made_utc_ms: i64) -> Result<Summary, VaultError> {
    if !(0..=LAST_UTC_MS).contains(&made_utc_ms) {
        return Err(VaultError::Damaged);
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let mut connection = Connection::open_with_flags(path, flags)?;
    // Nothing written in the file may run anything.
    connection.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
    connection.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false)?;
    connection.pragma_update(None, "cell_size_check", true)?;

    let from = version(&connection).map_err(|error| match error {
        StoreError::NewerDatabase => VaultError::Damaged,
        StoreError::Sqlite(error) => error.into(),
        _ => VaultError::Damaged,
    })?;
    if from > VERSION {
        return Err(VaultError::Newer);
    }
    // The same tables and nothing else: neither a trigger nor a view.
    if from == 0 || schema(&connection)? != schema_of(from)? {
        return Err(VaultError::Damaged);
    }
    let text = |query: &str| connection.query_row(query, [], |row| row.get::<_, String>(0));
    if text("PRAGMA encoding")? != "UTF-8" || text("PRAGMA integrity_check(1)")? != "ok" {
        return Err(VaultError::Damaged);
    }
    if connection.prepare("PRAGMA foreign_key_check")?.exists([])? {
        return Err(VaultError::Damaged);
    }
    check_time(&connection)?;
    let before = read_sessions(&connection, None)?;

    connection.pragma_update(None, "foreign_keys", true)?;
    migrate(&mut connection, from)?;
    for query in WRONG {
        if connection.query_row(query, [], |row| row.get::<_, i64>(0))? != 0 {
            return Err(VaultError::Damaged);
        }
    }
    // What was running then ended at its last saved point. What is installed
    // here is only known by looking at this PC.
    connection.execute("UPDATE sessions SET closed = 1", [])?;
    connection.execute("UPDATE titles SET installed = 0", [])?;
    connection.pragma_update(None, "journal_mode", "DELETE")?;
    drop(connection);

    let after = read_all(path)?;
    let summary = summary(&after, made_utc_ms);
    // A migration never changes an hour.
    if summary != self::summary(&before, made_utc_ms) {
        return Err(VaultError::Damaged);
    }
    Ok(summary)
}

fn check_time(connection: &Connection) -> Result<(), VaultError> {
    let wrong: i64 = connection.query_row(
        "SELECT count(*) FROM segments
         WHERE start_utc_ms NOT BETWEEN 0 AND ?1 OR end_utc_ms NOT BETWEEN 0 AND ?1
            OR duration_ms NOT BETWEEN 0 AND ?2
            OR end_utc_ms - start_utc_ms NOT BETWEEN -?2 AND ?2",
        [LAST_UTC_MS, LONGEST_MS],
        |row| row.get(0),
    )?;
    let all: i64 = connection.query_row("SELECT count(*) FROM segments", [], |row| row.get(0))?;
    if wrong == 0 && all <= MOST_SEGMENTS {
        Ok(())
    } else {
        Err(VaultError::Damaged)
    }
}

/// Reads everything as the app will: what cannot be read there is refused here.
fn read_all(path: &Path) -> Result<Vec<SessionRecord>, VaultError> {
    let wrong = |_: StoreError| VaultError::Damaged;
    let store = Store::staged(path).map_err(wrong)?;
    store.games().map_err(wrong)?;
    Rules::build(&store.claims().map_err(wrong)?);
    store.theme().map_err(wrong)?;
    store.cover_download().map_err(wrong)?;
    let nickname = store.nickname().map_err(wrong)?;
    if let Some(name) = nickname
        && checked_nickname(&name).ok().flatten() != Some(name)
    {
        return Err(VaultError::Damaged);
    }
    store.sessions().map_err(wrong)
}

fn summary(sessions: &[SessionRecord], made_utc_ms: i64) -> Summary {
    let report = report(sessions, &Utc);
    Summary {
        made_utc_ms,
        games: report.by_game.len(),
        total_ms: report.total_ms,
        sessions: report.sessions,
        last_utc_ms: report
            .by_game
            .values()
            .filter_map(|game| game.last_utc_ms)
            .max(),
    }
}
