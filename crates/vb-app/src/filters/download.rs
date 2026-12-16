//! Downloads filter lists over HTTPS with `hyper`, which Servo already
//! builds. A small single-thread `tokio` runtime lives only as long as one
//! update round, on the round's own thread (ADR 0016).

use std::time::Duration;

use http_body_util::{BodyExt as _, Empty, Limited};
use hyper::body::Bytes;
use hyper::header::{
    ETAG, HeaderMap, HeaderValue, IF_MODIFIED_SINCE, IF_NONE_MATCH, LAST_MODIFIED, USER_AGENT,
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

    async fn get(&self, uri: Uri, validators: Option<&Validators>) -> Result<Fetched, FetchError> {
        let mut request = Request::get(uri)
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
            StatusCode::OK => {}
            status => return Err(FetchError::Status(status.as_u16())),
        }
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
        Ok(Fetched::Body {
            bytes: body.to_bytes().to_vec(),
            validators,
        })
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
}
