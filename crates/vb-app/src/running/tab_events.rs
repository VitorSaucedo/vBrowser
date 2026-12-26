//! Tabs beyond opening and closing one: the tab menu, dragging, site icons
//! and tabs opened in the background.

use std::time::Instant;

use vb_engine::{Opening, PageId};

use super::Running;
use crate::ui::Action;

impl Running {
    /// Gives a page another opened its tab, in front or in the background.
    pub(super) fn page_opened(&mut self, page: PageId, opener: PageId, opening: Opening) {
        self.tabs
            .adopt(&mut self.engine, page, opener, opening, Instant::now());
    }

    /// Shows the new icon of `page`'s site on its tab.
    pub(super) fn favicon_changed(&mut self, page: PageId) {
        if let Some(tab) = self.tabs.tab_of(page) {
            let favicon = self.engine.favicon(page);
            self.favicons.set(self.ui.context(), tab, favicon.as_ref());
        }
    }

    /// Does what the tab menu or a drag asked for; `false` for other actions.
    pub(super) fn tab_menu(&mut self, action: &Action) -> bool {
        let now = Instant::now();
        let engine = &mut self.engine;
        match *action {
            Action::MoveTab { tab, index } => {
                self.tabs.move_tab(tab, index);
            }
            Action::ReloadTab(tab) => self.tabs.reload_tab(engine, tab),
            Action::DuplicateTab(tab) => {
                let start = self.start_page.clone();
                self.tabs.duplicate(engine, tab, start, now);
            }
            Action::TogglePinTab(tab) => {
                self.tabs.toggle_pin(tab);
            }
            Action::SuspendTab(tab) => {
                self.tabs.suspend_tab(engine, tab);
            }
            Action::SuspendOtherTabs(tab) => {
                self.tabs.suspend_others(engine, tab);
            }
            Action::CloseOtherTabs(tab) => self.tabs.close_others(engine, tab, now),
            Action::CloseTabsToRight(tab) => self.tabs.close_to_right(engine, tab, now),
            Action::ReopenClosedTab => {
                self.tabs.reopen_closed(engine, now);
            }
            _ => return false,
        }
        self.window.request_redraw();
        true
    }
}
