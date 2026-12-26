//! What the tab menu and dragging do to the row of tabs.

use std::time::Instant;

use vb_engine::{Engine, WebAddress};
use vb_tabs::TabId;

use super::{BrowserTabs, TabPage};

impl BrowserTabs {
    /// Puts `tab` at `index` (0 is the leftmost), after a drag.
    pub(crate) fn move_tab(&mut self, tab: TabId, index: usize) -> bool {
        self.strip.move_to(tab, index)
    }

    /// Pins or unpins `tab`. Pinned tabs stay compact on the left and are
    /// spared when closing other tabs.
    pub(crate) fn toggle_pin(&mut self, tab: TabId) -> bool {
        let next = !self.strip.is_pinned(tab);
        self.strip.set_pinned(tab, next)
    }

    /// Reloads `tab`'s page. A suspended tab loads afresh anyway once shown.
    pub(crate) fn reload_tab(&self, engine: &Engine, tab: TabId) {
        if let Some(TabPage::Live(page)) = self.pages.get(&tab) {
            engine.reload_page(*page);
        }
    }

    /// Suspends `tab` to free its memory now, unless it is active or playing
    /// media.
    pub(crate) fn suspend_tab(&mut self, engine: &mut Engine, tab: TabId) -> bool {
        if self.strip.active() == Some(tab) || self.activity.is_playing(tab) {
            return false;
        }
        let suspended = self.suspend_one(engine, tab);
        if suspended {
            tracing::debug!(?tab, "suspended tab on demand");
        }
        suspended
    }

    /// Suspends every other live tab except `keep`, the active tab and tabs
    /// playing media.
    pub(crate) fn suspend_others(&mut self, engine: &mut Engine, keep: TabId) -> bool {
        let targets: Vec<TabId> = self
            .strip
            .iter()
            .filter(|&tab| {
                tab != keep && self.strip.active() != Some(tab) && !self.activity.is_playing(tab)
            })
            .collect();
        let mut any = false;
        for tab in targets {
            if self.suspend_one(engine, tab) {
                tracing::debug!(?tab, "suspended other tab on demand");
                any = true;
            }
        }
        any
    }

    /// Opens `tab`'s address again in a new tab right after it, and shows
    /// it; `start` when `tab` shows the new tab page. Its history is not
    /// copied: Servo cannot.
    pub(crate) fn duplicate(
        &mut self,
        engine: &mut Engine,
        tab: TabId,
        start: WebAddress,
        now: Instant,
    ) {
        let Some(index) = self.strip.index_of(tab) else {
            return;
        };
        let address = self.address(engine, tab).unwrap_or(start);
        let page = engine.open_page(address);
        let copy = self.track(page);
        self.strip.insert_at(index + 1, copy);
        self.activate(engine, copy, now);
    }

    /// Closes every unpinned tab except `keep`, which becomes active.
    pub(crate) fn close_others(&mut self, engine: &mut Engine, keep: TabId, now: Instant) {
        if !self.strip.contains(keep) {
            return;
        }
        // Showing `keep` first spares waking up a neighbor of each closed tab.
        self.activate(engine, keep, now);
        let others: Vec<TabId> = self
            .strip
            .iter()
            .filter(|tab| *tab != keep && !self.strip.is_pinned(*tab))
            .collect();
        for tab in others {
            self.close(engine, tab, now);
        }
    }

    /// Closes unpinned tabs right of `tab`. If the active one is among them,
    /// `tab` becomes active.
    pub(crate) fn close_to_right(&mut self, engine: &mut Engine, tab: TabId, now: Instant) {
        let Some(index) = self.strip.index_of(tab) else {
            return;
        };
        let right: Vec<TabId> = self
            .strip
            .iter()
            .skip(index + 1)
            .filter(|tab| !self.strip.is_pinned(*tab))
            .collect();
        if self
            .strip
            .active()
            .is_some_and(|active| right.contains(&active))
        {
            self.activate(engine, tab, now);
        }
        for tab in right {
            self.close(engine, tab, now);
        }
    }
}
