//! Filter lists downloaded into the profile: what was accepted, and when the
//! list was last checked for a new version. The list texts themselves are
//! files in [`crate::Profile::filters_dir`].

use rusqlite::{Row, params};

use crate::{Database, StorageError, Timestamp};

/// A filter list kept in the profile, as recorded when it was accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredList {
    /// Which list: its `vb_shield::FilterList::id`.
    pub list: String,
    /// Its version, as `yyyymmddhhmm`.
    pub version: u64,
    /// How many rules it has.
    pub rules: u32,
    /// SHA-256 of the downloaded bytes, in hexadecimal.
    pub sha256: String,
    /// The server's `ETag`, to ask only for a changed copy next time.
    pub etag: Option<String>,
    /// The server's `Last-Modified`, for the same purpose.
    pub last_modified: Option<String>,
    /// How long the list stays current after a check, in seconds.
    pub expires_secs: u32,
    /// When this version was downloaded.
    pub downloaded_at: Timestamp,
    /// When the server was last asked for a newer version.
    pub checked_at: Timestamp,
}

impl StoredList {
    fn from_row(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            list: row.get(0)?,
            version: u64::try_from(row.get::<_, i64>(1)?).unwrap_or(0),
            rules: row.get(2)?,
            sha256: row.get(3)?,
            etag: row.get(4)?,
            last_modified: row.get(5)?,
            expires_secs: row.get(6)?,
            downloaded_at: Timestamp(row.get(7)?),
            checked_at: Timestamp(row.get(8)?),
        })
    }
}

impl Database {
    /// Every list kept in the profile.
    pub fn stored_lists(&self) -> Result<Vec<StoredList>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT list, version, rules, sha256, etag, last_modified, expires_secs, \
             downloaded_at, checked_at FROM filter_lists ORDER BY list",
        )?;
        let lists = statement
            .query_map([], StoredList::from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(lists)
    }

    /// Records `lists` as kept in the profile, replacing earlier records of
    /// the same lists, all or none.
    pub fn save_stored_lists(&self, lists: &[StoredList]) -> Result<(), StorageError> {
        let transaction = self.connection.unchecked_transaction()?;
        for list in lists {
            transaction.execute(
                "INSERT OR REPLACE INTO filter_lists (list, version, rules, sha256, etag, \
                 last_modified, expires_secs, downloaded_at, checked_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    list.list,
                    i64::try_from(list.version).unwrap_or(i64::MAX),
                    list.rules,
                    list.sha256,
                    list.etag,
                    list.last_modified,
                    list.expires_secs,
                    list.downloaded_at.0,
                    list.checked_at.0,
                ],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// Forgets every list kept in the profile, whose files were lost.
    pub fn forget_stored_lists(&self) -> Result<(), StorageError> {
        self.connection.execute("DELETE FROM filter_lists", [])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stored(list: &str, version: u64) -> StoredList {
        StoredList {
            list: list.to_owned(),
            version,
            rules: 50_000,
            sha256: "ab".repeat(32),
            etag: Some("W/\"6b22cca3-20d5b9\"".to_owned()),
            last_modified: None,
            expires_secs: 4 * 24 * 3600,
            downloaded_at: Timestamp(1_000),
            checked_at: Timestamp(2_000),
        }
    }

    #[test]
    fn lists_are_saved_replaced_and_listed() {
        let database = Database::in_memory().unwrap();
        assert!(database.stored_lists().unwrap().is_empty());
        let first = [stored("easylist", 202612150000), stored("easyprivacy", 1)];
        database.save_stored_lists(&first).unwrap();
        assert_eq!(database.stored_lists().unwrap(), first);
        let newer = StoredList {
            etag: None,
            last_modified: Some("Wed, 16 Dec 2026 17:38:43 GMT".to_owned()),
            checked_at: Timestamp(3_000),
            ..stored("easylist", 202612160000)
        };
        database
            .save_stored_lists(std::slice::from_ref(&newer))
            .unwrap();
        assert_eq!(
            database.stored_lists().unwrap(),
            [newer, stored("easyprivacy", 1)]
        );
    }

    #[test]
    fn lists_are_forgotten() {
        let database = Database::in_memory().unwrap();
        database
            .save_stored_lists(&[stored("easylist", 202612150000)])
            .unwrap();
        database.forget_stored_lists().unwrap();
        assert!(database.stored_lists().unwrap().is_empty());
    }
}
