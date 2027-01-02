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

/// Where the clock of Windows starts, in 1601. A clock may be that wrong.
const FIRST_UTC_MS: i64 = -11_644_473_600_000;
/// The last day of the year 9999: the page and the calendar stop there.
const LAST_UTC_MS: i64 = 253_402_300_799_999;
const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// Nobody keeps a game in front longer without closing it once.
const LONGEST_MS: i64 = 366 * DAY_MS;
/// All the sessions together, counted by a clock that only goes forward: a
/// hundred years. A report shares them day by day, so an absurd sum would
/// never end.
const MOST_MS: i64 = 100 * LONGEST_MS;
const MOST_SEGMENTS: i64 = 2_000_000;

// What the time of a real backup looks like, from `engine.rs`.
//
// A duration comes from the monotonic clock, its two dates from the clock of
// Windows, which can be wrong and can be set back or forward at any moment. So
// a date in the future, an end a little before its start and segments whose
// dates overlap are all real, and refusing them would lose a good backup. They
// add nothing: a total is a sum of durations, the dates only share it between
// days.
//
// What a real backup never holds:
// - dates and a duration further apart than the clock can move inside one
//   segment. Between two observations a difference of more than 5 s ends it
//   (`MAX_GAP_MS`), and observations come every 2 s at most, but for the first
//   and the last ones (`OBSERVE_EVERY_MS`): 5 s for each 2 s, and 15 s;
// - segments of several sessions mixed: one ends before the next one opens.
//
// Twice the same start, end and duration is real too: the clock was set back by
// just the time that went by. Refusing it would refuse a good backup.
const WRONG_TIME: [&str; 3] = [
    "SELECT count(*) FROM segments
         WHERE start_utc_ms NOT BETWEEN ?1 AND ?2 OR end_utc_ms NOT BETWEEN ?1 AND ?2
            OR duration_ms NOT BETWEEN 0 AND ?3
            OR abs(end_utc_ms - start_utc_ms - duration_ms) > duration_ms * 5 / 2 + 15000",
    "SELECT count(*) FROM (SELECT session_id, lag(session_id) OVER (ORDER BY id) AS earlier
                           FROM segments)
         WHERE session_id < earlier",
    "SELECT count(*) > ?4 OR total(duration_ms) > ?5 FROM segments",
];

/// Each says how many rows are wrong. `length` counts characters.
const WRONG: [&str; 9] = [
    "SELECT count(*) FROM games WHERE id NOT BETWEEN 1 AND 4294967295
         OR length(name) > 4096 OR length(path) > 40000
         OR created_utc_ms NOT BETWEEN -11644473600000 AND 253402300799999",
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
    // What was running then ended at its last saved point, as when Playprint
    // starts after a crash: too short, it does not count. On both sides of the
    // comparison below.
    let mut before = read_sessions(&connection, None)?;
    for session in &mut before {
        session.closed = true;
    }

    connection.pragma_update(None, "foreign_keys", true)?;
    migrate(&mut connection, from)?;
    for query in WRONG {
        if connection.query_row(query, [], |row| row.get::<_, i64>(0))? != 0 {
            return Err(VaultError::Damaged);
        }
    }
    connection.execute("UPDATE sessions SET closed = 1", [])?;
    // What is installed here is only known by looking at this PC.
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
    let bounds = [
        FIRST_UTC_MS,
        LAST_UTC_MS,
        LONGEST_MS,
        MOST_SEGMENTS,
        MOST_MS,
    ];
    for query in WRONG_TIME {
        let mut statement = connection.prepare(query)?;
        for index in 1..=statement.parameter_count() {
            statement.raw_bind_parameter(index, bounds[index - 1])?;
        }
        let mut rows = statement.raw_query();
        let wrong: i64 = rows.next()?.map_or(Ok(0), |row| row.get(0))?;
        if wrong != 0 {
            return Err(VaultError::Damaged);
        }
    }
    Ok(())
}

/// Reads everything as the app will: what cannot be read there is refused here.
fn read_all(path: &Path) -> Result<Vec<SessionRecord>, VaultError> {
    let wrong = |_: StoreError| VaultError::Damaged;
    let store = Store::staged(path).map_err(wrong)?;
    store.games().map_err(wrong)?;
    Rules::build(&store.claims().map_err(wrong)?);
    store.theme().map_err(wrong)?;
    store.cover_download().map_err(wrong)?;
    store.hidden_games().map_err(wrong)?;
    // None at all is also what the player may want on the card.
    let on_card = store.card_choice().map_err(wrong)?.nickname;
    let names = [store.nickname().map_err(wrong)?, on_card];
    for name in names.into_iter().flatten().filter(|name| !name.is_empty()) {
        if checked_nickname(&name).ok().flatten() != Some(name) {
            return Err(VaultError::Damaged);
        }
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
