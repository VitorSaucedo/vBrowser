//! Connects the ad and tracker blocker (`vb-shield`) to the engine's request
//! filter hook (ARQ-03).

use vb_engine::{FilterDecision, RequestFilter, ResourceKind, ResourceRequest};
use vb_shield::{Decision, Shield};

/// The engine's request filter, backed by a [`Shield`].
#[derive(Debug)]
pub(crate) struct ShieldFilter(Shield);

impl ShieldFilter {
    pub(crate) fn new(shield: Shield) -> Self {
        Self(shield)
    }
}

impl RequestFilter for ShieldFilter {
    fn check(&self, request: &ResourceRequest<'_>) -> FilterDecision {
        let page_url = request.page_url.map_or("", |url| url.as_str());
        match self
            .0
            .check(request.url.as_str(), page_url, kind(request.kind))
        {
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
    use url::Url;

    use super::*;

    fn check(
        filter: &ShieldFilter,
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
    fn blocks_what_the_shield_blocks() {
        let filter = ShieldFilter::new(Shield::from_lists(&["||ads.example^$script"]));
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
        let filter = ShieldFilter::new(Shield::from_lists(&["||t.example^$third-party"]));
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
                ShieldFilter::new(Shield::from_lists(&[&format!("||k.example^${option}")]));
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
