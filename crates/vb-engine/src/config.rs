//! Settings fixed for the engine's lifetime.

use std::path::PathBuf;

use servo::Opts;

use crate::{ScaleFactor, SurfaceSize};

/// Where pages keep cookies, site storage (`localStorage`, IndexedDB) and the
/// HSTS list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebStorage {
    /// In this directory, which must exist and stay across restarts. Servo
    /// writes cookies and HSTS there when the engine shuts down cleanly, so a
    /// crash loses the session's cookies.
    Persistent(PathBuf),
    /// In a temporary directory, deleted when the engine shuts down.
    Temporary,
}

impl WebStorage {
    /// Servo's options for this storage.
    pub(crate) fn servo_opts(&self) -> Opts {
        let (config_dir, temporary_storage) = match self {
            Self::Persistent(dir) => (Some(dir.clone()), false),
            Self::Temporary => (None, true),
        };
        Opts {
            config_dir,
            temporary_storage,
            ..Opts::default()
        }
    }
}

/// How the engine starts: see [`crate::Engine::new`].
#[derive(Debug, Clone)]
pub struct EngineConfig {
    /// The window's inner size.
    pub size: SurfaceSize,
    /// The window's HiDPI scale factor.
    pub scale: ScaleFactor,
    /// Where pages keep their data.
    pub storage: WebStorage,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persistent_storage_uses_the_directory() {
        let opts = WebStorage::Persistent(PathBuf::from("/p/web")).servo_opts();
        assert_eq!(opts.config_dir, Some(PathBuf::from("/p/web")));
        assert!(!opts.temporary_storage);
    }

    #[test]
    fn temporary_storage_has_no_directory() {
        let opts = WebStorage::Temporary.servo_opts();
        assert_eq!(opts.config_dir, None);
        assert!(opts.temporary_storage);
    }
}
