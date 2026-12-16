//! Vbrowser local persistence: history, bookmarks, settings and passwords.
//!
//! Everything lives in one [`Profile`] directory per user; the browser's own
//! data is in its [`Database`].

mod database;
mod profile;
mod settings;

pub use database::{Database, LoadedSettings, StorageError};
pub use profile::{Os, Profile, ProfileError};
pub use settings::{Blocking, IdleMinutes, LiveTabs, SearchProvider, SettingError, Settings};
