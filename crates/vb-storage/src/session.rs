//! The tabs open when the browser last ran, to continue where the user left
//! off (the `startup` setting).

use rusqlite::params;

use crate::{Database, StorageError};

/// One saved tab: its address and title, and whether it was active or pinned.
#[derive(Clone, PartialEq, Eq)]
pub struct SessionTab {
    /// The page's address, without credentials.
    pub url: String,
    /// The page's title, to label the tab before it loads again.
    pub title: Option<String>,
    /// Whether it was the active tab.
    pub active: bool,
    /// Whether it was pinned on the left of the strip.
    pub pinned: bool,
}

// Only whether there is an address, so addresses never reach logs (RUST-06).
impl std::fmt::Debug for SessionTab {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionTab")
            .field("active", &self.active)
            .field("pinned", &self.pinned)
            .finish_non_exhaustive()
    }
}

impl Database {
    /// Replaces the saved session with `tabs`, in order, all or none.
    pub fn save_session(&self, tabs: &[SessionTab]) -> Result<(), StorageError> {
        let transaction = self.connection.unchecked_transaction()?;
        transaction.execute("DELETE FROM session_tabs", [])?;
        for (position, tab) in tabs.iter().enumerate() {
            transaction.execute(
                "INSERT INTO session_tabs (position, url, title, active, pinned) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![position as i64, tab.url, tab.title, tab.active, tab.pinned],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// The saved session, in order. At most one tab is active: the first
    /// one marked so, in a database edited by hand.
    pub fn load_session(&self) -> Result<Vec<SessionTab>, StorageError> {
        let mut statement = self
            .connection
            .prepare("SELECT url, title, active, pinned FROM session_tabs ORDER BY position")?;
        let mut tabs = statement
            .query_map([], |row| {
                Ok(SessionTab {
                    url: row.get(0)?,
                    title: row.get(1)?,
                    active: row.get(2)?,
                    pinned: row.get(3)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let mut seen_active = false;
        for tab in tabs.iter_mut().filter(|tab| tab.active) {
            tab.active = !seen_active;
            seen_active = true;
        }
        Ok(tabs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(url: &str, active: bool) -> SessionTab {
        SessionTab {
            url: url.to_owned(),
            title: Some(format!("title of {url}")),
            active,
            pinned: false,
        }
    }

    #[test]
    fn a_saved_session_comes_back_in_order() {
        let database = Database::in_memory().unwrap();
        assert!(database.load_session().unwrap().is_empty());
        let mut first = tab("https://a.example/", false);
        first.pinned = true;
        let tabs = [first, tab("https://b.example/", true)];
        database.save_session(&tabs).unwrap();
        assert_eq!(database.load_session().unwrap(), tabs);
    }

    #[test]
    fn saving_replaces_the_previous_session() {
        let database = Database::in_memory().unwrap();
        database
            .save_session(&[
                tab("https://a.example/", true),
                tab("https://b.example/", false),
            ])
            .unwrap();
        database
            .save_session(&[tab("https://c.example/", true)])
            .unwrap();
        assert_eq!(
            database.load_session().unwrap(),
            [tab("https://c.example/", true)]
        );
        database.save_session(&[]).unwrap();
        assert!(database.load_session().unwrap().is_empty());
    }

    #[test]
    fn only_the_first_active_tab_stays_active() {
        let database = Database::in_memory().unwrap();
        let tabs = [
            tab("https://a.example/", true),
            tab("https://b.example/", true),
        ];
        database.save_session(&tabs).unwrap();
        let loaded = database.load_session().unwrap();
        assert!(loaded[0].active);
        assert!(!loaded[1].active);
    }

    #[test]
    fn debug_output_hides_addresses() {
        let text = format!("{:?}", tab("https://secret.example/", true));
        assert!(!text.contains("secret"));
    }
}
