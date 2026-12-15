//! Content blocking hook: the engine asks a [`RequestFilter`] about every
//! subresource a page loads (ARQ-03). The decision logic lives outside the
//! engine (`vb-shield`), so it stays testable without Servo.

use url::Url;

/// What a page is loading, as filter lists distinguish it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceKind {
    /// A frame inside the page (`<iframe>`).
    Subdocument,
    /// A script or worker.
    Script,
    /// A stylesheet.
    Stylesheet,
    /// An image.
    Image,
    /// A web font.
    Font,
    /// Audio, video or text tracks.
    Media,
    /// `fetch()` or `XMLHttpRequest`.
    Xhr,
    /// A WebSocket connection.
    WebSocket,
    /// A report sent by the browser (CSP reports).
    Ping,
    /// Anything else.
    Other,
}

/// One subresource request, as the filter sees it.
#[derive(Debug, Clone, Copy)]
pub struct ResourceRequest<'a> {
    /// What is being requested.
    pub url: &'a Url,
    /// The page that requests it, used to tell first from third parties.
    pub page_url: Option<&'a Url>,
    /// The kind of resource.
    pub kind: ResourceKind,
}

/// Whether a request may go ahead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterDecision {
    /// Let the request through.
    Allow,
    /// Cancel it; the page sees a network error.
    Block,
}

/// Decides which subresources load. Called on the UI thread for every
/// subresource, so it must be fast.
pub trait RequestFilter: 'static {
    /// The decision for `request`.
    fn check(&self, request: &ResourceRequest<'_>) -> FilterDecision;
}

/// A filter that allows everything, and an [`crate::ElementHider`] that hides nothing.
#[derive(Debug, Clone, Copy, Default)]
pub struct AllowAll;

impl RequestFilter for AllowAll {
    fn check(&self, _request: &ResourceRequest<'_>) -> FilterDecision {
        FilterDecision::Allow
    }
}

/// The kind of a request from Servo's fetch destination name, or `None` for
/// requests that are never filtered: documents (the page the user opened;
/// Servo reports frame navigations the same way) and non-web schemes.
pub(crate) fn kind_of(destination: &str, url: &Url) -> Option<ResourceKind> {
    match url.scheme() {
        "http" | "https" => {}
        "ws" | "wss" => return Some(ResourceKind::WebSocket),
        _ => return None,
    }
    let kind = match destination {
        "document" => return None,
        "iframe" | "frame" => ResourceKind::Subdocument,
        "script" | "worker" | "sharedworker" | "serviceworker" | "audioworklet"
        | "paintworklet" => ResourceKind::Script,
        "style" => ResourceKind::Stylesheet,
        "image" => ResourceKind::Image,
        "font" => ResourceKind::Font,
        "audio" | "video" | "track" => ResourceKind::Media,
        // `fetch()` and `XMLHttpRequest` have no destination.
        "" => ResourceKind::Xhr,
        "report" => ResourceKind::Ping,
        _ => ResourceKind::Other,
    };
    Some(kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(destination: &str, url: &str) -> Option<ResourceKind> {
        kind_of(destination, &Url::parse(url).unwrap())
    }

    #[test]
    fn documents_are_never_filtered() {
        assert_eq!(kind("document", "https://news.example/"), None);
    }

    #[test]
    fn internal_and_local_schemes_are_never_filtered() {
        assert_eq!(kind("style", "vbrowser://shared/theme.css"), None);
        assert_eq!(kind("image", "data:image/png;base64,AA=="), None);
        assert_eq!(kind("script", "blob:https://a.example/1"), None);
    }

    #[test]
    fn destinations_map_to_kinds() {
        let url = "https://cdn.example/x";
        for (destination, expected) in [
            ("iframe", ResourceKind::Subdocument),
            ("script", ResourceKind::Script),
            ("worker", ResourceKind::Script),
            ("style", ResourceKind::Stylesheet),
            ("image", ResourceKind::Image),
            ("font", ResourceKind::Font),
            ("video", ResourceKind::Media),
            ("", ResourceKind::Xhr),
            ("report", ResourceKind::Ping),
            ("manifest", ResourceKind::Other),
        ] {
            assert_eq!(kind(destination, url), Some(expected), "{destination:?}");
        }
    }

    #[test]
    fn websockets_are_filtered() {
        assert_eq!(
            kind("", "wss://live.example/socket"),
            Some(ResourceKind::WebSocket)
        );
    }
}
