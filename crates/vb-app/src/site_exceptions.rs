//! The sites where the user turned ad and tracker blocking off: kept in the
//! profile, applied by the blocker, listed and removed on the settings page.
//!
//! Settings page API (`vbrowser://settings/api/…`):
//! - `GET site_exceptions` answers `{"sites":[…]}`.
//! - `POST remove_site_exception?site=…` turns blocking back on there and
//!   answers the remaining sites.

use std::rc::Rc;

use vb_engine::{ApiCall, ApiMethod, ApiReply, InternalApi, Url};
use vb_storage::{Database, Site, StorageError, Timestamp};

use crate::json;
use crate::shield::ShieldBlocker;

/// The site of a web page's address; `None` for internal pages, files and
/// anything else blocking does not apply to.
pub(crate) fn site_of(url: &str) -> Option<Site> {
    let url = Url::parse(url).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    Site::from_host(url.host_str()?)
}

/// The sites with blocking off, shared by the window and the settings page.
#[derive(Debug, Clone)]
pub(crate) struct SiteExceptions {
    /// `None` for a temporary profile: exceptions last until the browser closes.
    database: Option<Rc<Database>>,
    blocker: ShieldBlocker,
}

impl SiteExceptions {
    /// Exceptions saved in `database`, applied by `blocker` once
    /// [`SiteExceptions::apply_saved`] runs.
    pub(crate) fn new(database: Option<Rc<Database>>, blocker: ShieldBlocker) -> Self {
        Self { database, blocker }
    }

    /// Applies the saved exceptions to the blocker. Call before any page
    /// opens, and after Servo installed the logger, so problems are reported.
    pub(crate) fn apply_saved(&self) {
        let Some(database) = &self.database else {
            return;
        };
        match database.site_exceptions() {
            Ok(sites) => {
                for site in &sites {
                    self.blocker.set_excepted(site, true);
                }
                tracing::debug!(sites = sites.len(), "sites with blocking off");
            }
            Err(error) => tracing::warn!(%error, "could not read the sites with blocking off"),
        }
    }

    #[cfg(test)]
    fn load(database: Option<Rc<Database>>, blocker: ShieldBlocker) -> Self {
        let exceptions = Self::new(database, blocker);
        exceptions.apply_saved();
        exceptions
    }

    /// Turns blocking off on `site` (`excepted`) or back on, saving first:
    /// if saving fails, nothing changes.
    pub(crate) fn set(
        &self,
        site: &Site,
        excepted: bool,
        now: Timestamp,
    ) -> Result<(), StorageError> {
        if let Some(database) = &self.database {
            if excepted {
                database.add_site_exception(site, now)?;
            } else {
                database.remove_site_exception(site)?;
            }
        }
        self.blocker.set_excepted(site, excepted);
        Ok(())
    }

    /// Whether blocking is off on `site`.
    pub(crate) fn is_excepted(&self, site: &Site) -> bool {
        self.blocker.is_excepted(site)
    }

    fn sites_json(&self) -> ApiReply {
        let mut out = String::from("{");
        json::push_key(&mut out, "sites");
        out.push('[');
        for (index, site) in self.blocker.exceptions().iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            json::push_string(&mut out, site.as_str());
        }
        out.push_str("]}");
        ApiReply::Json(out)
    }
}

impl InternalApi for SiteExceptions {
    fn call(&self, call: &ApiCall<'_>) -> ApiReply {
        match (call.endpoint, call.method) {
            ("site_exceptions", ApiMethod::Get) => self.sites_json(),
            ("remove_site_exception", ApiMethod::Post) => {
                let site = call
                    .params
                    .iter()
                    .find(|(key, _)| key == "site")
                    .and_then(|(_, value)| Site::from_host(value));
                let Some(site) = site else {
                    return ApiReply::BadRequest;
                };
                match self.set(&site, false, crate::history::now()) {
                    Ok(()) => self.sites_json(),
                    Err(error) => {
                        tracing::error!(%error, "could not turn blocking back on for a site");
                        ApiReply::Failed
                    }
                }
            }
            ("site_exceptions" | "remove_site_exception", _) => ApiReply::BadRequest,
            _ => ApiReply::NotFound,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::*;

    fn site(host: &str) -> Site {
        Site::from_host(host).unwrap()
    }

    fn call<'a>(
        endpoint: &'a str,
        method: ApiMethod,
        params: &[(&'a str, &'a str)],
    ) -> ApiCall<'a> {
        ApiCall {
            page: "settings",
            endpoint,
            method,
            params: params
                .iter()
                .map(|(key, value)| (Cow::Borrowed(*key), Cow::Borrowed(*value)))
                .collect(),
        }
    }

    #[test]
    fn only_web_pages_have_a_site() {
        assert_eq!(
            site_of("https://www.g1.globo.com/a?b"),
            Some(site("g1.globo.com"))
        );
        assert_eq!(site_of("http://127.0.0.1:8765/x"), Some(site("127.0.0.1")));
        for url in [
            "vbrowser://settings/",
            "file:///tmp/a",
            "data:text/html,x",
            "nonsense",
        ] {
            assert_eq!(site_of(url), None, "{url}");
        }
    }

    #[test]
    fn exceptions_are_saved_loaded_and_removed() {
        let database = Rc::new(Database::in_memory().unwrap());
        let first = SiteExceptions::load(Some(Rc::clone(&database)), ShieldBlocker::off());
        first.set(&site("b.example"), true, Timestamp(1)).unwrap();
        first.set(&site("a.example"), true, Timestamp(2)).unwrap();
        // A later start reads them back.
        let blocker = ShieldBlocker::off();
        let second = SiteExceptions::load(Some(database), blocker.clone());
        assert!(second.is_excepted(&site("a.example")));
        let listed = second.call(&call("site_exceptions", ApiMethod::Get, &[]));
        assert_eq!(
            listed,
            ApiReply::Json(r#"{"sites":["a.example","b.example"]}"#.to_owned())
        );
        let removed = second.call(&call(
            "remove_site_exception",
            ApiMethod::Post,
            &[("site", "www.a.example")],
        ));
        assert_eq!(
            removed,
            ApiReply::Json(r#"{"sites":["b.example"]}"#.to_owned())
        );
        assert!(!blocker.is_excepted(&site("a.example")));
    }

    #[test]
    fn a_temporary_profile_keeps_exceptions_in_memory() {
        let exceptions = SiteExceptions::load(None, ShieldBlocker::off());
        exceptions
            .set(&site("a.example"), true, Timestamp(1))
            .unwrap();
        assert!(exceptions.is_excepted(&site("a.example")));
    }

    #[test]
    fn malformed_calls_are_refused() {
        let exceptions = SiteExceptions::load(None, ShieldBlocker::off());
        for (endpoint, method, params) in [
            ("remove_site_exception", ApiMethod::Post, &[][..]),
            (
                "remove_site_exception",
                ApiMethod::Post,
                &[("site", "a b")][..],
            ),
            (
                "remove_site_exception",
                ApiMethod::Get,
                &[("site", "a.example")][..],
            ),
            ("site_exceptions", ApiMethod::Post, &[][..]),
        ] {
            assert_eq!(
                exceptions.call(&call(endpoint, method, params)),
                ApiReply::BadRequest
            );
        }
        assert_eq!(
            exceptions.call(&call("other", ApiMethod::Get, &[])),
            ApiReply::NotFound
        );
    }
}
