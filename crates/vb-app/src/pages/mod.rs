//! The browser's own pages (`vbrowser://`), bundled in the binary (WEB-04).

mod template;
mod theme_css;

use std::borrow::Cow;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use vb_engine::{InternalPages, InternalResource, SearchEngine};

use crate::fonts;
use crate::i18n::Strings;

/// Address of the new tab page, opened at startup and in every new tab.
pub(crate) const NEW_TAB: &str = "vbrowser://newtab";

/// Address of the settings page.
pub(crate) const SETTINGS: &str = "vbrowser://settings/";

/// Address of the history page.
pub(crate) const HISTORY: &str = "vbrowser://history/";

/// Address of the bookmarks page.
pub(crate) const BOOKMARKS: &str = "vbrowser://bookmarks/";

const HTML: &str = "text/html; charset=utf-8";
const CSS: &str = "text/css; charset=utf-8";
const JAVASCRIPT: &str = "text/javascript; charset=utf-8";
const FONT: &str = "font/ttf";

const NEW_TAB_HTML: &str = include_str!("../../../../resources/pages/newtab/index.html");
const NEW_TAB_CSS: &str = include_str!("../../../../resources/pages/newtab/newtab.css");
const NEW_TAB_JS: &str = include_str!("../../../../resources/pages/newtab/newtab.js");
const SETTINGS_HTML: &str = include_str!("../../../../resources/pages/settings/index.html");
const SETTINGS_CSS: &str = include_str!("../../../../resources/pages/settings/settings.css");
const SETTINGS_JS: &str = include_str!("../../../../resources/pages/settings/settings.js");
const HISTORY_HTML: &str = include_str!("../../../../resources/pages/history/index.html");
const HISTORY_CSS: &str = include_str!("../../../../resources/pages/history/history.css");
const HISTORY_JS: &str = include_str!("../../../../resources/pages/history/history.js");
const BOOKMARKS_HTML: &str = include_str!("../../../../resources/pages/bookmarks/index.html");
const BOOKMARKS_CSS: &str = include_str!("../../../../resources/pages/bookmarks/bookmarks.css");
const BOOKMARKS_JS: &str = include_str!("../../../../resources/pages/bookmarks/bookmarks.js");

/// Whether `url` is the new tab page, whose address the address field hides.
pub(crate) fn is_new_tab(url: &str) -> bool {
    url.trim_end_matches('/') == NEW_TAB
}

/// The search engine the new tab page submits to. Clones share the value,
/// which the settings change while Servo's network threads read it.
#[derive(Debug, Clone)]
pub(crate) struct SharedSearch(Arc<AtomicUsize>);

impl SharedSearch {
    pub(crate) fn new(search: SearchEngine) -> Self {
        Self(Arc::new(AtomicUsize::new(engine_index(search))))
    }

    pub(crate) fn set(&self, search: SearchEngine) {
        self.0.store(engine_index(search), Ordering::Relaxed);
    }

    /// Index of the current engine in [`SearchEngine::ALL`].
    fn index(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }
}

fn engine_index(search: SearchEngine) -> usize {
    // `ALL` lists every engine, so the fallback is never used.
    SearchEngine::ALL
        .iter()
        .position(|engine| *engine == search)
        .unwrap_or(0)
}

/// The new tab placeholder that names `search`.
fn search_hint_key(search: SearchEngine) -> &'static str {
    match search {
        SearchEngine::Google => "search_hint_google",
        SearchEngine::DuckDuckGo => "search_hint_duckduckgo",
    }
}

/// Every internal page, with texts and theme filled in once at startup. The
/// new tab page is rendered once per search engine.
#[derive(Debug)]
pub(crate) struct BundledPages {
    /// In the order of [`SearchEngine::ALL`].
    new_tab_html: Vec<String>,
    settings_html: String,
    history_html: String,
    bookmarks_html: String,
    theme_css: String,
    search: SharedSearch,
}

impl BundledPages {
    /// Renders the pages with `strings`; fails on a placeholder with no text.
    /// The new tab page follows `search`.
    pub(crate) fn new(strings: &Strings, search: SharedSearch) -> anyhow::Result<Self> {
        let new_tab_html = SearchEngine::ALL
            .into_iter()
            .map(|engine| {
                template::render(NEW_TAB_HTML, |key| match key {
                    "search_action" => Some(engine.form_action()),
                    "search_field" => Some(engine.query_field()),
                    "search_hint" => strings.lookup(search_hint_key(engine)),
                    other => strings.lookup(other),
                })
            })
            .collect::<anyhow::Result<_>>()?;
        Ok(Self {
            new_tab_html,
            settings_html: template::render(SETTINGS_HTML, |key| strings.lookup(key))?,
            history_html: template::render(HISTORY_HTML, |key| strings.lookup(key))?,
            bookmarks_html: template::render(BOOKMARKS_HTML, |key| strings.lookup(key))?,
            theme_css: theme_css::theme_css(),
            search,
        })
    }

    fn new_tab_html(&self) -> &str {
        self.new_tab_html
            .get(self.search.index())
            .or_else(|| self.new_tab_html.first())
            .map_or("", String::as_str)
    }
}

impl InternalPages for BundledPages {
    fn get(&self, host: &str, path: &str) -> Option<InternalResource> {
        let (bytes, mime): (Cow<'static, [u8]>, _) = match (host, path) {
            ("newtab", "") => (self.new_tab_html().to_owned().into_bytes().into(), HTML),
            ("newtab", "newtab.css") => (NEW_TAB_CSS.as_bytes().into(), CSS),
            ("newtab", "newtab.js") => (NEW_TAB_JS.as_bytes().into(), JAVASCRIPT),
            ("settings", "") => (self.settings_html.clone().into_bytes().into(), HTML),
            ("settings", "settings.css") => (SETTINGS_CSS.as_bytes().into(), CSS),
            ("settings", "settings.js") => (SETTINGS_JS.as_bytes().into(), JAVASCRIPT),
            ("history", "") => (self.history_html.clone().into_bytes().into(), HTML),
            ("history", "history.css") => (HISTORY_CSS.as_bytes().into(), CSS),
            ("history", "history.js") => (HISTORY_JS.as_bytes().into(), JAVASCRIPT),
            ("bookmarks", "") => (self.bookmarks_html.clone().into_bytes().into(), HTML),
            ("bookmarks", "bookmarks.css") => (BOOKMARKS_CSS.as_bytes().into(), CSS),
            ("bookmarks", "bookmarks.js") => (BOOKMARKS_JS.as_bytes().into(), JAVASCRIPT),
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

    fn pages() -> BundledPages {
        BundledPages::new(
            &Strings::load().unwrap(),
            SharedSearch::new(SearchEngine::Google),
        )
        .unwrap()
    }

    fn html(pages: &BundledPages, host: &str) -> String {
        let page = pages.get(host, "").unwrap();
        assert_eq!(page.mime, HTML);
        String::from_utf8(page.bytes.into_owned()).unwrap()
    }

    #[test]
    fn new_tab_renders_with_shipped_strings() {
        let html = html(&pages(), "newtab");
        assert!(!html.contains("{{"), "unfilled placeholder");
        assert!(html.contains("<title>Nova aba</title>"));
        assert!(html.contains(r#"action="https://www.google.com/search""#));
        assert!(html.contains("Pesquisar no Google"));
        assert!(html.contains(r#"href="vbrowser://settings/""#));
        assert!(html.contains(r#"href="vbrowser://history/""#));
        assert!(html.contains(r#"href="vbrowser://bookmarks/""#));
    }

    #[test]
    fn new_tab_follows_the_search_setting() {
        let search = SharedSearch::new(SearchEngine::Google);
        let pages = BundledPages::new(&Strings::load().unwrap(), search.clone()).unwrap();
        search.set(SearchEngine::DuckDuckGo);
        let html = html(&pages, "newtab");
        assert!(html.contains(r#"action="https://duckduckgo.com/""#));
        assert!(html.contains("Pesquisar no DuckDuckGo"));
    }

    #[test]
    fn settings_page_renders_with_shipped_strings() {
        let html = html(&pages(), "settings");
        assert!(!html.contains("{{"), "unfilled placeholder");
        assert!(html.contains("<title>Configurações</title>"));
        for name in [
            "search",
            "blocking",
            "suspend_after_minutes",
            "max_live_tabs",
            "suggestions",
        ] {
            assert!(html.contains(&format!(r#"name="{name}""#)), "{name}");
        }
    }

    #[test]
    fn history_page_renders_with_shipped_strings() {
        let html = html(&pages(), "history");
        assert!(!html.contains("{{"), "unfilled placeholder");
        assert!(html.contains("<title>Histórico</title>"));
    }

    #[test]
    fn bookmarks_page_renders_with_shipped_strings() {
        let html = html(&pages(), "bookmarks");
        assert!(!html.contains("{{"), "unfilled placeholder");
        assert!(html.contains("<title>Favoritos</title>"));
    }

    #[test]
    fn every_engine_has_an_index() {
        for (index, engine) in SearchEngine::ALL.into_iter().enumerate() {
            assert_eq!(engine_index(engine), index);
        }
    }

    #[test]
    fn every_file_the_page_links_is_served() {
        let pages = pages();
        for (host, path) in [
            ("newtab", "newtab.css"),
            ("newtab", "newtab.js"),
            ("settings", "settings.css"),
            ("settings", "settings.js"),
            ("history", "history.css"),
            ("history", "history.js"),
            ("bookmarks", "bookmarks.css"),
            ("bookmarks", "bookmarks.js"),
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
        assert!(pages.get("settings", "api/settings").is_none());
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
