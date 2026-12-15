//! Vbrowser ad and tracker blocking decisions, testable without Servo.
//!
//! [`Shield`] wraps Brave's `adblock` engine with the filter lists bundled in
//! `resources/filters/` (EasyList and EasyPrivacy). Only network rules are
//! loaded: hiding page elements (cosmetic filtering) is not done yet.

use adblock::Engine;
use adblock::lists::{FilterSet, ParseOptions, RuleTypes};
use adblock::request::Request;

/// EasyList: ads. See `resources/filters/README.md` for source and license.
const EASYLIST: &str = include_str!("../../../resources/filters/easylist.txt");
/// EasyPrivacy: trackers. See `resources/filters/README.md`.
const EASYPRIVACY: &str = include_str!("../../../resources/filters/easyprivacy.txt");

/// What a page is loading, as filter lists distinguish it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceKind {
    /// A frame inside the page (`<iframe>`).
    Subdocument,
    /// A script.
    Script,
    /// A stylesheet.
    Stylesheet,
    /// An image.
    Image,
    /// A web font.
    Font,
    /// Audio or video.
    Media,
    /// `fetch()` or `XMLHttpRequest`.
    Xhr,
    /// A WebSocket connection.
    WebSocket,
    /// `navigator.sendBeacon` or `<a ping>`.
    Ping,
    /// Anything else.
    Other,
}

impl ResourceKind {
    /// The request type name `adblock` understands.
    fn as_filter_type(self) -> &'static str {
        match self {
            Self::Subdocument => "sub_frame",
            Self::Script => "script",
            Self::Stylesheet => "stylesheet",
            Self::Image => "image",
            Self::Font => "font",
            Self::Media => "media",
            Self::Xhr => "xmlhttprequest",
            Self::WebSocket => "websocket",
            Self::Ping => "ping",
            Self::Other => "other",
        }
    }
}

/// Whether a request may go ahead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Let the request through.
    Allow,
    /// Cancel the request: it matched an ad or tracker rule.
    Block,
}

/// Blocks ads and trackers by matching requests against filter lists.
///
/// Not `Send`: built and used on the UI thread, where Servo asks about requests.
///
/// ```
/// use vb_shield::{Decision, ResourceKind, Shield};
/// let shield = Shield::from_lists(&["||ads.example^"]);
/// let decision = shield.check("https://ads.example/x.js", "https://news.example/", ResourceKind::Script);
/// assert_eq!(decision, Decision::Block);
/// ```
pub struct Shield {
    engine: Engine,
}

impl Shield {
    /// A shield with the bundled EasyList and EasyPrivacy. Parsing takes a
    /// noticeable moment, so build it once at startup.
    pub fn bundled() -> Self {
        Self::from_lists(&[EASYLIST, EASYPRIVACY])
    }

    /// A shield with the network rules of the given lists, in Adblock Plus
    /// syntax. Lines that do not parse are skipped.
    pub fn from_lists(lists: &[&str]) -> Self {
        let mut filters = FilterSet::new(false);
        for list in lists {
            let options = ParseOptions {
                rule_types: RuleTypes::NetworkOnly,
                ..ParseOptions::default()
            };
            filters.add_filter_list((*list).to_owned(), options);
        }
        Self {
            engine: Engine::new_with_filter_set(filters),
        }
    }

    /// Decides whether `url`, requested by the page at `page_url` for a
    /// `kind` resource, may load. Addresses the lists cannot parse are allowed.
    pub fn check(&self, url: &str, page_url: &str, kind: ResourceKind) -> Decision {
        let Ok(request) = Request::new(url, page_url, kind.as_filter_type(), "GET") else {
            return Decision::Allow;
        };
        if self.engine.check_network_request(&request).should_block() {
            Decision::Block
        } else {
            Decision::Allow
        }
    }
}

impl std::fmt::Debug for Shield {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Shield").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "https://news.example/article";

    fn shield() -> Shield {
        Shield::from_lists(&["||ads.example^\n\
             ||tracker.example^$third-party\n\
             ||cdn.example/banner/*$image\n\
             @@||ads.example/allowed.js"])
    }

    #[test]
    fn matching_requests_are_blocked() {
        let decision = shield().check("https://ads.example/x.js", PAGE, ResourceKind::Script);
        assert_eq!(decision, Decision::Block);
    }

    #[test]
    fn other_requests_are_allowed() {
        let decision = shield().check("https://news.example/app.js", PAGE, ResourceKind::Script);
        assert_eq!(decision, Decision::Allow);
    }

    #[test]
    fn exceptions_win_over_blocking_rules() {
        let url = "https://ads.example/allowed.js";
        assert_eq!(
            shield().check(url, PAGE, ResourceKind::Script),
            Decision::Allow
        );
    }

    #[test]
    fn third_party_rules_spare_first_party_requests() {
        let shield = shield();
        let url = "https://tracker.example/pixel";
        assert_eq!(
            shield.check(url, PAGE, ResourceKind::Image),
            Decision::Block
        );
        let own_page = "https://tracker.example/";
        assert_eq!(
            shield.check(url, own_page, ResourceKind::Image),
            Decision::Allow
        );
    }

    #[test]
    fn type_options_are_respected() {
        let shield = shield();
        let url = "https://cdn.example/banner/top.png";
        assert_eq!(
            shield.check(url, PAGE, ResourceKind::Image),
            Decision::Block
        );
        assert_eq!(
            shield.check(url, PAGE, ResourceKind::Script),
            Decision::Allow
        );
    }

    #[test]
    fn unparsable_addresses_are_allowed() {
        let decision = shield().check("not a url", PAGE, ResourceKind::Other);
        assert_eq!(decision, Decision::Allow);
    }

    #[test]
    fn every_kind_matches_its_filter_option() {
        // Option names as written in filter lists, which differ from request
        // type names in places (`subdocument` vs `sub_frame`).
        let options = [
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
        ];
        let url = "https://only.example/x";
        for (kind, option) in options {
            let shield = Shield::from_lists(&[&format!("||only.example^${option}")]);
            assert_eq!(shield.check(url, PAGE, kind), Decision::Block, "{kind:?}");
            // And only that kind: a rule for one type spares the others.
            let other = if kind == ResourceKind::Image {
                ResourceKind::Script
            } else {
                ResourceKind::Image
            };
            assert_eq!(shield.check(url, PAGE, other), Decision::Allow, "{kind:?}");
        }
    }

    #[test]
    fn bundled_lists_block_known_trackers() {
        let shield = Shield::bundled();
        let tracker = "https://www.googletagmanager.com/gtm.js?id=GTM-X";
        assert_eq!(
            shield.check(tracker, PAGE, ResourceKind::Script),
            Decision::Block
        );
        let wikipedia = "https://upload.wikimedia.org/wikipedia/commons/a.png";
        assert_eq!(
            shield.check(wikipedia, "https://en.wikipedia.org/", ResourceKind::Image),
            Decision::Allow
        );
    }
}
