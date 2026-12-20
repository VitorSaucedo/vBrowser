//! The directory a temporary profile keeps pages' data in, deleted when the
//! engine shuts down (ADR 0027).

use std::fs::{self, DirBuilder, File};
use std::hash::{BuildHasher as _, Hasher as _, RandomState};
use std::io;
use std::path::{Path, PathBuf};

/// Start of every temporary directory's name.
const PREFIX: &str = "vbrowser-temporary-";

/// File each directory holds locked while in use. The system releases the
/// lock when the process ends, however it ends.
const LOCK: &str = "in-use.lock";

/// How many names to try before giving up.
const ATTEMPTS: usize = 16;

/// A directory only this user can open, deleted with all it holds on drop.
#[derive(Debug)]
pub(crate) struct TemporaryDir {
    path: PathBuf,
    /// `None` once released, right before deleting.
    lock: Option<File>,
}

impl TemporaryDir {
    /// Creates a directory in the system's temporary directory, and deletes
    /// those that earlier runs left behind by crashing or being killed.
    pub(crate) fn new() -> io::Result<Self> {
        Self::new_in(&std::env::temp_dir())
    }

    fn new_in(parent: &Path) -> io::Result<Self> {
        let directory = Self::create(parent)?;
        directory.remove_abandoned(parent);
        Ok(directory)
    }

    fn create(parent: &Path) -> io::Result<Self> {
        for _ in 0..ATTEMPTS {
            let number = RandomState::new().build_hasher().finish();
            let path = parent.join(format!("{PREFIX}{number:016x}"));
            match private_dir().create(&path) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
            // Another instance may take the directory for an abandoned one
            // until the lock is held: then it is gone, so make another.
            let Ok(lock) = File::create_new(path.join(LOCK)) else {
                continue;
            };
            if lock.try_lock().is_ok() && path.join(LOCK).exists() {
                return Ok(Self {
                    path,
                    lock: Some(lock),
                });
            }
        }
        Err(io::ErrorKind::AlreadyExists.into())
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// Deletes this user's directories in `parent` that no process holds.
    /// Failures only leave them for the next time.
    fn remove_abandoned(&self, parent: &Path) {
        let Ok(entries) = fs::read_dir(parent) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let named = entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with(PREFIX));
            if named && path != self.path && same_owner(&path, &self.path) && is_abandoned(&path) {
                match fs::remove_dir_all(&path) {
                    Ok(()) => tracing::info!("deleted an abandoned temporary profile"),
                    Err(error) => {
                        tracing::warn!(%error, "could not delete an abandoned temporary profile");
                    }
                }
            }
        }
    }
}

impl Drop for TemporaryDir {
    fn drop(&mut self) {
        // Windows does not delete open files.
        self.lock = None;
        if let Err(error) = fs::remove_dir_all(&self.path) {
            tracing::error!(%error, "could not delete the temporary profile");
        }
    }
}

/// Whether the directory at `path` has a lock file that nobody holds.
fn is_abandoned(path: &Path) -> bool {
    File::open(path.join(LOCK)).is_ok_and(|lock| lock.try_lock().is_ok())
}

/// Creates directories that only their owner can open (pages' data is as
/// good as passwords).
fn private_dir() -> DirBuilder {
    #[cfg_attr(not(unix), expect(unused_mut, reason = "only Unix sets a mode"))]
    let mut builder = DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder
}

/// Whether `path` is a real directory (not a link) owned as `own` is. The
/// temporary directory is shared: others' entries must be left alone.
#[cfg(unix)]
fn same_owner(path: &Path, own: &Path) -> bool {
    use std::os::unix::fs::MetadataExt as _;
    match (fs::symlink_metadata(path), fs::symlink_metadata(own)) {
        (Ok(entry), Ok(own)) => entry.is_dir() && entry.uid() == own.uid(),
        _ => false,
    }
}

/// Windows gives each user a temporary directory of their own.
#[cfg(not(unix))]
fn same_owner(path: &Path, _own: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|entry| entry.is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A parent directory for one test, itself deleted at the end.
    fn parent() -> TemporaryDir {
        TemporaryDir::create(&std::env::temp_dir()).unwrap()
    }

    #[test]
    fn the_directory_and_its_contents_are_deleted_on_drop() {
        let parent = parent();
        let directory = TemporaryDir::new_in(parent.path()).unwrap();
        let path = directory.path().to_owned();
        fs::create_dir_all(path.join("clientstorage/bottles")).unwrap();
        fs::write(path.join("clientstorage/bottles/data"), "x").unwrap();
        drop(directory);
        assert!(!path.exists());
    }

    #[cfg(unix)]
    #[test]
    fn only_the_owner_can_open_it() {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = fs::metadata(parent().path()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }

    #[test]
    fn abandoned_directories_are_deleted_and_live_ones_kept() {
        let parent = parent();
        let live = TemporaryDir::new_in(parent.path()).unwrap();
        // As a killed process leaves it: the lock file is there, unlocked.
        let abandoned = parent.path().join(format!("{PREFIX}dead"));
        fs::create_dir(&abandoned).unwrap();
        fs::write(abandoned.join(LOCK), "").unwrap();
        fs::write(abandoned.join("cookie_jar.json"), "{}").unwrap();
        let unrelated = parent.path().join("someone-else");
        fs::create_dir(&unrelated).unwrap();
        fs::write(unrelated.join(LOCK), "").unwrap();

        let next = TemporaryDir::new_in(parent.path()).unwrap();
        assert!(!abandoned.exists());
        assert!(live.path().exists());
        assert!(next.path().exists());
        assert!(unrelated.exists());
    }

    #[cfg(unix)]
    #[test]
    fn links_are_not_followed() {
        let parent = parent();
        let target = parent.path().join("target");
        fs::create_dir(&target).unwrap();
        fs::write(target.join(LOCK), "").unwrap();
        std::os::unix::fs::symlink(&target, parent.path().join(format!("{PREFIX}link"))).unwrap();
        let _directory = TemporaryDir::new_in(parent.path()).unwrap();
        assert!(target.join(LOCK).exists());
    }
}
