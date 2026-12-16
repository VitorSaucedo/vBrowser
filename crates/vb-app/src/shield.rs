//! Connects the ad and tracker blocker (`vb-shield`) to the engine's request
//! filter (ARQ-03) and element hiding hooks.

use vb_engine::{
    ElementHider, FilterDecision, PageClasses, RequestFilter, ResourceKind, ResourceRequest, Url,
};
use vb_shield::{Decision, Shield};

/// The engine's request filter and element hider, backed by a [`Shield`],
/// or allowing and showing everything when blocking is off.
#[derive(Debug)]
pub(crate) struct ShieldBlocker(Option<Shield>);

impl ShieldBlocker {
    /// Blocks what `shield` blocks.
    pub(crate) fn new(shield: Shield) -> Self {
        Self(Some(shield))
    }

    /// Blocks nothing; no filter engine is loaded, which saves its memory.
    pub(crate) fn off() -> Self {
        Self(None)
    }
}

impl ElementHider for ShieldBlocker {
    fn page_selectors(&self, page_url: &Url) -> Vec<String> {
        self.0
            .as_ref()
            .map_or_else(Vec::new, |shield| shield.page_selectors(page_url.as_str()))
    }

    fn class_id_selectors(&self, page_url: &Url, found: &PageClasses) -> Vec<String> {
        self.0.as_ref().map_or_else(Vec::new, |shield| {
            shield.class_id_selectors(page_url.as_str(), &found.classes, &found.ids)
        })
    }
}

impl RequestFilter for ShieldBlocker {
    fn check(&self, request: &ResourceRequest<'_>) -> FilterDecision {
        let Some(shield) = &self.0 else {
            return FilterDecision::Allow;
        };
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
