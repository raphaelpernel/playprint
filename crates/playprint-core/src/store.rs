//! Local SQLite storage.

use std::collections::{BTreeSet, HashMap};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, ErrorCode, OpenFlags, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};

use crate::engine::{Change, GameId};
use crate::path::is_inside;
use crate::report::{Segment, SessionRecord};
use crate::rules::{Claim, TitleClaim};
use crate::sources::SourceId;
use crate::waiting::{Mark, Waiting};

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
    "
    CREATE TABLE titles (
        source TEXT NOT NULL,
        source_id TEXT NOT NULL,
        game_id INTEGER NOT NULL UNIQUE REFERENCES games(id),
        folder TEXT NOT NULL,
        folder_key TEXT NOT NULL,
        file TEXT,
        known INTEGER NOT NULL CHECK (known IN (0, 1)),
        installed INTEGER NOT NULL CHECK (installed IN (0, 1)),
        PRIMARY KEY (source, source_id)
    ) STRICT;
    CREATE TABLE title_files (
        game_id INTEGER NOT NULL REFERENCES titles(game_id),
        path_key TEXT NOT NULL,
        PRIMARY KEY (game_id, path_key)
    ) STRICT;
",
    "
    ALTER TABLE games ADD COLUMN confirmed INTEGER NOT NULL DEFAULT 0 CHECK (confirmed IN (0, 1));
",
    "
    ALTER TABLE games ADD COLUMN hidden INTEGER NOT NULL DEFAULT 0 CHECK (hidden IN (0, 1));
",
];

/// Only in a database that did not exist: an earlier one has neither row, which
/// is how someone who already plays is never asked anything.
const NEW_PLAYER: &str = "
    INSERT INTO preferences (key, value) VALUES ('first_launch', 'welcome'), ('tracking', '0');
";

const PAUSED: &str = "paused";
const THEME: &str = "theme";
const COVER_DOWNLOAD: &str = "cover_download";
const FIRST_LAUNCH: &str = "first_launch";
const TRACKING: &str = "tracking";
const NICKNAME: &str = "nickname";
const COVERS_FOLDER: &str = "covers_folder";
/// Absent until the player was told that Playprint asks for new versions.
const UPDATE_CHECK: &str = "update_check";
const UPDATE_CHECKED: &str = "update_checked";
const UPDATE_INSTALLING: &str = "update_installing";
const CARD_COVERS: &str = "card_covers";
const CARD_WITH_NICKNAME: &str = "card_with_nickname";
/// Absent while the card follows `NICKNAME`.
const CARD_NICKNAME: &str = "card_nickname";

/// What belongs to this PC rather than to the history: a restored backup never
/// changes them. `COVERS_FOLDER` is written by the restore itself.
const OF_THIS_PC: [&str; 7] = [
    TRACKING,
    FIRST_LAUNCH,
    PAUSED,
    COVERS_FOLDER,
    UPDATE_CHECK,
    UPDATE_CHECKED,
    UPDATE_INSTALLING,
];

/// The version this Playprint writes.
pub(crate) const VERSION: usize = MIGRATIONS.len();

/// Every table, each one after those that point at it.
const TABLES: [&str; 7] = [
    "title_files",
    "titles",
    "rules",
    "segments",
    "sessions",
    "preferences",
    "games",
];

/// The folder of the pictures, until a restore brings another one.
pub const FIRST_COVERS: &str = "covers";

/// `covers`, or `covers-` and a number: never anything that leads elsewhere.
pub fn is_covers_folder(name: &str) -> bool {
    let numbered = |number: &str| {
        (1..=9).contains(&number.len()) && number.bytes().all(|byte| byte.is_ascii_digit())
    };
    name == FIRST_COVERS || name.strip_prefix("covers-").is_some_and(numbered)
}

/// Short, so that a locked database cannot delay the observations.
const WRITE_PATIENCE: Duration = Duration::from_millis(if cfg!(test) { 20 } else { 250 });

/// What the player chose, not what is shown: `System` follows Windows.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    fn key(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

/// Where a new player is in the first launch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Step {
    Welcome,
    Games,
    Background,
}

impl Step {
    fn key(self) -> &'static str {
        match self {
            Self::Welcome => "welcome",
            Self::Games => "games",
            Self::Background => "background",
        }
    }
}

/// What the player decided on the games step, about the games it showed.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GamesChoice {
    pub kept: Vec<GameId>,
    pub left_out: Vec<GameId>,
    /// Whether missing pictures may be asked of Steam.
    pub pictures: bool,
}

/// What the player shows on the shared card, besides its games.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CardChoice {
    /// Else the initials of the games.
    pub covers: bool,
    pub with_nickname: bool,
    /// Written for the card. `None` follows the nickname of the settings.
    pub nickname: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("Ce fichier est déjà associé à « {0} ».")]
    AlreadyAssociated(String),
    #[error("Ce fichier est déjà associé à « {0} », un jeu que tu ignores.")]
    AlreadyIgnored(String),
    #[error(
        "Ce fichier est dans le dossier de plusieurs jeux détectés. Dans la liste des jeux, utilise « Choisir le fichier » sur le bon jeu, ou ignore l'autre."
    )]
    SeveralGames,
    #[error("Ce jeu n'existe plus.")]
    UnknownGame,
    #[error("Cette session n'existe plus.")]
    UnknownSession,
    #[error("Cette session est en cours. Elle pourra être supprimée une fois terminée.")]
    SessionRunning,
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
    /// File the player chose. Empty for a detected game without an answer.
    pub path: String,
    pub ignored: bool,
    /// Kept in the list of the first launch.
    pub confirmed: bool,
    /// The store title behind this game, installed or not.
    pub title: Option<TitleRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TitleRecord {
    pub source: SourceId,
    pub id: String,
    pub folder: String,
    /// File decided without the player.
    pub file: Option<String>,
    pub installed: bool,
}

/// An installed title, once it is decided which of its files is the game.
#[derive(Debug, Clone)]
pub struct FoundTitle {
    pub id: String,
    pub name: String,
    pub folder: String,
    pub folder_key: String,
    /// To show, and its keys. Both empty when the player has to choose.
    pub file: Option<String>,
    pub file_keys: Vec<String>,
    pub known: bool,
    /// Every program of the folder, relative to it.
    pub programs: Vec<String>,
}

/// Where a file added by hand went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Added {
    pub game: GameId,
    /// It answers for a game that was already detected.
    pub detected: bool,
}

/// What a setup is about to replace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installing {
    pub version: String,
    /// The version there before.
    pub from: String,
    /// The name of the copy made for it.
    pub copy: String,
}

pub struct Store {
    connection: Connection,
    path: PathBuf,
    /// The last state written, which names what may be added to it. Unknown in a
    /// damaged database, which may still be read in part.
    mark: Option<Mark>,
}

impl Store {
    /// Opens or creates the database, updates it, takes back what it refused
    /// before the last stop, then closes a session left open by a crash at its
    /// last saved point.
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
        if version == 0 {
            // All at once: stopped halfway, a new database would look like the
            // one of someone who already agreed to the tracking.
            let transaction = connection.transaction()?;
            for migration in MIGRATIONS {
                transaction.execute_batch(migration)?;
            }
            transaction.execute_batch(NEW_PLAYER)?;
            transaction.pragma_update(None, "user_version", MIGRATIONS.len() as i64)?;
            transaction.commit()?;
        }
        if version > 0 {
            migrate(&mut connection, version)?;
        }
        let waiting = Waiting::read(path)?;
        let mark = match start_over(&mut connection, waiting.as_ref()) {
            // Not what this database can hold: it must not keep it closed.
            Err(error) if waiting.is_some() && is_against_rules(&error) => {
                start_over(&mut connection, None)?
            }
            mark => mark?,
        };
        // Taken or not, it does not match any more.
        Waiting::forget(path);
        Ok(Self {
            connection,
            path: path.to_path_buf(),
            mark,
        })
    }

    /// Reads a database that was already checked and is not the player's own.
    pub(crate) fn staged(path: &Path) -> Result<Self, StoreError> {
        let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        Ok(Self {
            mark: Mark::of(&connection, PAUSED).ok(),
            path: path.to_path_buf(),
            connection,
        })
    }

    /// Closes a database that is about to move: all of it is in its one file.
    pub(crate) fn close_whole(self) -> Result<(), StoreError> {
        self.connection
            .pragma_update(None, "journal_mode", "DELETE")?;
        self.connection.close().map_err(|(_, error)| error)?;
        Ok(())
    }

    /// The folder of the pictures that go with these games.
    pub fn covers_folder(&self) -> Result<String, StoreError> {
        let saved = self.preference(COVERS_FOLDER)?;
        Ok(saved
            .filter(|name| is_covers_folder(name))
            .unwrap_or_else(|| FIRST_COVERS.into()))
    }

    /// Puts everything `staged` holds in place of everything here, or changes
    /// nothing: it is one transaction. Only what belongs to this PC stays.
    /// `between` is called in the middle, for the tests to fail there.
    pub(crate) fn replace_with(
        &mut self,
        staged: &Path,
        covers: &str,
        between: &mut dyn FnMut() -> std::io::Result<()>,
    ) -> Result<(), StoreError> {
        self.connection
            .execute("ATTACH ?1 AS staged", [staged.to_string_lossy()])?;
        let replaced = self.replace_rows(covers, between);
        // Once written, nothing may say that it is not.
        let _ = self.connection.execute("DETACH staged", []);
        if replaced.is_ok() {
            self.forget_waiting();
        }
        replaced
    }

    fn replace_rows(
        &mut self,
        covers: &str,
        between: &mut dyn FnMut() -> std::io::Result<()>,
    ) -> Result<(), StoreError> {
        let transaction = self.connection.transaction()?;
        transaction.pragma_update(None, "defer_foreign_keys", true)?;
        let mut kept = Vec::new();
        for key in OF_THIS_PC {
            let value: Option<String> = transaction
                .query_row(
                    "SELECT value FROM main.preferences WHERE key = ?1",
                    [key],
                    |row| row.get(0),
                )
                .optional()?;
            kept.push((key, value));
        }
        for table in TABLES {
            transaction.execute(&format!("DELETE FROM main.{table}"), [])?;
        }
        between()?;
        for table in TABLES {
            // Both were made by the same migrations: the columns are the same.
            transaction.execute(
                &format!("INSERT INTO main.{table} SELECT * FROM staged.{table}"),
                [],
            )?;
        }
        // So that the number of a deleted game or session is never given again.
        transaction.execute("DELETE FROM main.sqlite_sequence", [])?;
        transaction.execute(
            "INSERT INTO main.sqlite_sequence SELECT * FROM staged.sqlite_sequence",
            [],
        )?;
        for (key, value) in kept {
            transaction.execute("DELETE FROM main.preferences WHERE key = ?1", [key])?;
            if let Some(value) = value {
                save_preference(&transaction, key, &value)?;
            }
        }
        save_preference(&transaction, COVERS_FOLDER, covers)?;
        between()?;
        transaction.commit()?;
        self.note_mark();
        Ok(())
    }

    pub fn add_game(
        &mut self,
        name: &str,
        path: &str,
        keys: &[String],
        now_utc_ms: i64,
    ) -> Result<Added, StoreError> {
        let transaction = self.connection.transaction()?;
        check_free(&transaction, keys, None)?;
        let detected = title_waiting_for(&transaction, keys)?;
        let game = if let Some(game) = detected {
            transaction.execute(
                "UPDATE games SET name = ?1, path = ?2 WHERE id = ?3",
                params![name, path, game],
            )?;
            game
        } else {
            insert_game(&transaction, name, path, now_utc_ms)?
        };
        add_rules(&transaction, game, keys)?;
        transaction.commit()?;
        Ok(Added {
            game,
            detected: detected.is_some(),
        })
    }

    /// Records what one source found. A title joins the game it already is, or
    /// the game the player had associated in its folder; names, choices, hours
    /// and ignored games are never touched. `complete` says that a title that
    /// is not in `found` is no longer installed.
    pub fn apply_titles(
        &mut self,
        source: SourceId,
        found: &[FoundTitle],
        complete: bool,
        now_utc_ms: i64,
    ) -> Result<(), StoreError> {
        let transaction = self.connection.transaction()?;
        // The deepest folder first: a file belongs to the closest title.
        let mut found: Vec<_> = found.iter().collect();
        found.sort_by_key(|title| std::cmp::Reverse(title.folder_key.len()));
        if complete {
            transaction.execute(
                "UPDATE titles SET installed = 0 WHERE source = ?1",
                [source.key()],
            )?;
        }
        for title in found {
            let linked: Option<(GameId, String)> = transaction
                .query_row(
                    "SELECT game_id, folder_key FROM titles WHERE source = ?1 AND source_id = ?2",
                    [source.key(), &title.id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?;
            let game = match linked {
                Some((game, folder)) => {
                    if folder != title.folder_key {
                        move_choice(&transaction, game, &folder, title)?;
                    }
                    game
                }
                None => match game_chosen_in(&transaction, title)? {
                    Some(game) => game,
                    None => insert_game(&transaction, &title.name, "", now_utc_ms)?,
                },
            };
            transaction.execute(
                "INSERT INTO titles
                     (source, source_id, game_id, folder, folder_key, file, known, installed)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1)
                 ON CONFLICT (source, source_id) DO UPDATE SET
                     folder = excluded.folder, folder_key = excluded.folder_key,
                     file = excluded.file, known = excluded.known, installed = 1",
                params![
                    source.key(),
                    title.id,
                    game,
                    title.folder,
                    title.folder_key,
                    title.file,
                    title.known
                ],
            )?;
            transaction.execute("DELETE FROM title_files WHERE game_id = ?1", [game])?;
            for key in &title.file_keys {
                transaction.execute(
                    "INSERT OR IGNORE INTO title_files (game_id, path_key) VALUES (?1, ?2)",
                    params![game, key],
                )?;
            }
        }
        transaction.commit()?;
        Ok(())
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
        check_not_decided(&transaction, keys, game)?;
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

    /// A refresh of the stores never replaces this name.
    pub fn rename(&mut self, game: GameId, name: &str) -> Result<(), StoreError> {
        match self.connection.execute(
            "UPDATE games SET name = ?1 WHERE id = ?2",
            params![name, game],
        )? {
            0 => Err(StoreError::UnknownGame),
            _ => Ok(()),
        }
    }

    /// Removes a finished session and its segments, or nothing at all.
    pub fn delete_session(&mut self, session: i64) -> Result<(), StoreError> {
        let transaction = self.connection.transaction()?;
        let closed = transaction
            .query_row(
                "SELECT closed FROM sessions WHERE id = ?1",
                [session],
                |row| row.get(0),
            )
            .optional()?;
        match closed {
            None => return Err(StoreError::UnknownSession),
            Some(false) => return Err(StoreError::SessionRunning),
            Some(true) => {}
        }
        transaction.execute("DELETE FROM segments WHERE session_id = ?1", [session])?;
        transaction.execute("DELETE FROM sessions WHERE id = ?1", [session])?;
        transaction.commit()?;
        self.note_mark();
        Ok(())
    }

    /// Whether a missing cover may be asked of Steam. Yes until the player
    /// says no; anything but a clear yes is a no.
    pub fn cover_download(&self) -> Result<bool, StoreError> {
        Ok(self
            .preference(COVER_DOWNLOAD)?
            .is_none_or(|saved| saved == "1"))
    }

    pub fn set_cover_download(&mut self, allowed: bool) -> Result<(), StoreError> {
        self.set_preference(COVER_DOWNLOAD, if allowed { "1" } else { "0" })
    }

    /// Whether the player paused the tracking, even in a previous run.
    pub fn paused(&self) -> Result<bool, StoreError> {
        Ok(self.preference(PAUSED)?.as_deref() == Some("1"))
    }

    pub fn set_paused(&mut self, paused: bool) -> Result<(), StoreError> {
        let transaction = self.connection.transaction()?;
        write_pause(&transaction, paused)?;
        transaction.commit()?;
        self.note_mark();
        Ok(())
    }

    /// Whether the player agreed to the tracking. A database from before this
    /// question says nothing, and was already tracking.
    pub fn is_active(&self) -> Result<bool, StoreError> {
        Ok(self.preference(TRACKING)?.is_none_or(|saved| saved == "1"))
    }

    pub fn activate(&mut self) -> Result<(), StoreError> {
        self.set_preference(TRACKING, "1")
    }

    /// `None` once it is over, and for everyone who played before it existed.
    pub fn first_launch(&self) -> Result<Option<Step>, StoreError> {
        let saved = self.preference(FIRST_LAUNCH)?;
        Ok([Step::Welcome, Step::Games, Step::Background]
            .into_iter()
            .find(|step| saved.as_deref() == Some(step.key())))
    }

    pub fn set_step(&mut self, step: Step) -> Result<(), StoreError> {
        self.set_preference(FIRST_LAUNCH, step.key())
    }

    /// Records the games step and goes on to the next one, or does nothing.
    pub fn keep_games(&mut self, choice: &GamesChoice) -> Result<(), StoreError> {
        let transaction = self.connection.transaction()?;
        apply_choice(&transaction, choice)?;
        save_preference(&transaction, FIRST_LAUNCH, Step::Background.key())?;
        transaction.commit()?;
        Ok(())
    }

    /// Ends the first launch, or does nothing. `updates` is the answer about new
    /// versions, if the player saw the question.
    pub fn finish_first_launch(
        &mut self,
        activate: bool,
        choice: Option<&GamesChoice>,
        updates: Option<bool>,
    ) -> Result<(), StoreError> {
        let transaction = self.connection.transaction()?;
        if let Some(choice) = choice {
            apply_choice(&transaction, choice)?;
        }
        if activate {
            save_preference(&transaction, TRACKING, "1")?;
        }
        if let Some(updates) = updates {
            save_preference(&transaction, UPDATE_CHECK, if updates { "1" } else { "0" })?;
        }
        save_preference(&transaction, FIRST_LAUNCH, "done")?;
        transaction.commit()?;
        Ok(())
    }

    /// Whether Playprint may ask by itself if a new version exists. `None`
    /// until the player was told; anything but a clear yes is a no.
    pub fn update_check(&self) -> Result<Option<bool>, StoreError> {
        Ok(self.preference(UPDATE_CHECK)?.map(|saved| saved == "1"))
    }

    pub fn set_update_check(&mut self, allowed: bool) -> Result<(), StoreError> {
        self.set_preference(UPDATE_CHECK, if allowed { "1" } else { "0" })
    }

    /// The last time GitHub answered.
    pub fn update_checked(&self) -> Result<Option<i64>, StoreError> {
        Ok(self
            .preference(UPDATE_CHECKED)?
            .and_then(|saved| saved.parse().ok()))
    }

    pub fn set_update_checked(&mut self, utc_ms: i64) -> Result<(), StoreError> {
        self.set_preference(UPDATE_CHECKED, &utc_ms.to_string())
    }

    /// The setup that is about to replace this Playprint. Being there proves
    /// nothing: it may not have been removed after a refusal.
    pub fn set_update_installing(
        &mut self,
        installing: Option<&Installing>,
    ) -> Result<(), StoreError> {
        match installing {
            Some(Installing {
                version,
                from,
                copy,
            }) => self.set_preference(UPDATE_INSTALLING, &format!("{version}\n{from}\n{copy}")),
            None => {
                self.connection.execute(
                    "DELETE FROM preferences WHERE key = ?1",
                    [UPDATE_INSTALLING],
                )?;
                Ok(())
            }
        }
    }

    pub fn update_installing(&self) -> Result<Option<Installing>, StoreError> {
        let saved = self.preference(UPDATE_INSTALLING)?;
        Ok(saved.map(|saved| {
            let mut lines = saved.lines().map(str::to_owned);
            let mut next = || lines.next().unwrap_or_default();
            Installing {
                version: next(),
                from: next(),
                copy: next(),
            }
        }))
    }

    pub fn nickname(&self) -> Result<Option<String>, StoreError> {
        let saved = self.preference(NICKNAME)?;
        Ok(saved.filter(|name| !name.is_empty()))
    }

    pub fn set_nickname(&mut self, name: Option<&str>) -> Result<(), StoreError> {
        self.set_preference(NICKNAME, name.unwrap_or_default())
    }

    pub fn card_choice(&self) -> Result<CardChoice, StoreError> {
        let is_on = |key| -> Result<bool, StoreError> {
            Ok(self.preference(key)?.is_none_or(|saved| saved == "1"))
        };
        Ok(CardChoice {
            covers: is_on(CARD_COVERS)?,
            with_nickname: is_on(CARD_WITH_NICKNAME)?,
            nickname: self.preference(CARD_NICKNAME)?,
        })
    }

    pub fn set_card_choice(&mut self, choice: &CardChoice) -> Result<(), StoreError> {
        let transaction = self.connection.transaction()?;
        for (key, on) in [
            (CARD_COVERS, choice.covers),
            (CARD_WITH_NICKNAME, choice.with_nickname),
        ] {
            save_preference(&transaction, key, if on { "1" } else { "0" })?;
        }
        match &choice.nickname {
            Some(name) => save_preference(&transaction, CARD_NICKNAME, name)?,
            None => {
                transaction.execute("DELETE FROM preferences WHERE key = ?1", [CARD_NICKNAME])?;
            }
        }
        transaction.commit()?;
        Ok(())
    }

    /// The games that no shared card shows. Everything else ignores this.
    pub fn hidden_games(&self) -> Result<BTreeSet<GameId>, StoreError> {
        let mut statement = self
            .connection
            .prepare_cached("SELECT id FROM games WHERE hidden = 1")?;
        let games = statement.query_map([], |row| row.get(0))?;
        Ok(games.collect::<Result<_, _>>()?)
    }

    /// `hidden` is all of them: the others are shown.
    pub fn set_hidden_games(&mut self, hidden: &BTreeSet<GameId>) -> Result<(), StoreError> {
        let transaction = self.connection.transaction()?;
        transaction.execute("UPDATE games SET hidden = 0 WHERE hidden = 1", [])?;
        for game in hidden {
            transaction.execute("UPDATE games SET hidden = 1 WHERE id = ?1", [game])?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn theme(&self) -> Result<Theme, StoreError> {
        let saved = self.preference(THEME)?;
        let known = [Theme::Light, Theme::Dark]
            .into_iter()
            .find(|theme| saved.as_deref() == Some(theme.key()));
        Ok(known.unwrap_or_default())
    }

    pub fn set_theme(&mut self, theme: Theme) -> Result<(), StoreError> {
        self.set_preference(THEME, theme.key())
    }

    fn preference(&self, key: &str) -> Result<Option<String>, StoreError> {
        Ok(self
            .connection
            .query_row(
                "SELECT value FROM preferences WHERE key = ?1",
                [key],
                |row| row.get(0),
            )
            .optional()?)
    }

    fn set_preference(&mut self, key: &str, value: &str) -> Result<(), StoreError> {
        Ok(save_preference(&self.connection, key, value)?)
    }

    /// The first trace of Playprint on this PC: a game it knew, or a session.
    /// `None` until there is one.
    pub fn tracking_since(&self) -> Result<Option<i64>, StoreError> {
        Ok(self.connection.query_row(
            "SELECT min(first) FROM (
                 SELECT min(created_utc_ms) AS first FROM games
                 UNION ALL SELECT min(start_utc_ms) FROM segments)",
            [],
            |row| row.get(0),
        )?)
    }

    /// The same as if the hidden games had never been there: what is shared must
    /// not say when one of them was added or played.
    pub fn tracking_since_without(
        &self,
        hidden: &BTreeSet<GameId>,
    ) -> Result<Option<i64>, StoreError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT id, created_utc_ms FROM games
             UNION ALL SELECT game_id, min(start_utc_ms)
                 FROM segments JOIN sessions ON sessions.id = session_id GROUP BY game_id",
        )?;
        let mut first = None;
        let traces = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        for trace in traces {
            let (game, at): (GameId, i64) = trace?;
            if !hidden.contains(&game) {
                first = Some(first.map_or(at, |first: i64| first.min(at)));
            }
        }
        Ok(first)
    }

    pub fn games(&self) -> Result<Vec<Game>, StoreError> {
        let mut statement = self.connection.prepare_cached(
            "SELECT id, name, path, ignored, source, source_id, folder, file, installed, confirmed
             FROM games LEFT JOIN titles ON game_id = id
             ORDER BY name COLLATE NOCASE, id",
        )?;
        let games = statement.query_map([], |row| {
            let source: Option<String> = row.get(4)?;
            let title = match source.as_deref().and_then(SourceId::from_key) {
                None => None,
                Some(source) => Some(TitleRecord {
                    source,
                    id: row.get(5)?,
                    folder: row.get(6)?,
                    file: row.get(7)?,
                    installed: row.get(8)?,
                }),
            };
            Ok(Game {
                id: row.get(0)?,
                name: row.get(1)?,
                path: row.get(2)?,
                ignored: row.get(3)?,
                confirmed: row.get(9)?,
                title,
            })
        })?;
        Ok(games.collect::<Result<_, _>>()?)
    }

    /// What every game says about files, for `rules` to compare.
    pub fn claims(&self) -> Result<Vec<Claim>, StoreError> {
        let mut chosen = self.keys("SELECT game_id, path_key FROM rules")?;
        let mut files = self.keys("SELECT game_id, path_key FROM title_files")?;
        let mut statement = self.connection.prepare_cached(
            "SELECT id, ignored, folder_key, known
             FROM games LEFT JOIN titles ON game_id = id AND installed = 1",
        )?;
        let mut rows = statement.query([])?;
        let mut claims = Vec::new();
        while let Some(row) = rows.next()? {
            let game = row.get(0)?;
            let folder: Option<String> = row.get(2)?;
            let title = match folder {
                None => None,
                Some(folder) => Some(TitleClaim {
                    folder,
                    files: files.remove(&game).unwrap_or_default(),
                    known: row.get(3)?,
                }),
            };
            claims.push(Claim {
                game,
                ignored: row.get(1)?,
                chosen: chosen.remove(&game).unwrap_or_default(),
                title,
            });
        }
        Ok(claims)
    }

    fn keys(&self, query: &str) -> Result<HashMap<GameId, Vec<String>>, StoreError> {
        let mut statement = self.connection.prepare_cached(query)?;
        let mut rows = statement.query([])?;
        let mut keys: HashMap<GameId, Vec<String>> = HashMap::new();
        while let Some(row) = rows.next()? {
            keys.entry(row.get(0)?).or_default().push(row.get(1)?);
        }
        Ok(keys)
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
        self.note_mark();
        Ok(())
    }

    /// After each write of a session or of the pause. Outside of the transaction:
    /// reading a damaged part inside would undo a write that is good.
    fn note_mark(&mut self) {
        self.mark = Mark::of(&self.connection, PAUSED).ok();
    }

    /// Keeps beside the database what it refuses, for `open` to take back.
    /// `changes` are all those since the last ones it accepted, and end the
    /// session.
    pub(crate) fn keep_waiting(
        &self,
        changes: Vec<Change>,
        paused: Option<bool>,
    ) -> io::Result<()> {
        let mark = self.mark.clone().ok_or(io::ErrorKind::InvalidData)?;
        let waiting = Waiting {
            mark,
            changes,
            paused,
        };
        waiting.write(&self.path)
    }

    /// Whether nothing is kept there any more. What stays is for an earlier
    /// state: nobody takes it back.
    pub(crate) fn forget_waiting(&self) -> bool {
        Waiting::forget(&self.path)
    }

    /// What the database holds of the last segment.
    pub(crate) fn saved_ms(&self) -> u64 {
        self.mark.as_ref().map_or(0, Mark::saved_ms)
    }

    /// Every session, oldest first.
    pub fn sessions(&self) -> Result<Vec<SessionRecord>, StoreError> {
        Ok(read_sessions(&self.connection, None)?)
    }

    /// Those of one game, oldest first.
    pub fn sessions_of(&self, game: GameId) -> Result<Vec<SessionRecord>, StoreError> {
        Ok(read_sessions(&self.connection, Some(game))?)
    }
}

/// Of a database of any version: these columns have always been there.
pub(crate) fn read_sessions(
    connection: &Connection,
    game: Option<GameId>,
) -> rusqlite::Result<Vec<SessionRecord>> {
    let mut statement = connection.prepare_cached(
        "SELECT s.id, s.game_id, s.closed, g.start_utc_ms, g.end_utc_ms, g.duration_ms
         FROM sessions s JOIN segments g ON g.session_id = s.id
         WHERE ?1 IS NULL OR s.game_id = ?1
         ORDER BY s.id, g.id",
    )?;
    let mut rows = statement.query([game])?;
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

/// Brings a database from version `from` to the current one.
pub(crate) fn migrate(connection: &mut Connection, from: usize) -> rusqlite::Result<()> {
    for (index, migration) in MIGRATIONS.iter().enumerate().skip(from) {
        let transaction = connection.transaction()?;
        transaction.execute_batch(migration)?;
        transaction.pragma_update(None, "user_version", index as i64 + 1)?;
        transaction.commit()?;
    }
    Ok(())
}

/// Everything the schema of a database declares: kind, name, table and text.
pub(crate) type Schema = Vec<[String; 4]>;

pub(crate) fn schema(connection: &Connection) -> rusqlite::Result<Schema> {
    connection
        .prepare(
            "SELECT type, name, tbl_name, coalesce(sql, '') FROM sqlite_schema
             ORDER BY type, name",
        )?
        .query_map([], |row| {
            Ok([row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?])
        })?
        .collect()
}

/// What our own migrations make, up to `version`.
pub(crate) fn schema_of(version: usize) -> rusqlite::Result<Schema> {
    let connection = Connection::open_in_memory()?;
    for migration in &MIGRATIONS[..version] {
        connection.execute_batch(migration)?;
    }
    schema(&connection)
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

fn save_preference(connection: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    connection.execute(
        "INSERT INTO preferences (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        [key, value],
    )?;
    Ok(())
}

/// A game found while the list was on the screen is in neither part of the
/// choice, and stays as it is.
fn apply_choice(transaction: &Transaction, choice: &GamesChoice) -> rusqlite::Result<()> {
    for (games, ignored) in [(&choice.kept, false), (&choice.left_out, true)] {
        for game in games {
            transaction.execute(
                "UPDATE games SET ignored = ?1, confirmed = ?2 WHERE id = ?3",
                params![ignored, !ignored, game],
            )?;
        }
    }
    let pictures = if choice.pictures { "1" } else { "0" };
    save_preference(transaction, COVER_DOWNLOAD, pictures)
}

fn insert_game(
    transaction: &Transaction,
    name: &str,
    path: &str,
    now_utc_ms: i64,
) -> rusqlite::Result<GameId> {
    transaction.execute(
        "INSERT INTO games (name, path, created_utc_ms) VALUES (?1, ?2, ?3)",
        params![name, path, now_utc_ms],
    )?;
    Ok(transaction.last_insert_rowid())
}

/// The detected game that a file added by hand answers for: the installed
/// title around it, if the player has not chosen its file yet.
fn title_waiting_for(
    transaction: &Transaction,
    keys: &[String],
) -> Result<Option<GameId>, StoreError> {
    let mut statement = transaction.prepare(
        "SELECT id, name, ignored, folder_key FROM games JOIN titles ON game_id = id
         WHERE installed = 1 AND NOT EXISTS (SELECT 1 FROM rules WHERE rules.game_id = id)
         ORDER BY id",
    )?;
    let mut rows = statement.query([])?;
    let mut waiting = Vec::new();
    let mut ignored = None;
    while let Some(row) = rows.next()? {
        let folder: String = row.get(3)?;
        if !keys.iter().any(|key| is_inside(key, &folder)) {
            continue;
        }
        if row.get(2)? {
            ignored = Some(row.get(1)?);
        } else {
            waiting.push(row.get(0)?);
        }
    }
    match (&waiting[..], ignored) {
        ([game], _) => Ok(Some(*game)),
        ([], Some(name)) => Err(StoreError::AlreadyIgnored(name)),
        ([], None) => Ok(None),
        _ => Err(StoreError::SeveralGames),
    }
}

/// The game the player had associated by hand in the folder of a new title.
/// Of several: the one with the decided file, else the one with the same name,
/// else the oldest.
fn game_chosen_in(
    transaction: &Transaction,
    title: &FoundTitle,
) -> rusqlite::Result<Option<GameId>> {
    let mut statement = transaction.prepare(
        "SELECT id, name, path_key FROM games JOIN rules ON rules.game_id = id
         WHERE NOT EXISTS (SELECT 1 FROM titles WHERE titles.game_id = id)
         ORDER BY id",
    )?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, GameId>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
        ))
    })?;
    let mut inside = Vec::new();
    for row in rows {
        let row = row?;
        if is_inside(&row.2, &title.folder_key) {
            inside.push(row);
        }
    }
    let name = title.name.to_lowercase();
    let best = inside
        .iter()
        .find(|(_, _, key)| title.file_keys.contains(key))
        .or_else(|| inside.iter().find(|(_, own, _)| own.to_lowercase() == name))
        .or(inside.first());
    Ok(best.map(|(game, _, _)| *game))
}

/// The store moved this title: the file the player chose is now in the new
/// folder, if it is there at all.
fn move_choice(
    transaction: &Transaction,
    game: GameId,
    old_folder: &str,
    title: &FoundTitle,
) -> rusqlite::Result<()> {
    let keys: Vec<String> = transaction
        .prepare("SELECT path_key FROM rules WHERE game_id = ?1")?
        .query_map([game], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    for key in keys.iter().filter(|key| is_inside(key, old_folder)) {
        let relative = &key[old_folder.len() + 1..];
        let Some(program) = title
            .programs
            .iter()
            .find(|program| program.to_lowercase() == relative)
        else {
            continue;
        };
        let moved = format!("{}\\{relative}", title.folder_key);
        // Another game may already own the file at its new place.
        if transaction.execute(
            "UPDATE OR IGNORE rules SET path_key = ?1 WHERE path_key = ?2",
            [&moved, key],
        )? == 1
        {
            transaction.execute(
                "UPDATE games SET path = ?1 WHERE id = ?2",
                params![format!("{}\\{program}", title.folder), game],
            )?;
        }
    }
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

/// Refuses a file that already counts for another detected game. A file that
/// is in question between two titles is free: this is the answer.
fn check_not_decided(
    transaction: &Transaction,
    keys: &[String],
    game: GameId,
) -> Result<(), StoreError> {
    for key in keys {
        let mut statement = transaction.prepare(
            "SELECT id, name, ignored FROM title_files f
             JOIN titles t ON t.game_id = f.game_id AND installed = 1
             JOIN games ON id = f.game_id
             WHERE path_key = ?1
               AND (known = 1 OR NOT EXISTS (SELECT 1 FROM rules WHERE rules.game_id = id))",
        )?;
        let owners = statement
            .query_map([key], |row| {
                Ok((
                    row.get::<_, GameId>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, bool>(2)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        if let [(owner, name, ignored)] = &owners[..]
            && *owner != game
        {
            return Err(if *ignored {
                StoreError::AlreadyIgnored(name.clone())
            } else {
                StoreError::AlreadyAssociated(name.clone())
            });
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

pub(crate) fn version(connection: &Connection) -> Result<usize, StoreError> {
    let version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    usize::try_from(version).map_err(|_| StoreError::NewerDatabase)
}

/// The first write of a run, whole or not at all: what waited, if it is for this
/// very state, then the end of a session that a crash left open.
fn start_over(
    connection: &mut Connection,
    waiting: Option<&Waiting>,
) -> rusqlite::Result<Option<Mark>> {
    let transaction = connection.transaction()?;
    if let Some(waiting) = waiting
        && waiting.mark == Mark::of(&transaction, PAUSED)?
    {
        for change in &waiting.changes {
            apply_one(&transaction, change)?;
        }
        if let Some(paused) = waiting.paused {
            write_pause(&transaction, paused)?;
        }
    }
    transaction.execute("UPDATE sessions SET closed = 1 WHERE closed = 0", [])?;
    transaction.commit()?;
    Ok(Mark::of(connection, PAUSED).ok())
}

/// The changes themselves are wrong, whoever holds the database.
fn is_against_rules(error: &rusqlite::Error) -> bool {
    matches!(error, rusqlite::Error::StatementChangedRows(_))
        || error.sqlite_error_code() == Some(ErrorCode::ConstraintViolation)
}

fn write_pause(connection: &Connection, paused: bool) -> rusqlite::Result<()> {
    save_preference(connection, PAUSED, if paused { "1" } else { "0" })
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
impl Store {
    /// A disk without any room left: the files cannot grow any more, as SQLite
    /// itself sees it. What fits in the pages that are there still does, so they are
    /// filled first, with a game that no test looks at.
    pub(crate) fn fill_disk(&mut self, game: GameId) {
        self.connection
            .execute_batch(
                "PRAGMA synchronous = OFF;
                 PRAGMA max_page_count = 1;",
            )
            .unwrap();
        loop {
            let full = self.apply(&[
                Change::Open { game },
                Change::StartSegment { start_utc_ms: 1 },
                Change::Close,
            ]);
            if let Err(StoreError::Sqlite(error)) = full {
                assert_eq!(error.sqlite_error_code(), Some(ErrorCode::DiskFull));
                return;
            }
        }
    }

    pub(crate) fn free_disk(&mut self) {
        let free = "PRAGMA max_page_count = 1000000";
        self.connection.execute_batch(free).unwrap();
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
        let added = store.add_game(name, key, &[key.to_owned()], 0)?;
        Ok(added.game)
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
    fn a_restore_replaces_every_table() {
        let schema = schema_of(VERSION).unwrap();
        let mut tables: Vec<_> = schema
            .iter()
            .filter(|[kind, name, ..]| kind == "table" && name != "sqlite_sequence")
            .map(|[_, name, ..]| name.as_str())
            .collect();
        let mut known = TABLES.to_vec();
        tables.sort_unstable();
        known.sort_unstable();
        assert_eq!(tables, known, "add the new table to TABLES");
    }

    #[test]
    fn the_folder_of_the_pictures_never_leads_elsewhere() {
        for name in ["covers", "covers-1", "covers-123456789"] {
            assert!(is_covers_folder(name), "{name}");
        }
        for name in [
            "",
            "covers-",
            "covers-1234567890",
            "covers-1/..",
            r"covers\..",
            "..",
            r"\\pc\x",
        ] {
            assert!(!is_covers_folder(name), "{name}");
        }
        let folder = TempDir::new().unwrap();
        let mut store = open(&folder);
        assert_eq!(store.covers_folder().unwrap(), "covers");
        store
            .set_preference(COVERS_FOLDER, r"..\elsewhere")
            .unwrap();
        assert_eq!(store.covers_folder().unwrap(), "covers");
    }

    #[test]
    fn a_new_database_is_whole_or_does_not_exist() {
        let folder = TempDir::new().unwrap();
        let path = folder.path().join("playprint.db");
        // Refuses the fourth step of the creation, after the tables.
        let obstacle = Connection::open(&path).unwrap();
        obstacle
            .execute_batch("CREATE TABLE title_files (game_id INTEGER)")
            .unwrap();
        assert!(Store::open(&path).is_err());
        assert_eq!(version(&obstacle).unwrap(), 0);
        let games = obstacle.prepare("SELECT * FROM games").map(|_| ());
        assert!(games.is_err(), "no table is left behind");
        obstacle.execute_batch("DROP TABLE title_files").unwrap();
        let store = Store::open(&path).unwrap();
        assert!(!store.is_active().unwrap());
        assert_eq!(store.first_launch().unwrap(), Some(Step::Welcome));
    }

    #[test]
    fn the_theme_is_kept_and_follows_windows_by_default() {
        let folder = TempDir::new().unwrap();
        let mut store = open(&folder);
        assert_eq!(store.theme().unwrap(), Theme::System);
        for theme in [Theme::Dark, Theme::Light, Theme::System] {
            store.set_theme(theme).unwrap();
            drop(store);
            store = open(&folder);
            assert_eq!(store.theme().unwrap(), theme);
        }
        store.set_preference(THEME, "sepia").unwrap();
        assert_eq!(store.theme().unwrap(), Theme::System);
        assert!(!store.paused().unwrap());
    }

    #[test]
    fn the_tracking_starts_with_its_first_trace() {
        let folder = TempDir::new().unwrap();
        let mut store = open(&folder);
        assert_eq!(store.tracking_since().unwrap(), None);
        let key = r"c:\a.exe".to_owned();
        let added = store.add_game("A", &key, std::slice::from_ref(&key), 5_000);
        assert_eq!(store.tracking_since().unwrap(), Some(5_000));
        store.apply(&play(added.unwrap().game)).unwrap();
        assert_eq!(store.tracking_since().unwrap(), Some(1_000));
    }

    #[test]
    fn a_hidden_game_does_not_say_when_the_tracking_started() {
        let folder = TempDir::new().unwrap();
        let mut store = open(&folder);
        let mut add = |name: &str, at| {
            let key = format!(r"c:\{name}.exe");
            let added = store.add_game(name, &key, std::slice::from_ref(&key), at);
            added.unwrap().game
        };
        let (secret, shown) = (add("A", 500), add("B", 9_000));
        // Its session starts at 1 000, before the other game was known.
        store.apply(&play(secret)).unwrap();
        let without = |hidden: &[GameId]| {
            let hidden = hidden.iter().copied().collect();
            store.tracking_since_without(&hidden).unwrap()
        };
        assert_eq!(without(&[]), store.tracking_since().unwrap());
        assert_eq!(without(&[]), Some(500));
        assert_eq!(without(&[shown]), Some(500));
        // As if A had never been there.
        assert_eq!(without(&[secret]), Some(9_000));
        assert_eq!(without(&[secret, shown]), None);
    }

    fn add_session(store: &mut Store, game: GameId) -> i64 {
        store.apply(&play(game)).unwrap();
        store.apply(&[Change::Close]).unwrap();
        store.sessions().unwrap().last().unwrap().id
    }

    #[test]
    fn a_deleted_session_is_gone_with_its_segments_only() {
        let folder = TempDir::new().unwrap();
        let mut store = open(&folder);
        let game = add(&mut store, "A", r"c:\a.exe").unwrap();
        let (first, second) = (add_session(&mut store, game), add_session(&mut store, game));
        store.delete_session(first).unwrap();
        let left: i64 = store
            .connection
            .query_row("SELECT count(*) FROM segments", [], |row| row.get(0))
            .unwrap();
        assert_eq!((left, store.sessions().unwrap()[0].id), (1, second));
        assert!(matches!(
            store.delete_session(first),
            Err(StoreError::UnknownSession)
        ));
        // Its number is never given again.
        assert!(add_session(&mut store, game) > second);
        store.apply(&play(game)).unwrap();
        let running = store.sessions().unwrap().last().unwrap().id;
        assert!(matches!(
            store.delete_session(running),
            Err(StoreError::SessionRunning)
        ));
        assert_eq!(store.sessions().unwrap().len(), 3);
    }

    #[test]
    fn a_deletion_stopped_in_the_middle_leaves_the_session_whole() {
        let folder = TempDir::new().unwrap();
        let mut store = open(&folder);
        let game = add(&mut store, "A", r"c:\a.exe").unwrap();
        let session = add_session(&mut store, game);
        let before = store.sessions().unwrap();
        store
            .connection
            .execute_batch(
                "CREATE TEMP TRIGGER stop BEFORE DELETE ON sessions
                 BEGIN SELECT raise(ABORT, 'stopped'); END",
            )
            .unwrap();
        assert!(store.delete_session(session).is_err());
        assert_eq!(store.sessions().unwrap(), before);

        // The app dies between the two deletions: what is on the disk then.
        let data = folder.path().join("data");
        let crashed = TempDir::new().unwrap();
        let copy = |to: &Path| {
            std::fs::create_dir_all(to).unwrap();
            for file in std::fs::read_dir(&data).unwrap() {
                let file = file.unwrap();
                // The index of the log is locked, and made again when missing.
                if !file.file_name().to_string_lossy().ends_with("-shm") {
                    std::fs::copy(file.path(), to.join(file.file_name())).unwrap();
                }
            }
        };
        let transaction = store.connection.transaction().unwrap();
        transaction
            .execute("DELETE FROM segments WHERE session_id = ?1", [session])
            .unwrap();
        copy(&crashed.path().join("data"));
        drop(transaction);
        assert_eq!(open(&crashed).sessions().unwrap(), before);

        store.connection.execute_batch("DROP TRIGGER stop").unwrap();
        store.delete_session(session).unwrap();
        let after = TempDir::new().unwrap();
        copy(&after.path().join("data"));
        assert!(open(&after).sessions().unwrap().is_empty());
    }

    #[test]
    fn covers_may_be_downloaded_until_the_player_says_no() {
        let folder = TempDir::new().unwrap();
        let mut store = open(&folder);
        assert!(store.cover_download().unwrap());
        for allowed in [false, true] {
            store.set_cover_download(allowed).unwrap();
            drop(store);
            store = open(&folder);
            assert_eq!(store.cover_download().unwrap(), allowed);
        }
        store.set_preference(COVER_DOWNLOAD, "maybe").unwrap();
        assert!(!store.cover_download().unwrap());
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
