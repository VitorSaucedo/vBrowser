//! Chooses where pages keep their data: the user's profile, or nowhere.

use std::path::PathBuf;

use vb_engine::WebStorage;
use vb_storage::{Os, Profile, ProfileError};

use crate::cli::ProfileMode;

/// How the storage was chosen, to log once Servo has installed the logger.
#[derive(Debug)]
pub(crate) enum ProfileOutcome {
    /// The user's profile is in use.
    Opened(Profile),
    /// A temporary profile was asked for.
    Temporary,
    /// The profile could not be opened; pages use temporary storage.
    Failed(ProfileError),
}

impl ProfileOutcome {
    /// Reports the outcome. The profile path holds the user's name, so it is
    /// only logged at debug level (RUST-06).
    pub(crate) fn log(&self) {
        match self {
            Self::Opened(profile) => {
                tracing::info!("profile opened");
                tracing::debug!(dir = %profile.dir().display(), "profile directory");
            }
            Self::Temporary => {
                tracing::info!("temporary profile: pages keep no data after closing");
            }
            Self::Failed(error) => tracing::error!(
                %error,
                "could not open the profile; pages keep no data after closing"
            ),
        }
    }
}

/// Where pages keep their data in `mode`. A profile that cannot be opened
/// falls back to temporary storage rather than keeping the browser closed.
pub(crate) fn web_storage(mode: ProfileMode) -> (WebStorage, ProfileOutcome) {
    choose(mode, || {
        Profile::default_dir(Os::CURRENT, |name| std::env::var_os(name))
    })
}

fn choose(
    mode: ProfileMode,
    locate: impl FnOnce() -> Result<PathBuf, ProfileError>,
) -> (WebStorage, ProfileOutcome) {
    if mode == ProfileMode::Temporary {
        return (WebStorage::Temporary, ProfileOutcome::Temporary);
    }
    match locate().and_then(Profile::open) {
        Ok(profile) => (
            WebStorage::Persistent(profile.web_dir()),
            ProfileOutcome::Opened(profile),
        ),
        Err(error) => (WebStorage::Temporary, ProfileOutcome::Failed(error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vb-app-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn temporary_mode_never_touches_the_profile() {
        let (storage, outcome) = choose(ProfileMode::Temporary, || {
            panic!("the profile must not be located")
        });
        assert_eq!(storage, WebStorage::Temporary);
        assert!(matches!(outcome, ProfileOutcome::Temporary));
    }

    #[test]
    fn default_mode_keeps_pages_data_in_the_profile() {
        let dir = scratch("default");
        let (storage, outcome) = choose(ProfileMode::Default, || Ok(dir.clone()));
        assert_eq!(storage, WebStorage::Persistent(dir.join("web")));
        assert!(matches!(outcome, ProfileOutcome::Opened(_)));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_unusable_profile_falls_back_to_temporary_storage() {
        let (storage, outcome) = choose(ProfileMode::Default, || {
            Err(ProfileError::NoDataDir("HOME"))
        });
        assert_eq!(storage, WebStorage::Temporary);
        assert!(matches!(outcome, ProfileOutcome::Failed(_)));
    }
}
