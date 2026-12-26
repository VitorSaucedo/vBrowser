//! Downloads filter lists over HTTPS with `hyper`, which Servo already
//! builds. A small single-thread `tokio` runtime lives only as long as one
//! update round, on the round's own thread (ADR 0016).

use std::time::Duration;

use http_body_util::{BodyExt as _, Empty, Limited};
use hyper::body::Bytes;
use hyper::header::{
    ETAG, HeaderMap, HeaderValue, IF_MODIFIED_SINCE, IF_NONE_MATCH, LAST_MODIFIED, LOCATION,
    USER_AGENT,
};
use hyper::{Request, StatusCode, Uri};
use hyper_rustls::HttpsConnector;
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;
use tokio::runtime::Runtime;

use super::round::{Fetch, FetchError, Fetched, Validators};

/// Longest wait for one list, connection and download included.
const TIMEOUT: Duration = Duration::from_secs(30);

/// Most HTTPS redirects followed for a single list download (SEG-04).
const MAX_REDIRECTS: usize = 3;

/// Sent as `User-Agent`: the product name only, no version or system.
const AGENT: &str = "Vbrowser";

/// Downloads lists for one round.
pub(crate) struct Downloader {
    runtime: Runtime,
    client: Client<HttpsConnector<HttpConnector>, Empty<Bytes>>,
}

impl Downloader {
    /// A downloader that only speaks HTTPS, trusting Mozilla's root
    /// certificates (`webpki-roots`), as Servo does.
    pub(crate) fn new() -> Result<Self, FetchError> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| FetchError::Network(error.to_string()))?;
        let connector = hyper_rustls::HttpsConnectorBuilder::new()
            .with_provider_and_webpki_roots(rustls::crypto::aws_lc_rs::default_provider())
            .map_err(|error| FetchError::Network(error.to_string()))?
            .https_only()
            .enable_http1()
            .build();
        let client = Client::builder(TokioExecutor::new()).build(connector);
        Ok(Self { runtime, client })
    }

    async fn get(
        &self,
        mut uri: Uri,
        validators: Option<&Validators>,
    ) -> Result<Fetched, FetchError> {
        for redirects in 0..=MAX_REDIRECTS {
            let mut request = Request::get(uri.clone())
                .header(USER_AGENT, AGENT)
                .body(Empty::new())
                .map_err(|error| FetchError::Network(error.to_string()))?;
            if let Some(validators) = validators {
                add_validators(request.headers_mut(), validators);
            }
            let response = self
                .client
                .request(request)
                .await
                .map_err(|error| FetchError::Network(error.to_string()))?;
            match response.status() {
                StatusCode::NOT_MODIFIED => return Ok(Fetched::NotModified),
                StatusCode::OK => {
                    let validators = validators_of(response.headers());
                    let body = Limited::new(response.into_body(), vb_shield::MAX_LIST_BYTES)
                        .collect()
                        .await
                        .map_err(|error| {
                            if error.is::<http_body_util::LengthLimitError>() {
                                FetchError::TooLarge
                            } else {
                                FetchError::Network(error.to_string())
                            }
                        })?;
                    return Ok(Fetched::Body {
                        bytes: body.to_bytes().to_vec(),
                        validators,
                    });
                }
                status if is_redirect(status) && redirects < MAX_REDIRECTS => {
                    let location = response
                        .headers()
                        .get(LOCATION)
                        .and_then(|value| value.to_str().ok())
                        .ok_or(FetchError::Status(status.as_u16()))?;
                    uri = resolve_https_redirect(&uri, location)?;
                }
                status => return Err(FetchError::Status(status.as_u16())),
            }
        }
        Err(FetchError::Network("too many redirects".to_owned()))
    }
}

impl Fetch for Downloader {
    fn fetch(&mut self, url: &str, validators: Option<&Validators>) -> Result<Fetched, FetchError> {
        let uri: Uri = url
            .parse()
            .map_err(|_| FetchError::Network("invalid address".to_owned()))?;
        self.runtime.block_on(async {
            tokio::time::timeout(TIMEOUT, self.get(uri, validators))
                .await
                .map_err(|_| FetchError::Timeout)?
        })
    }
}

/// Asks for the list only if it changed. Stored values that are not valid
/// header values are left out: the full list then comes back.
fn add_validators(headers: &mut HeaderMap, validators: &Validators) {
    let pairs = [
        (IF_NONE_MATCH, validators.etag.as_deref()),
        (IF_MODIFIED_SINCE, validators.last_modified.as_deref()),
    ];
    for (name, value) in pairs {
        if let Some(value) = value.and_then(|value| HeaderValue::from_str(value).ok()) {
            headers.insert(name, value);
        }
    }
}

fn is_redirect(status: StatusCode) -> bool {
    matches!(
        status,
        StatusCode::MOVED_PERMANENTLY
            | StatusCode::FOUND
            | StatusCode::SEE_OTHER
            | StatusCode::TEMPORARY_REDIRECT
            | StatusCode::PERMANENT_REDIRECT
    )
}

/// Resolves a `Location` header against `current`, strictly requiring HTTPS
/// so filter list downloads can never be downgraded to plain HTTP (SEG-04).
fn resolve_https_redirect(current: &Uri, location: &str) -> Result<Uri, FetchError> {
    let location = location.trim();
    if location.is_empty() {
        return Err(FetchError::Network("empty redirect location".to_owned()));
    }
    let resolved = if let Some(rest) = location.strip_prefix("//") {
        format!("https://{rest}")
    } else if location.contains("://") {
        location.to_owned()
    } else {
        let authority = current
            .authority()
            .ok_or_else(|| FetchError::Network("missing host on redirect".to_owned()))?;
        if location.starts_with('/') {
            format!("https://{authority}{location}")
        } else {
            let base = current.path();
            let dir = base.rsplit_once('/').map_or("/", |(prefix, _)| prefix);
            format!("https://{authority}{dir}/{location}")
        }
    };
    let next: Uri = resolved
        .parse()
        .map_err(|_| FetchError::Network("invalid redirect address".to_owned()))?;
    if next.scheme_str() != Some("https") || next.authority().is_none() {
        return Err(FetchError::Network("non-HTTPS redirect refused".to_owned()));
    }
    Ok(next)
}

/// The validators the server sent, ignoring values that are not text.
fn validators_of(headers: &HeaderMap) -> Validators {
    let text = |name| {
        headers
            .get(name)
            .and_then(|value: &HeaderValue| value.to_str().ok())
            .map(str::to_owned)
    };
    Validators {
        etag: text(ETAG),
        last_modified: text(LAST_MODIFIED),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validators_become_conditional_headers() {
        let mut headers = HeaderMap::new();
        add_validators(
            &mut headers,
            &Validators {
                etag: Some("W/\"6b22cca3-20d5b9\"".to_owned()),
                last_modified: Some("Wed, 16 Dec 2026 17:38:43 GMT".to_owned()),
            },
        );
        assert_eq!(headers[IF_NONE_MATCH], "W/\"6b22cca3-20d5b9\"");
        assert_eq!(headers[IF_MODIFIED_SINCE], "Wed, 16 Dec 2026 17:38:43 GMT");
    }

    #[test]
    fn invalid_stored_validators_are_left_out() {
        let mut headers = HeaderMap::new();
        add_validators(
            &mut headers,
            &Validators {
                etag: Some("line\nbreak".to_owned()),
                last_modified: None,
            },
        );
        assert!(headers.is_empty());
    }

    #[test]
    fn validators_are_read_from_the_answer() {
        let mut headers = HeaderMap::new();
        headers.insert(ETAG, HeaderValue::from_static("\"abc\""));
        let validators = validators_of(&headers);
        assert_eq!(validators.etag.as_deref(), Some("\"abc\""));
        assert_eq!(validators.last_modified, None);
    }

    #[test]
    fn https_redirects_are_resolved_and_downgrades_refused() {
        let base: Uri = "https://easylist.to/easylist/easylist.txt".parse().unwrap();
        assert_eq!(
            resolve_https_redirect(&base, "https://cdn.easylist.to/easylist.txt")
                .unwrap()
                .to_string(),
            "https://cdn.easylist.to/easylist.txt"
        );
        assert_eq!(
            resolve_https_redirect(&base, "/v2/easylist.txt")
                .unwrap()
                .to_string(),
            "https://easylist.to/v2/easylist.txt"
        );
        assert_eq!(
            resolve_https_redirect(&base, "//mirror.easylist.to/easylist.txt")
                .unwrap()
                .to_string(),
            "https://mirror.easylist.to/easylist.txt"
        );
        assert!(resolve_https_redirect(&base, "http://easylist.to/easylist.txt").is_err());
        assert!(resolve_https_redirect(&base, "").is_err());
    }
}
