//! Command line: `vbrowser [OPTIONS] [ADDRESS...]` opens each address in its
//! own tab, or prints help/version and exits.

use std::fmt;
use std::path::PathBuf;

use vb_engine::{SearchEngine, WebAddress};

use crate::ui::omnibox;

/// Option that keeps pages from storing anything after the browser closes,
/// for tests and measurements that must not depend on earlier runs.
const TEMPORARY_PROFILE: &str = "--temporary-profile";

/// Option that selects an explicit profile directory.
const PROFILE: &str = "--profile";

/// Usage text printed for `-h` / `--help`.
const HELP: &str = "\
Vbrowser — a light, private web browser built on Servo.

Usage: vbrowser [OPTIONS] [ADDRESS...]

Options:
  --profile <DIR>        Use a specific profile directory
  --temporary-profile    Keep no data after the browser closes
  -h, --help             Print this help message and exit
  -V, --version          Print the version and exit

Each ADDRESS is opened in its own tab (URLs and host names open directly;
other text is searched with the configured search engine).";

/// Version line printed for `-V` / `--version`.
const VERSION: &str = concat!("vbrowser ", env!("CARGO_PKG_VERSION"));

/// Where pages keep their data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ProfileMode {
    /// In the platform's default user profile, kept across restarts.
    Default,
    /// In an explicit directory given with `--profile <DIR>`.
    Custom(PathBuf),
    /// Nowhere: a temporary directory deleted on exit.
    Temporary,
}

/// What the command line asks the binary to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CliAction {
    /// Print usage text and exit with status 0.
    Help,
    /// Print version text and exit with status 0.
    Version,
    /// Start the browser (or forward `targets` to a running instance).
    Run {
        profile: ProfileMode,
        targets: Vec<String>,
    },
}

/// Why command line parsing failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CliError {
    /// An unrecognized flag starting with `-`.
    UnknownOption(String),
    /// A flag that requires a value did not get one.
    MissingValue(&'static str),
    /// `--profile` and `--temporary-profile` were passed together.
    ConflictingProfiles,
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownOption(flag) => {
                write!(f, "unknown option `{flag}` (try `--help`)")
            }
            Self::MissingValue(flag) => {
                write!(f, "option `{flag}` requires a directory path")
            }
            Self::ConflictingProfiles => {
                write!(
                    f,
                    "`{PROFILE}` and `{TEMPORARY_PROFILE}` cannot be used together"
                )
            }
        }
    }
}

impl std::error::Error for CliError {}

/// Usage text for `-h` / `--help`.
pub(crate) fn help_text() -> &'static str {
    HELP
}

/// Version line for `-V` / `--version`.
pub(crate) fn version_text() -> &'static str {
    VERSION
}

/// Parses command line arguments (without the program name).
pub(crate) fn parse(args: &[String]) -> Result<CliAction, CliError> {
    let mut profile = ProfileMode::Default;
    let mut targets = Vec::new();
    let mut index = 0;
    let mut accept_options = true;

    while index < args.len() {
        let arg = &args[index];
        index += 1;

        if accept_options && arg == "--" {
            accept_options = false;
            continue;
        }
        if accept_options && arg.starts_with('-') && arg != "-" {
            if arg == "-h" || arg == "--help" {
                return Ok(CliAction::Help);
            }
            if arg == "-V" || arg == "--version" {
                return Ok(CliAction::Version);
            }
            if arg == TEMPORARY_PROFILE {
                if matches!(profile, ProfileMode::Custom(_)) {
                    return Err(CliError::ConflictingProfiles);
                }
                profile = ProfileMode::Temporary;
                continue;
            }
            if arg == PROFILE {
                let value = args
                    .get(index)
                    .filter(|value| !value.is_empty())
                    .ok_or(CliError::MissingValue(PROFILE))?;
                index += 1;
                set_custom_profile(&mut profile, value)?;
                continue;
            }
            if let Some(value) = arg.strip_prefix("--profile=") {
                if value.is_empty() {
                    return Err(CliError::MissingValue(PROFILE));
                }
                set_custom_profile(&mut profile, value)?;
                continue;
            }
            return Err(CliError::UnknownOption(arg.clone()));
        }
        targets.push(arg.clone());
    }

    Ok(CliAction::Run { profile, targets })
}

fn set_custom_profile(profile: &mut ProfileMode, dir: &str) -> Result<(), CliError> {
    if matches!(profile, ProfileMode::Temporary) {
        return Err(CliError::ConflictingProfiles);
    }
    *profile = ProfileMode::Custom(PathBuf::from(dir));
    Ok(())
}

/// The addresses to open at startup, one tab each, in order.
///
/// Each argument is read like address field text: URLs and host names open,
/// other text becomes a search. Blank arguments are skipped.
pub(crate) fn startup_addresses(
    args: impl IntoIterator<Item = String>,
    search: SearchEngine,
) -> Vec<WebAddress> {
    args.into_iter()
        .filter_map(|arg| omnibox::resolve(&arg, search))
        .collect()
}

/// The program's arguments, skipping its name and any that are not valid UTF-8.
pub(crate) fn args() -> Vec<String> {
    std::env::args_os()
        .skip(1)
        .filter_map(|arg| match arg.into_string() {
            Ok(arg) => Some(arg),
            Err(_) => {
                tracing::warn!("ignoring a command line argument that is not UTF-8");
                None
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEARCH: SearchEngine = SearchEngine::Google;

    fn strings(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| (*arg).to_owned()).collect()
    }

    fn addresses(args: &[&str]) -> Vec<WebAddress> {
        startup_addresses(strings(args), SEARCH)
    }

    fn address(url: &str) -> WebAddress {
        WebAddress::parse(url).unwrap()
    }

    #[test]
    fn no_arguments_open_nothing() {
        assert_eq!(
            parse(&[]).unwrap(),
            CliAction::Run {
                profile: ProfileMode::Default,
                targets: Vec::new(),
            }
        );
        assert!(addresses(&[]).is_empty());
    }

    #[test]
    fn help_and_version_flags_short_circuit() {
        assert_eq!(parse(&strings(&["--help"])).unwrap(), CliAction::Help);
        assert_eq!(parse(&strings(&["-h"])).unwrap(), CliAction::Help);
        assert_eq!(parse(&strings(&["--version"])).unwrap(), CliAction::Version);
        assert_eq!(parse(&strings(&["-V"])).unwrap(), CliAction::Version);
        assert!(help_text().contains("--profile"));
        assert!(version_text().starts_with("vbrowser "));
    }

    #[test]
    fn urls_and_hosts_open_in_order() {
        assert_eq!(
            addresses(&["https://servo.org/a", "wikipedia.org", "vbrowser://newtab"]),
            [
                address("https://servo.org/a"),
                address("https://wikipedia.org"),
                address("vbrowser://newtab"),
            ]
        );
    }

    #[test]
    fn other_text_becomes_a_search() {
        assert_eq!(addresses(&["rust lang"]), [SEARCH.search("rust lang")]);
    }

    #[test]
    fn temporary_and_custom_profile_options_are_parsed() {
        assert_eq!(
            parse(&strings(&["--temporary-profile", "servo.org"])).unwrap(),
            CliAction::Run {
                profile: ProfileMode::Temporary,
                targets: strings(&["servo.org"]),
            }
        );
        assert_eq!(
            parse(&strings(&["--profile", "/tmp/work", "servo.org"])).unwrap(),
            CliAction::Run {
                profile: ProfileMode::Custom(PathBuf::from("/tmp/work")),
                targets: strings(&["servo.org"]),
            }
        );
        assert_eq!(
            parse(&strings(&["--profile=/tmp/work"])).unwrap(),
            CliAction::Run {
                profile: ProfileMode::Custom(PathBuf::from("/tmp/work")),
                targets: Vec::new(),
            }
        );
    }

    #[test]
    fn unknown_missing_and_conflicting_options_fail() {
        assert_eq!(
            parse(&strings(&["--verbose"])),
            Err(CliError::UnknownOption("--verbose".to_owned()))
        );
        assert_eq!(
            parse(&strings(&["--profile"])),
            Err(CliError::MissingValue("--profile"))
        );
        assert_eq!(
            parse(&strings(&["--profile="])),
            Err(CliError::MissingValue("--profile"))
        );
        assert_eq!(
            parse(&strings(&["--temporary-profile", "--profile", "/tmp/a"])),
            Err(CliError::ConflictingProfiles)
        );
        assert_eq!(
            parse(&strings(&["--profile", "/tmp/a", "--temporary-profile"])),
            Err(CliError::ConflictingProfiles)
        );
    }

    #[test]
    fn double_dash_ends_option_parsing() {
        assert_eq!(
            parse(&strings(&["--", "--not-a-flag"])).unwrap(),
            CliAction::Run {
                profile: ProfileMode::Default,
                targets: strings(&["--not-a-flag"]),
            }
        );
    }
}
