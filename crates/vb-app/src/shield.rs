//! Connects the ad and tracker blocker (`vb-shield`) to the engine's request
//! filter (ARQ-03) and element hiding hooks.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::{Duration, Instant};

use anyhow::Context as _;

use vb_engine::{
    ElementHider, FilterDecision, PageClasses, RequestFilter, ResourceKind, ResourceRequest, Url,
};
use vb_shield::{Decision, Shield};
use vb_storage::Site;

/// The engine's request filter and element hider, backed by a [`Shield`],
/// or allowing and showing everything when blocking is off, in general or on
/// the site of the page.
///
/// Clones share their state, so the browser keeps one to change it while the
/// engine uses another. Used on the UI thread only.
#[derive(Debug, Clone, Default)]
pub(crate) struct ShieldBlocker(Rc<State>);

#[derive(Debug, Default)]
struct State {
    shield: RefCell<Option<Shield>>,
    /// Sites where the user turned blocking off.
    exceptions: RefCell<HashSet<Site>>,
}

impl ShieldBlocker {
    /// Blocks what `shield` blocks.
    pub(crate) fn new(shield: Shield) -> Self {
        let blocker = Self::default();
        blocker.set(Some(shield));
        blocker
    }

    /// Blocks nothing; no filter engine is loaded, which saves its memory.
    pub(crate) fn off() -> Self {
        Self::default()
    }

    /// Starts blocking with `shield`, or stops and frees the filter engine.
    /// Pages already loaded keep what was blocked or hidden.
    pub(crate) fn set(&self, shield: Option<Shield>) {
        *self.0.shield.borrow_mut() = shield;
    }

    /// Whether a filter engine is loaded.
    pub(crate) fn is_on(&self) -> bool {
        self.0.shield.borrow().is_some()
    }

    /// Turns blocking off on `site` (`true`) or back on (`false`).
    pub(crate) fn set_excepted(&self, site: &Site, excepted: bool) {
        let mut exceptions = self.0.exceptions.borrow_mut();
        if excepted {
            exceptions.insert(site.clone());
        } else {
            exceptions.remove(site);
        }
    }

    /// Whether the user turned blocking off on `site`.
    pub(crate) fn is_excepted(&self, site: &Site) -> bool {
        self.0.exceptions.borrow().contains(site)
    }

    /// Every site where blocking is off, in alphabetical order.
    pub(crate) fn exceptions(&self) -> Vec<Site> {
        let mut sites: Vec<Site> = self.0.exceptions.borrow().iter().cloned().collect();
        sites.sort();
        sites
    }

    /// Whether `page_url` is on a site where blocking is off. Called for every
    /// request: it compares the host as text instead of building a [`Site`]
    /// (hosts of web addresses are already lower case).
    fn page_is_excepted(&self, page_url: Option<&Url>) -> bool {
        let Some(host) = page_url.and_then(Url::host_str) else {
            return false;
        };
        let host = host.strip_prefix("www.").unwrap_or(host);
        self.0.exceptions.borrow().contains(host)
    }
}

/// The filter engine with the bundled lists, and how long loading took,
/// since it runs on every startup.
pub(crate) fn load_bundled() -> anyhow::Result<(Shield, Duration)> {
    let started = Instant::now();
    let shield = Shield::bundled().context("could not start ad and tracker blocking")?;
    Ok((shield, started.elapsed()))
}

impl ElementHider for ShieldBlocker {
    fn page_selectors(&self, page_url: &Url) -> Vec<String> {
        if self.page_is_excepted(Some(page_url)) {
            return Vec::new();
        }
        self.0
            .shield
            .borrow()
            .as_ref()
            .map_or_else(Vec::new, |shield| shield.page_selectors(page_url.as_str()))
    }

    fn class_id_selectors(&self, page_url: &Url, found: &PageClasses) -> Vec<String> {
        if self.page_is_excepted(Some(page_url)) {
            return Vec::new();
        }
        self.0
            .shield
            .borrow()
            .as_ref()
            .map_or_else(Vec::new, |shield| {
                shield.class_id_selectors(page_url.as_str(), &found.classes, &found.ids)
            })
    }
}

impl RequestFilter for ShieldBlocker {
    fn check(&self, request: &ResourceRequest<'_>) -> FilterDecision {
        let shield = self.0.shield.borrow();
        let Some(shield) = shield.as_ref() else {
            return FilterDecision::Allow;
        };
        if self.page_is_excepted(request.page_url) {
            return FilterDecision::Allow;
        }
        let page_url = request.page_url.map_or("", |url| url.as_str());
        match shield.check(request.url.as_str(), page_url, kind(request.kind)) {
            Decision::Allow => FilterDecision::Allow,
            Decision::Block => FilterDecision::Block,
        }
    }
}

/// The engine and the shield each have their own kind type (ARQ-02).
fn kind(kind: ResourceKind) -> vb_shield::ResourceKind {
    use vb_shield::ResourceKind as Shield;
    match kind {
        ResourceKind::Subdocument => Shield::Subdocument,
        ResourceKind::Script => Shield::Script,
        ResourceKind::Stylesheet => Shield::Stylesheet,
        ResourceKind::Image => Shield::Image,
        ResourceKind::Font => Shield::Font,
        ResourceKind::Media => Shield::Media,
        ResourceKind::Xhr => Shield::Xhr,
        ResourceKind::WebSocket => Shield::WebSocket,
        ResourceKind::Ping => Shield::Ping,
        ResourceKind::Other => Shield::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(
        filter: &ShieldBlocker,
        url: &str,
        page: Option<&str>,
        kind: ResourceKind,
    ) -> FilterDecision {
        let url = Url::parse(url).unwrap();
        let page = page.map(|page| Url::parse(page).unwrap());
        filter.check(&ResourceRequest {
            url: &url,
            page_url: page.as_ref(),
            kind,
        })
    }

    #[test]
    fn hides_what_the_shield_hides() {
        let blocker = ShieldBlocker::new(Shield::from_lists(&["news.example##.promo\n##.ad-box"]));
        let page = Url::parse("https://news.example/a").unwrap();
        assert_eq!(blocker.page_selectors(&page), [".promo"]);
        let found = PageClasses {
            classes: vec!["ad-box".to_owned()],
            ids: Vec::new(),
        };
        assert_eq!(blocker.class_id_selectors(&page, &found), [".ad-box"]);
    }

    #[test]
    fn off_blocks_and_hides_nothing() {
        let blocker = ShieldBlocker::off();
        let page = Url::parse("https://news.example/").unwrap();
        assert_eq!(
            check(
                &blocker,
                "https://ads.example/a.js",
                Some(page.as_str()),
                ResourceKind::Script
            ),
            FilterDecision::Allow
        );
        assert!(blocker.page_selectors(&page).is_empty());
        let found = PageClasses {
            classes: vec!["ad".to_owned()],
            ids: Vec::new(),
        };
        assert!(blocker.class_id_selectors(&page, &found).is_empty());
    }

    #[test]
    fn excepted_sites_block_and_hide_nothing() {
        let blocker = ShieldBlocker::new(Shield::from_lists(&[
            "||ads.example^$script\nnews.example##.promo\n##.ad-box",
        ]));
        let site = Site::from_host("news.example").unwrap();
        let engine_side = blocker.clone();
        let ad = "https://ads.example/a.js";
        let found = PageClasses {
            classes: vec!["ad-box".to_owned()],
            ids: Vec::new(),
        };
        blocker.set_excepted(&site, true);
        for page in ["https://news.example/a", "https://www.news.example/"] {
            assert_eq!(
                check(&engine_side, ad, Some(page), ResourceKind::Script),
                FilterDecision::Allow
            );
            let page = Url::parse(page).unwrap();
            assert!(engine_side.page_selectors(&page).is_empty());
            assert!(engine_side.class_id_selectors(&page, &found).is_empty());
        }
        // Other sites, subdomains included, still block.
        for page in ["https://other.example/", "https://sub.news.example/"] {
            assert_eq!(
                check(&engine_side, ad, Some(page), ResourceKind::Script),
                FilterDecision::Block
            );
        }
        // Without a page there is no site to except.
        assert_eq!(
            check(&engine_side, ad, None, ResourceKind::Script),
            FilterDecision::Block
        );
        blocker.set_excepted(&site, false);
        assert!(!blocker.is_excepted(&site));
        assert_eq!(
            check(
                &engine_side,
                ad,
                Some("https://news.example/"),
                ResourceKind::Script
            ),
            FilterDecision::Block
        );
    }

    #[test]
    fn clones_share_the_switch() {
        let blocker = ShieldBlocker::off();
        let engine_side = blocker.clone();
        let ad = "https://ads.example/a.js";
        let page = Some("https://news.example/");
        blocker.set(Some(Shield::from_lists(&["||ads.example^$script"])));
        assert!(engine_side.is_on());
        assert_eq!(
            check(&engine_side, ad, page, ResourceKind::Script),
            FilterDecision::Block
        );
        blocker.set(None);
        assert!(!engine_side.is_on());
        assert_eq!(
            check(&engine_side, ad, page, ResourceKind::Script),
            FilterDecision::Allow
        );
    }

    #[test]
    fn blocks_what_the_shield_blocks() {
        let filter = ShieldBlocker::new(Shield::from_lists(&["||ads.example^$script"]));
        let page = Some("https://news.example/");
        let ad = "https://ads.example/a.js";
        assert_eq!(
            check(&filter, ad, page, ResourceKind::Script),
            FilterDecision::Block
        );
        assert_eq!(
            check(&filter, ad, page, ResourceKind::Image),
            FilterDecision::Allow
        );
    }

    #[test]
    fn third_party_rules_need_the_page() {
        let filter = ShieldBlocker::new(Shield::from_lists(&["||t.example^$third-party"]));
        let url = "https://t.example/p";
        let own = Some("https://t.example/");
        assert_eq!(
            check(&filter, url, own, ResourceKind::Image),
            FilterDecision::Allow
        );
        let other = Some("https://news.example/");
        assert_eq!(
            check(&filter, url, other, ResourceKind::Image),
            FilterDecision::Block
        );
    }

    #[test]
    fn every_kind_reaches_the_matching_shield_kind() {
        for (engine_kind, option) in [
            (ResourceKind::Subdocument, "subdocument"),
            (ResourceKind::Script, "script"),
            (ResourceKind::Stylesheet, "stylesheet"),
            (ResourceKind::Image, "image"),
            (ResourceKind::Font, "font"),
            (ResourceKind::Media, "media"),
            (ResourceKind::Xhr, "xmlhttprequest"),
            (ResourceKind::WebSocket, "websocket"),
            (ResourceKind::Ping, "ping"),
            (ResourceKind::Other, "other"),
        ] {
            let filter =
                ShieldBlocker::new(Shield::from_lists(&[&format!("||k.example^${option}")]));
            let decision = check(
                &filter,
                "https://k.example/x",
                Some("https://p.example/"),
                engine_kind,
            );
            assert_eq!(decision, FilterDecision::Block, "{engine_kind:?}");
        }
    }
}
