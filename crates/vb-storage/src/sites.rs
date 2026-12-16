//! Sites where ad and tracker blocking is turned off by the user.

use std::borrow::Borrow;
use std::fmt;

use rusqlite::params;

use crate::{Database, StorageError, Timestamp};

/// A site, as the host of its pages: lower case, without a leading `www.`,
/// so `www.Example.com` and `example.com` are the same site. Other
/// subdomains are other sites.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Site(String);

impl Site {
    /// The site of pages served from `host`, or `None` for an empty host or
    /// one with characters no host name has.
    ///
    /// ```
    /// use vb_storage::Site;
    /// let site = Site::from_host("WWW.Example.com").unwrap();
    /// assert_eq!(site.as_str(), "example.com");
    /// assert!(Site::from_host("a b").is_none());
    /// ```
    pub fn from_host(host: &str) -> Option<Self> {
        let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
        let host = host.strip_prefix("www.").unwrap_or(&host);
        let valid = !host.is_empty()
            && host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'));
        valid.then(|| Self(host.to_owned()))
    }

    /// The site as text, such as `example.com`.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Lets a set of sites be searched with a host as text, without allocating.
impl Borrow<str> for Site {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Site {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Site").field(&self.0).finish()
    }
}

impl Database {
    /// Turns blocking off on `site` (adding it again does nothing).
    pub fn add_site_exception(&self, site: &Site, at: Timestamp) -> Result<(), StorageError> {
        self.connection.execute(
            "INSERT OR IGNORE INTO site_exceptions (site, added_at) VALUES (?1, ?2)",
            params![site.as_str(), at.0],
        )?;
        Ok(())
    }

    /// Turns blocking back on for `site`.
    pub fn remove_site_exception(&self, site: &Site) -> Result<(), StorageError> {
        self.connection.execute(
            "DELETE FROM site_exceptions WHERE site = ?1",
            params![site.as_str()],
        )?;
        Ok(())
    }

    /// Every site with blocking off, in alphabetical order. Rows edited into
    /// something that is not a site are skipped.
    pub fn site_exceptions(&self) -> Result<Vec<Site>, StorageError> {
        let mut statement = self
            .connection
            .prepare("SELECT site FROM site_exceptions ORDER BY site")?;
        let sites = statement
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(sites
            .iter()
            .filter_map(|site| Site::from_host(site))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(host: &str) -> Site {
        Site::from_host(host).unwrap()
    }

    #[test]
    fn hosts_are_normalized() {
        assert_eq!(site("Example.COM").as_str(), "example.com");
        assert_eq!(site("www.example.com").as_str(), "example.com");
        assert_eq!(site("example.com.").as_str(), "example.com");
        assert_eq!(site("news.example.com").as_str(), "news.example.com");
        assert_eq!(site("xn--ao-oja.example").as_str(), "xn--ao-oja.example");
        assert_eq!(site("127.0.0.1").as_str(), "127.0.0.1");
        assert_eq!(site("[::1]").as_str(), "[::1]");
    }

    #[test]
    fn non_hosts_are_refused() {
        for host in ["", "  ", ".", "a b", "a/b", "a?b", "ação.example"] {
            assert!(Site::from_host(host).is_none(), "{host:?}");
        }
    }

    #[test]
    fn exceptions_are_added_listed_and_removed() {
        let database = Database::in_memory().unwrap();
        database
            .add_site_exception(&site("b.example"), Timestamp(1))
            .unwrap();
        database
            .add_site_exception(&site("a.example"), Timestamp(2))
            .unwrap();
        database
            .add_site_exception(&site("www.a.example"), Timestamp(3))
            .unwrap();
        assert_eq!(
            database.site_exceptions().unwrap(),
            [site("a.example"), site("b.example")]
        );
        database.remove_site_exception(&site("a.example")).unwrap();
        database
            .remove_site_exception(&site("never.example"))
            .unwrap();
        assert_eq!(database.site_exceptions().unwrap(), [site("b.example")]);
    }

    #[test]
    fn edited_rows_that_are_not_sites_are_skipped() {
        let database = Database::in_memory().unwrap();
        database
            .connection
            .execute("INSERT INTO site_exceptions VALUES ('not a site', 1)", [])
            .unwrap();
        assert!(database.site_exceptions().unwrap().is_empty());
    }
}
