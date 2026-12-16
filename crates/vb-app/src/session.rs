//! Continuing where the user left off: the open tabs are saved as they
//! change, while the `startup` setting asks for it, and come back at the
//! next start (ADR 0022).

use std::rc::Rc;

use vb_storage::{Database, SessionTab, Startup};

/// The saved session and whether the tabs changed since it was saved.
pub(crate) struct Session {
    database: Option<Rc<Database>>,
    startup: Startup,
    changed: bool,
}

impl Session {
    pub(crate) fn new(database: Option<Rc<Database>>, startup: Startup) -> Self {
        Self {
            database,
            startup,
            changed: false,
        }
    }

    /// The tabs to bring back at startup: none unless the setting asks.
    pub(crate) fn saved(&self) -> Vec<SessionTab> {
        let Some(database) = self.database.as_ref().filter(|_| self.restores()) else {
            return Vec::new();
        };
        database.load_session().unwrap_or_else(|error| {
            tracing::error!(%error, "could not read the last session");
            Vec::new()
        })
    }

    /// Follows the setting. Turning it off forgets the saved tabs; turning
    /// it on saves the current ones at the next chance.
    pub(crate) fn set_startup(&mut self, startup: Startup) {
        if startup == self.startup {
            return;
        }
        self.startup = startup;
        if self.restores() {
            self.changed = true;
        } else {
            self.write(&[]);
        }
    }

    /// The tabs changed: their order, addresses, titles or the active one.
    pub(crate) fn mark_changed(&mut self) {
        self.changed = self.restores();
    }

    /// Saves the tabs `snapshot` gives, if they changed since the last save.
    pub(crate) fn save_if_changed(&mut self, snapshot: impl FnOnce() -> Vec<SessionTab>) {
        if std::mem::take(&mut self.changed) {
            self.write(&snapshot());
        }
    }

    fn restores(&self) -> bool {
        self.startup == Startup::Restore
    }

    fn write(&self, tabs: &[SessionTab]) {
        if let Some(database) = &self.database
            && let Err(error) = database.save_session(tabs)
        {
            tracing::error!(%error, "could not save the open tabs");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(url: &str) -> SessionTab {
        SessionTab {
            url: url.to_owned(),
            title: None,
            active: true,
        }
    }

    fn session(startup: Startup) -> (Session, Rc<Database>) {
        let database = Rc::new(Database::in_memory().unwrap());
        (Session::new(Some(Rc::clone(&database)), startup), database)
    }

    #[test]
    fn nothing_is_saved_or_restored_unless_the_setting_asks() {
        let (mut session, database) = session(Startup::NewTab);
        session.mark_changed();
        session.save_if_changed(|| vec![tab("https://a.example/")]);
        assert!(database.load_session().unwrap().is_empty());
        database.save_session(&[tab("https://a.example/")]).unwrap();
        assert!(session.saved().is_empty());
    }

    #[test]
    fn changed_tabs_are_saved_once() {
        let (mut session, database) = session(Startup::Restore);
        session.mark_changed();
        session.save_if_changed(|| vec![tab("https://a.example/")]);
        assert_eq!(session.saved(), [tab("https://a.example/")]);
        session.save_if_changed(|| panic!("nothing changed since the last save"));
        assert_eq!(database.load_session().unwrap().len(), 1);
    }

    #[test]
    fn turning_the_setting_off_forgets_the_tabs() {
        let (mut session, database) = session(Startup::Restore);
        session.mark_changed();
        session.save_if_changed(|| vec![tab("https://a.example/")]);
        session.set_startup(Startup::NewTab);
        assert!(database.load_session().unwrap().is_empty());
        session.set_startup(Startup::Restore);
        session.save_if_changed(|| vec![tab("https://b.example/")]);
        assert_eq!(session.saved(), [tab("https://b.example/")]);
    }
}
