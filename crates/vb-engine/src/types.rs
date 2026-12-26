//! Engine-independent value types shared with the rest of the workspace.

use std::fmt;

use url::Url;

use crate::{EngineError, INTERNAL_SCHEME};

/// Size of a drawing surface in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SurfaceSize {
    /// Width in physical pixels.
    pub width: u32,
    /// Height in physical pixels.
    pub height: u32,
}

impl SurfaceSize {
    /// Whether either side is zero, as with a minimized window.
    pub fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }

    /// The same size with each side raised to at least one pixel.
    pub(crate) fn at_least_one(self) -> Self {
        Self {
            width: self.width.max(1),
            height: self.height.max(1),
        }
    }
}

impl From<SurfaceSize> for dpi::PhysicalSize<u32> {
    fn from(size: SurfaceSize) -> Self {
        Self::new(size.width, size.height)
    }
}

/// Ratio between physical and logical pixels (1.0 on regular screens, 2.0 on HiDPI).
///
/// ```
/// use vb_engine::ScaleFactor;
/// assert!(ScaleFactor::new(1.5).is_ok());
/// assert!(ScaleFactor::new(0.0).is_err());
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScaleFactor(f32);

impl ScaleFactor {
    /// Validates a scale factor reported by the windowing system.
    pub fn new(value: f64) -> Result<Self, EngineError> {
        // `as f32` loses precision only, never validity, for finite positive values.
        let narrowed = value as f32;
        if value.is_finite() && value > 0.0 && narrowed.is_finite() && narrowed > 0.0 {
            Ok(Self(narrowed))
        } else {
            Err(EngineError::InvalidScaleFactor(value))
        }
    }

    /// The factor as Servo expects it.
    pub(crate) fn get(self) -> f32 {
        self.0
    }
}

/// An address the engine can open: `http`, `https`, or one of the browser's
/// own `vbrowser://` pages.
///
/// ```
/// use vb_engine::WebAddress;
/// assert!(WebAddress::parse("https://servo.org").is_ok());
/// assert!(WebAddress::parse("vbrowser://newtab").is_ok());
/// assert!(WebAddress::parse("file:///etc/passwd").is_err());
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct WebAddress(Url);

impl WebAddress {
    /// Parses untrusted text into an address, accepting only `http`, `https`
    /// and `vbrowser` with a page name (SEG-03).
    pub fn parse(text: &str) -> Result<Self, EngineError> {
        let url = Url::parse(text).map_err(EngineError::InvalidUrl)?;
        match url.scheme() {
            "http" | "https" => Ok(Self(url)),
            INTERNAL_SCHEME if url.host_str().is_some_and(|host| !host.is_empty()) => Ok(Self(url)),
            other => Err(EngineError::UnsupportedScheme(other.to_owned())),
        }
    }

    /// The address as text.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    pub(crate) fn into_url(self) -> Url {
        self.0
    }
}

/// A web search provider used when the address field holds a query.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchEngine {
    /// Google, the default (`busca_padrao`).
    Google,
    /// DuckDuckGo, which does not profile its users.
    DuckDuckGo,
    /// Startpage: private Google results without tracking.
    Startpage,
    /// Brave Search: independent index with no tracking.
    Brave,
    /// Qwant: European privacy-oriented search engine.
    Qwant,
}

impl SearchEngine {
    /// Every search engine, in the order settings list them.
    pub const ALL: [Self; 5] = [
        Self::Google,
        Self::DuckDuckGo,
        Self::Startpage,
        Self::Brave,
        Self::Qwant,
    ];

    /// The address that searches for `query`, with the query properly encoded.
    ///
    /// ```
    /// use vb_engine::{SearchEngine, WebAddress};
    /// let address = SearchEngine::Google.search("rust lang");
    /// assert_eq!(address, WebAddress::parse("https://www.google.com/search?q=rust+lang").unwrap());
    /// ```
    pub fn search(self, query: &str) -> WebAddress {
        let url = Url::parse_with_params(self.form_action(), [(self.query_field(), query)])
            .expect("search base URLs are valid constants");
        WebAddress(url)
    }

    /// The address a search form submits to with `GET`.
    pub fn form_action(self) -> &'static str {
        match self {
            Self::Google => "https://www.google.com/search",
            Self::DuckDuckGo => "https://duckduckgo.com/",
            Self::Startpage => "https://www.startpage.com/sp/search",
            Self::Brave => "https://search.brave.com/search",
            Self::Qwant => "https://www.qwant.com/",
        }
    }

    /// The name of the query parameter in a search form.
    pub fn query_field(self) -> &'static str {
        match self {
            Self::Startpage => "query",
            Self::Google | Self::DuckDuckGo | Self::Brave | Self::Qwant => "q",
        }
    }
}

// Only the host is shown so full URLs never end up in logs by accident (RUST-06).
impl fmt::Debug for WebAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("WebAddress")
            .field(&self.0.host_str().unwrap_or(""))
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_factor_accepts_common_values() {
        for value in [0.5, 1.0, 1.25, 2.0, 3.0] {
            assert_eq!(ScaleFactor::new(value).unwrap().get(), value as f32);
        }
    }

    #[test]
    fn scale_factor_rejects_invalid_values() {
        for value in [
            0.0,
            -1.0,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            1e-300,
            1e300,
        ] {
            assert!(
                ScaleFactor::new(value).is_err(),
                "{value} should be rejected"
            );
        }
    }

    #[test]
    fn web_address_accepts_http_and_https() {
        assert!(WebAddress::parse("https://servo.org").is_ok());
        assert!(WebAddress::parse("http://example.com/a?b=c").is_ok());
    }

    #[test]
    fn web_address_accepts_internal_pages() {
        assert!(WebAddress::parse("vbrowser://newtab").is_ok());
        assert!(WebAddress::parse("vbrowser://newtab/").is_ok());
    }

    #[test]
    fn web_address_rejects_internal_scheme_without_page() {
        for text in ["vbrowser:newtab", "vbrowser:///newtab", "vbrowser://"] {
            assert!(
                WebAddress::parse(text).is_err(),
                "{text} should be rejected"
            );
        }
    }

    #[test]
    fn web_address_rejects_other_schemes() {
        for text in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "data:text/html,x",
            "ftp://a.b",
        ] {
            assert!(
                matches!(
                    WebAddress::parse(text),
                    Err(EngineError::UnsupportedScheme(_))
                ),
                "{text} should be rejected"
            );
        }
    }

    #[test]
    fn web_address_rejects_garbage() {
        for text in ["", "servo.org", "https://", "not a url"] {
            assert!(
                WebAddress::parse(text).is_err(),
                "{text:?} should be rejected"
            );
        }
    }

    #[test]
    fn surface_size_emptiness() {
        assert!(
            SurfaceSize {
                width: 0,
                height: 10
            }
            .is_empty()
        );
        assert!(
            !SurfaceSize {
                width: 1,
                height: 1
            }
            .is_empty()
        );
        let grown = SurfaceSize {
            width: 0,
            height: 0,
        }
        .at_least_one();
        assert_eq!(
            grown,
            SurfaceSize {
                width: 1,
                height: 1
            }
        );
    }

    #[test]
    fn search_encodes_the_query() {
        let address = SearchEngine::Google.search("ação & 1+1=2 #tag?");
        let url = address.into_url();
        assert_eq!(url.host_str(), Some("www.google.com"));
        assert_eq!(url.path(), "/search");
        let pairs: Vec<_> = url.query_pairs().collect();
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].0, "q");
        assert_eq!(pairs[0].1, "ação & 1+1=2 #tag?");
        assert_eq!(url.fragment(), None);
    }

    #[test]
    fn privacy_search_engines_build_expected_urls() {
        assert_eq!(
            SearchEngine::DuckDuckGo.search("servo").into_url().as_str(),
            "https://duckduckgo.com/?q=servo"
        );
        assert_eq!(
            SearchEngine::Startpage.search("servo").into_url().as_str(),
            "https://www.startpage.com/sp/search?query=servo"
        );
        assert_eq!(
            SearchEngine::Brave.search("servo").into_url().as_str(),
            "https://search.brave.com/search?q=servo"
        );
        assert_eq!(
            SearchEngine::Qwant.search("servo").into_url().as_str(),
            "https://www.qwant.com/?q=servo"
        );
    }

    #[test]
    fn web_address_debug_hides_path_and_query() {
        let address = WebAddress::parse("https://servo.org/secret?token=123").unwrap();
        let shown = format!("{address:?}");
        assert!(shown.contains("servo.org"));
        assert!(!shown.contains("secret") && !shown.contains("token"));
    }
}
