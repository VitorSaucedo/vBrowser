//! Visited addresses that match what is typed in the address field, one row
//! per address, for the address field's suggestions.

use rusqlite::params_from_iter;
use rusqlite::types::Value;

use crate::text_search::Terms;
use crate::{Database, StorageError, Timestamp};

/// One visited address with how often and how recently it was visited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisitedPage {
    /// The address.
    pub url: String,
    /// The title of its most recent visit that has one.
    pub title: Option<String>,
    /// How many visits it has in the history.
    pub visits: u32,
    /// Its most recent visit.
    pub last_visit: Timestamp,
}

impl Database {
    /// Up to `limit` visited addresses whose address or title contain every
    /// word of `text` (case and Latin accents ignored), most recently visited
    /// first. Blank text matches nothing: there is nothing to suggest yet.
    pub fn visited_pages(&self, text: &str, limit: u32) -> Result<Vec<VisitedPage>, StorageError> {
        let terms = Terms::new(text);
        if terms.is_empty() {
            return Ok(Vec::new());
        }
        let limit_param = terms.patterns().len() + 1;
        // The newest titles are looked up for the chosen addresses only:
        // looking them up for every matching address took up to 10x longer
        // with 20 000 visits.
        let sql = format!(
            "SELECT top.url, \
                    (SELECT title FROM visits AS latest \
                      WHERE latest.url = top.url AND latest.title IS NOT NULL \
                      ORDER BY visited_at DESC, id DESC LIMIT 1), \
                    top.visits, top.last \
             FROM (SELECT url, count(*) AS visits, max(visited_at) AS last \
                   FROM visits WHERE {} \
                   GROUP BY url ORDER BY last DESC LIMIT ?{limit_param}) AS top \
             ORDER BY top.last DESC, top.url",
            terms.condition(&["search_text"])
        );
        let parameters = terms
            .patterns()
            .iter()
            .map(|pattern| Value::Text(pattern.clone()))
            .chain([Value::Integer(i64::from(limit))]);
        let pages = self
            .connection
            .prepare_cached(&sql)?
            .query_map(params_from_iter(parameters), |row| {
                Ok(VisitedPage {
                    url: row.get(0)?,
                    title: row.get(1)?,
                    visits: row.get(2)?,
                    last_visit: Timestamp(row.get(3)?),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(pages)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visit(database: &Database, url: &str, title: Option<&str>, at: i64) {
        database.add_visit(url, title, Timestamp(at)).unwrap();
    }

    #[test]
    fn visits_to_one_address_become_one_page() {
        let database = Database::in_memory().unwrap();
        visit(&database, "https://a.example/", Some("Old"), 1);
        visit(&database, "https://b.example/", Some("B"), 2);
        visit(&database, "https://a.example/", Some("New"), 3);
        // A title the page has not reported yet does not hide the last one.
        visit(&database, "https://b.example/", None, 4);
        let pages = database.visited_pages("example", 10).unwrap();
        assert_eq!(
            pages,
            [
                VisitedPage {
                    url: "https://b.example/".to_owned(),
                    title: Some("B".to_owned()),
                    visits: 2,
                    last_visit: Timestamp(4),
                },
                VisitedPage {
                    url: "https://a.example/".to_owned(),
                    title: Some("New".to_owned()),
                    visits: 2,
                    last_visit: Timestamp(3),
                },
            ]
        );
    }

    #[test]
    fn pages_never_titled_have_no_title() {
        let database = Database::in_memory().unwrap();
        visit(&database, "https://a.example/", None, 1);
        let pages = database.visited_pages("a.ex", 10).unwrap();
        assert_eq!(pages[0].title, None);
    }

    #[test]
    fn every_word_must_match() {
        let database = Database::in_memory().unwrap();
        visit(
            &database,
            "https://doc.rust-lang.org/std",
            Some("Std docs"),
            1,
        );
        visit(&database, "https://servo.org/", Some("Servo"), 2);
        let urls = |text| -> Vec<String> {
            database
                .visited_pages(text, 10)
                .unwrap()
                .into_iter()
                .map(|page| page.url)
                .collect()
        };
        assert_eq!(urls("Docs RUST"), ["https://doc.rust-lang.org/std"]);
        assert!(urls("docs servo").is_empty());
        assert!(urls("100%").is_empty());
        visit(
            &database,
            "https://news.example/",
            Some("Notícias de São Paulo"),
            3,
        );
        assert_eq!(urls("sao noticias"), ["https://news.example/"]);
    }

    #[test]
    fn blank_text_suggests_nothing() {
        let database = Database::in_memory().unwrap();
        visit(&database, "https://a.example/", None, 1);
        assert!(database.visited_pages("  ", 10).unwrap().is_empty());
    }

    #[test]
    fn the_limit_counts_addresses_not_visits() {
        let database = Database::in_memory().unwrap();
        for at in 1..=3 {
            visit(&database, "https://same.example/", None, at * 2);
            visit(
                &database,
                &format!("https://{at}.example/"),
                None,
                at * 2 + 1,
            );
        }
        let pages = database.visited_pages("example", 2).unwrap();
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0].url, "https://3.example/");
        assert_eq!(pages[1].url, "https://same.example/");
        assert_eq!(pages[1].visits, 3);
    }

    #[test]
    fn latest_title_lookup_uses_the_url_time_index() {
        let database = Database::in_memory().unwrap();
        let terms = Terms::new("example");
        let sql = format!(
            "EXPLAIN QUERY PLAN SELECT top.url, \
                    (SELECT title FROM visits AS latest \
                      WHERE latest.url = top.url AND latest.title IS NOT NULL \
                      ORDER BY visited_at DESC, id DESC LIMIT 1), \
                    top.visits, top.last \
             FROM (SELECT url, count(*) AS visits, max(visited_at) AS last \
                   FROM visits WHERE {} \
                   GROUP BY url ORDER BY last DESC LIMIT ?2) AS top \
             ORDER BY top.last DESC, top.url",
            terms.condition(&["search_text"])
        );
        let mut statement = database.connection.prepare(&sql).unwrap();
        let details: Vec<String> = statement
            .query_map(
                params_from_iter([Value::Text("%example%".to_owned()), Value::Integer(10)]),
                |row| row.get(3),
            )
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
