//! Find in page (Ctrl+F): what is being searched for, in which page, and how
//! the last search went. The engine does the searching (`Engine::find`);
//! this decides which search to ask for and which answers still count.

use vb_engine::{FindMatches, FindRequest, FindTarget};

/// A search to ask the engine for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FindCall<P> {
    pub(crate) page: P,
    pub(crate) query: String,
    pub(crate) target: FindTarget,
    pub(crate) request: FindRequest,
}

/// A search to undo: the selection it left in `page`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StopCall<P> {
    pub(crate) page: P,
    pub(crate) query: String,
}

/// What the find bar shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FindStatus {
    /// Nothing typed yet.
    Empty,
    /// Waiting for the page to answer.
    Searching,
    /// The page answered.
    Done(FindMatches),
    /// The page could not be searched.
    Failed,
}

/// The find bar's state. It belongs to one page (a `PageId`; any id in
/// tests); switching tabs closes it.
#[derive(Debug)]
pub(crate) struct Finder<P> {
    /// The page searched while the bar is open.
    page: Option<P>,
    /// The text searched for; kept when the bar closes, to search it again.
    query: String,
    /// The last answer for `query`.
    matches: Option<FindMatches>,
    /// The search still waiting for an answer; older answers are dropped.
    waiting: Option<FindRequest>,
    /// The last search could not be run.
    failed: bool,
    last_request: u64,
}

impl<P> Default for Finder<P> {
    fn default() -> Self {
        Self {
            page: None,
            query: String::new(),
            matches: None,
            waiting: None,
            failed: false,
            last_request: 0,
        }
    }
}

impl<P: Copy + PartialEq> Finder<P> {
    /// Whether the bar is open.
    pub(crate) fn is_open(&self) -> bool {
        self.page.is_some()
    }

    /// What the bar shows.
    pub(crate) fn status(&self) -> FindStatus {
        if self.query.trim().is_empty() {
            FindStatus::Empty
        } else if self.waiting.is_some() && self.matches.is_none() {
            FindStatus::Searching
        } else if let Some(matches) = self.matches {
            FindStatus::Done(matches)
        } else if self.failed {
            FindStatus::Failed
        } else {
            FindStatus::Searching
        }
    }

    /// Opens the bar on `page`, searching the last text again.
    pub(crate) fn open(&mut self, page: P) -> Option<FindCall<P>> {
        if self.page == Some(page) {
            return None;
        }
        self.page = Some(page);
        self.matches = None;
        self.search(FindTarget::FromView)
    }

    /// Closes the bar; returns the selection to clear.
    pub(crate) fn close(&mut self) -> Option<StopCall<P>> {
        let page = self.page.take()?;
        self.waiting = None;
        self.matches = None;
        (!self.query.trim().is_empty()).then(|| StopCall {
            page,
            query: self.query.clone(),
        })
    }

    /// The text changed: searches it from the current view.
    pub(crate) fn typed(&mut self, query: &str) -> Option<FindCall<P>> {
        if query == self.query {
            return None;
        }
        query.clone_into(&mut self.query);
        self.matches = None;
        self.search(FindTarget::FromView)
    }

    /// Moves to the next match, or the previous one; the first search for
    /// the text if it has no answer yet.
    pub(crate) fn step(&mut self, forward: bool) -> Option<FindCall<P>> {
        let target = match self.matches {
            Some(matches) if matches.total > 0 => {
                let current = i64::try_from(matches.current).unwrap_or(0);
                FindTarget::At(if forward { current + 1 } else { current - 1 })
            }
            _ => FindTarget::FromView,
        };
        self.search(target)
    }

    /// Takes the engine's answer to `request`; answers to older requests,
    /// or for another page, are dropped. Returns whether it was taken.
    pub(crate) fn answer(
        &mut self,
        page: P,
        request: FindRequest,
        matches: Option<FindMatches>,
    ) -> bool {
        if self.page != Some(page) || self.waiting != Some(request) {
            return false;
        }
        self.waiting = None;
        self.failed = matches.is_none();
        self.matches = matches;
        true
    }

    /// The active page is now `active`: the bar closes if it was open on
    /// another page.
    pub(crate) fn follow_active(&mut self, active: Option<P>) -> Option<StopCall<P>> {
        match self.page {
            Some(page) if Some(page) != active => self.close(),
            _ => None,
        }
    }

    /// `page` moved to another document, whose matches are unknown.
    pub(crate) fn address_changed(&mut self, page: P) {
        if self.page == Some(page) {
            self.matches = None;
            self.waiting = None;
            self.failed = false;
        }
    }

    /// `page` finished loading: searches it again if its matches are unknown.
    pub(crate) fn page_loaded(&mut self, page: P) -> Option<FindCall<P>> {
        let unknown = self.matches.is_none() && self.waiting.is_none();
        if self.page == Some(page) && unknown {
            self.search(FindTarget::FromView)
        } else {
            None
        }
    }

    fn search(&mut self, target: FindTarget) -> Option<FindCall<P>> {
        let page = self.page?;
        if self.query.trim().is_empty() {
            self.waiting = None;
            self.matches = None;
            return None;
        }
        self.last_request += 1;
        let request = FindRequest(self.last_request);
        self.waiting = Some(request);
        self.failed = false;
        Some(FindCall {
            page,
            query: self.query.clone(),
            target,
            request,
        })
    }
}

#[cfg(test)]
#[path = "find_tests.rs"]
mod tests;
