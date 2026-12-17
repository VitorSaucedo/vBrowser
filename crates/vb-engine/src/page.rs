//! Page identity, page events and a snapshot of what a page shows, for the UI.

use std::fmt;

use servo::{LoadStatus, WebView, WebViewId};
use url::Url;

use crate::popups::Opening;
use crate::{FindMatches, FindRequest, WebAddress};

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
        /// Whether its tab should become the active one.
        opening: Opening,
    },
    /// A page closed itself (`window.close()`). Call [`crate::Engine::close_page`].
    PageClosed(PageId),
    /// A page finished loading a document; [`crate::Engine::page_state`] has
    /// its address and, usually, its title.
    PageLoaded(PageId),
    /// A page moved to another address (a navigation, back or forward); it
    /// may still be loading. [`crate::Engine::page_state`] has the address.
    AddressChanged(PageId),
    /// A page changed its title.
    TitleChanged(PageId),
    /// A page started or stopped playing media (`<audio>`, `<video>`).
    MediaPlayback {
        /// The page.
        page: PageId,
        /// Whether media is playing now.
        playing: bool,
    },
    /// A page's icon changed; [`crate::Engine::favicon`] gives the new one.
    FaviconChanged(PageId),
    /// A page tried to open a pop-up without the user clicking or typing in
    /// it, and it was blocked.
    PopupBlocked(PageId),
    /// The answer to [`crate::Engine::find`].
    FindResult {
        /// The page searched.
        page: PageId,
        /// The request this answers.
        request: FindRequest,
        /// How the search went; `None` when the page could not be searched.
        matches: Option<FindMatches>,
    },
    /// A page entered or left full screen (a video, a game). The app makes
    /// the window full screen and hides its bar, or undoes that.
    FullScreen {
        /// The page.
        page: PageId,
        /// Whether it is full screen now.
        on: bool,
    },
}

/// What is kept of a page whose web view was closed to save memory: enough to
/// reload it and to label its tab. History, scroll position and form input are lost.
#[derive(Clone, PartialEq, Eq)]
pub struct SuspendedPage {
    pub(crate) url: Url,
    pub(crate) title: Option<String>,
}

impl SuspendedPage {
    /// A page to open at `address` when its tab is shown, labeled with
    /// `title` until then: a tab restored from the last session.
    pub fn new(address: WebAddress, title: Option<String>) -> Self {
        Self {
            url: address.into_url(),
            title,
        }
    }

    /// What the tab shows while suspended: the last address and title.
    pub fn state(&self) -> PageState {
        PageState {
            url: Some(self.url.to_string()),
            title: self.title.clone(),
            load: LoadState::Loaded,
            can_go_back: false,
            can_go_forward: false,
            blocked: 0,
        }
    }
}

// Only the host is shown so full URLs never end up in logs by accident (RUST-06).
impl fmt::Debug for SuspendedPage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SuspendedPage")
            .field("host", &self.url.host_str().unwrap_or(""))
            .finish_non_exhaustive()
    }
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
    /// Ads and trackers blocked since the current page started loading.
    pub blocked: u32,
}

impl PageState {
    pub(crate) fn of(webview: &WebView, blocked: u32) -> Self {
        Self {
            url: webview
                .url()
                .map(|url| String::from(without_credentials(url))),
            title: webview.page_title(),
            load: webview.load_status().into(),
            can_go_back: webview.can_go_back(),
            can_go_forward: webview.can_go_forward(),
            blocked,
        }
    }
}

/// `url` without a username or password. After a site asks for them
/// (HTTP authentication) Servo keeps them in the page's address, as the
/// Fetch standard does with the request's; they must not reach the address
/// bar, the history or the logs.
pub(crate) fn without_credentials(mut url: Url) -> Url {
    if url.username().is_empty() && url.password().is_none() {
        return url;
    }
    // Only fails for addresses that cannot have credentials, which then
    // have none to remove.
    let _ = url.set_username("");
    let _ = url.set_password(None);
    url
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suspended_page_keeps_address_and_title_only() {
        let page = SuspendedPage {
            url: Url::parse("https://servo.org/a").unwrap(),
            title: Some("Servo".to_owned()),
        };
        let state = page.state();
        assert_eq!(state.url.as_deref(), Some("https://servo.org/a"));
        assert_eq!(state.title.as_deref(), Some("Servo"));
        assert_eq!(state.load, LoadState::Loaded);
        assert!(!state.can_go_back && !state.can_go_forward);
    }

    #[test]
    fn suspended_page_debug_hides_the_path() {
        let page = SuspendedPage {
            url: Url::parse("https://servo.org/secret?q=1").unwrap(),
            title: None,
        };
        let debug = format!("{page:?}");
        assert!(debug.contains("servo.org"));
        assert!(!debug.contains("secret"));
    }

    #[test]
    fn load_status_maps() {
        assert_eq!(LoadState::from(LoadStatus::Started), LoadState::Loading);
        assert_eq!(LoadState::from(LoadStatus::HeadParsed), LoadState::Loading);
        assert_eq!(LoadState::from(LoadStatus::Complete), LoadState::Loaded);
        assert_eq!(LoadState::from(LoadStatus::Stopped), LoadState::Loaded);
    }

    #[test]
    fn credentials_are_removed_from_addresses() {
        let url = Url::parse("http://ana:segredo@example.com:8080/a?b#c").unwrap();
        assert_eq!(
            without_credentials(url).as_str(),
            "http://example.com:8080/a?b#c"
        );
        let user_only = Url::parse("https://ana@example.com/").unwrap();
        assert_eq!(
            without_credentials(user_only).as_str(),
            "https://example.com/"
        );
    }

    #[test]
    fn addresses_without_credentials_are_kept() {
        for text in [
            "https://example.com/",
            "data:text/html,x",
            "vbrowser://newtab",
        ] {
            let url = Url::parse(text).unwrap();
            assert_eq!(without_credentials(url.clone()), url);
        }
    }
}
