//! The ordered row of tabs and which one is active.

/// One tab and the tab that opened it, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Entry<K> {
    key: K,
    opener: Option<K>,
}

/// An ordered row of tabs with at most one active tab.
///
/// ```
/// use vb_tabs::TabStrip;
/// let mut tabs = TabStrip::new();
/// tabs.push(1);
/// tabs.push(2);
/// tabs.activate(2);
/// assert_eq!(tabs.remove(2), Some(1));
/// assert_eq!(tabs.active(), Some(1));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabStrip<K> {
    entries: Vec<Entry<K>>,
    active: Option<K>,
}

impl<K> Default for TabStrip<K> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            active: None,
        }
    }
}

impl<K: Copy + Eq> TabStrip<K> {
    /// An empty strip.
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of tabs.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether there are no tabs left.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Whether `key` is one of the tabs.
    pub fn contains(&self, key: K) -> bool {
        self.position(key).is_some()
    }

    /// The tabs from left to right.
    pub fn iter(&self) -> impl Iterator<Item = K> + '_ {
        self.entries.iter().map(|entry| entry.key)
    }

    /// The active tab, if any.
    pub fn active(&self) -> Option<K> {
        self.active
    }

    /// Adds a tab at the end, as the "new tab" button does. Duplicates are ignored.
    pub fn push(&mut self, key: K) {
        if !self.contains(key) {
            self.entries.push(Entry { key, opener: None });
        }
    }

    /// Adds a tab at `index` (0 is the leftmost), or at the end when the
    /// strip is shorter, as reopening a closed tab does. Duplicates are ignored.
    pub fn insert_at(&mut self, index: usize, key: K) {
        if !self.contains(key) {
            let index = index.min(self.len());
            self.entries.insert(index, Entry { key, opener: None });
        }
    }

    /// Where `key` is, 0 being the leftmost tab.
    pub fn index_of(&self, key: K) -> Option<usize> {
        self.position(key)
    }

    /// The tab at `index`, 0 being the leftmost.
    pub fn get(&self, index: usize) -> Option<K> {
        self.entries.get(index).map(|entry| entry.key)
    }

    /// The rightmost tab.
    pub fn last(&self) -> Option<K> {
        self.entries.last().map(|entry| entry.key)
    }

    /// Adds a tab opened from `opener` (a link or `window.open`).
    ///
    /// It goes right after the opener and after the tabs the opener already
    /// opened, so links opened in sequence keep their order. With an unknown
    /// opener it goes at the end. Duplicates are ignored.
    pub fn insert_opened_from(&mut self, key: K, opener: K) {
        if self.contains(key) {
            return;
        }
        let Some(opener_index) = self.position(opener) else {
            self.push(key);
            return;
        };
        let siblings = self.entries[opener_index + 1..]
            .iter()
            .take_while(|entry| entry.opener == Some(opener))
            .count();
        let entry = Entry {
            key,
            opener: Some(opener),
        };
        self.entries.insert(opener_index + 1 + siblings, entry);
    }

    /// Moves `key` to `index` (0 is the leftmost; past the end means last),
    /// as dragging a tab does. A moved tab no longer counts as opened from
    /// another, so later links do not land next to it. Returns `false` for
    /// unknown keys.
    pub fn move_to(&mut self, key: K, index: usize) -> bool {
        let Some(from) = self.position(key) else {
            return false;
        };
        let entry = self.entries.remove(from);
        let index = index.min(self.len());
        self.entries.insert(
            index,
            Entry {
                opener: None,
                ..entry
            },
        );
        true
    }

    /// Makes `key` the active tab. Returns `false` for unknown keys.
    pub fn activate(&mut self, key: K) -> bool {
        let known = self.contains(key);
        if known {
            self.active = Some(key);
        }
        known
    }

    /// Removes `key` and returns the tab that should become active, if the
    /// removed tab was the active one: its right neighbor, else its left one.
    /// The strip already has that tab marked active.
    pub fn remove(&mut self, key: K) -> Option<K> {
        let index = self.position(key)?;
        self.entries.remove(index);
        for entry in &mut self.entries {
            if entry.opener == Some(key) {
                entry.opener = None;
            }
        }
        if self.active != Some(key) {
            return None;
        }
        let next = self
            .entries
            .get(index)
            .or_else(|| index.checked_sub(1).and_then(|left| self.entries.get(left)))
            .map(|entry| entry.key);
        self.active = next;
        next
    }

    /// The tab after the active one, wrapping around (Ctrl+Tab).
    pub fn next(&self) -> Option<K> {
        self.neighbor(1)
    }

    /// The tab before the active one, wrapping around (Ctrl+Shift+Tab).
    pub fn previous(&self) -> Option<K> {
        self.neighbor(self.len().checked_sub(1)?)
    }

    fn neighbor(&self, step: usize) -> Option<K> {
        let index = self.position(self.active?)?;
        let target = (index + step) % self.len();
        Some(self.entries[target].key)
    }

    fn position(&self, key: K) -> Option<usize> {
        self.entries.iter().position(|entry| entry.key == key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strip(keys: &[u32]) -> TabStrip<u32> {
        let mut tabs = TabStrip::new();
        for &key in keys {
            tabs.push(key);
        }
        tabs
    }

    fn order(tabs: &TabStrip<u32>) -> Vec<u32> {
        tabs.iter().collect()
    }

    #[test]
    fn empty_strip_has_nothing_active() {
        let tabs = TabStrip::<u32>::new();
        assert!(tabs.is_empty());
        assert_eq!(tabs.active(), None);
        assert_eq!(tabs.next(), None);
        assert_eq!(tabs.previous(), None);
    }

    #[test]
    fn push_appends_and_ignores_duplicates() {
        let mut tabs = strip(&[1, 2]);
        tabs.push(1);
        assert_eq!(order(&tabs), [1, 2]);
    }

    #[test]
    fn activate_rejects_unknown_tabs() {
        let mut tabs = strip(&[1]);
        assert!(tabs.activate(1));
        assert!(!tabs.activate(9));
        assert_eq!(tabs.active(), Some(1));
    }

    #[test]
    fn opened_tabs_go_after_opener_in_sequence() {
        let mut tabs = strip(&[1, 2, 3]);
        tabs.insert_opened_from(10, 1);
        tabs.insert_opened_from(11, 1);
        tabs.insert_opened_from(12, 1);
        assert_eq!(order(&tabs), [1, 10, 11, 12, 2, 3]);
    }

    #[test]
    fn tab_opened_from_a_child_goes_after_the_child() {
        let mut tabs = strip(&[1, 2]);
        tabs.insert_opened_from(10, 1);
        tabs.insert_opened_from(20, 10);
        assert_eq!(order(&tabs), [1, 10, 20, 2]);
    }

    #[test]
    fn unknown_opener_appends() {
        let mut tabs = strip(&[1]);
        tabs.insert_opened_from(5, 99);
        assert_eq!(order(&tabs), [1, 5]);
    }

    #[test]
    fn removing_active_prefers_right_neighbor() {
        let mut tabs = strip(&[1, 2, 3]);
        tabs.activate(2);
        assert_eq!(tabs.remove(2), Some(3));
        assert_eq!(tabs.active(), Some(3));
    }

    #[test]
    fn removing_last_active_falls_back_left() {
        let mut tabs = strip(&[1, 2, 3]);
        tabs.activate(3);
        assert_eq!(tabs.remove(3), Some(2));
        assert_eq!(tabs.active(), Some(2));
    }

    #[test]
    fn removing_inactive_keeps_active() {
        let mut tabs = strip(&[1, 2, 3]);
        tabs.activate(1);
        assert_eq!(tabs.remove(3), None);
        assert_eq!(tabs.active(), Some(1));
        assert_eq!(order(&tabs), [1, 2]);
    }

    #[test]
    fn removing_the_only_tab_empties_the_strip() {
        let mut tabs = strip(&[1]);
        tabs.activate(1);
        assert_eq!(tabs.remove(1), None);
        assert!(tabs.is_empty());
        assert_eq!(tabs.active(), None);
    }

    #[test]
    fn removing_unknown_tab_changes_nothing() {
        let mut tabs = strip(&[1, 2]);
        tabs.activate(2);
        assert_eq!(tabs.remove(9), None);
        assert_eq!(order(&tabs), [1, 2]);
        assert_eq!(tabs.active(), Some(2));
    }

    #[test]
    fn closing_opener_forgets_the_relationship() {
        let mut tabs = strip(&[1, 2]);
        tabs.insert_opened_from(10, 1);
        tabs.remove(1);
        // A new tab from 2 must not be grouped with 10, whose opener is gone.
        tabs.insert_opened_from(20, 2);
        assert_eq!(order(&tabs), [10, 2, 20]);
    }

    #[test]
    fn next_and_previous_wrap_around() {
        let mut tabs = strip(&[1, 2, 3]);
        tabs.activate(3);
        assert_eq!(tabs.next(), Some(1));
        assert_eq!(tabs.previous(), Some(2));
        tabs.activate(1);
        assert_eq!(tabs.previous(), Some(3));
    }

    #[test]
    fn single_tab_cycles_to_itself() {
        let mut tabs = strip(&[7]);
        tabs.activate(7);
        assert_eq!(tabs.next(), Some(7));
        assert_eq!(tabs.previous(), Some(7));
    }

    #[test]
    fn cycling_without_active_tab_does_nothing() {
        let tabs = strip(&[1, 2]);
        assert_eq!(tabs.next(), None);
    }

    #[test]
    fn tabs_go_back_where_they_were() {
        let mut tabs = TabStrip::new();
        tabs.push(1);
        tabs.push(2);
        tabs.insert_at(1, 3);
        assert_eq!(tabs.iter().collect::<Vec<_>>(), [1, 3, 2]);
        tabs.insert_at(99, 4);
        tabs.insert_at(0, 2);
        assert_eq!(tabs.iter().collect::<Vec<_>>(), [1, 3, 2, 4]);
        assert_eq!(tabs.index_of(2), Some(2));
        assert_eq!(tabs.index_of(9), None);
    }

    #[test]
    fn tabs_are_found_by_position() {
        let mut tabs = TabStrip::new();
        assert_eq!(tabs.last(), None);
        tabs.push(1);
        tabs.push(2);
        assert_eq!(tabs.get(0), Some(1));
        assert_eq!(tabs.get(2), None);
        assert_eq!(tabs.last(), Some(2));
    }

    #[test]
    fn moving_a_tab_reorders_the_strip() {
        let mut tabs = strip(&[1, 2, 3, 4]);
        assert!(tabs.move_to(1, 2));
        assert_eq!(tabs.iter().collect::<Vec<_>>(), [2, 3, 1, 4]);
        assert!(tabs.move_to(4, 0));
        assert_eq!(tabs.iter().collect::<Vec<_>>(), [4, 2, 3, 1]);
        assert!(tabs.move_to(2, 99));
        assert_eq!(tabs.iter().collect::<Vec<_>>(), [4, 3, 1, 2]);
        assert!(!tabs.move_to(9, 0));
    }

    #[test]
    fn a_moved_tab_is_no_longer_grouped_with_its_opener() {
        let mut tabs = strip(&[1]);
        tabs.insert_opened_from(2, 1);
        tabs.move_to(2, 1);
        tabs.insert_opened_from(3, 1);
        assert_eq!(tabs.iter().collect::<Vec<_>>(), [1, 3, 2]);
    }
}
