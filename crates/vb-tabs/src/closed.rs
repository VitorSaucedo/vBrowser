//! Recently closed tabs, to reopen them (Ctrl+Shift+T).

use std::collections::VecDeque;

/// A closed tab: what is needed to open it again, and where it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosedTab<A> {
    /// What to open again, such as the page's address.
    pub page: A,
    /// Its position in the strip when it was closed, 0 being the leftmost.
    pub index: usize,
}

/// The most recently closed tabs, newest last, holding at most a fixed
/// number: the oldest is forgotten first.
///
/// ```
/// use vb_tabs::{ClosedTab, ClosedTabs};
/// let mut closed = ClosedTabs::new(2);
/// for page in ["a", "b", "c"] {
///     closed.push(ClosedTab { page, index: 0 });
/// }
/// assert_eq!(closed.pop().map(|tab| tab.page), Some("c"));
/// assert_eq!(closed.pop().map(|tab| tab.page), Some("b"));
/// assert_eq!(closed.pop(), None);
/// ```
#[derive(Debug, Clone)]
pub struct ClosedTabs<A> {
    tabs: VecDeque<ClosedTab<A>>,
    capacity: usize,
}

impl<A> ClosedTabs<A> {
    /// An empty list that keeps up to `capacity` tabs.
    pub fn new(capacity: usize) -> Self {
        Self {
            tabs: VecDeque::with_capacity(capacity),
            capacity,
        }
    }

    /// Remembers a tab just closed, forgetting the oldest one if full.
    pub fn push(&mut self, tab: ClosedTab<A>) {
        if self.capacity == 0 {
            return;
        }
        if self.tabs.len() == self.capacity {
            self.tabs.pop_front();
        }
        self.tabs.push_back(tab);
    }

    /// Takes the most recently closed tab.
    pub fn pop(&mut self) -> Option<ClosedTab<A>> {
        self.tabs.pop_back()
    }

    /// Number of tabs remembered.
    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    /// Whether no tab is remembered.
    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(page: u32) -> ClosedTab<u32> {
        ClosedTab { page, index: 0 }
    }

    #[test]
    fn the_newest_comes_back_first() {
        let mut closed = ClosedTabs::new(10);
        closed.push(tab(1));
        closed.push(ClosedTab { page: 2, index: 3 });
        assert_eq!(closed.pop(), Some(ClosedTab { page: 2, index: 3 }));
        assert_eq!(closed.pop(), Some(tab(1)));
        assert!(closed.is_empty());
    }

    #[test]
    fn the_oldest_is_forgotten_when_full() {
        let mut closed = ClosedTabs::new(3);
        for page in 1..=5 {
            closed.push(tab(page));
        }
        assert_eq!(closed.len(), 3);
        let pages: Vec<_> = std::iter::from_fn(|| closed.pop())
            .map(|t| t.page)
            .collect();
        assert_eq!(pages, [5, 4, 3]);
    }

    #[test]
    fn zero_capacity_remembers_nothing() {
        let mut closed = ClosedTabs::new(0);
        closed.push(tab(1));
        assert_eq!(closed.pop(), None);
    }
}
