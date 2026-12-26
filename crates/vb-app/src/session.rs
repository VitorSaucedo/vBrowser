//! Continuing where the user left off: the open tabs are saved as they
//! change, while the `startup` setting asks for it, and come back at the
//! next start (ADR 0022).

use std::rc::Rc;

use vb_storage::{Database, SessionTab, Startup};

use crate::shortcuts::Command;
use crate::ui::Action;

/// The saved session and whether the tabs changed since it was saved.
pub(crate) struct Session {
    database: Option<Rc<Database>>,
    startup: Startup,
    changed: bool,
    /// The snapshot last written, so identical snapshots skip the database.
    last_saved: Option<Vec<SessionTab>>,
}

impl Session {
    pub(crate) fn new(database: Option<Rc<Database>>, startup: Startup) -> Self {
        Self {
            database,
            startup,
            changed: false,
            last_saved: None,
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
            self.last_saved = None;
            self.write(&[]);
        }
    }

    /// The tabs changed: their order, addresses, titles or the active one.
    pub(crate) fn mark_changed(&mut self) {
        self.changed = self.restores();
    }

    /// Marks the session changed if `command` can change the saved tab list or
    /// which tab is active. Page navigations (`Back`, `Forward`, `Reload`)
    /// report address changes through engine events instead.
    pub(crate) fn on_command(&mut self, command: Command) {
        if command_changes(command) {
            self.mark_changed();
        }
    }

    /// Marks the session changed if `action` can change the saved tab list,
    /// order or active tab.
    pub(crate) fn on_action(&mut self, action: &Action) {
        if action_changes(action) {
            self.mark_changed();
        }
    }

    /// Saves the tabs `snapshot` gives, if they changed since the last save.
    pub(crate) fn save_if_changed(&mut self, snapshot: impl FnOnce() -> Vec<SessionTab>) {
        if !std::mem::take(&mut self.changed) {
            return;
        }
        let tabs = snapshot();
        if self.last_saved.as_deref() == Some(tabs.as_slice()) {
            return;
        }
        if self.write(&tabs) {
            self.last_saved = Some(tabs);
        }
    }

    fn restores(&self) -> bool {
        self.startup == Startup::Restore
    }

    fn write(&self, tabs: &[SessionTab]) -> bool {
        let Some(database) = &self.database else {
            return true;
        };
        match database.save_session(tabs) {
            Ok(()) => true,
            Err(error) => {
                tracing::error!(%error, "could not save the open tabs");
                false
            }
        }
    }
}

/// Whether `command` can change the saved tab list or which tab is active.
fn command_changes(command: Command) -> bool {
    match command {
        Command::NewTab
        | Command::CloseTab
        | Command::NextTab
        | Command::PreviousTab
        | Command::OpenSettings
        | Command::OpenHistory
        | Command::OpenBookmarks
        | Command::ReopenClosedTab
        | Command::GoToTab(_)
        | Command::GoToLastTab => true,
        Command::FocusAddress
        | Command::NewPrivateWindow
        | Command::ToggleBookmark
        | Command::Find
        | Command::FindNext
        | Command::FindPrevious
        | Command::Reload
        | Command::Stop
        | Command::Back
        | Command::Forward
        | Command::Zoom(_)
        | Command::ToggleFullScreen
        | Command::ExitPageFullScreen => false,
    }
}

/// Whether `action` can change the saved tab list, order or active tab.
fn action_changes(action: &Action) -> bool {
    match action {
        Action::NewTab
        | Action::CloseTab(_)
        | Action::ActivateTab(_)
        | Action::MoveTab { .. }
        | Action::DuplicateTab(_)
        | Action::TogglePinTab(_)
        | Action::CloseOtherTabs(_)
        | Action::CloseTabsToRight(_)
        | Action::ReopenClosedTab
        | Action::OpenBookmarks
        | Action::OpenHistory
        | Action::OpenSettings => true,
        Action::Go(_)
        | Action::AddressTyped(_)
        | Action::NewPrivateWindow
        | Action::ToggleBookmark
        | Action::FindTyped(_)
        | Action::FindStep(_)
        | Action::CloseFind
        | Action::OpenFind
        | Action::ToggleFullScreen
        | Action::Back
        | Action::Forward
        | Action::Reload
        | Action::Stop
        | Action::ResetZoom
        | Action::SetPopupsAllowed(_)
        | Action::ReloadTab(_)
        | Action::SuspendTab(_)
        | Action::SuspendOtherTabs(_)
        | Action::SetSiteBlocking { .. } => false,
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
            pinned: false,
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
    fn identical_snapshots_skip_writing_to_the_database() {
        let (mut session, database) = session(Startup::Restore);
        session.mark_changed();
        session.save_if_changed(|| vec![tab("https://a.example/")]);
        // Replace the stored row out-of-band so a redundant write would show.
        database
            .save_session(&[tab("https://sentinel.example/")])
            .unwrap();
        session.mark_changed();
        session.save_if_changed(|| vec![tab("https://a.example/")]);
        assert_eq!(
            database.load_session().unwrap(),
            [tab("https://sentinel.example/")]
        );
        // A different snapshot writes again.
        session.mark_changed();
        session.save_if_changed(|| vec![tab("https://b.example/")]);
        assert_eq!(
            database.load_session().unwrap(),
            [tab("https://b.example/")]
        );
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

    #[test]
    fn typing_and_view_actions_do_not_rewrite_the_session() {
        let (mut session, database) = session(Startup::Restore);
        let non_tab_actions = [
            Action::AddressTyped("rust".to_owned()),
            Action::FindTyped("servo".to_owned()),
            Action::FindStep(true),
            Action::CloseFind,
            Action::OpenFind,
            Action::ToggleFullScreen,
            Action::Go("https://servo.org".to_owned()),
            Action::ToggleBookmark,
            Action::ResetZoom,
            Action::SetPopupsAllowed(true),
            Action::SuspendTab(vb_tabs::TabIds::default().next_id()),
            Action::SuspendOtherTabs(vb_tabs::TabIds::default().next_id()),
            Action::SetSiteBlocking {
                site: vb_storage::Site::from_host("a.example").unwrap(),
                blocking: vb_storage::Blocking::Off,
            },
        ];
        for action in non_tab_actions {
            session.on_action(&action);
        }
        for command in [
            Command::FocusAddress,
            Command::Find,
            Command::FindNext,
            Command::Zoom(crate::zoom::ZoomStep::In),
            Command::ToggleBookmark,
            Command::ToggleFullScreen,
        ] {
            session.on_command(command);
        }
        session.save_if_changed(|| panic!("non-tab actions must not snapshot or write"));
        assert!(database.load_session().unwrap().is_empty());
    }

    #[test]
    fn tab_operations_mark_the_session_changed() {
        let tab_id = vb_tabs::TabIds::default().next_id();
        for action in [
            Action::NewTab,
            Action::CloseTab(tab_id),
            Action::ActivateTab(tab_id),
            Action::MoveTab {
                tab: tab_id,
                index: 0,
            },
            Action::DuplicateTab(tab_id),
            Action::TogglePinTab(tab_id),
            Action::CloseOtherTabs(tab_id),
            Action::CloseTabsToRight(tab_id),
            Action::ReopenClosedTab,
            Action::OpenBookmarks,
            Action::OpenHistory,
            Action::OpenSettings,
        ] {
            assert!(action_changes(&action), "{action:?}");
        }
        for command in [
            Command::NewTab,
            Command::CloseTab,
            Command::NextTab,
            Command::PreviousTab,
            Command::OpenSettings,
            Command::OpenHistory,
            Command::OpenBookmarks,
            Command::ReopenClosedTab,
            Command::GoToTab(0),
            Command::GoToLastTab,
        ] {
            assert!(command_changes(command), "{command:?}");
        }
    }
}
