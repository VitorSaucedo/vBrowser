//! Vbrowser ad and tracker blocking decisions, testable without Servo.
//!
//! [`Shield`] wraps Brave's `adblock` engine with the filter lists bundled in
//! `resources/filters/` (EasyList, EasyPrivacy and EasyList Portuguese). It
//! decides which requests load ([`Shield::check`]) and which page elements
//! are hidden ([`Shield::page_selectors`], [`Shield::class_id_selectors`]).

mod cosmetic;
mod rules;

use adblock::Engine;
use adblock::request::Request;

/// The engine for the bundled lists, built and serialized by `build.rs`.
/// See `resources/filters/README.md` for the lists' source and license.
const BUNDLED_ENGINE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/bundled.dat"));

/// Why the shield could not start.
#[derive(Debug, thiserror::Error)]
pub enum ShieldError {
    /// The engine embedded at build time could not be loaded.
    #[error("the bundled filter engine cannot be loaded: {0}")]
    BundledEngine(String),
}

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
    /// A shield with the bundled lists (see `resources/filters/`), loaded from the
    /// engine `build.rs` prepared, so no list is parsed at startup.
    pub fn bundled() -> Result<Self, ShieldError> {
        let mut engine = Engine::default();
        engine
            .deserialize(BUNDLED_ENGINE)
            .map_err(|error| ShieldError::BundledEngine(format!("{error:?}")))?;
        Ok(Self { engine })
    }

    /// A shield with the network and element hiding rules of the given lists,
    /// in Adblock Plus syntax. Lines that do not parse are skipped.
    pub fn from_lists(lists: &[&str]) -> Self {
        Self {
            engine: Engine::new_with_filter_set(rules::filter_set(lists)),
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
        let shield = Shield::bundled().unwrap();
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
