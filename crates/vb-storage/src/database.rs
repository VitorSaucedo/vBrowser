//! The browser's own database: one SQLite file in the profile.
//!
//! The schema version lives in SQLite's `user_version`. Each version adds its
//! tables in [`MIGRATIONS`]; a database from a newer version is refused, never
//! downgraded or overwritten.

use rusqlite::{Connection, Transaction, params};

use crate::text_search::search_text;
use crate::{Profile, Settings};

/// Database file name inside the profile.
pub(crate) const FILE_NAME: &str = "vbrowser.sqlite";

/// SQL that takes the schema from version `n` to `n + 1`, at index `n`.
const MIGRATIONS: &[&str] = &[
    // 1: settings as key/value text (see `Settings::to_pairs`).
    "CREATE TABLE settings (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL) STRICT;",
    // 2: browsing history (see `history`).
    "CREATE TABLE visits (
        id INTEGER PRIMARY KEY,
        url TEXT NOT NULL,
        title TEXT,
        visited_at INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX visits_by_time ON visits (visited_at, id);",
    // 3: sites with blocking turned off (see `sites`).
    "CREATE TABLE site_exceptions (site TEXT PRIMARY KEY NOT NULL, added_at INTEGER NOT NULL) STRICT;",
    // 4: filter lists downloaded into the profile (see `filter_lists`).
    "CREATE TABLE filter_lists (
        list TEXT PRIMARY KEY NOT NULL,
        version INTEGER NOT NULL,
        rules INTEGER NOT NULL,
        sha256 TEXT NOT NULL,
        etag TEXT,
        last_modified TEXT,
        expires_secs INTEGER NOT NULL,
        downloaded_at INTEGER NOT NULL,
        checked_at INTEGER NOT NULL
    ) STRICT;",
    // 5: page zoom chosen per site (see `zoom`).
    "CREATE TABLE site_zoom (site TEXT PRIMARY KEY NOT NULL, percent INTEGER NOT NULL) STRICT;",
    // 6: the tabs open when the browser last ran (see `session`).
    "CREATE TABLE session_tabs (
        position INTEGER PRIMARY KEY,
        url TEXT NOT NULL,
        title TEXT,
        active INTEGER NOT NULL
    ) STRICT;",
    // 7: saved pages (see `bookmarks`).
    "CREATE TABLE bookmarks (
        id INTEGER PRIMARY KEY,
        url TEXT NOT NULL UNIQUE,
        title TEXT NOT NULL,
        added_at INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX bookmarks_by_time ON bookmarks (added_at, id);",
    // 8: look up a URL's latest visit without scanning every visit.
    "CREATE INDEX visits_by_url_time ON visits (url, visited_at DESC, id DESC);",
    // 9: folded URL + title text for accent-insensitive search.
    "ALTER TABLE visits ADD COLUMN search_text TEXT NOT NULL DEFAULT '';
    ALTER TABLE bookmarks ADD COLUMN search_text TEXT NOT NULL DEFAULT '';",
    // 10: remember pinned tabs across restarts.
    "ALTER TABLE session_tabs ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0;",
];

/// Zero-based index of migration 9 in [`MIGRATIONS`].
const SEARCH_TEXT_MIGRATION: usize = 8;

/// Why the database cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    /// SQLite failed: unreadable or corrupt file, full disk...
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// The file was written by a newer Vbrowser; it is left untouched.
    #[error("the database has schema version {found}, newer than this version knows ({known})")]
    NewerSchema {
        /// The version in the file.
        found: u32,
        /// The newest version this build knows.
        known: u32,
    },
}

/// Settings read from the database, with the keys whose stored value was
/// invalid and fell back to its default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedSettings {
    /// The settings in effect.
    pub settings: Settings,
    /// Keys whose stored value was invalid.
    pub invalid: Vec<String>,
}

/// An open, up to date database.
#[derive(Debug)]
pub struct Database {
    pub(crate) connection: Connection,
}

impl Database {
    /// Opens the profile's database, creating it or bringing its schema up to
    /// date as needed.
    ///
    /// Writes go through SQLite's write-ahead log with `synchronous=NORMAL`,
    /// so recording a visit does not wait for the disk on the UI thread; a
    /// power cut may lose the last few writes, never corrupt the file.
    pub fn open(profile: &Profile) -> Result<Self, StorageError> {
        let database = Self::migrated(Connection::open(profile.database_path())?)?;
        database
            .connection
            .execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;")?;
        Ok(database)
    }

    /// A database that lives in memory only and is lost when dropped, for a
    /// temporary profile and for tests.
    pub fn in_memory() -> Result<Self, StorageError> {
        Self::migrated(Connection::open_in_memory()?)
    }

    fn migrated(connection: Connection) -> Result<Self, StorageError> {
        let known = MIGRATIONS.len() as u32;
        let found: u32 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if found > known {
            return Err(StorageError::NewerSchema { found, known });
        }
        // `found <= known`, so the slice start is in range.
        for (version, sql) in MIGRATIONS.iter().enumerate().skip(found as usize) {
            let transaction = connection.unchecked_transaction()?;
            transaction.execute_batch(sql)?;
            if version == SEARCH_TEXT_MIGRATION {
                backfill_search_text(&transaction)?;
            }
            transaction.pragma_update(None, "user_version", version as u32 + 1)?;
            transaction.commit()?;
        }
        Ok(Self { connection })
    }

    /// The stored settings; anything missing or invalid is at its default.
    pub fn load_settings(&self) -> Result<LoadedSettings, StorageError> {
        let mut statement = self.connection.prepare("SELECT key, value FROM settings")?;
        let pairs = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let (settings, invalid) = Settings::from_pairs(pairs);
        Ok(LoadedSettings { settings, invalid })
    }

    /// Stores every setting, all or none.
    pub fn save_settings(&self, settings: &Settings) -> Result<(), StorageError> {
        let transaction = self.connection.unchecked_transaction()?;
        for (key, value) in settings.to_pairs() {
            transaction.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2) \
                 ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }
}

/// Fills `search_text` for visits and bookmarks created before migration 9.
fn backfill_search_text(transaction: &Transaction<'_>) -> Result<(), StorageError> {
    let visits: Vec<(i64, String, Option<String>)> = {
        let mut statement = transaction.prepare("SELECT id, url, title FROM visits")?;
        statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
            .collect::<Result<_, _>>()?
    };
    {
        let mut update = transaction.prepare("UPDATE visits SET search_text = ?2 WHERE id = ?1")?;
        for (id, url, title) in visits {
            let folded = search_text(&url, title.as_deref());
            update.execute(params![id, folded])?;
        }
    }
    let bookmarks: Vec<(i64, String, String)> = {
        let mut statement = transaction.prepare("SELECT id, url, title FROM bookmarks")?;
        statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
            .collect::<Result<_, _>>()?
    };
    {
        let mut update =
            transaction.prepare("UPDATE bookmarks SET search_text = ?2 WHERE id = ?1")?;
        for (id, url, title) in bookmarks {
            let folded = search_text(&url, Some(&title));
            update.execute(params![id, folded])?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Blocking, IdleMinutes, SearchProvider};

    fn custom() -> Settings {
        Settings {
            search: SearchProvider::DuckDuckGo,
            blocking: Blocking::Off,
            suspend_after: IdleMinutes::new(5).unwrap(),
            ..Settings::default()
        }
    }

    /// A fresh profile under the system temporary directory, removed on drop.
    struct ScratchProfile(Profile);

    impl ScratchProfile {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("vb-storage-db-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            Self(Profile::open(dir).unwrap())
        }
    }

    impl Drop for ScratchProfile {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(self.0.dir());
        }
    }

    #[test]
    fn a_new_database_has_default_settings() {
        let loaded = Database::in_memory().unwrap().load_settings().unwrap();
        assert_eq!(loaded.settings, Settings::default());
        assert!(loaded.invalid.is_empty());
    }

    #[test]
    fn saved_settings_are_loaded_back() {
        let database = Database::in_memory().unwrap();
        database.save_settings(&custom()).unwrap();
        assert_eq!(database.load_settings().unwrap().settings, custom());
        // Saving again replaces the values.
        database.save_settings(&Settings::default()).unwrap();
        assert_eq!(
            database.load_settings().unwrap().settings,
            Settings::default()
        );
    }

    #[test]
    fn settings_survive_reopening_the_profile() {
        let scratch = ScratchProfile::new("reopen");
        Database::open(&scratch.0)
            .unwrap()
            .save_settings(&custom())
            .unwrap();
        let reopened = Database::open(&scratch.0).unwrap();
        assert_eq!(reopened.load_settings().unwrap().settings, custom());
        assert!(scratch.0.database_path().is_file());
    }

    #[test]
    fn invalid_stored_values_are_reported() {
        let database = Database::in_memory().unwrap();
        database
            .connection
            .execute("INSERT INTO settings VALUES ('search', 'altavista')", [])
            .unwrap();
        let loaded = database.load_settings().unwrap();
        assert_eq!(loaded.settings.search, SearchProvider::Google);
        assert_eq!(loaded.invalid, ["search"]);
    }

    #[test]
    fn a_newer_schema_is_refused_and_left_untouched() {
        let scratch = ScratchProfile::new("newer");
        let path = scratch.0.database_path();
        let future = Connection::open(&path).unwrap();
        future.pragma_update(None, "user_version", 99).unwrap();
        drop(future);
        let error = Database::open(&scratch.0).unwrap_err();
        assert!(matches!(
            error,
            StorageError::NewerSchema {
                found: 99,
                known: 10
            }
        ));
        let version: u32 = Connection::open(&path)
            .unwrap()
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, 99);
    }

    #[test]
    fn migrations_set_the_schema_version() {
        let database = Database::in_memory().unwrap();
        let version: u32 = database
            .connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version as usize, MIGRATIONS.len());
    }

    #[test]
    fn migration_adds_the_url_time_index_to_an_older_database() {
        let scratch = ScratchProfile::new("migrate-v7");
        let connection = Connection::open(scratch.0.database_path()).unwrap();
        for (version, sql) in MIGRATIONS.iter().enumerate().take(7) {
            connection.execute_batch(sql).unwrap();
            connection
                .pragma_update(None, "user_version", version as u32 + 1)
                .unwrap();
        }
        drop(connection);

        let database = Database::open(&scratch.0).unwrap();
        let version: u32 = database
            .connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version as usize, MIGRATIONS.len());
        let exists: bool = database
            .connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'index' AND name = 'visits_by_url_time')",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(exists);
    }

    #[test]
    fn migration_backfills_folded_search_text_for_existing_rows() {
        let scratch = ScratchProfile::new("migrate-v8");
        let connection = Connection::open(scratch.0.database_path()).unwrap();
        for (version, sql) in MIGRATIONS.iter().enumerate().take(8) {
            connection.execute_batch(sql).unwrap();
            connection
                .pragma_update(None, "user_version", version as u32 + 1)
                .unwrap();
        }
        connection
            .execute(
                "INSERT INTO visits (url, title, visited_at) VALUES (?1, ?2, 1)",
                params!["https://noticias.example/", "Café em São Paulo"],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO bookmarks (url, title, added_at) VALUES (?1, ?2, 1)",
                params!["https://acao.example/", "Ação Rápida"],
            )
            .unwrap();
        drop(connection);

        let database = Database::open(&scratch.0).unwrap();
        let visits = database
            .visits(&crate::HistoryQuery {
                text: Some("sao paulo".to_owned()),
                limit: 10,
                ..crate::HistoryQuery::default()
            })
            .unwrap();
        assert_eq!(visits.len(), 1);
        assert_eq!(visits[0].url, "https://noticias.example/");
        let bookmarks = database.bookmarks("acao rapida", 10).unwrap();
        assert_eq!(bookmarks.len(), 1);
        assert_eq!(bookmarks[0].url, "https://acao.example/");
    }
}
