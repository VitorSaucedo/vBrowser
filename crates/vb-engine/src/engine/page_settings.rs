//! What the user decides about a page beyond navigation: pop-ups on its
//! site and leaving full screen.

use super::Engine;
use crate::PageId;

impl Engine {
    /// Allows (or blocks again) pop-ups opened without a click on the site
    /// of `page`, until the browser closes.
    pub fn set_popups_allowed(&self, page: PageId, allowed: bool) {
        if let Some(url) = self.pages.get(page).and_then(|webview| webview.url()) {
            self.pages.popups().set_allowed(&url, allowed);
        }
    }

    /// Whether pop-ups are allowed on the site of `page`.
    pub fn popups_allowed(&self, page: PageId) -> bool {
        self.pages
            .get(page)
            .and_then(|webview| webview.url())
            .is_some_and(|url| self.pages.popups().is_allowed(&url))
    }

    /// Takes `page` out of full screen, as its own exit would.
    pub fn exit_full_screen(&self, page: PageId) {
        if let Some(webview) = self.pages.get(page) {
            webview.exit_fullscreen();
        }
    }
}
