//! What the user decides about a page beyond navigation: pop-ups on its
//! site and leaving full screen.

use super::Engine;
use crate::{Favicon, PageId};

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

    /// The icon of the site `page` shows, small enough to keep per tab;
    /// `None` until the site has one.
    pub fn favicon(&self, page: PageId) -> Option<Favicon> {
        let webview = self.pages.get(page)?;
        let image = webview.favicon()?;
        Favicon::from_servo(&image)
    }

    /// Takes `page` out of full screen, as its own exit would.
    pub fn exit_full_screen(&self, page: PageId) {
        if let Some(webview) = self.pages.get(page) {
            webview.exit_fullscreen();
        }
    }
}
