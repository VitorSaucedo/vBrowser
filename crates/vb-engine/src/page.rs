//! Page identity, page events and a snapshot of what a page shows, for the UI.

use servo::{LoadStatus, WebView, WebViewId};

/// Identifies one open page (one tab's web view). Cheap to copy and compare.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PageId(pub(crate) WebViewId);

/// Something a page did on its own that the app must reflect in its tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineEvent {
    /// A page opened another one (`target=_blank`, `window.open`). The new page
    /// already exists, hidden; the app decides where its tab goes.
    PageOpened {
        /// The new page.
        page: PageId,
        /// The page that opened it.
        opener: PageId,
    },
    /// A page closed itself (`window.close()`). Call [`crate::Engine::close_page`].
    PageClosed(PageId),
}

/// Whether the page is still loading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadState {
    /// Headers or subresources are still arriving.
    Loading,
    /// The document finished loading or was stopped.
    Loaded,
}

impl From<LoadStatus> for LoadState {
    fn from(status: LoadStatus) -> Self {
        match status {
            LoadStatus::Started | LoadStatus::HeadParsed => Self::Loading,
            LoadStatus::Complete | LoadStatus::Stopped => Self::Loaded,
        }
    }
}

/// What the toolbar needs to show about the active page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageState {
    /// The page's address, as text. May be any scheme (`about:`, `data:`...).
    pub url: Option<String>,
    /// The document title, if it has one.
    pub title: Option<String>,
    /// Loading progress.
    pub load: LoadState,
    /// Whether there is history to go back to.
    pub can_go_back: bool,
    /// Whether there is history to go forward to.
    pub can_go_forward: bool,
}

impl PageState {
    pub(crate) fn of(webview: &WebView) -> Self {
        Self {
            url: webview.url().map(String::from),
            title: webview.page_title(),
            load: webview.load_status().into(),
            can_go_back: webview.can_go_back(),
            can_go_forward: webview.can_go_forward(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_status_maps() {
        assert_eq!(LoadState::from(LoadStatus::Started), LoadState::Loading);
        assert_eq!(LoadState::from(LoadStatus::HeadParsed), LoadState::Loading);
        assert_eq!(LoadState::from(LoadStatus::Complete), LoadState::Loaded);
        assert_eq!(LoadState::from(LoadStatus::Stopped), LoadState::Loaded);
    }
}
