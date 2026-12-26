//! Bookmarks: a flat list of saved pages, one per address, newest first.
//!
//! Addresses and titles come from the web or the user (SEG-03): they are
//! stored and returned as given, and only ever bound as SQL parameters.

use rusqlite::{OptionalExtension as _, Row, params, params_from_iter};

use crate::bookmark_html::ImportedBookmark;
use crate::text_search::{Terms, search_text};
use crate::{Database, StorageError, Timestamp};

/// Identifies one bookmark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BookmarkId(pub i64);

/// One saved page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bookmark {
    /// Its identity, to rename or delete it.
    pub id: BookmarkId,
    /// The page's address.
    pub url: String,
    /// The name shown for it: the page title when saved, or the user's own.
    pub title: String,
    /// When it was saved.
    pub added_at: Timestamp,
}

impl Database {
    /// Saves `url` as a bookmark named `title`. Saving an address that is
    /// already a bookmark keeps the existing one, name included, and returns
    /// its id.
    pub fn add_bookmark(
        &self,
        url: &str,
        title: &str,
        at: Timestamp,
    ) -> Result<BookmarkId, StorageError> {
        let folded = search_text(url, Some(title));
        self.connection.execute(
            "INSERT INTO bookmarks (url, title, added_at, search_text) VALUES (?1, ?2, ?3, ?4) \
             ON CONFLICT (url) DO NOTHING",
            params![url, title, at.0, folded],
        )?;
        let id = self.connection.query_row(
            "SELECT id FROM bookmarks WHERE url = ?1",
            params![url],
            |row| row.get(0),
        )?;
        Ok(BookmarkId(id))
    }

    /// The bookmark saved for exactly `url`, if any.
    pub fn bookmark_for(&self, url: &str) -> Result<Option<BookmarkId>, StorageError> {
        let id = self
            .connection
            .prepare_cached("SELECT id FROM bookmarks WHERE url = ?1")?
            .query_row(params![url], |row| row.get(0))
            .optional()?;
        Ok(id.map(BookmarkId))
    }

    /// Gives a bookmark another name. Renaming one that does not exist does
    /// nothing.
    pub fn rename_bookmark(&self, id: BookmarkId, title: &str) -> Result<(), StorageError> {
        let transaction = self.connection.unchecked_transaction()?;
        let url: Option<String> = transaction
            .query_row(
                "SELECT url FROM bookmarks WHERE id = ?1",
                params![id.0],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(url) = url {
            let folded = search_text(&url, Some(title));
            transaction.execute(
                "UPDATE bookmarks SET title = ?2, search_text = ?3 WHERE id = ?1",
                params![id.0, title, folded],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// Deletes a bookmark. Deleting one that does not exist does nothing.
    pub fn delete_bookmark(&self, id: BookmarkId) -> Result<(), StorageError> {
        self.connection
            .execute("DELETE FROM bookmarks WHERE id = ?1", params![id.0])?;
        Ok(())
    }

    /// Up to `limit` bookmarks whose address or name contain every word of
    /// `text` (case and Latin accents ignored), newest first. Blank text
    /// matches every bookmark.
    pub fn bookmarks(&self, text: &str, limit: u32) -> Result<Vec<Bookmark>, StorageError> {
        let terms = Terms::new(text);
        let limit_param = terms.patterns().len() + 1;
        let sql = format!(
            "SELECT id, url, title, added_at FROM bookmarks WHERE {} \
             ORDER BY added_at DESC, id DESC LIMIT ?{limit_param}",
            terms.condition(&["search_text"])
        );
        let parameters = terms
            .patterns()
            .iter()
            .map(|pattern| rusqlite::types::Value::Text(pattern.clone()))
            .chain([rusqlite::types::Value::Integer(i64::from(limit))]);
        let bookmarks = self
            .connection
            .prepare_cached(&sql)?
            .query_map(params_from_iter(parameters), bookmark_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(bookmarks)
    }

    /// Every saved bookmark, newest first, for export.
    pub fn all_bookmarks(&self) -> Result<Vec<Bookmark>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT id, url, title, added_at FROM bookmarks ORDER BY added_at DESC, id DESC",
        )?;
        let bookmarks = statement
            .query_map([], bookmark_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(bookmarks)
    }

    /// Imports `items` in one transaction, skipping addresses that are already
    /// bookmarked. Returns how many new bookmarks were added.
    pub fn import_bookmarks(
        &self,
        items: &[ImportedBookmark],
        fallback_at: Timestamp,
    ) -> Result<usize, StorageError> {
        let transaction = self.connection.unchecked_transaction()?;
        let mut inserted = 0;
        {
            let mut statement = transaction.prepare(
                "INSERT INTO bookmarks (url, title, added_at, search_text) \
                 VALUES (?1, ?2, ?3, ?4) ON CONFLICT (url) DO NOTHING",
            )?;
            for item in items {
                let at = item.added_at.unwrap_or(fallback_at);
                let folded = search_text(&item.url, Some(&item.title));
                inserted += statement.execute(params![item.url, item.title, at.0, folded])?;
            }
        }
        transaction.commit()?;
        Ok(inserted)
    }
}

fn bookmark_from_row(row: &Row<'_>) -> rusqlite::Result<Bookmark> {
    Ok(Bookmark {
        id: BookmarkId(row.get(0)?),
        url: row.get(1)?,
        title: row.get(2)?,
        added_at: Timestamp(row.get(3)?),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(database: &Database, text: &str) -> Vec<String> {
        database
            .bookmarks(text, 100)
            .unwrap()
            .into_iter()
            .map(|bookmark| bookmark.title)
            .collect()
    }

    #[test]
    fn bookmarks_are_listed_newest_first() {
        let database = Database::in_memory().unwrap();
        database
            .add_bookmark("https://a.example/", "A", Timestamp(1))
            .unwrap();
        database
            .add_bookmark("https://b.example/", "B", Timestamp(2))
            .unwrap();
        assert_eq!(titles(&database, ""), ["B", "A"]);
    }

    #[test]
    fn saving_an_address_twice_keeps_the_first_bookmark() {
        let database = Database::in_memory().unwrap();
        let first = database
            .add_bookmark("https://a.example/", "Mine", Timestamp(1))
            .unwrap();
        let again = database
            .add_bookmark("https://a.example/", "Page title", Timestamp(2))
            .unwrap();
        assert_eq!(first, again);
        assert_eq!(titles(&database, ""), ["Mine"]);
    }

    #[test]
    fn bookmarks_are_found_by_exact_address() {
        let database = Database::in_memory().unwrap();
        let id = database
            .add_bookmark("https://a.example/", "A", Timestamp(1))
            .unwrap();
        assert_eq!(
            database.bookmark_for("https://a.example/").unwrap(),
            Some(id)
        );
        assert_eq!(database.bookmark_for("https://a.example").unwrap(), None);
    }

    #[test]
    fn bookmarks_can_be_renamed_and_deleted() {
        let database = Database::in_memory().unwrap();
        let id = database
            .add_bookmark("https://a.example/", "A", Timestamp(1))
            .unwrap();
        database.rename_bookmark(id, "Renamed").unwrap();
        database.rename_bookmark(BookmarkId(999), "x").unwrap();
        assert_eq!(titles(&database, ""), ["Renamed"]);
        database.delete_bookmark(BookmarkId(999)).unwrap();
        database.delete_bookmark(id).unwrap();
        assert!(titles(&database, "").is_empty());
        assert_eq!(database.bookmark_for("https://a.example/").unwrap(), None);
    }

    #[test]
    fn every_word_must_match_the_address_or_the_name() {
        let database = Database::in_memory().unwrap();
        database
            .add_bookmark("https://doc.rust-lang.org/", "Docs", Timestamp(1))
            .unwrap();
        database
            .add_bookmark("https://servo.org/", "Servo", Timestamp(2))
            .unwrap();
        assert_eq!(titles(&database, "RUST docs"), ["Docs"]);
        assert_eq!(titles(&database, "rust servo"), Vec::<String>::new());
        assert_eq!(titles(&database, "org"), ["Servo", "Docs"]);
    }

    #[test]
    fn search_ignores_accents_including_after_rename() {
        let database = Database::in_memory().unwrap();
        let id = database
            .add_bookmark("https://cafe.example/", "Café de São Paulo", Timestamp(1))
            .unwrap();
        assert_eq!(titles(&database, "cafe sao"), ["Café de São Paulo"]);
        database.rename_bookmark(id, "Notícias & Ação").unwrap();
        assert_eq!(titles(&database, "noticias acao"), ["Notícias & Ação"]);
        assert!(titles(&database, "sao").is_empty());
    }

    #[test]
    fn import_adds_new_bookmarks_and_skips_existing_ones() {
        let database = Database::in_memory().unwrap();
        database
            .add_bookmark("https://a.example/", "Existing", Timestamp(10))
            .unwrap();
        let items = [
            ImportedBookmark {
                url: "https://a.example/".to_owned(),
                title: "Duplicate".to_owned(),
                added_at: Some(Timestamp(20)),
            },
            ImportedBookmark {
                url: "https://b.example/".to_owned(),
                title: "Café".to_owned(),
                added_at: Some(Timestamp(30)),
            },
            ImportedBookmark {
                url: "https://c.example/".to_owned(),
                title: "C".to_owned(),
                added_at: None,
            },
        ];
        let added = database.import_bookmarks(&items, Timestamp(25)).unwrap();
        assert_eq!(added, 2);
        assert_eq!(
            database
                .all_bookmarks()
                .unwrap()
                .into_iter()
                .map(|b| (b.url, b.title))
                .collect::<Vec<_>>(),
            [
                ("https://b.example/".to_owned(), "Café".to_owned()),
                ("https://c.example/".to_owned(), "C".to_owned()),
                ("https://a.example/".to_owned(), "Existing".to_owned()),
            ]
        );
        // Imported rows are searchable without accents.
        assert_eq!(titles(&database, "cafe"), ["Café"]);
    }

    #[test]
    fn wildcards_in_the_search_match_literally() {
        let database = Database::in_memory().unwrap();
        database
            .add_bookmark("https://a.example/", "100% off", Timestamp(1))
            .unwrap();
        database
            .add_bookmark("https://b.example/", "1000 things", Timestamp(2))
            .unwrap();
        assert_eq!(titles(&database, "100%"), ["100% off"]);
        assert!(titles(&database, "_").is_empty());
    }

    #[test]
    fn the_limit_is_respected() {
        let database = Database::in_memory().unwrap();
        for at in 1..=5 {
            database
                .add_bookmark(&format!("https://{at}.example/"), "x", Timestamp(at))
                .unwrap();
        }
        assert_eq!(database.bookmarks("", 2).unwrap().len(), 2);
    }

    #[test]
    fn untrusted_text_is_stored_as_given() {
        let database = Database::in_memory().unwrap();
        let title = "'); DROP TABLE bookmarks; -- <script>";
        database
            .add_bookmark("https://a.example/?q='\"", title, Timestamp(1))
            .unwrap();
        let stored = database.bookmarks("", 10).unwrap();
        assert_eq!(stored[0].url, "https://a.example/?q='\"");
        assert_eq!(stored[0].title, title);
    }
}
