//! Stable tab identity, independent of the page a tab currently holds.

/// Identifies one tab for as long as it is open, even when its page is
/// suspended and later recreated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TabId(u64);

/// Hands out unique [`TabId`]s.
///
/// ```
/// use vb_tabs::TabIds;
/// let mut ids = TabIds::default();
/// assert_ne!(ids.next_id(), ids.next_id());
/// ```
#[derive(Debug, Default)]
pub struct TabIds {
    next: u64,
}

impl TabIds {
    /// A tab id never returned before by this allocator.
    pub fn next_id(&mut self) -> TabId {
        let id = TabId(self.next);
        // A u64 counter cannot realistically wrap in one session.
        self.next = self.next.wrapping_add(1);
        id
    }
}
