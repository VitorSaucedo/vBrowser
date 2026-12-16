//! How the engine answers requests it handles itself: blocked loads and
//! internal API calls.

use http::header::{CACHE_CONTROL, CONTENT_TYPE};
use http::{HeaderMap, HeaderValue, StatusCode};
use servo::{WebResourceLoad, WebResourceResponse};
use url::Url;

use crate::api::ApiReply;
use crate::filter;

/// How a blocked request is answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Blocked {
    /// A network error, which the page handles like any failed load.
    Cancel,
    /// An empty HTML document. For frames: a cancelled frame load never
    /// finishes in Servo 0.9.0, so the page holding it never fires `load`
    /// nor reaches `LoadStatus::Complete` (and step 2 of element hiding
    /// never runs).
    EmptyDocument,
}

impl Blocked {
    pub(crate) fn answer(kind: filter::ResourceKind) -> Self {
        match kind {
            filter::ResourceKind::Subdocument => Self::EmptyDocument,
            _ => Self::Cancel,
        }
    }
}

/// Answers a blocked frame with an empty HTML document, never cached.
pub(crate) fn respond_empty_document(load: WebResourceLoad, url: Url) {
    let mut headers = HeaderMap::new();
    headers.insert(
        CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    let response = WebResourceResponse::new(url)
        .status_code(StatusCode::OK)
        .status_message(b"OK".to_vec())
        .headers(headers);
    load.intercept(response).finish();
}

/// Sends an API reply. Never cached: the state behind it changes.
pub(crate) fn respond(load: WebResourceLoad, url: Url, reply: ApiReply) {
    let (status, body) = match reply {
        ApiReply::Json(json) => (StatusCode::OK, json.into_bytes()),
        ApiReply::BadRequest => (StatusCode::BAD_REQUEST, Vec::new()),
        ApiReply::NotFound => (StatusCode::NOT_FOUND, Vec::new()),
        ApiReply::Failed => (StatusCode::INTERNAL_SERVER_ERROR, Vec::new()),
    };
    let mut headers = HeaderMap::new();
    headers.insert(
        CONTENT_TYPE,
        HeaderValue::from_static("application/json; charset=utf-8"),
    );
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    let response = WebResourceResponse::new(url)
        .status_code(status)
        .status_message(status.canonical_reason().unwrap_or("").into())
        .headers(headers);
    let mut intercepted = load.intercept(response);
    intercepted.send_body_data(body);
    intercepted.finish();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filter::ResourceKind;

    #[test]
    fn blocked_frames_get_an_empty_document_so_their_page_finishes_loading() {
        assert_eq!(
            Blocked::answer(ResourceKind::Subdocument),
            Blocked::EmptyDocument
        );
        for kind in [
            ResourceKind::Script,
            ResourceKind::Stylesheet,
            ResourceKind::Image,
            ResourceKind::Font,
            ResourceKind::Media,
            ResourceKind::Xhr,
            ResourceKind::WebSocket,
            ResourceKind::Ping,
            ResourceKind::Other,
        ] {
            assert_eq!(Blocked::answer(kind), Blocked::Cancel, "{kind:?}");
        }
    }
}
