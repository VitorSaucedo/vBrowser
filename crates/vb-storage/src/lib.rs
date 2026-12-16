//! Vbrowser local persistence: history, bookmarks, settings and passwords.
//!
//! Everything lives in one [`Profile`] directory per user; the browser's own
//! data is in its [`Database`].

mod database;
mod filter_lists;
mod history;
mod profile;
mod settings;
mod sites;
mod zoom;

pub use database::{Database, LoadedSettings, StorageError};
pub use filter_lists::StoredList;
pub use history::{HistoryQuery, Timestamp, Visit, VisitId};
pub use profile::{Os, Profile, ProfileError};
pub use settings::{
    Appearance, Blocking, FilterUpdates, HistoryRecording, IdleMinutes, LiveTabs, SearchProvider,
    SettingError, Settings,
};
pub use sites::Site;
pub use zoom::ZoomPercent;
