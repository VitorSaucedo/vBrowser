//! Calls from internal pages to the browser, and which requests may reach
//! `vbrowser://` addresses at all.
//!
//! An internal page calls its own API with `fetch`:
//! `vbrowser://{page}/api/{endpoint}?{key}={value}`. Servo shows the browser
//! every request before loading it, with the tab it comes from but no body and
//! no reliable referrer, so the tab decides: a call is answered only while the
//! tab shows that same internal page. Web pages can link to internal pages,
//! but cannot embed them, load their files or call their APIs.

use std::borrow::Cow;

use http::Method;
use url::Url;

use crate::INTERNAL_SCHEME;

/// Path prefix of an internal page's API.
const API_PREFIX: &str = "/api/";

/// The HTTP method of an [`ApiCall`]: `Get` reads, `Post` changes something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiMethod {
    /// Reads state.
    Get,
    /// Changes state.
    Post,
}

/// A call from the internal page `vbrowser://{page}/` to its API.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiCall<'a> {
    /// Host of the internal page, such as `settings`.
    pub page: &'a str,
    /// What follows `/api/`, such as `set`.
    pub endpoint: &'a str,
    /// How it was called.
    pub method: ApiMethod,
    /// Query parameters, decoded, in order.
    pub params: Vec<(Cow<'a, str>, Cow<'a, str>)>,
}

/// The answer to an [`ApiCall`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiReply {
    /// Success, with a JSON body.
    Json(String),
    /// The call has missing or invalid parameters, or the wrong method.
    BadRequest,
    /// No such endpoint.
    NotFound,
    /// The call was valid but the browser could not carry it out.
    Failed,
}

/// Answers the API calls of internal pages.
///
/// Called on the thread that runs the engine, while Servo reports a request.
pub trait InternalApi {
    /// Answers `call`. Only calls from a tab showing `call.page` arrive here.
    fn call(&self, call: &ApiCall<'_>) -> ApiReply;
}

/// An [`InternalApi`] without endpoints, for pages that call nothing.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoApi;

impl InternalApi for NoApi {
    fn call(&self, _call: &ApiCall<'_>) -> ApiReply {
        ApiReply::NotFound
    }
}

/// What to do with a request, from the request and the tab it comes from.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Access<'a> {
    /// Not an internal address: the usual web rules apply.
    Web,
    /// An internal page or file the tab may load.
    Allow,
    /// An API call from the page that owns the API.
    Api(ApiCall<'a>),
    /// Refused: a web page reaching for internal content.
    Deny,
}

/// The internal request about to load and the tab it is for.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Requested<'a> {
    pub(crate) url: &'a Url,
    pub(crate) method: &'a Method,
    /// Loads a whole tab's page (a navigation), not something inside one.
    pub(crate) main_frame: bool,
    /// The address the tab's history shows.
    pub(crate) shown: Option<&'a Url>,
    /// The last page the tab navigated to or reported, which changes before
    /// `shown` when a navigation starts.
    pub(crate) document: Option<&'a Url>,
}

/// Decides what `request` may do. Both views of the tab must agree, so a page
/// cannot borrow the internal page's rights while the tab moves between them.
pub(crate) fn access<'a>(request: Requested<'a>) -> Access<'a> {
    let url = request.url;
    if url.scheme() != INTERNAL_SCHEME {
        return Access::Web;
    }
    if let Some(endpoint) = url.path().strip_prefix(API_PREFIX) {
        return api_access(request, endpoint);
    }
    if request.main_frame || request.document.is_some_and(is_internal) {
        Access::Allow
    } else {
        Access::Deny
    }
}

fn api_access<'a>(request: Requested<'a>, endpoint: &'a str) -> Access<'a> {
    let url = request.url;
    let Some(page) = url.host_str().filter(|host| !host.is_empty()) else {
        return Access::Deny;
    };
    let shows_page = |shown: Option<&Url>| {
        shown.is_some_and(|shown| is_internal(shown) && shown.host_str() == Some(page))
    };
    if request.main_frame
        || endpoint.is_empty()
        || !shows_page(request.shown)
        || !shows_page(request.document)
    {
        return Access::Deny;
    }
    let method = match *request.method {
        Method::GET => ApiMethod::Get,
        Method::POST => ApiMethod::Post,
        _ => return Access::Deny,
    };
    Access::Api(ApiCall {
        page,
        endpoint,
        method,
        params: url.query_pairs().collect(),
    })
}

fn is_internal(url: &Url) -> bool {
    url.scheme() == INTERNAL_SCHEME
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> Url {
        Url::parse(text).unwrap()
    }

    const SETTINGS: &str = "vbrowser://settings/";
    const SITE: &str = "https://evil.example/";

    /// A `fetch` of `target` from a tab whose history and last document are
    /// `shown` and `document`.
    fn fetch(target: &str, method: Method, shown: &str, document: &str) -> String {
        let (target, shown, document) = (url(target), url(shown), url(document));
        let access = access(Requested {
            url: &target,
            method: &method,
            main_frame: false,
            shown: Some(&shown),
            document: Some(&document),
        });
        format!("{access:?}")
    }

    fn navigate(target: &str, shown: Option<&str>) -> String {
        let target = url(target);
        let shown = shown.map(url);
        let access = access(Requested {
            url: &target,
            method: &Method::GET,
            main_frame: true,
            shown: shown.as_ref(),
            document: Some(&target),
        });
        format!("{access:?}")
    }

    #[test]
    fn web_addresses_follow_the_web_rules() {
        assert_eq!(fetch(SITE, Method::GET, SITE, SITE), "Web");
        assert_eq!(
            fetch("http://a.example/api/set", Method::POST, SETTINGS, SETTINGS),
            "Web"
        );
    }

    #[test]
    fn the_settings_page_calls_its_api() {
        let target = url("vbrowser://settings/api/set?search=duckduckgo&x=a%20b");
        let shown = url(SETTINGS);
        let access = access(Requested {
            url: &target,
            method: &Method::POST,
            main_frame: false,
            shown: Some(&shown),
            document: Some(&shown),
        });
        let Access::Api(call) = access else {
            panic!("expected an API call, got {access:?}");
        };
        assert_eq!(call.page, "settings");
        assert_eq!(call.endpoint, "set");
        assert_eq!(call.method, ApiMethod::Post);
        assert_eq!(
            call.params,
            [
                ("search".into(), "duckduckgo".into()),
                ("x".into(), "a b".into())
            ]
        );
        let read = fetch(
            "vbrowser://settings/api/settings",
            Method::GET,
            SETTINGS,
            SETTINGS,
        );
        assert!(read.contains("method: Get"));
    }

    #[test]
    fn web_pages_cannot_call_the_api() {
        let api = "vbrowser://settings/api/set?blocking=off";
        // From a site in the tab, or from a settings page framed by it.
        assert_eq!(fetch(api, Method::POST, SITE, SITE), "Deny");
        // A site that just navigated its tab to the settings page.
        assert_eq!(fetch(api, Method::POST, SITE, SETTINGS), "Deny");
        // A site loading after the user left the settings page.
        assert_eq!(fetch(api, Method::POST, SETTINGS, SITE), "Deny");
        // No history yet.
        let target = url(api);
        let none = access(Requested {
            url: &target,
            method: &Method::POST,
            main_frame: false,
            shown: None,
            document: None,
        });
        assert_eq!(none, Access::Deny);
    }

    #[test]
    fn internal_pages_only_call_their_own_api() {
        let api = "vbrowser://settings/api/set?blocking=off";
        let newtab = "vbrowser://newtab/";
        assert_eq!(fetch(api, Method::POST, newtab, newtab), "Deny");
    }

    #[test]
    fn the_api_is_never_a_page() {
        assert_eq!(
            navigate("vbrowser://settings/api/set?blocking=off", None),
            "Deny"
        );
        assert_eq!(navigate("vbrowser://settings/api/", Some(SETTINGS)), "Deny");
    }

    #[test]
    fn only_get_and_post_reach_the_api() {
        let api = "vbrowser://settings/api/settings";
        assert_eq!(fetch(api, Method::DELETE, SETTINGS, SETTINGS), "Deny");
        assert_eq!(fetch(api, Method::PUT, SETTINGS, SETTINGS), "Deny");
    }

    #[test]
    fn anyone_may_open_an_internal_page() {
        assert_eq!(navigate(SETTINGS, Some(SITE)), "Allow");
        assert_eq!(navigate("vbrowser://newtab/", None), "Allow");
    }

    #[test]
    fn internal_pages_load_their_files() {
        let css = "vbrowser://shared/theme.css";
        assert_eq!(fetch(css, Method::GET, SETTINGS, SETTINGS), "Allow");
        assert_eq!(fetch(css, Method::GET, SITE, "vbrowser://newtab/"), "Allow");
    }

    #[test]
    fn web_pages_cannot_embed_or_read_internal_files() {
        assert_eq!(fetch("vbrowser://newtab/", Method::GET, SITE, SITE), "Deny");
        assert_eq!(
            fetch(
                "vbrowser://shared/fonts/Inter-Regular.ttf",
                Method::GET,
                SITE,
                SITE
            ),
            "Deny"
        );
    }
}
