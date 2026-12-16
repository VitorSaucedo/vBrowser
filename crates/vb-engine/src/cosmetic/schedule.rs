//! When to look again for elements a page added after it loaded: a few
//! times on a growing interval after loading (late ad slots), and shortly
//! after the user interacts with it (infinite scroll). Never on a fixed
//! timer, so an idle page costs nothing.

use std::collections::HashMap;
use std::hash::Hash;
use std::time::{Duration, Instant};

use url::Url;

/// Waits between the rescans after a page loads: at 1, 3, 7, 15 and 31 s.
const AFTER_LOAD: [Duration; 5] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
    Duration::from_secs(8),
    Duration::from_secs(16),
];

/// Wait after an interaction, which often makes the page load more content.
const AFTER_INPUT: Duration = Duration::from_secs(1);

/// The next rescan of one page, valid while it still shows `url`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Due {
    url: Url,
    at: Instant,
    /// Index in [`AFTER_LOAD`] of the wait that follows this rescan;
    /// past its end, this rescan is the last.
    next: usize,
}

/// The pending rescans, one at most per page.
#[derive(Debug)]
pub(crate) struct Rescans<K> {
    pending: HashMap<K, Due>,
}

impl<K> Default for Rescans<K> {
    fn default() -> Self {
        Self {
            pending: HashMap::new(),
        }
    }
}

impl<K: Copy + Eq + Hash> Rescans<K> {
    /// `page` finished loading `url`: start the rescans after loading.
    pub(crate) fn loaded(&mut self, page: K, url: Url, now: Instant) {
        let due = Due {
            url,
            at: now + AFTER_LOAD[0],
            next: 1,
        };
        self.pending.insert(page, due);
    }

    /// The user interacted with `page`, which shows `url`: rescan soon,
    /// unless a rescan is already due sooner.
    pub(crate) fn interacted(&mut self, page: K, url: Url, now: Instant) {
        let at = now + AFTER_INPUT;
        match self.pending.get_mut(&page) {
            Some(due) if due.url == url => due.at = due.at.min(at),
            _ => {
                let due = Due {
                    url,
                    at,
                    next: AFTER_LOAD.len(),
                };
                self.pending.insert(page, due);
            }
        }
    }

    /// Forgets `page`'s rescans: it navigated away or closed.
    pub(crate) fn forget(&mut self, page: K) {
        self.pending.remove(&page);
    }

    /// The pages due for a rescan at `now`, with the address each was
    /// scheduled for; their next rescan is scheduled, or dropped after the
    /// last one.
    pub(crate) fn take_due(&mut self, now: Instant) -> Vec<(K, Url)> {
        let mut due = Vec::new();
        self.pending.retain(|page, entry| {
            if entry.at > now {
                return true;
            }
            due.push((*page, entry.url.clone()));
            match AFTER_LOAD.get(entry.next) {
                Some(wait) => {
                    entry.at = now + *wait;
                    entry.next += 1;
                    true
                }
                None => false,
            }
        });
        due
    }

    /// When the next rescan is due, if any is pending.
    pub(crate) fn next_deadline(&self) -> Option<Instant> {
        self.pending.values().map(|due| due.at).min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> Url {
        Url::parse(text).unwrap()
    }

    fn secs(start: Instant, seconds: u64) -> Instant {
        start + Duration::from_secs(seconds)
    }

    #[test]
    fn rescans_after_loading_back_off_then_stop() {
        let start = Instant::now();
        let mut rescans = Rescans::default();
        rescans.loaded(1, url("https://news.example/"), start);
        let mut times = Vec::new();
        let mut now = start;
        while let Some(deadline) = rescans.next_deadline() {
            now = deadline;
            assert_eq!(rescans.take_due(now).len(), 1);
            times.push(now.duration_since(start).as_secs());
        }
        assert_eq!(times, [1, 3, 7, 15, 31]);
        assert!(rescans.take_due(secs(now, 100)).is_empty());
    }

    #[test]
    fn nothing_is_due_early() {
        let start = Instant::now();
        let mut rescans = Rescans::default();
        rescans.loaded(1, url("https://news.example/"), start);
        assert!(rescans.take_due(start).is_empty());
        assert_eq!(rescans.next_deadline(), Some(secs(start, 1)));
    }

    #[test]
    fn interaction_brings_the_rescan_closer_without_restarting_the_backoff() {
        let start = Instant::now();
        let page = url("https://news.example/");
        let mut rescans = Rescans::default();
        rescans.loaded(1, page.clone(), start);
        rescans.take_due(secs(start, 1));
        rescans.take_due(secs(start, 3));
        // Next after-load rescan at 7 s; an interaction at 4 s brings it to 5 s.
        rescans.interacted(1, page.clone(), secs(start, 4));
        assert_eq!(rescans.next_deadline(), Some(secs(start, 5)));
        // An interaction cannot push a sooner rescan back.
        rescans.interacted(1, page, secs(start, 4) + Duration::from_millis(900));
        assert_eq!(rescans.next_deadline(), Some(secs(start, 5)));
    }

    #[test]
    fn interaction_after_the_backoff_rescans_once() {
        let start = Instant::now();
        let page = url("https://news.example/");
        let mut rescans = Rescans::default();
        rescans.interacted(1, page.clone(), start);
        assert_eq!(rescans.take_due(secs(start, 1)), [(1, page)]);
        assert_eq!(rescans.next_deadline(), None);
    }

    #[test]
    fn a_new_address_replaces_the_old_schedule() {
        let start = Instant::now();
        let mut rescans = Rescans::default();
        rescans.loaded(1, url("https://a.example/"), start);
        rescans.interacted(1, url("https://b.example/"), start);
        assert_eq!(
            rescans.take_due(secs(start, 1)),
            [(1, url("https://b.example/"))]
        );
        assert_eq!(rescans.next_deadline(), None);
    }

    #[test]
    fn pages_are_independent_and_can_be_forgotten() {
        let start = Instant::now();
        let mut rescans = Rescans::default();
        rescans.loaded(1, url("https://a.example/"), start);
        rescans.loaded(2, url("https://b.example/"), secs(start, 1));
        rescans.forget(1);
        assert!(rescans.take_due(secs(start, 1)).is_empty());
        assert_eq!(rescans.take_due(secs(start, 2)).len(), 1);
    }
}
