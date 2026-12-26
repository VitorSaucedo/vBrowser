//! The profile: the one directory where the browser keeps a user's data.
//!
//! Layout:
//!
//! ```text
//! <profile>/
//! ├─ vbrowser.sqlite   the browser's own data: settings (see `Database`)
//! ├─ in-use.lock       held locked while a running instance owns the profile
//! ├─ instance.sock     local Unix socket that forwards URLs to that instance
//! ├─ filters/          downloaded filter lists and the engine built from them
//! └─ web/              cookies, site storage and HSTS, written by the web engine
//! ```

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

/// Name of the profile directory under the platform's data directory.
const UNIX_NAME: &str = "vbrowser";
/// Windows and macOS folders conventionally use the product's display name.
const DISPLAY_NAME: &str = "Vbrowser";
/// Subdirectory for the web engine's own files.
const WEB_DIR: &str = "web";
/// Subdirectory for downloaded filter lists.
const FILTERS_DIR: &str = "filters";
/// Lock file held by the running browser instance for this profile.
const LOCK_FILE: &str = "in-use.lock";
/// Unix domain socket used to forward command line addresses to that instance.
const SOCKET_FILE: &str = "instance.sock";

/// Why a profile could not be used.
#[derive(Debug, thiserror::Error)]
pub enum ProfileError {
    /// None of the environment variables that locate a data directory is set
    /// to an absolute path.
    #[error("no data directory: set {0}")]
    NoDataDir(&'static str),
    /// The profile directory could not be created or is not a directory.
    /// The message leaves the path out: it holds the user's name.
    #[error("cannot create the profile directory: {source}")]
    Create {
        /// The directory that failed.
        path: PathBuf,
        /// The underlying error.
        source: io::Error,
    },
}

/// Operating system families, which keep user data in different places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    /// Linux and other Unix-like systems, following the XDG base directories.
    Unix,
    /// Windows: the roaming application data folder.
    Windows,
    /// macOS: `~/Library/Application Support`.
    MacOs,
}

impl Os {
    /// The system this build runs on.
    pub const CURRENT: Self = if cfg!(windows) {
        Self::Windows
    } else if cfg!(target_os = "macos") {
        Self::MacOs
    } else {
        Self::Unix
    };
}

/// An existing, usable profile directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    dir: PathBuf,
}

impl Profile {
    /// The default profile location on `os`, reading environment variables
    /// through `var`:
    ///
    /// - Unix: `$XDG_DATA_HOME/vbrowser`, else `$HOME/.local/share/vbrowser`;
    /// - Windows: `%APPDATA%\Vbrowser`;
    /// - macOS: `$HOME/Library/Application Support/Vbrowser`.
    ///
    /// Relative and empty values are ignored, as the XDG specification asks.
    ///
    /// ```
    /// use std::path::Path;
    /// use vb_storage::{Os, Profile};
    /// let dir = Profile::default_dir(Os::Unix, |name| {
    ///     (name == "HOME").then(|| "/home/ana".into())
    /// });
    /// assert_eq!(dir.unwrap(), Path::new("/home/ana/.local/share/vbrowser"));
    /// ```
    pub fn default_dir(
        os: Os,
        var: impl Fn(&str) -> Option<OsString>,
    ) -> Result<PathBuf, ProfileError> {
        let absolute = |name: &str| var(name).map(PathBuf::from).filter(|p| p.is_absolute());
        match os {
            Os::Unix => absolute("XDG_DATA_HOME")
                .or_else(|| absolute("HOME").map(|home| home.join(".local/share")))
                .map(|data| data.join(UNIX_NAME))
                .ok_or(ProfileError::NoDataDir("HOME")),
            Os::Windows => absolute("APPDATA")
                .map(|data| data.join(DISPLAY_NAME))
                .ok_or(ProfileError::NoDataDir("APPDATA")),
            Os::MacOs => absolute("HOME")
                .map(|home| home.join("Library/Application Support").join(DISPLAY_NAME))
                .ok_or(ProfileError::NoDataDir("HOME")),
        }
    }

    /// Opens the profile at `dir`, creating it and its subdirectories if
    /// needed. On Unix, directories created here are private to the user
    /// (mode 0700): cookies are as good as passwords.
    pub fn open(dir: PathBuf) -> Result<Self, ProfileError> {
        let profile = Self { dir };
        create_private_dir(&profile.dir)?;
        create_private_dir(&profile.web_dir())?;
        create_private_dir(&profile.filters_dir())?;
        Ok(profile)
    }

    /// The profile directory.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The browser's own database file (see [`crate::Database`]).
    pub fn database_path(&self) -> PathBuf {
        self.dir.join(crate::database::FILE_NAME)
    }

    /// The directory the web engine keeps its own files in: cookies, site
    /// storage (`localStorage`, IndexedDB) and HSTS.
    pub fn web_dir(&self) -> PathBuf {
        self.dir.join(WEB_DIR)
    }

    /// The directory for downloaded filter lists and the blocking engine
    /// built from them.
    pub fn filters_dir(&self) -> PathBuf {
        self.dir.join(FILTERS_DIR)
    }

    /// The lock file held while a browser instance owns this profile.
    pub fn lock_path(&self) -> PathBuf {
        self.dir.join(LOCK_FILE)
    }

    /// The local Unix socket that forwards addresses to the running instance.
    pub fn socket_path(&self) -> PathBuf {
        self.dir.join(SOCKET_FILE)
    }
}

fn create_private_dir(path: &Path) -> Result<(), ProfileError> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path).map_err(|source| ProfileError::Create {
        path: path.to_owned(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    fn env(vars: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        let vars: HashMap<String, OsString> = vars
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).into()))
            .collect();
        move |name| vars.get(name).cloned()
    }

    fn dir(os: Os, vars: &[(&str, &str)]) -> Result<PathBuf, ProfileError> {
        Profile::default_dir(os, env(vars))
    }

    /// A fresh path under the system temporary directory, removed on drop.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let name = format!("vb-storage-test-{}-{n}", std::process::id());
            Self(std::env::temp_dir().join(name))
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn unix_prefers_xdg_data_home() {
        let vars = [("XDG_DATA_HOME", "/data"), ("HOME", "/home/ana")];
        assert_eq!(dir(Os::Unix, &vars).unwrap(), Path::new("/data/vbrowser"));
    }

    #[test]
    fn unix_falls_back_to_home() {
        let vars = [("HOME", "/home/ana")];
        let expected = Path::new("/home/ana/.local/share/vbrowser");
        assert_eq!(dir(Os::Unix, &vars).unwrap(), expected);
    }

    #[test]
    fn relative_and_empty_values_are_ignored() {
        let vars = [("XDG_DATA_HOME", "data"), ("HOME", "/home/ana")];
        let expected = Path::new("/home/ana/.local/share/vbrowser");
        assert_eq!(dir(Os::Unix, &vars).unwrap(), expected);
        let vars = [("XDG_DATA_HOME", ""), ("HOME", "")];
        assert!(matches!(
            dir(Os::Unix, &vars),
            Err(ProfileError::NoDataDir("HOME"))
        ));
    }

    #[test]
    fn windows_uses_appdata() {
        // Windows paths are only absolute on Windows itself.
        let appdata = if cfg!(windows) {
            r"C:\Users\Ana\AppData\Roaming"
        } else {
            "/Users/Ana/AppData/Roaming"
        };
        let found = dir(Os::Windows, &[("APPDATA", appdata), ("HOME", "/x")]).unwrap();
        assert_eq!(found, Path::new(appdata).join("Vbrowser"));
        assert!(matches!(
            dir(Os::Windows, &[("HOME", "/x")]),
            Err(ProfileError::NoDataDir("APPDATA"))
        ));
    }

    #[test]
    fn macos_uses_application_support() {
        let found = dir(Os::MacOs, &[("HOME", "/Users/ana")]).unwrap();
        let expected = Path::new("/Users/ana/Library/Application Support/Vbrowser");
        assert_eq!(found, expected);
    }

    #[test]
    fn open_creates_the_profile_and_web_directories() {
        let scratch = Scratch::new();
        let path = scratch.0.join("nested/profile");
        let profile = Profile::open(path.clone()).unwrap();
        assert_eq!(profile.dir(), path);
        assert!(profile.web_dir().is_dir());
        assert!(profile.filters_dir().is_dir());
        assert_eq!(profile.lock_path(), path.join("in-use.lock"));
        assert_eq!(profile.socket_path(), path.join("instance.sock"));
        // Opening again keeps working.
        assert_eq!(Profile::open(path).unwrap(), profile);
    }

    #[cfg(unix)]
    #[test]
    fn created_directories_are_private() {
        use std::os::unix::fs::PermissionsExt;
        let scratch = Scratch::new();
        let profile = Profile::open(scratch.0.join("p")).unwrap();
        for dir in [
            profile.dir().to_owned(),
            profile.web_dir(),
            profile.filters_dir(),
        ] {
            let mode = std::fs::metadata(&dir).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o700, "{}", dir.display());
        }
    }

    #[test]
    fn a_file_in_the_way_is_an_error() {
        let scratch = Scratch::new();
        std::fs::create_dir_all(&scratch.0).unwrap();
        let file = scratch.0.join("taken");
        std::fs::write(&file, b"").unwrap();
        assert!(matches!(
            Profile::open(file),
            Err(ProfileError::Create { .. })
        ));
    }
}
