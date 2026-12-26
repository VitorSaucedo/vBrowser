//! The browser's tabs: their order, the page each one holds, and suspending
//! idle tabs to save memory (ADR 0006).

use std::collections::HashMap;
use std::time::Instant;

use vb_engine::{Engine, Opening, PageId, PageState, SuspendedPage, WebAddress};
use vb_tabs::{Activity, ClosedTab, ClosedTabs, SuspensionPolicy, TabId, TabIds, TabStrip};

use crate::pages;
use crate::ui::TabInfo;

mod menu;
mod session;

/// How many closed tabs Ctrl+Shift+T can bring back.
const CLOSED_KEPT: usize = 10;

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
    /// Recently closed tabs, for this session only.
    closed: ClosedTabs<WebAddress>,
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
            closed: ClosedTabs::new(CLOSED_KEPT),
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

    /// The tab at `index`, 0 being the leftmost.
    pub(crate) fn nth(&self, index: usize) -> Option<TabId> {
        self.strip.get(index)
    }

    /// The rightmost tab.
    pub(crate) fn last(&self) -> Option<TabId> {
        self.strip.last()
    }

    /// The pages of the tabs that are not suspended.
    pub(crate) fn live_pages(&self) -> impl Iterator<Item = PageId> + '_ {
        self.by_page.keys().copied()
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

    /// Gives a tab to a page another page opened, next to its opener. It
    /// becomes the active tab unless it was opened in the background (a
    /// middle click or Ctrl+click on a link).
    pub(crate) fn adopt(
        &mut self,
        engine: &mut Engine,
        page: PageId,
        opener: PageId,
        opening: Opening,
        now: Instant,
    ) {
        let tab = self.track(page);
        match self.tab_of(opener) {
            Some(opener) => self.strip.insert_opened_from(tab, opener),
            None => self.strip.push(tab),
        }
        match opening {
            Opening::Front => self.activate(engine, tab, now),
            // Idle from now on, as if it had just been left.
            Opening::Background => self.activity.touch(tab, now),
        }
    }

    /// Whether `tab` is still open.
    pub(crate) fn contains(&self, tab: TabId) -> bool {
        self.strip.contains(tab)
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

    /// Opens the most recently closed tab again where it was, and activates
    /// it. Its history (back and forward) is not restored. Returns `false`
    /// when there is none.
    pub(crate) fn reopen_closed(&mut self, engine: &mut Engine, now: Instant) -> bool {
        let Some(ClosedTab {
            page: address,
            index,
        }) = self.closed.pop()
        else {
            return false;
        };
        let page = engine.open_page(address);
        let tab = self.track(page);
        self.strip.insert_at(index, tab);
        self.activate(engine, tab, now);
        true
    }

    /// Closes `tab` and activates its neighbor if it was active.
    pub(crate) fn close(&mut self, engine: &mut Engine, tab: TabId, now: Instant) {
        if let Some(index) = self.strip.index_of(tab)
            && let Some(address) = self.address(engine, tab)
        {
            self.closed.push(ClosedTab {
                page: address,
                index,
            });
        }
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
            if self.suspend_one(engine, tab) {
                tracing::debug!(?tab, "suspended idle tab");
                suspended_any = true;
            }
        }
        suspended_any
    }

    /// Suspends one live tab; returns `false` if already suspended or unable
    /// to suspend (active tab or no address yet).
    pub(super) fn suspend_one(&mut self, engine: &mut Engine, tab: TabId) -> bool {
        let Some(TabPage::Live(page)) = self.pages.get(&tab) else {
            return false;
        };
        let page = *page;
        let Some(suspended) = engine.suspend_page(page) else {
            return false;
        };
        self.by_page.remove(&page);
        self.pages.insert(tab, TabPage::Suspended(suspended));
        true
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
            .map(|tab| TabInfo {
                tab,
                state: self.state(engine, tab),
                site: None,
                zoom: None,
                popups: None,
                favicon: None,
                bookmarked: None,
                playing: self.activity.is_playing(tab),
                suspended: matches!(self.pages.get(&tab), Some(TabPage::Suspended(_))),
                pinned: self.strip.is_pinned(tab),
            })
            .collect()
    }

    /// The address to reopen `tab` at, unless it shows nothing worth
    /// reopening (an empty new tab page).
    fn address(&self, engine: &Engine, tab: TabId) -> Option<WebAddress> {
        let state = self.state(engine, tab)?;
        let url = state.url.as_deref().filter(|url| !pages::is_new_tab(url))?;
        WebAddress::parse(url).ok()
    }

    fn state(&self, engine: &Engine, tab: TabId) -> Option<PageState> {
        match self.pages.get(&tab)? {
            TabPage::Live(page) => engine.page_state(*page),
            TabPage::Suspended(suspended) => Some(suspended.state()),
        }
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
