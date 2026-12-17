//! Decides whether address field text is an address or a search.

use vb_engine::{SearchEngine, WebAddress};

/// Turns what the user typed into an address to open; `None` for blank input.
///
/// Full `http(s)` URLs and `vbrowser://` pages open as typed, host-like text gets a scheme, and
/// everything else (including other schemes such as `file:`) becomes a search.
pub(crate) fn resolve(input: &str, search: SearchEngine) -> Option<WebAddress> {
    let input = input.trim();
    if input.is_empty() {
        return None;
    }
    if let Ok(address) = WebAddress::parse(input) {
        return Some(address);
    }
    if let Some(address) = as_host(input) {
        return Some(address);
    }
    Some(search.search(input))
}

/// Whether [`resolve`] opens `input` as an address rather than searching it.
pub(crate) fn is_address(input: &str) -> bool {
    let input = input.trim();
    WebAddress::parse(input).is_ok() || as_host(input).is_some()
}

/// Accepts `example.com/path` or `localhost:8080`; local hosts use plain http.
fn as_host(input: &str) -> Option<WebAddress> {
    if input.contains(char::is_whitespace) {
        return None;
    }
    let host = input.split(['/', '?', '#']).next().unwrap_or(input);
    let is_local = host == "localhost" || host.starts_with("localhost:");
    let scheme = if is_local { "http" } else { "https" };
    if !is_local && !host.contains('.') {
        return None;
    }
    WebAddress::parse(&format!("{scheme}://{input}")).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolved(input: &str) -> WebAddress {
        resolve(input, SearchEngine::Google).unwrap()
    }

    fn address(url: &str) -> WebAddress {
        WebAddress::parse(url).unwrap()
    }

    #[test]
    fn internal_pages_open_as_typed() {
        assert_eq!(resolved("vbrowser://newtab"), address("vbrowser://newtab"));
    }

    #[test]
    fn full_urls_open_as_typed() {
        assert_eq!(
            resolved("https://servo.org/a?b=1"),
            address("https://servo.org/a?b=1")
        );
        assert_eq!(
            resolved("http://example.com"),
            address("http://example.com")
        );
    }

    #[test]
    fn hosts_get_https() {
        assert_eq!(resolved("servo.org"), address("https://servo.org"));
        assert_eq!(
            resolved("  wiki.org/Rust  "),
            address("https://wiki.org/Rust")
        );
    }

    #[test]
    fn localhost_gets_http() {
        assert_eq!(
            resolved("localhost:8080/x"),
            address("http://localhost:8080/x")
        );
        assert_eq!(resolved("localhost"), address("http://localhost"));
    }

    #[test]
    fn phrases_and_words_are_searched() {
        for query in ["rust lang", "ação", "what is 2.5", "localhost is slow"] {
            assert_eq!(
                resolved(query),
                SearchEngine::Google.search(query),
                "{query}"
            );
        }
    }

    #[test]
    fn other_schemes_are_searched_not_opened() {
        for query in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "javascript:a.b",
        ] {
            assert_eq!(
                resolved(query),
                SearchEngine::Google.search(query),
                "{query}"
            );
        }
    }

    #[test]
    fn addresses_are_told_from_searches() {
        for address in [
            "servo.org",
            " https://a.example/x ",
            "localhost:8080",
            "vbrowser://settings",
        ] {
            assert!(is_address(address), "{address}");
        }
        for search in ["rust lang", "ação", "file:///etc/passwd", ""] {
            assert!(!is_address(search), "{search}");
        }
    }

    #[test]
    fn blank_input_does_nothing() {
        assert_eq!(resolve("", SearchEngine::Google), None);
        assert_eq!(resolve("   ", SearchEngine::Google), None);
    }
}
