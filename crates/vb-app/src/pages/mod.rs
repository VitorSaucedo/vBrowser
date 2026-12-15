//! The browser's own pages (`vbrowser://`), bundled in the binary (WEB-04).

mod template;
mod theme_css;

use std::borrow::Cow;

use vb_engine::{InternalPages, InternalResource, SearchEngine};
use vb_theme::LIGHT;

use crate::fonts;
use crate::i18n::Strings;

/// Address of the new tab page, opened at startup and in every new tab.
pub(crate) const NEW_TAB: &str = "vbrowser://newtab";

const HTML: &str = "text/html; charset=utf-8";
const CSS: &str = "text/css; charset=utf-8";
const JAVASCRIPT: &str = "text/javascript; charset=utf-8";
const FONT: &str = "font/ttf";

const NEW_TAB_HTML: &str = include_str!("../../../../resources/pages/newtab/index.html");
const NEW_TAB_CSS: &str = include_str!("../../../../resources/pages/newtab/newtab.css");
const NEW_TAB_JS: &str = include_str!("../../../../resources/pages/newtab/newtab.js");

/// Whether `url` is the new tab page, whose address the address field hides.
pub(crate) fn is_new_tab(url: &str) -> bool {
    url.trim_end_matches('/') == NEW_TAB
}

/// Every internal page, with texts and theme filled in once at startup.
#[derive(Debug)]
pub(crate) struct BundledPages {
    new_tab_html: String,
    theme_css: String,
}

impl BundledPages {
    /// Renders the pages with `strings`; fails on a placeholder with no text.
    pub(crate) fn new(strings: &Strings, search: SearchEngine) -> anyhow::Result<Self> {
        let lookup = |key: &str| match key {
            "search_action" => Some(search.form_action()),
            "search_field" => Some(search.query_field()),
            other => strings.lookup(other),
        };
        Ok(Self {
            new_tab_html: template::render(NEW_TAB_HTML, lookup)?,
            theme_css: theme_css::theme_css(&LIGHT),
        })
    }
}

impl InternalPages for BundledPages {
    fn get(&self, host: &str, path: &str) -> Option<InternalResource> {
        let (bytes, mime): (Cow<'static, [u8]>, _) = match (host, path) {
            ("newtab", "") => (self.new_tab_html.clone().into_bytes().into(), HTML),
            ("newtab", "newtab.css") => (NEW_TAB_CSS.as_bytes().into(), CSS),
            ("newtab", "newtab.js") => (NEW_TAB_JS.as_bytes().into(), JAVASCRIPT),
            ("shared", "theme.css") => (self.theme_css.clone().into_bytes().into(), CSS),
            ("shared", "fonts/Inter-Regular.ttf") => (fonts::INTER.into(), FONT),
            ("shared", "fonts/SpaceGrotesk-Medium.ttf") => {
                (fonts::SPACE_GROTESK_MEDIUM.into(), FONT)
            }
            _ => return None,
        };
        Some(InternalResource { bytes, mime })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEARCH: SearchEngine = SearchEngine::Google;

    fn pages() -> BundledPages {
        BundledPages::new(&Strings::load().unwrap(), SEARCH).unwrap()
    }

    #[test]
    fn new_tab_renders_with_shipped_strings() {
        let page = pages().get("newtab", "").unwrap();
        let html = String::from_utf8(page.bytes.into_owned()).unwrap();
        assert_eq!(page.mime, HTML);
        assert!(!html.contains("{{"), "unfilled placeholder");
        assert!(html.contains("<title>Nova aba</title>"));
        assert!(html.contains(r#"action="https://www.google.com/search""#));
    }

    #[test]
    fn every_file_the_page_links_is_served() {
        let pages = pages();
        for (host, path) in [
            ("newtab", "newtab.css"),
            ("newtab", "newtab.js"),
            ("shared", "theme.css"),
            ("shared", "fonts/Inter-Regular.ttf"),
            ("shared", "fonts/SpaceGrotesk-Medium.ttf"),
        ] {
            let file = pages.get(host, path);
            assert!(
                file.is_some_and(|file| !file.bytes.is_empty()),
                "{host}/{path}"
            );
        }
    }

    #[test]
    fn unknown_files_are_not_served() {
        let pages = pages();
        assert!(pages.get("newtab", "missing.js").is_none());
        assert!(pages.get("settings", "").is_none());
        assert!(pages.get("shared", "../newtab").is_none());
    }

    #[test]
    fn new_tab_address_is_recognized() {
        assert!(is_new_tab("vbrowser://newtab"));
        assert!(is_new_tab("vbrowser://newtab/"));
        assert!(!is_new_tab("vbrowser://newtab/newtab.js"));
        assert!(!is_new_tab("https://newtab"));
    }
}
