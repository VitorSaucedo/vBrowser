//! Settings fixed for the engine's lifetime.

use std::path::PathBuf;

use servo::Opts;

use crate::temporary::TemporaryDir;
use crate::{EngineError, ScaleFactor, SurfaceSize};

/// Where pages keep cookies, site storage (`localStorage`, IndexedDB) and the
/// HSTS list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebStorage {
    /// In this directory, which must exist and stay across restarts. Servo
    /// writes cookies and HSTS there when the engine shuts down cleanly, so a
    /// crash loses the session's cookies.
    Persistent(PathBuf),
    /// In a temporary directory, deleted when the engine shuts down. If the
    /// process is killed, the next engine with temporary storage deletes it.
    Temporary,
}

impl WebStorage {
    /// Servo's options for this storage, and the directory to delete once
    /// Servo has shut down, if it is temporary.
    ///
    /// Servo always gets a directory and never `temporary_storage`: in 0.9.0
    /// that option leaves pages' data in the current directory and in the
    /// system's temporary directory (ADR 0027).
    pub(crate) fn open(self) -> Result<(Opts, Option<TemporaryDir>), EngineError> {
        let (config_dir, temporary) = match self {
            Self::Persistent(dir) => (dir, None),
            Self::Temporary => {
                let directory = TemporaryDir::new().map_err(EngineError::TemporaryStorage)?;
                (directory.path().to_owned(), Some(directory))
            }
        };
        let opts = Opts {
            config_dir: Some(config_dir),
            temporary_storage: false,
            ..Opts::default()
        };
        Ok((opts, temporary))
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
        let storage = WebStorage::Persistent(PathBuf::from("/p/web"));
        let (opts, temporary) = storage.open().unwrap();
        assert_eq!(opts.config_dir, Some(PathBuf::from("/p/web")));
        assert!(!opts.temporary_storage);
        assert!(temporary.is_none());
    }

    /// Without a directory of ours, or with `temporary_storage`, Servo 0.9.0
    /// leaves pages' data in `./bottles/` and `/tmp/cache.sqlite3`.
    #[test]
    fn temporary_storage_is_a_directory_deleted_at_the_end() {
        let (opts, temporary) = WebStorage::Temporary.open().unwrap();
        let dir = opts.config_dir.unwrap();
        assert!(dir.is_absolute() && dir.is_dir());
        assert!(!opts.temporary_storage);
        drop(temporary);
        assert!(!dir.exists());
    }
}
