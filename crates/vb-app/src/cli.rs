//! Command line: `vbrowser [--temporary-profile] [ADDRESS...]` opens each
//! address in its own tab.

use vb_engine::{SearchEngine, WebAddress};

use crate::ui::omnibox;

/// The addresses to open at startup, one tab each, in order.
///
/// Each argument is read like address field text: URLs and host names open,
/// other text becomes a search. Arguments starting with `-` are reserved for
/// future options and skipped, as are blank ones.
pub(crate) fn startup_addresses(
    args: impl IntoIterator<Item = String>,
    search: SearchEngine,
) -> Vec<WebAddress> {
    args.into_iter()
        .filter(|arg| !arg.starts_with('-'))
        .filter_map(|arg| omnibox::resolve(&arg, search))
        .collect()
}

/// Option that keeps pages from storing anything after the browser closes,
/// for tests and measurements that must not depend on earlier runs.
const TEMPORARY_PROFILE: &str = "--temporary-profile";

/// Where pages keep their data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProfileMode {
    /// In the user's profile, kept across restarts.
    Default,
    /// Nowhere: a temporary directory deleted on exit.
    Temporary,
}

/// The profile mode the arguments ask for.
pub(crate) fn profile_mode(args: &[String]) -> ProfileMode {
    if args.iter().any(|arg| arg == TEMPORARY_PROFILE) {
        ProfileMode::Temporary
    } else {
        ProfileMode::Default
    }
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

    fn addresses(args: &[&str]) -> Vec<WebAddress> {
        startup_addresses(args.iter().map(|arg| (*arg).to_owned()), SEARCH)
    }

    fn address(url: &str) -> WebAddress {
        WebAddress::parse(url).unwrap()
    }

    #[test]
    fn no_arguments_open_nothing() {
        assert!(addresses(&[]).is_empty());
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
    fn temporary_profile_is_an_option() {
        let args = |list: &[&str]| list.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>();
        assert_eq!(profile_mode(&args(&["servo.org"])), ProfileMode::Default);
        let temporary = args(&["--temporary-profile", "servo.org"]);
        assert_eq!(profile_mode(&temporary), ProfileMode::Temporary);
        // It is not mistaken for an address.
        let opened = startup_addresses(temporary, SEARCH);
        assert_eq!(opened, [address("https://servo.org")]);
    }

    #[test]
    fn options_and_blank_arguments_are_skipped() {
        assert_eq!(
            addresses(&["--verbose", "-x", "", "   ", "servo.org"]),
            [address("https://servo.org")]
        );
    }
}
