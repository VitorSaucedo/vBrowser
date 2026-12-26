//! The browser's own pages (`vbrowser://`), bundled in the binary (WEB-04).

mod template;
mod theme_css;

use std::borrow::Cow;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use vb_engine::{InternalPages, InternalResource, SearchEngine};
use vb_storage::Language;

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

/// The settings the pages follow: the search engine the new tab page submits
/// to and the language. Clones share the values, which the settings change
/// while Servo's network threads read them.
#[derive(Debug, Clone)]
pub(crate) struct SharedChoices(Arc<Choices>);

/// Indexes in [`SearchEngine::ALL`] and [`Language::ALL`].
#[derive(Debug)]
struct Choices {
    search: AtomicUsize,
    language: AtomicUsize,
}

impl SharedChoices {
    pub(crate) fn new(search: SearchEngine, language: Language) -> Self {
        Self(Arc::new(Choices {
            search: AtomicUsize::new(index_of(&SearchEngine::ALL, search)),
            language: AtomicUsize::new(index_of(&Language::ALL, language)),
        }))
    }

    pub(crate) fn set(&self, search: SearchEngine, language: Language) {
        let search = index_of(&SearchEngine::ALL, search);
        self.0.search.store(search, Ordering::Relaxed);
        let language = index_of(&Language::ALL, language);
        self.0.language.store(language, Ordering::Relaxed);
    }
}

fn index_of<T: PartialEq>(all: &[T], choice: T) -> usize {
    // `ALL` lists every choice, so the fallback is never used.
    all.iter().position(|item| *item == choice).unwrap_or(0)
}

/// The new tab placeholder that names `search`.
fn search_hint_key(search: SearchEngine) -> &'static str {
    match search {
        SearchEngine::Google => "search_hint_google",
        SearchEngine::DuckDuckGo => "search_hint_duckduckgo",
        SearchEngine::Startpage => "search_hint_startpage",
        SearchEngine::Brave => "search_hint_brave",
        SearchEngine::Qwant => "search_hint_qwant",
    }
}

/// Every internal page, with texts and theme filled in once at startup, so
/// changing the language only picks another set.
#[derive(Debug)]
pub(crate) struct BundledPages {
    /// In the order of [`Language::ALL`].
    translated: Vec<TranslatedPages>,
    theme_css: String,
    choices: SharedChoices,
}

/// The pages' HTML in one language. The new tab page is rendered once per
/// search engine.
#[derive(Debug)]
struct TranslatedPages {
    /// In the order of [`SearchEngine::ALL`].
    new_tab: Vec<String>,
    settings: String,
    history: String,
    bookmarks: String,
}

impl TranslatedPages {
    fn render(strings: &Strings) -> anyhow::Result<Self> {
        let new_tab = SearchEngine::ALL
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
            new_tab,
            settings: template::render(SETTINGS_HTML, |key| strings.lookup(key))?,
            history: template::render(HISTORY_HTML, |key| strings.lookup(key))?,
            bookmarks: template::render(BOOKMARKS_HTML, |key| strings.lookup(key))?,
        })
    }
}

impl BundledPages {
    /// Renders the pages in every language; fails on a placeholder with no
    /// text. The pages served follow `choices`.
    pub(crate) fn new(choices: SharedChoices) -> anyhow::Result<Self> {
        let translated = Language::ALL
            .into_iter()
            .map(|language| TranslatedPages::render(&Strings::load(language)?))
            .collect::<anyhow::Result<_>>()?;
        Ok(Self {
            translated,
            theme_css: theme_css::theme_css(),
            choices,
        })
    }

    /// The HTML of the page at `host` in the current language.
    fn html(&self, host: &str) -> Option<&str> {
        let language = self.choices.0.language.load(Ordering::Relaxed);
        let pages = self.translated.get(language)?;
        match host {
            "newtab" => {
                let search = self.choices.0.search.load(Ordering::Relaxed);
                pages.new_tab.get(search).map(String::as_str)
            }
            "settings" => Some(&pages.settings),
            "history" => Some(&pages.history),
            "bookmarks" => Some(&pages.bookmarks),
            _ => None,
        }
    }
}

impl InternalPages for BundledPages {
    fn get(&self, host: &str, path: &str) -> Option<InternalResource> {
        let (bytes, mime): (Cow<'static, [u8]>, _) = match (host, path) {
            (host, "") => (self.html(host)?.to_owned().into_bytes().into(), HTML),
            ("newtab", "newtab.css") => (NEW_TAB_CSS.as_bytes().into(), CSS),
            ("newtab", "newtab.js") => (NEW_TAB_JS.as_bytes().into(), JAVASCRIPT),
            ("settings", "settings.css") => (SETTINGS_CSS.as_bytes().into(), CSS),
            ("settings", "settings.js") => (SETTINGS_JS.as_bytes().into(), JAVASCRIPT),
            ("history", "history.css") => (HISTORY_CSS.as_bytes().into(), CSS),
            ("history", "history.js") => (HISTORY_JS.as_bytes().into(), JAVASCRIPT),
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

    const PORTUGUESE: Language = Language::BrazilianPortuguese;

    fn pages() -> BundledPages {
        pages_in(Language::English)
    }

    fn pages_in(language: Language) -> BundledPages {
        BundledPages::new(SharedChoices::new(SearchEngine::Google, language)).unwrap()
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
        assert!(html.contains("<title>New tab</title>"));
        assert!(html.contains(r#"action="https://www.google.com/search""#));
        assert!(html.contains("Search Google"));
        assert!(html.contains(r#"href="vbrowser://settings/""#));
        assert!(html.contains(r#"href="vbrowser://history/""#));
        assert!(html.contains(r#"href="vbrowser://bookmarks/""#));
    }

    #[test]
    fn new_tab_follows_the_search_setting() {
        let pages = pages();
        pages
            .choices
            .set(SearchEngine::DuckDuckGo, Language::English);
        let html = html(&pages, "newtab");
        assert!(html.contains(r#"action="https://duckduckgo.com/""#));
        assert!(html.contains("Search DuckDuckGo"));
    }

    #[test]
    fn every_page_follows_the_language_setting() {
        let pages = pages();
        for (host, english, portuguese) in [
            ("newtab", "New tab", "Nova aba"),
            ("settings", "Settings", "Configurações"),
            ("history", "History", "Histórico"),
            ("bookmarks", "Bookmarks", "Favoritos"),
        ] {
            for (language, title) in [(PORTUGUESE, portuguese), (Language::English, english)] {
                pages.choices.set(SearchEngine::Google, language);
                let html = html(&pages, host);
                assert!(!html.contains("{{"), "unfilled placeholder");
                assert!(html.contains(&format!("<title>{title}</title>")), "{html}");
                assert!(html.contains(&format!(r#"<html lang="{}">"#, language.tag())));
            }
        }
    }

    #[test]
    fn the_settings_page_offers_every_language() {
        let html = html(&pages_in(PORTUGUESE), "settings");
        for language in Language::ALL {
            let option = format!(r#"name="language" value="{}""#, language.tag());
            assert!(html.contains(&option), "{option}");
        }
    }

    #[test]
    fn settings_page_renders_with_shipped_strings() {
        let html = html(&pages(), "settings");
        assert!(!html.contains("{{"), "unfilled placeholder");
        assert!(html.contains("<title>Settings</title>"));
        for name in [
            "search",
            "blocking",
            "suspend_after_minutes",
            "max_live_tabs",
            "suggestions",
            "tracking_params",
            "force_dark",
        ] {
            assert!(html.contains(&format!(r#"name="{name}""#)), "{name}");
        }
    }

    #[test]
    fn every_engine_has_an_index() {
        for (index, engine) in SearchEngine::ALL.into_iter().enumerate() {
            assert_eq!(index_of(&SearchEngine::ALL, engine), index);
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
