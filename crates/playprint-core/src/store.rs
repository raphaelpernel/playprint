//! Local SQLite storage.

use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::engine::{Change, GameId};
use crate::report::{Segment, SessionRecord};
use crate::rules::Rules;

/// One entry per version, applied in order. Never edit a released entry.
const MIGRATIONS: &[&str] = &[
    "
    CREATE TABLE games (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        name TEXT NOT NULL,
        path TEXT NOT NULL,
        created_utc_ms INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE rules (
        path_key TEXT PRIMARY KEY,
        game_id INTEGER NOT NULL REFERENCES games(id)
    ) STRICT;
    CREATE TABLE sessions (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        game_id INTEGER NOT NULL REFERENCES games(id),
        closed INTEGER NOT NULL DEFAULT 0 CHECK (closed IN (0, 1))
    ) STRICT;
    CREATE UNIQUE INDEX one_open_session ON sessions(closed) WHERE closed = 0;
    CREATE TABLE segments (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        session_id INTEGER NOT NULL REFERENCES sessions(id),
        start_utc_ms INTEGER NOT NULL,
        end_utc_ms INTEGER NOT NULL,
        duration_ms INTEGER NOT NULL CHECK (duration_ms >= 0)
    ) STRICT;
    CREATE INDEX segments_by_session ON segments(session_id);
",
    "
    ALTER TABLE games ADD COLUMN ignored INTEGER NOT NULL DEFAULT 0 CHECK (ignored IN (0, 1));
    CREATE TABLE preferences (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
    ) STRICT;
",
];

const PAUSED: &str = "paused";

/// Short, so that a locked database cannot delay the observations.
const WRITE_PATIENCE: Duration = Duration::from_millis(250);

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("Ce fichier est déjà associé à « {0} ».")]
    AlreadyAssociated(String),
    #[error("Ce fichier est déjà associé à « {0} », un jeu que tu ignores.")]
    AlreadyIgnored(String),
    #[error("Ce jeu n'existe plus.")]
    UnknownGame,
    #[error(
        "Tes données n'ont pas pu être sauvegardées avant leur mise à jour. Elles n'ont pas été modifiées ({0})."
    )]
    Backup(String),
    #[error(
        "Tes données viennent d'une version plus récente de Playprint. Installe la dernière version pour les ouvrir."
    )]
    NewerDatabase,
    #[error("Les données locales ne sont pas accessibles ({0}).")]
    Sqlite(#[from] rusqlite::Error),
    #[error("Le dossier des données n'est pas accessible ({0}).")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Game {
    pub id: GameId,
    pub name: String,
    pub path: String,
    pub ignored: bool,
}

pub struct Store {
    connection: Connection,
}

impl Store {
    /// Opens or creates the database, updates it, then closes a session left
    /// open by a crash at its last saved point.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let mut connection = Connection::open(path)?;
        // Checked before anything can write to the file.
        let version = version(&connection)?;
        if version > MIGRATIONS.len() {
            return Err(StoreError::NewerDatabase);
        }
        connection.busy_timeout(WRITE_PATIENCE)?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "FULL")?;
        connection.pragma_update(None, "foreign_keys", true)?;
        if (1..MIGRATIONS.len()).contains(&version) {
            back_up(&connection, path, version)
                .map_err(|error| StoreError::Backup(error.to_string()))?;
        }
        for (index, migration) in MIGRATIONS.iter().enumerate().skip(version) {
            let transaction = connection.transaction()?;
            transaction.execute_batch(migration)?;
            transaction.pragma_update(None, "user_version", index as i64 + 1)?;
            transaction.commit()?;
        }
        connection.execute("UPDATE sessions SET closed = 1 WHERE closed = 0", [])?;
        Ok(Self { connection })
    }

    pub fn add_game(
        &mut self,
        name: &str,
        path: &str,
        keys: &[String],
        now_utc_ms: i64,
    ) -> Result<GameId, StoreError> {
        let transaction = self.connection.transaction()?;
        check_free(&transaction, keys, None)?;
        transaction.execute(
            "INSERT INTO games (name, path, created_utc_ms) VALUES (?1, ?2, ?3)",
            params![name, path, now_utc_ms],
        )?;
        let id = transaction.last_insert_rowid();
        add_rules(&transaction, id, keys)?;
        transaction.commit()?;
        Ok(id)
    }

    /// The game keeps its name and its sessions; only `keys` count from now
    /// on. Returns false if they are the ones it already had.
    pub fn change_file(
        &mut self,
        game: GameId,
        path: &str,
        keys: &[String],
    ) -> Result<bool, StoreError> {
        let transaction = self.connection.transaction()?;
        check_free(&transaction, keys, Some(game))?;
        if transaction.execute(
            "UPDATE games SET path = ?1 WHERE id = ?2",
            params![path, game],
        )? == 0
        {
            return Err(StoreError::UnknownGame);
        }
        let mut before: Vec<String> = transaction
            .prepare("SELECT path_key FROM rules WHERE game_id = ?1")?
            .query_map([game], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        let mut after = keys.to_vec();
        before.sort();
        after.sort();
        let changed = before != after;
        if changed {
            transaction.execute("DELETE FROM rules WHERE game_id = ?1", [game])?;
            add_rules(&transaction, game, keys)?;
        }
        transaction.commit()?;
        Ok(changed)
    }

    pub fn set_ignored(&mut self, game: GameId, ignored: bool) -> Result<(), StoreError> {
        match self.connection.execute(
            "UPDATE games SET ignored = ?1 WHERE id = ?2",
            params![ignored, game],
        )? {
            0 => Err(StoreError::UnknownGame),
            _ => Ok(()),
        }
    }

    /// Whether the player paused the tracking, even in a previous run.
    pub fn paused(&self) -> Result<bool, StoreError> {
        let value: Option<String> = self
            .connection
            .query_row(
                "SELECT value FROM preferences WHERE key = ?1",
                [PAUSED],
                |row| row.get(0),
            )
            .optional()?;
        Ok(value.as_deref() == Some("1"))
    }

    pub fn set_paused(&mut self, paused: bool) -> Result<(), StoreError> {
        self.connection.execute(
            "INSERT INTO preferences (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            [PAUSED, if paused { "1" } else { "0" }],
        )?;
        Ok(())
    }

    pub fn games(&self) -> Result<Vec<Game>, StoreError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT id, name, path, ignored FROM games ORDER BY name COLLATE NOCASE, id",
        )?;
        let games = statement.query_map([], |row| {
            Ok(Game {
                id: row.get(0)?,
                name: row.get(1)?,
                path: row.get(2)?,
                ignored: row.get(3)?,
            })
        })?;
        Ok(games.collect::<Result<_, _>>()?)
    }

    pub fn rules(&self) -> Result<Rules, StoreError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT path_key, game_id, ignored FROM rules JOIN games ON id = game_id",
        )?;
        let mut rows = statement.query([])?;
        let mut rules = Rules::default();
        while let Some(row) = rows.next()? {
            if row.get(2)? {
                rules.ignored.insert(row.get(0)?);
            } else {
                rules.exact.insert(row.get(0)?, row.get(1)?);
            }
        }
        Ok(rules)
    }

    /// Applies every change, or none of them.
    pub fn apply(&mut self, changes: &[Change]) -> Result<(), StoreError> {
        if changes.is_empty() {
            return Ok(());
        }
        let transaction = self.connection.transaction()?;
        for change in changes {
            apply_one(&transaction, change)?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// Every session, oldest first.
    pub fn sessions(&self) -> Result<Vec<SessionRecord>, StoreError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT s.id, s.game_id, s.closed, g.start_utc_ms, g.end_utc_ms, g.duration_ms
             FROM sessions s JOIN segments g ON g.session_id = s.id
             ORDER BY s.id, g.id",
        )?;
        let mut rows = statement.query([])?;
        let mut sessions: Vec<SessionRecord> = Vec::new();
        while let Some(row) = rows.next()? {
            let id = row.get(0)?;
            if sessions.last().is_none_or(|session| session.id != id) {
                sessions.push(SessionRecord {
                    id,
                    game: row.get(1)?,
                    closed: row.get(2)?,
                    segments: Vec::new(),
                });
            }
            if let Some(session) = sessions.last_mut() {
                session.segments.push(Segment {
                    start_utc_ms: row.get(3)?,
                    end_utc_ms: row.get(4)?,
                    duration_ms: row.get::<_, i64>(5)? as u64,
                });
            }
        }
        Ok(sessions)
    }
}

/// Copies the database as it is, next to it, before its schema changes. An
/// older copy of the same version is only replaced by a complete one.
fn back_up(connection: &Connection, path: &Path, version: usize) -> Result<(), StoreError> {
    let copy = path.with_extension(format!("v{version}.bak"));
    let partial = path.with_extension(format!("v{version}.bak.tmp"));
    if partial.exists() {
        std::fs::remove_file(&partial)?;
    }
    connection.execute("VACUUM INTO ?1", [partial.to_string_lossy()])?;
    // SQLite does not promise that this file has reached the disk.
    std::fs::File::options()
        .write(true)
        .open(&partial)?
        .sync_all()?;
    std::fs::rename(&partial, &copy)?;
    Ok(())
}

/// Refuses keys that belong to a game other than `except`.
fn check_free(
    transaction: &Transaction,
    keys: &[String],
    except: Option<GameId>,
) -> Result<(), StoreError> {
    for key in keys {
        let owner: Option<(GameId, String, bool)> = transaction
            .query_row(
                "SELECT id, name, ignored FROM games JOIN rules ON game_id = id
                 WHERE path_key = ?1",
                [key],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        match owner {
            Some((id, name, ignored)) if Some(id) != except => {
                return Err(if ignored {
                    StoreError::AlreadyIgnored(name)
                } else {
                    StoreError::AlreadyAssociated(name)
                });
            }
            _ => {}
        }
    }
    Ok(())
}

fn add_rules(transaction: &Transaction, game: GameId, keys: &[String]) -> rusqlite::Result<()> {
    for key in keys {
        transaction.execute(
            "INSERT INTO rules (path_key, game_id) VALUES (?1, ?2)",
            params![key, game],
        )?;
    }
    Ok(())
}

fn version(connection: &Connection) -> Result<usize, StoreError> {
    let version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    usize::try_from(version).map_err(|_| StoreError::NewerDatabase)
}

fn apply_one(transaction: &Transaction, change: &Change) -> rusqlite::Result<()> {
    let changed = match *change {
        Change::Open { game } => {
            transaction.execute("INSERT INTO sessions (game_id) VALUES (?1)", [game])?
        }
        Change::StartSegment { start_utc_ms } => transaction.execute(
            "INSERT INTO segments (session_id, start_utc_ms, end_utc_ms, duration_ms)
             SELECT id, ?1, ?1, 0 FROM sessions WHERE closed = 0",
            [start_utc_ms],
        )?,
        Change::Extend {
            end_utc_ms,
            duration_ms,
        } => transaction.execute(
            "UPDATE segments SET end_utc_ms = ?1, duration_ms = ?2 WHERE id = (
                 SELECT max(g.id) FROM segments g
                 JOIN sessions s ON s.id = g.session_id WHERE s.closed = 0)",
            params![end_utc_ms, duration_ms as i64],
        )?,
        Change::Close => {
            transaction.execute("UPDATE sessions SET closed = 1 WHERE closed = 0", [])?
        }
    };
    // A change that finds no open session is a bug, not something to ignore.
    if changed == 1 {
        Ok(())
    } else {
        Err(rusqlite::Error::StatementChangedRows(changed))
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    fn open(folder: &TempDir) -> Store {
        Store::open(&folder.path().join("data").join("playprint.db")).unwrap()
    }

    fn add(store: &mut Store, name: &str, key: &str) -> Result<GameId, StoreError> {
        store.add_game(name, key, &[key.to_owned()], 0)
    }

    fn play(game: GameId) -> [Change; 3] {
        [
            Change::Open { game },
            Change::StartSegment {
                start_utc_ms: 1_000,
            },
            Change::Extend {
                end_utc_ms: 61_000,
                duration_ms: 60_000,
            },
        ]
    }

    #[test]
    fn an_open_session_is_closed_at_its_last_saved_point() {
        let folder = TempDir::new().unwrap();
        let mut store = open(&folder);
        let game = add(&mut store, "A", r"c:\a.exe").unwrap();
        store.apply(&play(game)).unwrap();
        assert!(!store.sessions().unwrap()[0].closed);
        drop(store);

        let store = open(&folder);
        let sessions = store.sessions().unwrap();
        assert_eq!(sessions.len(), 1);
        assert!(sessions[0].closed);
        assert_eq!(sessions[0].segments[0].end_utc_ms, 61_000);
        assert_eq!(sessions[0].duration_ms(), 60_000);
        assert_eq!(store.games().unwrap()[0].name, "A");
        assert_eq!(version(&store.connection).unwrap(), MIGRATIONS.len());
    }

    #[test]
    fn a_failed_batch_leaves_nothing() {
        let folder = TempDir::new().unwrap();
        let mut store = open(&folder);
        let game = add(&mut store, "A", r"c:\a.exe").unwrap();
        let mut changes = play(game).to_vec();
        changes.push(Change::Open { game }); // refused: one is already open
        assert!(store.apply(&changes).is_err());
        assert!(store.sessions().unwrap().is_empty());
        assert!(store.apply(&[Change::Close]).is_err());
    }

    #[test]
    fn a_newer_database_is_left_untouched() {
        let folder = TempDir::new().unwrap();
        let path = folder.path().join("playprint.db");
        let connection = Connection::open(&path).unwrap();
        connection.pragma_update(None, "user_version", 99).unwrap();
        drop(connection);
        let before = std::fs::read(&path).unwrap();
        assert!(matches!(Store::open(&path), Err(StoreError::NewerDatabase)));
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }

    #[test]
    fn a_file_belongs_to_one_game() {
        let folder = TempDir::new().unwrap();
        let mut store = open(&folder);
        add(&mut store, "A", r"c:\a.exe").unwrap();
        let error = add(&mut store, "B", r"c:\a.exe").unwrap_err();
        assert_eq!(error.to_string(), "Ce fichier est déjà associé à « A ».");
        assert_eq!(store.games().unwrap().len(), 1);
    }

    #[test]
    fn a_file_that_is_not_a_database_is_an_error() {
        let folder = TempDir::new().unwrap();
        let path = folder.path().join("playprint.db");
        std::fs::write(
            &path,
            "not a database, but long enough to be read".repeat(50),
        )
        .unwrap();
        assert!(Store::open(&path).is_err());
    }
}
