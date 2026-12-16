//! Vbrowser local persistence: history, bookmarks, settings and passwords.
//!
//! Everything lives in one [`Profile`] directory per user.

mod profile;

pub use profile::{Os, Profile, ProfileError};
