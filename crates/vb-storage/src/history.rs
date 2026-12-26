//! Browsing history: one row per visit, newest first.
//!
//! Addresses and titles come from the web (SEG-03): they are stored and
//! returned as given, and only ever bound as SQL parameters.

use rusqlite::{OptionalExtension as _, Row, params};

use crate::text_search::{like_pattern, search_text};
use crate::{Database, StorageError};

/// Milliseconds since the Unix epoch, in UTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp(pub i64);

impl Timestamp {
    /// This moment minus `days` days.
    ///
    /// ```
    /// use vb_storage::Timestamp;
    /// assert_eq!(Timestamp(100_000_000).minus_days(1), Timestamp(13_600_000));
    /// ```
    pub fn minus_days(self, days: u32) -> Self {
        Self(self.0.saturating_sub(i64::from(days) * 24 * 60 * 60 * 1000))
    }
}

/// Identifies one visit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VisitId(pub i64);

/// One page visit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Visit {
    /// Its identity, to change or delete it.
    pub id: VisitId,
    /// The address visited.
    pub url: String,
    /// The page title, once known.
    pub title: Option<String>,
    /// When it happened.
    pub visited_at: Timestamp,
}

/// Which visits to list: newest first, `limit` at a time.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HistoryQuery {
    /// Only visits whose address or title contain this text (ASCII letters
    /// match in any case). Empty or `None` matches everything.
    pub text: Option<String>,
    /// Only visits older than this one, to list the next page.
    pub before: Option<(Timestamp, VisitId)>,
    /// Most visits to return.
    pub limit: u32,
}

impl Database {
    /// Records a visit to `url` at `at`. Visiting the address of the newest
    /// visit again (a reload) moves that visit to `at` instead of adding one.
    pub fn add_visit(
        &self,
        url: &str,
        title: Option<&str>,
        at: Timestamp,
    ) -> Result<VisitId, StorageError> {
        let transaction = self.connection.unchecked_transaction()?;
        let newest: Option<(i64, String, Option<String>)> = transaction
            .query_row(
                "SELECT id, url, title FROM visits ORDER BY visited_at DESC, id DESC LIMIT 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        let id = match newest {
            Some((id, newest_url, newest_title)) if newest_url == url => {
                let effective_title = title.or(newest_title.as_deref());
                let folded = search_text(url, effective_title);
                transaction.execute(
                    "UPDATE visits SET visited_at = ?2, title = ?3, search_text = ?4 WHERE id = ?1",
                    params![id, at.0, effective_title, folded],
                )?;
                id
            }
            _ => {
                let folded = search_text(url, title);
                transaction.execute(
                    "INSERT INTO visits (url, title, visited_at, search_text) VALUES (?1, ?2, ?3, ?4)",
                    params![url, title, at.0, folded],
                )?;
                transaction.last_insert_rowid()
            }
        };
        transaction.commit()?;
        Ok(VisitId(id))
    }

    /// Sets the title of the newest visit to `url`, for pages that report
    /// their title after loading. Does nothing if `url` was never visited.
    pub fn set_title(&self, url: &str, title: &str) -> Result<(), StorageError> {
        let folded = search_text(url, Some(title));
        self.connection.execute(
            "UPDATE visits SET title = ?2, search_text = ?3 WHERE id = \
             (SELECT id FROM visits WHERE url = ?1 ORDER BY visited_at DESC, id DESC LIMIT 1)",
            params![url, title, folded],
        )?;
        Ok(())
    }

    /// The visits `query` asks for, newest first.
    pub fn visits(&self, query: &HistoryQuery) -> Result<Vec<Visit>, StorageError> {
        let pattern = query
            .text
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(like_pattern);
        let (before_time, before_id) = query
            .before
            .map_or((i64::MAX, i64::MAX), |(time, id)| (time.0, id.0));
        let mut statement = self.connection.prepare_cached(
            "SELECT id, url, title, visited_at FROM visits \
             WHERE (visited_at, id) < (?1, ?2) \
               AND (?3 IS NULL OR search_text LIKE ?3 ESCAPE '\\') \
             ORDER BY visited_at DESC, id DESC LIMIT ?4",
        )?;
        let visits = statement
            .query_map(
                params![before_time, before_id, pattern, query.limit],
                visit_from_row,
            )?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(visits)
    }

    /// Deletes one visit. Deleting a visit that does not exist does nothing.
    pub fn delete_visit(&self, id: VisitId) -> Result<(), StorageError> {
        self.connection
            .execute("DELETE FROM visits WHERE id = ?1", params![id.0])?;
        Ok(())
    }

    /// Deletes every visit.
    pub fn clear_history(&self) -> Result<(), StorageError> {
        self.connection.execute("DELETE FROM visits", [])?;
        Ok(())
    }

    /// Deletes visits older than `cutoff`; returns how many.
    pub fn prune_history(&self, cutoff: Timestamp) -> Result<usize, StorageError> {
        Ok(self.connection.execute(
            "DELETE FROM visits WHERE visited_at < ?1",
            params![cutoff.0],
        )?)
    }
}

fn visit_from_row(row: &Row<'_>) -> rusqlite::Result<Visit> {
    Ok(Visit {
        id: VisitId(row.get(0)?),
        url: row.get(1)?,
        title: row.get(2)?,
        visited_at: Timestamp(row.get(3)?),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(database: &Database) -> Vec<(String, Option<String>, i64)> {
        let query = HistoryQuery {
            limit: 100,
            ..HistoryQuery::default()
        };
        database
            .visits(&query)
            .unwrap()
            .into_iter()
            .map(|visit| (visit.url, visit.title, visit.visited_at.0))
            .collect()
    }

    fn entry(url: &str, title: Option<&str>, at: i64) -> (String, Option<String>, i64) {
        (url.to_owned(), title.map(str::to_owned), at)
    }

    #[test]
    fn visits_are_listed_newest_first() {
        let database = Database::in_memory().unwrap();
        database
            .add_visit("https://a.example/", Some("A"), Timestamp(1))
            .unwrap();
        database
            .add_visit("https://b.example/", None, Timestamp(2))
            .unwrap();
        assert_eq!(
            all(&database),
            [
                entry("https://b.example/", None, 2),
                entry("https://a.example/", Some("A"), 1),
            ]
        );
    }

    #[test]
    fn a_reload_moves_the_newest_visit() {
        let database = Database::in_memory().unwrap();
        let first = database
            .add_visit("https://a.example/", Some("A"), Timestamp(1))
            .unwrap();
        let again = database
            .add_visit("https://a.example/", None, Timestamp(5))
            .unwrap();
        assert_eq!(first, again);
        assert_eq!(all(&database), [entry("https://a.example/", Some("A"), 5)]);
        // Coming back later, after another page, is a new visit.
        database
            .add_visit("https://b.example/", None, Timestamp(6))
            .unwrap();
        database
            .add_visit("https://a.example/", None, Timestamp(7))
            .unwrap();
        assert_eq!(all(&database).len(), 3);
    }

    #[test]
    fn late_titles_go_to_the_newest_visit_of_the_address() {
        let database = Database::in_memory().unwrap();
        database
            .add_visit("https://a.example/", None, Timestamp(1))
            .unwrap();
        database
            .add_visit("https://b.example/", None, Timestamp(2))
            .unwrap();
        database
            .add_visit("https://a.example/", None, Timestamp(3))
            .unwrap();
        database.set_title("https://a.example/", "Late").unwrap();
        database
            .set_title("https://never.example/", "None")
            .unwrap();
        assert_eq!(
            all(&database),
            [
                entry("https://a.example/", Some("Late"), 3),
                entry("https://b.example/", None, 2),
                entry("https://a.example/", None, 1),
            ]
        );
    }

    #[test]
    fn text_matches_address_or_title_and_escapes_wildcards() {
        let database = Database::in_memory().unwrap();
        database
            .add_visit("https://rust-lang.org/", Some("Rust"), Timestamp(1))
            .unwrap();
        database
            .add_visit("https://servo.org/", Some("Servo engine"), Timestamp(2))
            .unwrap();
        database
            .add_visit("https://a.example/100%", None, Timestamp(3))
            .unwrap();
        let find = |text: &str| -> Vec<String> {
            let query = HistoryQuery {
                text: Some(text.to_owned()),
                limit: 10,
                ..HistoryQuery::default()
            };
            database
                .visits(&query)
                .unwrap()
                .into_iter()
                .map(|v| v.url)
                .collect()
        };
        assert_eq!(find("ENGINE"), ["https://servo.org/"]);
        assert_eq!(find("rust-lang"), ["https://rust-lang.org/"]);
        assert_eq!(find("100%"), ["https://a.example/100%"]);
        assert!(
            find("%").len() == 1,
            "a literal % matches only addresses with it"
        );
        assert!(find("_").is_empty());
        assert_eq!(find("  ").len(), 3, "blank text matches everything");
        database
            .add_visit(
                "https://noticias.example/",
                Some("Café em São Paulo"),
                Timestamp(4),
            )
            .unwrap();
        assert_eq!(find("cafe"), ["https://noticias.example/"]);
        assert_eq!(find("SAO PAULO"), ["https://noticias.example/"]);
        database
            .set_title("https://noticias.example/", "Ação em MÜNCHEN")
            .unwrap();
        assert_eq!(find("acao"), ["https://noticias.example/"]);
        assert_eq!(find("munchen"), ["https://noticias.example/"]);
    }

    #[test]
    fn pages_continue_before_the_last_visit_shown() {
        let database = Database::in_memory().unwrap();
        for at in 1..=5 {
            database
                .add_visit(&format!("https://{at}.example/"), None, Timestamp(at))
                .unwrap();
        }
        // Two visits at the same moment are told apart by their id.
        database
            .add_visit("https://same.example/", None, Timestamp(5))
            .unwrap();
        let mut query = HistoryQuery {
            limit: 2,
            ..HistoryQuery::default()
        };
        let mut seen = Vec::new();
        loop {
            let page = database.visits(&query).unwrap();
            let Some(last) = page.last() else { break };
            query.before = Some((last.visited_at, last.id));
            seen.extend(page.into_iter().map(|visit| visit.visited_at.0));
        }
        assert_eq!(seen, [5, 5, 4, 3, 2, 1]);
    }

    #[test]
    fn visits_can_be_deleted_one_by_one_or_all() {
        let database = Database::in_memory().unwrap();
        let a = database
            .add_visit("https://a.example/", None, Timestamp(1))
            .unwrap();
        database
            .add_visit("https://b.example/", None, Timestamp(2))
            .unwrap();
        database.delete_visit(a).unwrap();
        database.delete_visit(VisitId(999)).unwrap();
        assert_eq!(all(&database), [entry("https://b.example/", None, 2)]);
        database.clear_history().unwrap();
        assert!(all(&database).is_empty());
    }

    #[test]
    fn pruning_deletes_only_older_visits() {
        let database = Database::in_memory().unwrap();
        database
            .add_visit("https://old.example/", None, Timestamp(10))
            .unwrap();
        database
            .add_visit("https://new.example/", None, Timestamp(20))
            .unwrap();
        assert_eq!(database.prune_history(Timestamp(20)).unwrap(), 1);
        assert_eq!(all(&database), [entry("https://new.example/", None, 20)]);
    }

    #[test]
    fn untrusted_text_is_stored_as_given() {
        let database = Database::in_memory().unwrap();
        let title = "'); DROP TABLE visits; -- <script>";
        database
            .add_visit("https://a.example/?q='\"", Some(title), Timestamp(1))
            .unwrap();
        assert_eq!(
            all(&database),
            [entry("https://a.example/?q='\"", Some(title), 1)]
        );
    }

    #[test]
    fn minus_days_does_not_overflow() {
        assert_eq!(Timestamp(i64::MIN).minus_days(1), Timestamp(i64::MIN));
    }

    #[test]
    fn set_title_uses_the_url_time_index() {
        let database = Database::in_memory().unwrap();
        let mut statement = database
            .connection
            .prepare(
                "EXPLAIN QUERY PLAN UPDATE visits SET title = ?2 WHERE id = \
                 (SELECT id FROM visits WHERE url = ?1 ORDER BY visited_at DESC, id DESC LIMIT 1)",
            )
            .unwrap();
        let details: Vec<String> = statement
            .query_map(params!["https://a.example/", "A"], |row| row.get(3))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert!(
            details
                .iter()
                .any(|detail| detail.contains("visits_by_url_time")),
            "{details:?}"
        );
    }
}
