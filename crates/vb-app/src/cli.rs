//! Command line: `vbrowser [ADDRESS...]` opens each address in its own tab.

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
    fn options_and_blank_arguments_are_skipped() {
        assert_eq!(
            addresses(&["--verbose", "-x", "", "   ", "servo.org"]),
            [address("https://servo.org")]
        );
    }
}
