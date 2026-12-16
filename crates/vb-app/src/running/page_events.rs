//! Pages asking for more than their area: pop-ups (blocked or allowed) and
//! full screen (ADR 0021).

use vb_engine::PageId;
use winit::window::Fullscreen;

use super::Running;
use crate::ui::PopupNotice;

/// A page in full screen, and how to put the window back afterwards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PageFullScreen {
    page: PageId,
    /// The window was already full screen (F11) before the page asked.
    window_was_full: bool,
}

impl Running {
    /// Counts a pop-up the active or a background page was not allowed to open.
    pub(super) fn popup_blocked(&mut self, page: PageId) {
        *self.popups_blocked.entry(page).or_default() += 1;
    }

    /// What the pop-up badge shows for the active page.
    pub(super) fn popup_notice(&self) -> Option<PopupNotice> {
        let page = self.engine.active_page()?;
        Some(PopupNotice {
            blocked: self.popups_blocked.get(&page).copied().unwrap_or_default(),
            allowed: self.engine.popups_allowed(page),
        })
    }

    /// Allows pop-ups on the active page's site, or blocks them again.
    pub(super) fn set_popups_allowed(&mut self, allowed: bool) {
        if let Some(page) = self.engine.active_page() {
            self.engine.set_popups_allowed(page, allowed);
            self.popups_blocked.remove(&page);
        }
    }

    /// Follows a page entering or leaving full screen: the window follows
    /// and the bar hides. Only the active page may take the screen.
    pub(super) fn page_full_screen(&mut self, page: PageId, on: bool) {
        if on {
            if self.engine.active_page() != Some(page) {
                self.engine.exit_full_screen(page);
                return;
            }
            let window_was_full = self.full_screen.map_or_else(
                || self.window.fullscreen().is_some(),
                |current| current.window_was_full,
            );
            self.full_screen = Some(PageFullScreen {
                page,
                window_was_full,
            });
            self.window
                .set_fullscreen(Some(Fullscreen::Borderless(None)));
            self.ui.set_bar_hidden(true);
        } else if let Some(current) = self.full_screen.filter(|current| current.page == page) {
            self.full_screen = None;
            if !current.window_was_full {
                self.window.set_fullscreen(None);
            }
            self.ui.set_bar_hidden(false);
        }
        self.window.request_redraw();
    }

    /// A page in full screen gives the screen back once it is no longer the
    /// active one, however that happened (another tab chosen or opened, its
    /// tab closed).
    pub(super) fn keep_full_screen_on_active_page(&mut self) {
        if self
            .full_screen
            .is_some_and(|current| Some(current.page) != self.engine.active_page())
        {
            self.leave_page_full_screen();
        }
    }

    /// Asks the full screen page to leave it (Esc, F11, switching tabs);
    /// the page then reports it left.
    pub(super) fn leave_page_full_screen(&mut self) -> bool {
        let Some(current) = self.full_screen else {
            return false;
        };
        self.engine.exit_full_screen(current.page);
        // Servo reports the exit; until then, give the window back anyway so
        // a page that never answers cannot keep the screen.
        self.page_full_screen(current.page, false);
        true
    }
}
