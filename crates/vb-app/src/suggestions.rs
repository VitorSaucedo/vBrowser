//! What the address field suggests while typing: bookmarks and visited
//! pages that match the text, best first.
//!
//! Suggestions are local only (SEG-01): typed text is never sent anywhere
//! before the user opens something.

use std::rc::Rc;

use vb_storage::{AddressSuggestions, Bookmark, Database, Timestamp, VisitedPage, fold_text};

use crate::settings_api::SettingsStore;

/// Most suggestions shown below the field's own "go to" or "search" row.
pub(crate) const MAX_SUGGESTIONS: usize = 5;

/// Most bookmarks and visited pages read from the database to rank.
const CANDIDATES: u32 = 40;

const DAY_MILLIS: i64 = 24 * 60 * 60 * 1000;

/// A page suggested for the typed text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Suggestion {
    /// Its address, opened as is when chosen.
    pub(crate) url: String,
    /// Its title, if known: the bookmark's name or the page's last title.
    pub(crate) title: Option<String>,
    /// Whether it is a bookmark.
    pub(crate) bookmarked: bool,
}

/// The suggestions for the text last typed into the address field.
#[derive(Debug)]
pub(crate) struct Suggestions {
    /// `None` for a temporary profile: only the typed text is offered.
    database: Option<Rc<Database>>,
    settings: Rc<SettingsStore>,
    text: String,
    found: Vec<Suggestion>,
}

impl Suggestions {
    pub(crate) fn new(database: Option<Rc<Database>>, settings: Rc<SettingsStore>) -> Self {
        Self {
            database,
            settings,
            text: String::new(),
            found: Vec::new(),
        }
    }

    /// Finds the suggestions for `text`, typed at `now`.
    pub(crate) fn update(&mut self, text: &str, now: Timestamp) {
        if text == self.text {
            return;
        }
        text.clone_into(&mut self.text);
        self.found = self.find(text, now);
    }

    /// The text the current suggestions are for.
    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    /// The current suggestions, best first.
    pub(crate) fn found(&self) -> &[Suggestion] {
        &self.found
    }

    fn find(&self, text: &str, now: Timestamp) -> Vec<Suggestion> {
        let on = self.settings.current().suggestions == AddressSuggestions::On;
        let Some(database) = self.database.as_deref().filter(|_| on) else {
            return Vec::new();
        };
        if text.trim().is_empty() {
            return Vec::new();
        }
        let bookmarks = database.bookmarks(text, CANDIDATES);
        let pages = database.visited_pages(text, CANDIDATES);
        match (bookmarks, pages) {
            (Ok(bookmarks), Ok(pages)) => rank(text, bookmarks, pages, now),
            (Err(error), _) | (_, Err(error)) => {
                tracing::warn!(%error, "could not read address suggestions");
                Vec::new()
            }
        }
    }
}

/// How well an address and title match what was typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Match {
    /// Every word appears somewhere.
    Inside,
    /// Every word starts a word of the title or a part of the address.
    WordStart,
    /// The address, without its scheme and `www.`, starts with the text.
    AddressStart,
}

/// One address with everything known about it, before ranking.
#[derive(Debug)]
struct Candidate {
    suggestion: Suggestion,
    visits: u32,
    last_visit: Option<Timestamp>,
}

/// The best [`MAX_SUGGESTIONS`] of `bookmarks` and `pages` for `text`.
///
/// How well the text matches comes first: a typed address beginning beats a
/// word beginning, which beats a match inside a word. Then bookmarks, then
/// how often and how recently the page was visited.
fn rank(
    text: &str,
    bookmarks: Vec<Bookmark>,
    pages: Vec<VisitedPage>,
    now: Timestamp,
) -> Vec<Suggestion> {
    let mut candidates: Vec<Candidate> = bookmarks
        .into_iter()
        .map(|bookmark| Candidate {
            suggestion: Suggestion {
                url: bookmark.url,
                title: Some(bookmark.title),
                bookmarked: true,
            },
            visits: 0,
            last_visit: None,
        })
        .collect();
    for page in pages {
        match candidates
            .iter_mut()
            .find(|candidate| candidate.suggestion.url == page.url)
        {
            Some(bookmark) => {
                bookmark.visits = page.visits;
                bookmark.last_visit = Some(page.last_visit);
            }
            None => candidates.push(Candidate {
                suggestion: Suggestion {
                    url: page.url,
                    title: page.title,
                    bookmarked: false,
                },
                visits: page.visits,
                last_visit: Some(page.last_visit),
            }),
        }
    }
    let words: Vec<String> = text.split_whitespace().map(fold_text).collect();
    let mut scored: Vec<(u32, Candidate)> = candidates
        .into_iter()
        .map(|candidate| (score(&words, &candidate, now), candidate))
        .collect();
    scored.sort_by(|(a_score, a), (b_score, b)| {
        b_score
            .cmp(a_score)
            .then(b.last_visit.cmp(&a.last_visit))
            .then(a.suggestion.url.cmp(&b.suggestion.url))
    });
    scored
        .into_iter()
        .take(MAX_SUGGESTIONS)
        .map(|(_, candidate)| candidate.suggestion)
        .collect()
}

/// Higher is better; see [`rank`] for the order of importance.
fn score(words: &[String], candidate: &Candidate, now: Timestamp) -> u32 {
    let suggestion = &candidate.suggestion;
    let quality = match_quality(words, &suggestion.url, suggestion.title.as_deref());
    let quality = match quality {
        Match::Inside => 0,
        Match::WordStart => 1,
        Match::AddressStart => 2,
    };
    let bookmark = if suggestion.bookmarked { 300 } else { 0 };
    let visits = candidate.visits.min(20) * 10;
    let recency =
        candidate
            .last_visit
            .map_or(0, |at| match now.0.saturating_sub(at.0) / DAY_MILLIS {
                0 => 60,
                1..=6 => 40,
                7..=29 => 20,
                _ => 0,
            });
    quality * 1000 + bookmark + visits + recency
}

fn match_quality(words: &[String], url: &str, title: Option<&str>) -> Match {
    let address = fold_text(bare_address(url));
    let title = fold_text(title.unwrap_or_default());
    if let [only] = words
        && address.starts_with(only.as_str())
    {
        return Match::AddressStart;
    }
    let starts_a_word = |word: &str| {
        let starts_in = |text: &str| {
            text.split(|c: char| !c.is_alphanumeric())
                .any(|part| part.starts_with(word))
        };
        starts_in(&address) || starts_in(&title)
    };
    if words.iter().all(|word| starts_a_word(word)) {
        Match::WordStart
    } else {
        Match::Inside
    }
}

/// `url` without its `http(s)://` and a leading `www.`, as people type it.
fn bare_address(url: &str) -> &str {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    rest.strip_prefix("www.").unwrap_or(rest)
}

#[cfg(test)]
mod tests {
    use vb_storage::{BookmarkId, Settings};

    use super::*;

    const NOW: Timestamp = Timestamp(100 * DAY_MILLIS);

    fn days_ago(days: i64) -> Timestamp {
        Timestamp(NOW.0 - days * DAY_MILLIS)
    }

    fn bookmark(url: &str, title: &str) -> Bookmark {
        Bookmark {
            id: BookmarkId(0),
            url: url.to_owned(),
            title: title.to_owned(),
            added_at: Timestamp(0),
        }
    }

    fn page(url: &str, title: Option<&str>, visits: u32, last_visit: Timestamp) -> VisitedPage {
        VisitedPage {
            url: url.to_owned(),
            title: title.map(str::to_owned),
            visits,
            last_visit,
        }
    }

    fn urls(suggestions: &[Suggestion]) -> Vec<&str> {
        suggestions
            .iter()
            .map(|suggestion| suggestion.url.as_str())
            .collect()
    }

    #[test]
    fn typed_address_beginnings_come_first() {
        let pages = vec![
            page("https://news.example/servo", Some("Servo news"), 20, NOW),
            page("https://www.servo.org/", Some("Servo"), 1, days_ago(60)),
            page("https://blog.example/observo", None, 20, NOW),
        ];
        let ranked = rank("servo", Vec::new(), pages, NOW);
        assert_eq!(
            urls(&ranked),
            [
                "https://www.servo.org/",
                "https://news.example/servo",
                "https://blog.example/observo"
            ]
        );
    }

    #[test]
    fn bookmarks_beat_history_that_matches_as_well() {
        let pages = vec![page("https://rust.example/a", None, 5, NOW)];
        let bookmarks = vec![bookmark("https://rust.example/b", "B")];
        let ranked = rank("rust", bookmarks, pages, NOW);
        assert_eq!(
            urls(&ranked),
            ["https://rust.example/b", "https://rust.example/a"]
        );
        assert!(ranked[0].bookmarked);
    }

    #[test]
    fn frequent_and_recent_pages_rank_higher() {
        let pages = vec![
            page("https://a.example/old", None, 1, days_ago(40)),
            page("https://a.example/often", None, 15, days_ago(40)),
            page("https://a.example/today", None, 1, NOW),
        ];
        let ranked = rank("a.example", Vec::new(), pages, NOW);
        assert_eq!(
            urls(&ranked),
            [
                "https://a.example/often",
                "https://a.example/today",
                "https://a.example/old"
            ]
        );
    }

    #[test]
    fn a_visited_bookmark_is_suggested_once_with_its_own_name() {
        let pages = vec![page("https://a.example/", Some("Page"), 3, NOW)];
        let bookmarks = vec![bookmark("https://a.example/", "Mine")];
        let ranked = rank("a", bookmarks, pages, NOW);
        assert_eq!(
            ranked,
            [Suggestion {
                url: "https://a.example/".to_owned(),
                title: Some("Mine".to_owned()),
                bookmarked: true,
            }]
        );
    }

    #[test]
    fn at_most_the_maximum_is_suggested() {
        let pages = (0..10)
            .map(|index| page(&format!("https://{index}.example/"), None, 1, NOW))
            .collect();
        assert_eq!(
            rank("example", Vec::new(), pages, NOW).len(),
            MAX_SUGGESTIONS
        );
    }

    #[test]
    fn ties_are_broken_the_same_way_every_time() {
        let pages = vec![
            page("https://b.example/", None, 1, NOW),
            page("https://a.example/", None, 1, NOW),
        ];
        let ranked = rank("example", Vec::new(), pages, NOW);
        assert_eq!(urls(&ranked), ["https://a.example/", "https://b.example/"]);
    }

    #[test]
    fn match_quality_reads_titles_and_addresses() {
        let words =
            |text: &str| -> Vec<String> { text.split_whitespace().map(fold_text).collect() };
        let quality = |text, url, title| match_quality(&words(text), url, title);
        assert_eq!(
            quality("Wiki", "https://www.wikipedia.org/", None),
            Match::AddressStart
        );
        assert_eq!(
            quality("cafe sao", "https://x.example/", Some("Café de São Paulo")),
            Match::WordStart
        );
        assert_eq!(
            quality("rust docs", "https://x.example/", Some("The Rust Docs")),
            Match::WordStart
        );
        assert_eq!(
            quality("lang", "https://doc.rust-lang.org/", None),
            Match::WordStart
        );
        assert_eq!(
            quality("ust", "https://doc.rust-lang.org/", None),
            Match::Inside
        );
        // Several words never count as a typed address.
        assert_eq!(
            quality("servo org", "https://servo.org/", None),
            Match::WordStart
        );
    }

    #[test]
    fn bare_addresses_drop_scheme_and_www() {
        assert_eq!(bare_address("https://www.a.example/x"), "a.example/x");
        assert_eq!(bare_address("http://a.example"), "a.example");
        assert_eq!(bare_address("vbrowser://settings/"), "vbrowser://settings/");
    }

    fn suggestions(settings: Settings) -> Suggestions {
        let database = Rc::new(Database::in_memory().unwrap());
        database
            .add_visit("https://servo.org/", Some("Servo"), days_ago(1))
            .unwrap();
        let store = Rc::new(SettingsStore::new(settings, Some(Rc::clone(&database))));
        Suggestions::new(Some(database), store)
    }

    #[test]
    fn suggestions_come_from_the_database() {
        let mut suggestions = suggestions(Settings::default());
        suggestions.update("serv", NOW);
        assert_eq!(suggestions.text(), "serv");
        assert_eq!(urls(suggestions.found()), ["https://servo.org/"]);
        suggestions.update("   ", NOW);
        assert!(suggestions.found().is_empty());
    }

    #[test]
    fn nothing_is_suggested_with_the_setting_off() {
        let mut suggestions = suggestions(Settings {
            suggestions: AddressSuggestions::Off,
            ..Settings::default()
        });
        suggestions.update("serv", NOW);
        assert!(suggestions.found().is_empty());
    }

    #[test]
    fn a_temporary_profile_suggests_nothing() {
        let store = Rc::new(SettingsStore::new(Settings::default(), None));
        let mut suggestions = Suggestions::new(None, store);
        suggestions.update("serv", NOW);
        assert!(suggestions.found().is_empty());
    }
}
