//! Opens the user's profile at startup: where pages keep their data, and the
//! user's settings. Nothing here stops the browser from starting: a profile
//! or database that cannot be used falls back to temporary storage and
//! default settings, and the problem is reported.

use std::path::PathBuf;

use vb_engine::WebStorage;
use vb_storage::{Database, Os, Profile, ProfileError, Settings, StorageError};

use crate::cli::ProfileMode;
use crate::instance::{self, AcquireOutcome, InstanceServer};

/// What opening the profile decided the process should do.
#[derive(Debug)]
pub(crate) enum OpenOutcome {
    /// Proceed to start the browser window with this startup state.
    Start(Box<Startup>),
    /// Another instance owns the profile and accepted our command line args.
    Forwarded,
    /// Another instance owns the profile and could not be reached.
    AlreadyRunning(String),
}

/// What startup found in the profile.
#[derive(Debug)]
pub(crate) struct Startup {
    /// Where pages keep cookies and site storage.
    pub(crate) storage: WebStorage,
    /// The user's settings, or the defaults.
    pub(crate) settings: Settings,
    /// Where settings changes are saved; `None` when there is no usable
    /// profile, so changes last until the browser closes.
    pub(crate) database: Option<Database>,
    /// Where downloaded filter lists are kept; `None` without a usable
    /// profile and database, so the bundled lists stay in use.
    pub(crate) filters_dir: Option<PathBuf>,
    /// Single-instance lock and IPC listener for a persistent profile.
    pub(crate) instance: Option<InstanceServer>,
    /// What happened, to log once Servo has installed the logger.
    pub(crate) report: Report,
}

/// How the profile and the settings were opened.
#[derive(Debug)]
pub(crate) struct Report {
    profile: ProfileOutcome,
    settings: SettingsOutcome,
    instance_lock_error: Option<String>,
}

#[derive(Debug)]
enum ProfileOutcome {
    /// The user's profile is in use.
    Opened(Profile),
    /// A temporary profile was asked for.
    Temporary,
    /// The profile could not be opened; pages use temporary storage.
    Failed(ProfileError),
}

#[derive(Debug)]
enum SettingsOutcome {
    /// Read from the profile; these keys held invalid values.
    Loaded { invalid: Vec<String> },
    /// No profile to read them from: defaults, nothing saved.
    Defaults,
    /// The database could not be read; defaults are used.
    Failed(StorageError),
}

impl Report {
    /// Logs the outcome. The profile path holds the user's name, so it is
    /// only logged at debug level (RUST-06).
    pub(crate) fn log(&self) {
        match &self.profile {
            ProfileOutcome::Opened(profile) => {
                tracing::info!("profile opened");
                tracing::debug!(dir = %profile.dir().display(), "profile directory");
            }
            ProfileOutcome::Temporary => {
                tracing::info!("temporary profile: pages keep no data after closing");
            }
            ProfileOutcome::Failed(error) => tracing::error!(
                %error,
                "could not open the profile; pages keep no data after closing"
            ),
        }
        if let Some(error) = &self.instance_lock_error {
            tracing::warn!(%error, "could not lock the profile; single-instance guard off");
        }
        match &self.settings {
            SettingsOutcome::Loaded { invalid } => {
                for key in invalid {
                    tracing::warn!(key, "invalid stored setting; using its default");
                }
            }
            SettingsOutcome::Defaults => tracing::debug!("default settings"),
            SettingsOutcome::Failed(error) => {
                tracing::error!(%error, "could not read the settings; using defaults");
            }
        }
    }
}

/// Opens the profile `mode` asks for, in its platform or explicit location. If
/// another instance already owns the persistent profile, forwards `targets` to
/// it.
pub(crate) fn open(mode: ProfileMode, targets: &[String]) -> OpenOutcome {
    open_with(mode, targets, || {
        Profile::default_dir(Os::CURRENT, |name| std::env::var_os(name))
    })
}

fn open_with(
    mode: ProfileMode,
    targets: &[String],
    locate: impl FnOnce() -> Result<PathBuf, ProfileError>,
) -> OpenOutcome {
    let profile = match mode {
        ProfileMode::Temporary => ProfileOutcome::Temporary,
        ProfileMode::Custom(dir) => match Profile::open(dir) {
            Ok(profile) => ProfileOutcome::Opened(profile),
            Err(error) => ProfileOutcome::Failed(error),
        },
        ProfileMode::Default => match locate().and_then(Profile::open) {
            Ok(profile) => ProfileOutcome::Opened(profile),
            Err(error) => ProfileOutcome::Failed(error),
        },
    };
    let (instance, instance_lock_error) = match &profile {
        ProfileOutcome::Opened(opened) => {
            match instance::acquire(&opened.lock_path(), &opened.socket_path(), targets) {
                AcquireOutcome::Primary(server) => (Some(server), None),
                AcquireOutcome::Forwarded => return OpenOutcome::Forwarded,
                AcquireOutcome::AlreadyRunning(error) => {
                    return OpenOutcome::AlreadyRunning(error);
                }
                AcquireOutcome::LockError(error) => (None, Some(error.to_string())),
            }
        }
        ProfileOutcome::Temporary | ProfileOutcome::Failed(_) => (None, None),
    };
    let (storage, (settings, database, settings_outcome)) = match &profile {
        ProfileOutcome::Opened(opened) => (
            WebStorage::Persistent(opened.web_dir()),
            load_settings(opened),
        ),
        ProfileOutcome::Temporary | ProfileOutcome::Failed(_) => (
            WebStorage::Temporary,
            (Settings::default(), None, SettingsOutcome::Defaults),
        ),
    };
    let filters_dir = match (&profile, &database) {
        (ProfileOutcome::Opened(opened), Some(_)) => Some(opened.filters_dir()),
        _ => None,
    };
    OpenOutcome::Start(Box::new(Startup {
        storage,
        settings,
        database,
        filters_dir,
        instance,
        report: Report {
            profile,
            settings: settings_outcome,
            instance_lock_error,
        },
    }))
}

/// The stored settings and the open database, or the defaults and no
/// database when it cannot be read (it is then not written either).
fn load_settings(profile: &Profile) -> (Settings, Option<Database>, SettingsOutcome) {
    let opened = Database::open(profile)
        .and_then(|database| database.load_settings().map(|loaded| (database, loaded)));
    match opened {
        Ok((database, loaded)) => (
            loaded.settings,
            Some(database),
            SettingsOutcome::Loaded {
                invalid: loaded.invalid,
            },
        ),
        Err(error) => (Settings::default(), None, SettingsOutcome::Failed(error)),
    }
}

#[cfg(test)]
mod tests {
    use vb_storage::{Blocking, SearchProvider};

    use super::*;

    /// A fresh directory under the system temporary directory, removed on drop.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("vb-app-test-{}-{name}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            Self(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn start(outcome: OpenOutcome) -> Startup {
        match outcome {
            OpenOutcome::Start(startup) => *startup,
            other => panic!("expected startup, got {other:?}"),
        }
    }

    #[test]
    fn temporary_mode_never_touches_the_profile() {
        let startup = start(open_with(ProfileMode::Temporary, &[], || {
            panic!("the profile must not be located")
        }));
        assert_eq!(startup.storage, WebStorage::Temporary);
        assert_eq!(startup.settings, Settings::default());
        assert!(startup.database.is_none());
        assert!(startup.filters_dir.is_none());
        assert!(startup.instance.is_none());
        assert!(matches!(startup.report.profile, ProfileOutcome::Temporary));
    }

    #[test]
    fn default_mode_keeps_pages_data_in_the_profile() {
        let scratch = Scratch::new("default");
        let startup = start(open_with(ProfileMode::Default, &[], || {
            Ok(scratch.0.clone())
        }));
        assert_eq!(
            startup.storage,
            WebStorage::Persistent(scratch.0.join("web"))
        );
        assert!(matches!(startup.report.profile, ProfileOutcome::Opened(_)));
        assert!(matches!(
            startup.report.settings,
            SettingsOutcome::Loaded { .. }
        ));
        assert_eq!(startup.filters_dir, Some(scratch.0.join("filters")));
        assert!(startup.instance.is_some());
    }

    #[test]
    fn custom_profile_opens_its_directory_without_reading_default_location() {
        let scratch = Scratch::new("custom");
        let startup = start(open_with(
            ProfileMode::Custom(scratch.0.clone()),
            &[],
            || panic!("default directory must not be located"),
        ));
        assert_eq!(
            startup.storage,
            WebStorage::Persistent(scratch.0.join("web"))
        );
        assert_eq!(startup.filters_dir, Some(scratch.0.join("filters")));
        assert!(startup.instance.is_some());
    }

    #[cfg(unix)]
    #[test]
    fn opening_an_in_use_profile_forwards_arguments_to_the_owner() {
        let scratch = Scratch::new("single-instance");
        let first = start(open_with(ProfileMode::Default, &[], || {
            Ok(scratch.0.clone())
        }));
        let args = vec!["https://servo.org".to_owned()];
        let second = open_with(ProfileMode::Default, &args, || Ok(scratch.0.clone()));
        assert!(matches!(second, OpenOutcome::Forwarded));
        assert_eq!(first.instance.as_ref().unwrap().take_requests(), vec![args]);
    }

    #[test]
    fn stored_settings_are_used() {
        let scratch = Scratch::new("stored");
        let profile = Profile::open(scratch.0.clone()).unwrap();
        let stored = Settings {
            search: SearchProvider::DuckDuckGo,
            blocking: Blocking::Off,
            ..Settings::default()
        };
        Database::open(&profile)
            .unwrap()
            .save_settings(&stored)
            .unwrap();
        let startup = start(open_with(ProfileMode::Default, &[], || {
            Ok(scratch.0.clone())
        }));
        assert_eq!(startup.settings, stored);
        assert!(startup.database.is_some());
    }

    #[test]
    fn an_unreadable_database_falls_back_to_defaults() {
        let scratch = Scratch::new("unreadable");
        let profile = Profile::open(scratch.0.clone()).unwrap();
        std::fs::write(profile.database_path(), b"not a database").unwrap();
        let startup = start(open_with(ProfileMode::Default, &[], || {
            Ok(scratch.0.clone())
        }));
        assert_eq!(startup.settings, Settings::default());
        assert!(
            startup.database.is_none(),
            "an unreadable file is never overwritten"
        );
        assert!(startup.filters_dir.is_none(), "nowhere to record lists");
        assert!(matches!(
            startup.report.settings,
            SettingsOutcome::Failed(_)
        ));
        // Pages still keep their data.
        assert!(matches!(startup.storage, WebStorage::Persistent(_)));
    }

    #[test]
    fn an_unusable_profile_falls_back_to_temporary_storage() {
        let startup = start(open_with(ProfileMode::Default, &[], || {
            Err(ProfileError::NoDataDir("HOME"))
        }));
        assert_eq!(startup.storage, WebStorage::Temporary);
        assert_eq!(startup.settings, Settings::default());
        assert!(startup.instance.is_none());
        assert!(matches!(startup.report.profile, ProfileOutcome::Failed(_)));
    }
}
