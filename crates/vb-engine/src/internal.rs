//! The `vbrowser://` scheme: internal pages served from the binary.
//!
//! The engine only routes requests; the app decides what each page contains
//! through [`InternalPages`], so pages stay testable without Servo.

use std::borrow::Cow;
use std::future::{self, Future};
use std::pin::Pin;

use http::HeaderValue;
use http::header::CONTENT_TYPE;
use servo::protocol_handler::{
    DoneChannel, FetchContext, HttpStatus, NetworkError, ProtocolHandler, ProtocolRegistry,
    Request, ResourceFetchTiming, Response, ResponseBody,
};
use url::Url;

/// Scheme of the browser's own pages, as in `vbrowser://newtab`.
pub const INTERNAL_SCHEME: &str = "vbrowser";

/// One file of an internal page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InternalResource {
    /// File contents.
    pub bytes: Cow<'static, [u8]>,
    /// Media type sent as `Content-Type`, such as `text/html; charset=utf-8`.
    /// Servo refuses module scripts and stylesheets without the right one.
    pub mime: &'static str,
}

/// Supplies the files behind `vbrowser://` addresses.
///
/// Called from Servo's network threads, so it must be `Send + Sync`.
pub trait InternalPages: Send + Sync + 'static {
    /// The file at `vbrowser://{host}/{path}`. `path` has no leading slash and
    /// is empty for the page itself. `None` answers with a network error.
    fn get(&self, host: &str, path: &str) -> Option<InternalResource>;
}

/// A registry with the `vbrowser` scheme bound to `pages`, for `ServoBuilder`.
pub(crate) fn registry(pages: impl InternalPages) -> ProtocolRegistry {
    let mut registry = ProtocolRegistry::default();
    registry
        .register(INTERNAL_SCHEME, InternalProtocol(Box::new(pages)))
        .expect("a fresh registry accepts the non-reserved vbrowser scheme");
    registry
}

struct InternalProtocol(Box<dyn InternalPages>);

impl ProtocolHandler for InternalProtocol {
    fn load<'a>(
        &'a self,
        request: &'a mut Request,
        _done_chan: &mut DoneChannel,
        _context: &FetchContext,
    ) -> Pin<Box<dyn Future<Output = Response> + Send + 'a>> {
        let url = request.current_url();
        let resource = locate(url.as_url()).and_then(|(host, path)| self.0.get(host, path));
        let response = match resource {
            Some(resource) => {
                let mut response =
                    Response::new(url, ResourceFetchTiming::new(request.timing_type()));
                response
                    .headers
                    .insert(CONTENT_TYPE, HeaderValue::from_static(resource.mime));
                *response.body.lock() = ResponseBody::Done(resource.bytes.into_owned());
                response.status = HttpStatus::default();
                response
            }
            None => {
                tracing::debug!("unknown internal page requested");
                Response::network_error(NetworkError::ResourceLoadError(
                    "no such internal page".into(),
                ))
            }
        };
        Box::pin(future::ready(response))
    }

    /// Module scripts are fetched in CORS mode, and `vbrowser://` URLs have an
    /// opaque origin, so without this a page could not load its own modules.
    /// Web pages may not read these files: `api::access` refuses their
    /// requests before they get here. User data still only goes through an
    /// internal page's API, never into these files.
    fn is_fetchable(&self) -> bool {
        true
    }
}

/// Splits `vbrowser://host/path` into host and path (without the leading slash).
fn locate(url: &Url) -> Option<(&str, &str)> {
    if url.scheme() != INTERNAL_SCHEME {
        return None;
    }
    let host = url.host_str().filter(|host| !host.is_empty())?;
    Some((host, url.path().trim_start_matches('/')))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(text: &str) -> Option<(String, String)> {
        let url = Url::parse(text).unwrap();
        locate(&url).map(|(host, path)| (host.to_owned(), path.to_owned()))
    }

    fn pair(host: &str, path: &str) -> Option<(String, String)> {
        Some((host.to_owned(), path.to_owned()))
    }

    #[test]
    fn page_without_path() {
        assert_eq!(parts("vbrowser://newtab"), pair("newtab", ""));
        assert_eq!(parts("vbrowser://newtab/"), pair("newtab", ""));
    }

    #[test]
    fn file_inside_a_page() {
        assert_eq!(
            parts("vbrowser://newtab/newtab.js"),
            pair("newtab", "newtab.js")
        );
        assert_eq!(
            parts("vbrowser://shared/fonts/a.ttf?x#y"),
            pair("shared", "fonts/a.ttf")
        );
    }

    #[test]
    fn other_schemes_and_missing_hosts_are_ignored() {
        assert_eq!(parts("https://newtab/"), None);
        assert_eq!(parts("vbrowser:newtab"), None);
        assert_eq!(parts("vbrowser:///newtab"), None);
    }
}
