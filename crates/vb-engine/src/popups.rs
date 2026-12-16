//! Pop-up blocking: a page may open another (`window.open`, links with
//! `target=_blank`) only right after the user clicked or typed in it, or on
//! sites where the user allowed pop-ups (ADR 0021).
//!
//! Servo 0.9.0 leaves this to the embedder: its own popup blocker is a TODO
//! and the request to open a page does not say whether the user acted.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use servo::WebViewId;
use url::Url;

/// How long after the user's last click or key press a page may still
/// open another: HTML's "transient activation".
pub(crate) const ACTIVATION_LASTS: Duration = Duration::from_secs(5);

/// Whether a page may open another now.
fn allowed(last_activation: Option<Instant>, now: Instant, site_allowed: bool) -> bool {
    site_allowed
        || last_activation.is_some_and(|at| now.saturating_duration_since(at) < ACTIVATION_LASTS)
}

/// The site pop-ups are allowed on: the host, lower case, without a leading
/// `www.`. `None` for addresses without a host.
fn site_of(url: &Url) -> Option<String> {
    let host = url.host_str()?.to_ascii_lowercase();
    let host = host
        .strip_prefix("www.")
        .map_or(host.clone(), str::to_owned);
    (!host.is_empty()).then_some(host)
}

/// When each page last had the user's attention, and the sites allowed to
/// open pop-ups for this session.
#[derive(Debug, Default)]
pub(crate) struct Popups {
    activations: RefCell<HashMap<WebViewId, Instant>>,
    allowed_sites: RefCell<HashSet<String>>,
}

impl Popups {
    /// The user clicked or typed in `page`.
    pub(crate) fn activated(&self, page: WebViewId, at: Instant) {
        self.activations.borrow_mut().insert(page, at);
    }

    /// Whether `page`, showing `url`, may open another page now.
    pub(crate) fn may_open(&self, page: WebViewId, url: Option<&Url>, now: Instant) -> bool {
        let site_allowed = url
            .and_then(site_of)
            .is_some_and(|site| self.allowed_sites.borrow().contains(&site));
        let last = self.activations.borrow().get(&page).copied();
        allowed(last, now, site_allowed)
    }

    /// Allows or blocks pop-ups again on the site of `url`.
    pub(crate) fn set_allowed(&self, url: &Url, allowed: bool) {
        let Some(site) = site_of(url) else {
            return;
        };
        let mut sites = self.allowed_sites.borrow_mut();
        if allowed {
            sites.insert(site);
        } else {
            sites.remove(&site);
        }
    }

    /// Whether pop-ups are allowed on the site of `url`.
    pub(crate) fn is_allowed(&self, url: &Url) -> bool {
        site_of(url).is_some_and(|site| self.allowed_sites.borrow().contains(&site))
    }

    /// Forgets a closed page.
    pub(crate) fn forget(&self, page: WebViewId) {
        self.activations.borrow_mut().remove(&page);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> Url {
        Url::parse(text).unwrap()
    }

    #[test]
    fn opening_needs_a_recent_click_or_key() {
        let now = Instant::now();
        let later = now + Duration::from_secs(2);
        assert!(allowed(Some(now), later, false));
        assert!(!allowed(Some(now), now + ACTIVATION_LASTS, false));
        assert!(!allowed(None, now, false));
    }

    #[test]
    fn allowed_sites_open_without_a_click() {
        let now = Instant::now();
        assert!(allowed(None, now, true));
    }

    #[test]
    fn sites_ignore_case_and_www() {
        assert_eq!(
            site_of(&url("https://WWW.Example.com/a")).as_deref(),
            Some("example.com")
        );
        assert_eq!(
            site_of(&url("https://news.example.com")).as_deref(),
            Some("news.example.com")
        );
        assert_eq!(site_of(&url("data:text/html,x")), None);
    }

    #[test]
    fn allowing_a_site_covers_its_www_form_and_can_be_undone() {
        let popups = Popups::default();
        popups.set_allowed(&url("https://www.example.com/"), true);
        assert!(popups.is_allowed(&url("https://example.com/other")));
        assert!(!popups.is_allowed(&url("https://other.example/")));
        popups.set_allowed(&url("https://example.com/"), false);
        assert!(!popups.is_allowed(&url("https://example.com/")));
    }
}
