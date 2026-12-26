//! The tabs as a saved session, and bringing one back.

use std::time::Instant;

use vb_engine::{Engine, SuspendedPage, WebAddress};
use vb_storage::SessionTab;

use super::{BrowserTabs, TabPage};

impl BrowserTabs {
    /// The tabs to save, in order. The new tab page is left out: there is
    /// nothing in it to come back to.
    pub(crate) fn snapshot(&self, engine: &Engine) -> Vec<SessionTab> {
        let active = self.strip.active();
        self.strip
            .iter()
            .filter_map(|tab| {
                let address = self.address(engine, tab)?;
                let title = self.state(engine, tab).and_then(|state| state.title);
                Some(SessionTab {
                    url: address.as_str().to_owned(),
                    title,
                    active: Some(tab) == active,
                    pinned: self.strip.is_pinned(tab),
                })
            })
            .collect()
    }

    /// Opens `saved` as tabs at the end of the row, all suspended but the
    /// one that was active (or the first), which is shown. Returns whether
    /// any tab came back.
    pub(crate) fn restore(
        &mut self,
        engine: &mut Engine,
        saved: Vec<SessionTab>,
        now: Instant,
    ) -> bool {
        let Some((pages, active)) = restorable(saved) else {
            return false;
        };
        let mut shown = None;
        for (index, (page, pinned)) in pages.into_iter().enumerate() {
            let tab = self.ids.next_id();
            self.pages.insert(tab, TabPage::Suspended(page));
            self.strip.push(tab);
            if pinned {
                self.strip.set_pinned(tab, true);
            }
            if index == active {
                shown = Some(tab);
            }
        }
        if let Some(tab) = shown {
            self.activate(engine, tab, now);
        }
        true
    }
}

/// The saved tabs that can be opened again (with their pinned flag), and which
/// of them to show: the one that was active, else the first. `None` when none can.
fn restorable(saved: Vec<SessionTab>) -> Option<(Vec<(SuspendedPage, bool)>, usize)> {
    let mut active = 0;
    let mut pages = Vec::with_capacity(saved.len());
    for tab in saved {
        // A database edited by hand may hold anything.
        let Ok(address) = WebAddress::parse(&tab.url) else {
            continue;
        };
        if tab.active {
            active = pages.len();
        }
        pages.push((SuspendedPage::new(address, tab.title), tab.pinned));
    }
    (!pages.is_empty()).then_some((pages, active))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(url: &str, active: bool) -> SessionTab {
        SessionTab {
            url: url.to_owned(),
            title: Some("title".to_owned()),
            active,
            pinned: false,
        }
    }

    #[test]
    fn the_active_tab_is_shown_again() {
        let mut first = tab("https://a.example/", false);
        first.pinned = true;
        let saved = vec![first, tab("https://b.example/", true)];
        let (pages, active) = restorable(saved).unwrap();
        assert_eq!(pages.len(), 2);
        assert_eq!(active, 1);
        assert!(pages[0].1);
        assert_eq!(
            pages[1].0.state().url.as_deref(),
            Some("https://b.example/")
        );
        assert_eq!(pages[1].0.state().title.as_deref(), Some("title"));
    }

    #[test]
    fn invalid_addresses_are_skipped_and_the_active_one_still_found() {
        let saved = vec![
            tab("not an address", false),
            tab("https://a.example/", false),
            tab("https://b.example/", true),
        ];
        let (pages, active) = restorable(saved).unwrap();
        assert_eq!(pages.len(), 2);
        assert_eq!(active, 1);
    }

    #[test]
    fn without_an_active_tab_the_first_is_shown() {
        let saved = vec![
            tab("https://a.example/", false),
            tab("https://b.example/", false),
        ];
        assert_eq!(restorable(saved).unwrap().1, 0);
    }

    #[test]
    fn nothing_to_restore() {
        assert!(restorable(Vec::new()).is_none());
        assert!(restorable(vec![tab("::", true)]).is_none());
    }
}
