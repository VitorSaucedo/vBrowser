//! Vbrowser local persistence: history, bookmarks, settings and passwords.
//!
//! Everything lives in one [`Profile`] directory per user; the browser's own
//! data is in its [`Database`].

mod database;
mod history;
mod profile;
mod settings;
mod sites;

pub use database::{Database, LoadedSettings, StorageError};
pub use history::{HistoryQuery, Timestamp, Visit, VisitId};
pub use profile::{Os, Profile, ProfileError};
pub use settings::{
    Blocking, HistoryRecording, IdleMinutes, LiveTabs, SearchProvider, SettingError, Settings,
};
pub use sites::Site;
