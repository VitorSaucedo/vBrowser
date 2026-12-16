//! Moving pages around their history, stopping them and zooming them.

use servo::WebView;

use super::Engine;
use crate::{PageId, WebAddress};

impl Engine {
    /// Navigates the active page to `address`.
    pub fn load(&self, address: WebAddress) {
        if let Some(webview) = self.active_webview() {
            webview.load(address.into_url());
        }
    }

    /// Goes one step back in the active page's history, if possible.
    pub fn go_back(&self) {
        if let Some(webview) = self.active_webview().filter(WebView::can_go_back) {
            webview.go_back(1);
        }
    }

    /// Goes one step forward in the active page's history, if possible.
    pub fn go_forward(&self) {
        if let Some(webview) = self.active_webview().filter(WebView::can_go_forward) {
            webview.go_forward(1);
        }
    }

    /// Reloads the active page.
    pub fn reload(&self) {
        if let Some(webview) = self.active_webview() {
            webview.reload();
        }
    }

    /// Reloads `page`, active or not (the tab menu).
    pub fn reload_page(&self, page: PageId) {
        if let Some(webview) = self.pages.get(page) {
            webview.reload();
        }
    }

    /// Stops loading the active page, as `window.stop()` does: what the
    /// document still lacks (images, scripts, frames) is abandoned.
    ///
    /// Servo 0.9.0 offers the embedder no way to stop, so this runs
    /// `window.stop()` in the page. A navigation still waiting for the
    /// server's first response is not cancelled (ADR 0020).
    pub fn stop(&self) {
        if let Some(webview) = self.active_webview() {
            webview.evaluate_javascript("window.stop()", |result| {
                if let Err(error) = result {
                    tracing::debug!(?error, "could not stop the page");
                }
            });
        }
    }

    /// The zoom of `page`, 1.0 being the page's own size.
    pub fn zoom(&self, page: PageId) -> Option<f32> {
        self.pages.get(page).map(|webview| webview.page_zoom())
    }

    /// Zooms `page` to `zoom` (1.0 is the page's own size).
    pub fn set_zoom(&self, page: PageId, zoom: f32) {
        if let Some(webview) = self.pages.get(page) {
            webview.set_page_zoom(zoom);
        }
    }
}
