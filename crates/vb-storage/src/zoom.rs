//! Page zoom the user chose per site.

use rusqlite::params;

use crate::{Database, Site, StorageError};

/// A page zoom as a whole percentage of the page's own size, from
/// [`ZoomPercent::MIN`] to [`ZoomPercent::MAX`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ZoomPercent(u16);

impl ZoomPercent {
    /// The smallest zoom kept: 10%.
    pub const MIN: u16 = 10;
    /// The largest zoom kept: 1000%.
    pub const MAX: u16 = 1000;
    /// The page's own size.
    pub const DEFAULT: Self = Self(100);

    /// `percent` as a zoom, or `None` outside [`Self::MIN`]..=[`Self::MAX`].
    ///
    /// ```
    /// use vb_storage::ZoomPercent;
    /// assert_eq!(ZoomPercent::new(125).unwrap().get(), 125);
    /// assert!(ZoomPercent::new(0).is_none());
    /// ```
    pub fn new(percent: u16) -> Option<Self> {
        (Self::MIN..=Self::MAX)
            .contains(&percent)
            .then_some(Self(percent))
    }

    /// The percentage.
    pub fn get(self) -> u16 {
        self.0
    }
}

impl Database {
    /// Remembers `zoom` for `site`; the default zoom forgets the site.
    pub fn set_site_zoom(&self, site: &Site, zoom: ZoomPercent) -> Result<(), StorageError> {
        if zoom == ZoomPercent::DEFAULT {
            self.connection.execute(
                "DELETE FROM site_zoom WHERE site = ?1",
                params![site.as_str()],
            )?;
        } else {
            self.connection.execute(
                "INSERT OR REPLACE INTO site_zoom (site, percent) VALUES (?1, ?2)",
                params![site.as_str(), zoom.0],
            )?;
        }
        Ok(())
    }

    /// Every site with a zoom of its own. Rows edited into something that is
    /// not a site or not a zoom are skipped.
    pub fn site_zooms(&self) -> Result<Vec<(Site, ZoomPercent)>, StorageError> {
        let mut statement = self
            .connection
            .prepare("SELECT site, percent FROM site_zoom ORDER BY site")?;
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows
            .iter()
            .filter_map(|(site, percent)| {
                let zoom = u16::try_from(*percent).ok().and_then(ZoomPercent::new)?;
                Some((Site::from_host(site)?, zoom))
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(host: &str) -> Site {
        Site::from_host(host).unwrap()
    }

    fn zoom(percent: u16) -> ZoomPercent {
        ZoomPercent::new(percent).unwrap()
    }

    #[test]
    fn percent_range_is_enforced() {
        assert_eq!(ZoomPercent::new(10), Some(ZoomPercent(10)));
        assert_eq!(ZoomPercent::new(1000), Some(ZoomPercent(1000)));
        assert_eq!(ZoomPercent::new(9), None);
        assert_eq!(ZoomPercent::new(1001), None);
    }

    #[test]
    fn zooms_are_set_replaced_and_listed() {
        let database = Database::in_memory().unwrap();
        database
            .set_site_zoom(&site("b.example"), zoom(150))
            .unwrap();
        database
            .set_site_zoom(&site("a.example"), zoom(80))
            .unwrap();
        database
            .set_site_zoom(&site("a.example"), zoom(90))
            .unwrap();
        assert_eq!(
            database.site_zooms().unwrap(),
            [
                (site("a.example"), zoom(90)),
                (site("b.example"), zoom(150))
            ]
        );
    }

    #[test]
    fn the_default_zoom_forgets_the_site() {
        let database = Database::in_memory().unwrap();
        database
            .set_site_zoom(&site("a.example"), zoom(125))
            .unwrap();
        database
            .set_site_zoom(&site("a.example"), ZoomPercent::DEFAULT)
            .unwrap();
        database
            .set_site_zoom(&site("never.example"), ZoomPercent::DEFAULT)
            .unwrap();
        assert!(database.site_zooms().unwrap().is_empty());
    }

    #[test]
    fn edited_rows_out_of_range_are_skipped() {
        let database = Database::in_memory().unwrap();
        for row in [
            "('not a site', 120)",
            "('a.example', 0)",
            "('b.example', 70000)",
            "('c.example', -5)",
        ] {
            database
                .connection
                .execute(&format!("INSERT INTO site_zoom VALUES {row}"), [])
                .unwrap();
        }
        assert!(database.site_zooms().unwrap().is_empty());
    }
}
