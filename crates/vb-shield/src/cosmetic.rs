//! Element hiding (cosmetic filtering): which CSS selectors hide ads on a page.
//!
//! Selectors come from two queries, as `adblock` splits them: those known from
//! the page address alone ([`Shield::page_selectors`]), and generic rules keyed
//! by the classes and ids the page actually uses
//! ([`Shield::class_id_selectors`]), which are far too many to send to every page.

use crate::Shield;

impl Shield {
    /// Selectors of elements to hide on the page at `page_url`, known before
    /// it loads: rules for its site and generic rules that are not keyed by a
    /// class or id. Empty for addresses the lists cannot parse.
    ///
    /// ```
    /// use vb_shield::Shield;
    /// let shield = Shield::from_lists(&["news.example##.sponsored"]);
    /// assert_eq!(shield.page_selectors("https://news.example/a"), [".sponsored"]);
    /// assert!(shield.page_selectors("https://other.example/").is_empty());
    /// ```
    pub fn page_selectors(&self, page_url: &str) -> Vec<String> {
        let resources = self.engine.url_cosmetic_resources(page_url);
        contained(resources.hide_selectors)
    }

    /// Selectors of elements to hide on the page at `page_url`, from generic
    /// rules matching the `classes` and `ids` found in it. Empty when the
    /// lists turn generic hiding off for that page (`$generichide`).
    ///
    /// ```
    /// use vb_shield::Shield;
    /// let shield = Shield::from_lists(&["##.ad-box"]);
    /// let classes = ["ad-box".to_owned(), "story".to_owned()];
    /// let hidden = shield.class_id_selectors("https://news.example/", &classes, &[]);
    /// assert_eq!(hidden, [".ad-box"]);
    /// ```
    pub fn class_id_selectors(
        &self,
        page_url: &str,
        classes: &[String],
        ids: &[String],
    ) -> Vec<String> {
        let resources = self.engine.url_cosmetic_resources(page_url);
        if resources.generichide {
            return Vec::new();
        }
        let selectors = self
            .engine
            .hidden_class_id_selectors(classes, ids, &resources.exceptions);
        contained(selectors)
    }
}

/// Keeps only the selectors that [`is_self_contained`] accepts.
fn contained(selectors: impl IntoIterator<Item = String>) -> Vec<String> {
    selectors
        .into_iter()
        .filter(|selector| is_self_contained(selector))
        .collect()
}

/// Whether `selector` can be followed by a `{ ... }` block without changing
/// how the rest of a stylesheet parses. Each selector becomes its own rule, so
/// one the browser does not support only drops that rule; this rejects the
/// ones that would instead swallow the next rules or add declarations: braces,
/// comments, unbalanced brackets or quotes, and a trailing backslash.
fn is_self_contained(selector: &str) -> bool {
    let mut open = Vec::new();
    let mut quote = None;
    let mut previous = None;
    let mut chars = selector.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if chars.next().is_none() {
                return false;
            }
            previous = None;
            continue;
        }
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '{' | '}' => return false,
            '*' if previous == Some('/') => return false,
            '[' | '(' => open.push(c),
            ']' if open.pop() != Some('[') => return false,
            ')' if open.pop() != Some('(') => return false,
            _ => {}
        }
        previous = Some(c);
    }
    quote.is_none() && open.is_empty() && !selector.trim().is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "https://news.example/article";

    fn sorted(mut selectors: Vec<String>) -> Vec<String> {
        selectors.sort();
        selectors
    }

    #[test]
    fn site_rules_apply_to_their_site_only() {
        let shield = Shield::from_lists(&["news.example##.promo\nother.example##.x"]);
        assert_eq!(shield.page_selectors(PAGE), [".promo"]);
        assert_eq!(
            shield.page_selectors("https://sub.news.example/"),
            [".promo"]
        );
        assert!(
            shield
                .page_selectors("https://unrelated.example/")
                .is_empty()
        );
    }

    #[test]
    fn complex_generic_rules_come_with_the_page() {
        let shield = Shield::from_lists(&["##div[data-ad-slot]"]);
        assert_eq!(shield.page_selectors(PAGE), ["div[data-ad-slot]"]);
    }

    #[test]
    fn site_exceptions_cancel_generic_rules() {
        let shield = Shield::from_lists(&["##.banner\nnews.example#@#.banner"]);
        let classes = ["banner".to_owned()];
        assert!(shield.class_id_selectors(PAGE, &classes, &[]).is_empty());
        let elsewhere = shield.class_id_selectors("https://b.example/", &classes, &[]);
        assert_eq!(elsewhere, [".banner"]);
    }

    #[test]
    fn class_and_id_rules_need_a_match_in_the_page() {
        let shield = Shield::from_lists(&["##.ad-box\n###top-ad\n##.unused"]);
        let classes = ["ad-box".to_owned(), "story".to_owned()];
        let ids = ["top-ad".to_owned(), "main".to_owned()];
        let hidden = sorted(shield.class_id_selectors(PAGE, &classes, &ids));
        assert_eq!(hidden, ["#top-ad", ".ad-box"]);
    }

    #[test]
    fn generichide_turns_generic_rules_off() {
        let shield = Shield::from_lists(&[
            "##.ad-box\n##div[data-ad]\nnews.example##.promo\n@@||news.example^$generichide",
        ]);
        let classes = ["ad-box".to_owned()];
        assert!(shield.class_id_selectors(PAGE, &classes, &[]).is_empty());
        // Site rules still apply.
        assert_eq!(shield.page_selectors(PAGE), [".promo"]);
    }

    #[test]
    fn unparsable_pages_hide_nothing() {
        let shield = Shield::from_lists(&["##div[data-ad]"]);
        assert!(shield.page_selectors("not a url").is_empty());
    }

    #[test]
    fn bundled_lists_hide_known_ad_slots() {
        let shield = Shield::bundled().unwrap();
        assert!(!shield.page_selectors("https://www.uol.com.br/").is_empty());
        // Wikipedia has an EasyList `$generichide` exception.
        let wikipedia = "https://en.wikipedia.org/wiki/Rust";
        assert!(shield.page_selectors(wikipedia).is_empty());
    }

    #[test]
    fn bundled_portuguese_list_hides_brazilian_ad_slots() {
        let shield = Shield::bundled().unwrap();
        let g1 = shield.page_selectors("https://g1.globo.com/");
        assert!(
            g1.iter().any(|selector| selector == ".bstn-feed-ad"),
            "{g1:?}"
        );
    }

    #[test]
    fn ordinary_selectors_are_self_contained() {
        for selector in [
            ".ad",
            "#top > div.banner",
            r#"a[href^="https://ads.example/"]"#,
            "div:not(.story):has(> iframe)",
            r#"[title="{ not a block }"]"#,
            r"\31 23",
            "a[href*='/*']",
        ] {
            assert!(is_self_contained(selector), "{selector}");
        }
    }

    #[test]
    fn selectors_that_could_leak_into_other_rules_are_rejected() {
        for selector in [
            "",
            "  ",
            ".a{color:red}.b",
            ".a}",
            ".a /* comment",
            ".a[href",
            ".a(",
            ".a)",
            ".a]",
            "div:not(.a]",
            r#"[title="open"#,
            r".a\",
        ] {
            assert!(!is_self_contained(selector), "{selector}");
        }
    }

    #[test]
    fn rejected_selectors_are_dropped() {
        let kept = contained([".ok".to_owned(), ".bad{".to_owned()]);
        assert_eq!(kept, [".ok"]);
    }
}
