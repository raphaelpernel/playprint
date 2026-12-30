//! Local SQLite storage.

use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::engine::{Change, GameId};
use crate::report::{Segment, SessionRecord};

/// One entry per version, applied in order. Never edit a released entry.
const MIGRATIONS: &[&str] = &["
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
"];

/// Short, so that a locked database cannot delay the observations.
const WRITE_PATIENCE: Duration = Duration::from_millis(250);

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("Ce fichier est déjà associé à « {0} ».")]
    AlreadyAssociated(String),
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
        for key in keys {
            let owner = transaction
                .query_row(
                    "SELECT name FROM games JOIN rules ON game_id = id WHERE path_key = ?1",
                    [key],
                    |row| row.get(0),
                )
                .optional()?;
            if let Some(owner) = owner {
                return Err(StoreError::AlreadyAssociated(owner));
            }
        }
        transaction.execute(
            "INSERT INTO games (name, path, created_utc_ms) VALUES (?1, ?2, ?3)",
            params![name, path, now_utc_ms],
        )?;
        let id = transaction.last_insert_rowid();
        for key in keys {
            transaction.execute(
                "INSERT INTO rules (path_key, game_id) VALUES (?1, ?2)",
                params![key, id],
            )?;
        }
        transaction.commit()?;
        Ok(id)
    }

    pub fn games(&self) -> Result<Vec<Game>, StoreError> {
        let mut statement = self
            .connection
            .prepare_cached("SELECT id, name, path FROM games ORDER BY name COLLATE NOCASE, id")?;
        let games = statement.query_map([], |row| {
            Ok(Game {
                id: row.get(0)?,
                name: row.get(1)?,
                path: row.get(2)?,
            })
        })?;
        Ok(games.collect::<Result<_, _>>()?)
    }

    /// Normalized executable path to game.
    pub fn rules(&self) -> Result<HashMap<String, GameId>, StoreError> {
        let mut statement = self
            .connection
            .prepare_cached("SELECT path_key, game_id FROM rules")?;
        let rules = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rules.collect::<Result<_, _>>()?)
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
