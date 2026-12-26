//! Vbrowser local persistence: history, bookmarks, settings and passwords.
//!
//! Everything lives in one [`Profile`] directory per user; the browser's own
//! data is in its [`Database`].

mod bookmark_html;
mod bookmarks;
mod database;
mod filter_lists;
mod history;
mod profile;
mod session;
mod settings;
mod sites;
mod suggestions;
mod text_search;
mod zoom;

pub use bookmark_html::{
    ImportedBookmark, MAX_BOOKMARKS_HTML_BYTES, export_bookmarks_html, parse_bookmarks_html,
};
pub use bookmarks::{Bookmark, BookmarkId};
pub use database::{Database, LoadedSettings, StorageError};
pub use filter_lists::StoredList;
pub use history::{HistoryQuery, Timestamp, Visit, VisitId};
pub use profile::{Os, Profile, ProfileError};
pub use session::SessionTab;
pub use settings::{
    AddressSuggestions, Appearance, Blocking, FilterUpdates, ForceDarkSetting, HistoryRecording,
    IdleMinutes, Language, LiveTabs, SearchProvider, SettingError, Settings, Startup,
    TrackingParamsSetting,
};
pub use sites::Site;
pub use suggestions::VisitedPage;
pub use text_search::fold_text;
pub use zoom::ZoomPercent;
