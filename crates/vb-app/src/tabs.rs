//! The browser's tabs: their order, the page each one holds, and suspending
//! idle tabs to save memory (ADR 0006).

use std::collections::HashMap;
use std::time::Instant;

use vb_engine::{Engine, PageId, SuspendedPage, WebAddress};
use vb_tabs::{Activity, SuspensionPolicy, TabId, TabIds, TabStrip};

use crate::ui::TabInfo;

/// What a tab currently holds.
#[derive(Debug)]
enum TabPage {
    /// A web view in the engine.
    Live(PageId),
    /// The web view was closed to free memory; reopened on activation.
    Suspended(SuspendedPage),
}

/// Every open tab, kept in step with the engine's pages.
#[derive(Debug)]
pub(crate) struct BrowserTabs {
    strip: TabStrip<TabId>,
    ids: TabIds,
    pages: HashMap<TabId, TabPage>,
    /// Reverse lookup for engine events, which name pages.
    by_page: HashMap<PageId, TabId>,
    activity: Activity<TabId>,
    policy: SuspensionPolicy,
}

impl BrowserTabs {
    pub(crate) fn new(policy: SuspensionPolicy) -> Self {
        Self {
            strip: TabStrip::new(),
            ids: TabIds::default(),
            pages: HashMap::new(),
            by_page: HashMap::new(),
            activity: Activity::default(),
            policy,
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.strip.is_empty()
    }

    /// The leftmost tab.
    pub(crate) fn first(&self) -> Option<TabId> {
        self.strip.iter().next()
    }

    pub(crate) fn active(&self) -> Option<TabId> {
        self.strip.active()
    }

    pub(crate) fn next(&self) -> Option<TabId> {
        self.strip.next()
    }

    pub(crate) fn previous(&self) -> Option<TabId> {
        self.strip.previous()
    }

    /// The tab holding `page`, if it is live.
    pub(crate) fn tab_of(&self, page: PageId) -> Option<TabId> {
        self.by_page.get(&page).copied()
    }

    /// Opens `address` in a new tab at the end and makes it active.
    pub(crate) fn open(&mut self, engine: &mut Engine, address: WebAddress, now: Instant) {
        let page = engine.open_page(address);
        let tab = self.track(page);
        self.strip.push(tab);
        self.activate(engine, tab, now);
    }

    /// Gives a tab to a page another page opened, next to its opener, and activates it.
    pub(crate) fn adopt(
        &mut self,
        engine: &mut Engine,
        page: PageId,
        opener: PageId,
        now: Instant,
    ) {
        let tab = self.track(page);
        match self.tab_of(opener) {
            Some(opener) => self.strip.insert_opened_from(tab, opener),
            None => self.strip.push(tab),
        }
        self.activate(engine, tab, now);
    }

    /// Shows `tab`, reopening its page first if it was suspended.
    pub(crate) fn activate(&mut self, engine: &mut Engine, tab: TabId, now: Instant) {
        if !self.strip.contains(tab) {
            return;
        }
        if let Some(previous) = self.strip.active() {
            self.activity.touch(previous, now);
        }
        self.strip.activate(tab);
        self.activity.touch(tab, now);
        if let Some(page) = self.live_page(engine, tab) {
            engine.activate_page(page);
        }
    }

    /// Closes `tab` and activates its neighbor if it was active.
    pub(crate) fn close(&mut self, engine: &mut Engine, tab: TabId, now: Instant) {
        let next = self.strip.remove(tab);
        self.activity.forget(tab);
        if let Some(TabPage::Live(page)) = self.pages.remove(&tab) {
            self.by_page.remove(&page);
            engine.close_page(page);
        }
        if let Some(next) = next {
            self.activate(engine, next, now);
        }
    }

    /// Records whether the page of a tab plays media, which exempts it from suspension.
    pub(crate) fn set_playing(&mut self, page: PageId, playing: bool) {
        if let Some(tab) = self.tab_of(page) {
            self.activity.set_playing(tab, playing);
        }
    }

    /// Uses `policy` from now on; the next [`BrowserTabs::suspend_idle`]
    /// applies it.
    pub(crate) fn set_policy(&mut self, policy: SuspensionPolicy) {
        self.policy = policy;
    }

    /// Suspends the tabs the policy picks at `now`. Returns whether any was.
    pub(crate) fn suspend_idle(&mut self, engine: &mut Engine, now: Instant) -> bool {
        let live = self.live_tabs();
        let chosen = self
            .activity
            .to_suspend(self.policy, &live, self.strip.active(), now);
        let mut suspended_any = false;
        for tab in chosen {
            let Some(TabPage::Live(page)) = self.pages.get(&tab) else {
                continue;
            };
            let page = *page;
            if let Some(suspended) = engine.suspend_page(page) {
                tracing::debug!(?tab, "suspended idle tab");
                self.by_page.remove(&page);
                self.pages.insert(tab, TabPage::Suspended(suspended));
                suspended_any = true;
            }
        }
        suspended_any
    }

    /// When the next tab becomes idle enough to suspend.
    pub(crate) fn next_deadline(&self, now: Instant) -> Option<Instant> {
        let live = self.live_tabs();
        self.activity
            .next_deadline(self.policy, &live, self.strip.active(), now)
    }

    /// The tabs in order, as the UI shows them.
    pub(crate) fn infos(&self, engine: &Engine) -> Vec<TabInfo> {
        self.strip
            .iter()
            .map(|tab| {
                let state = match self.pages.get(&tab) {
                    Some(TabPage::Live(page)) => engine.page_state(*page),
                    Some(TabPage::Suspended(suspended)) => Some(suspended.state()),
                    None => None,
                };
                TabInfo {
                    tab,
                    state,
                    site: None,
                }
            })
            .collect()
    }

    fn track(&mut self, page: PageId) -> TabId {
        let tab = self.ids.next_id();
        self.pages.insert(tab, TabPage::Live(page));
        self.by_page.insert(page, tab);
        tab
    }

    /// The live page of `tab`, restoring it first if it was suspended.
    fn live_page(&mut self, engine: &mut Engine, tab: TabId) -> Option<PageId> {
        let page = match self.pages.get(&tab)? {
            TabPage::Live(page) => *page,
            TabPage::Suspended(suspended) => {
                let page = engine.restore_page(suspended);
                tracing::debug!(?tab, "restored suspended tab");
                self.pages.insert(tab, TabPage::Live(page));
                self.by_page.insert(page, tab);
                page
            }
        };
        Some(page)
    }

    fn live_tabs(&self) -> Vec<TabId> {
        self.strip
            .iter()
            .filter(|tab| matches!(self.pages.get(tab), Some(TabPage::Live(_))))
            .collect()
    }
}
