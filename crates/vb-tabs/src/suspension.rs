//! Which idle tabs to suspend (close their page, keep the tab) to save memory.
//!
//! Pure policy: the caller passes the current time, so every rule is tested
//! without waiting.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::time::{Duration, Instant};

/// When live tabs get suspended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SuspensionPolicy {
    /// An inactive tab unused for this long is suspended.
    pub idle_after: Duration,
    /// Most live (not suspended) tabs; past it the least recently used go first.
    pub max_live: usize,
}

impl SuspensionPolicy {
    /// Defaults sized for 4 GB machines: 20 minutes, 6 live tabs.
    pub const DEFAULT: Self = Self {
        idle_after: Duration::from_secs(20 * 60),
        max_live: 6,
    };
}

impl Default for SuspensionPolicy {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// When each tab was last used and which tabs play media.
#[derive(Debug, Clone)]
pub struct Activity<K> {
    last_used: HashMap<K, Instant>,
    playing: HashSet<K>,
}

impl<K> Default for Activity<K> {
    fn default() -> Self {
        Self {
            last_used: HashMap::new(),
            playing: HashSet::new(),
        }
    }
}

impl<K: Copy + Eq + Hash> Activity<K> {
    /// Records that `key` was in use at `now` (opened, activated or left).
    pub fn touch(&mut self, key: K, now: Instant) {
        self.last_used.insert(key, now);
    }

    /// Marks whether `key` plays media; playing tabs are never suspended.
    pub fn set_playing(&mut self, key: K, playing: bool) {
        if playing {
            self.playing.insert(key);
        } else {
            self.playing.remove(&key);
        }
    }

    /// Whether `key` plays media now.
    pub fn is_playing(&self, key: K) -> bool {
        self.playing.contains(&key)
    }

    /// Forgets a closed tab.
    pub fn forget(&mut self, key: K) {
        self.last_used.remove(&key);
        self.playing.remove(&key);
    }

    /// The live tabs to suspend at `now`, least recently used first: every
    /// candidate idle for `policy.idle_after`, then more until at most
    /// `policy.max_live` remain live. The active tab and tabs playing media are
    /// never candidates; a tab with no recorded use counts as used just now.
    pub fn to_suspend(
        &self,
        policy: SuspensionPolicy,
        live: &[K],
        active: Option<K>,
        now: Instant,
    ) -> Vec<K> {
        let mut candidates = self.candidates(live, active, now);
        candidates.sort_by_key(|&(_, last_used)| last_used);
        let over_limit = live.len().saturating_sub(policy.max_live);
        candidates
            .into_iter()
            .enumerate()
            .filter(|&(rank, (_, last_used))| {
                rank < over_limit || now.saturating_duration_since(last_used) >= policy.idle_after
            })
            .map(|(_, (key, _))| key)
            .collect()
    }

    /// When the next tab becomes idle enough to suspend, so the caller can
    /// sleep until then. `None` when no live tab could ever be suspended.
    pub fn next_deadline(
        &self,
        policy: SuspensionPolicy,
        live: &[K],
        active: Option<K>,
        now: Instant,
    ) -> Option<Instant> {
        self.candidates(live, active, now)
            .into_iter()
            .filter_map(|(_, last_used)| last_used.checked_add(policy.idle_after))
            .min()
    }

    fn candidates(&self, live: &[K], active: Option<K>, now: Instant) -> Vec<(K, Instant)> {
        live.iter()
            .copied()
            .filter(|&key| Some(key) != active && !self.playing.contains(&key))
            .map(|key| (key, self.last_used.get(&key).copied().unwrap_or(now)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: Duration = Duration::from_secs(60);

    fn policy(max_live: usize) -> SuspensionPolicy {
        SuspensionPolicy {
            idle_after: 20 * MINUTE,
            max_live,
        }
    }

    /// Tabs 0..ages.len(), each last used `ages[i]` minutes before `now`.
    fn activity(ages: &[u32], now: Instant) -> Activity<u32> {
        let mut activity = Activity::default();
        for (key, &age) in (0..).zip(ages) {
            activity.touch(key, now - MINUTE * age);
        }
        activity
    }

    fn live(count: u32) -> Vec<u32> {
        (0..count).collect()
    }

    #[test]
    fn default_policy_is_twenty_minutes_and_six_tabs() {
        assert_eq!(SuspensionPolicy::default().idle_after, 20 * MINUTE);
        assert_eq!(SuspensionPolicy::default().max_live, 6);
    }

    #[test]
    fn recently_used_tabs_stay_live() {
        let now = Instant::now() + 60 * MINUTE;
        let activity = activity(&[0, 5, 19], now);
        assert!(
            activity
                .to_suspend(policy(6), &live(3), Some(0), now)
                .is_empty()
        );
    }

    #[test]
    fn idle_tabs_are_suspended_oldest_first() {
        let now = Instant::now() + 60 * MINUTE;
        let activity = activity(&[0, 20, 45, 3], now);
        assert_eq!(
            activity.to_suspend(policy(6), &live(4), Some(0), now),
            [2, 1]
        );
    }

    #[test]
    fn active_tab_is_never_suspended() {
        let now = Instant::now() + 60 * MINUTE;
        let activity = activity(&[50, 0], now);
        assert_eq!(
            activity.to_suspend(policy(6), &live(2), Some(0), now),
            [1u32; 0]
        );
    }

    #[test]
    fn playing_tabs_are_never_suspended() {
        let now = Instant::now() + 60 * MINUTE;
        let mut activity = activity(&[0, 50, 50], now);
        activity.set_playing(1, true);
        assert_eq!(activity.to_suspend(policy(6), &live(3), Some(0), now), [2]);
        activity.set_playing(1, false);
        assert_eq!(
            activity.to_suspend(policy(6), &live(3), Some(0), now),
            [1, 2]
        );
    }

    #[test]
    fn too_many_live_tabs_suspend_the_least_recently_used() {
        let now = Instant::now() + 60 * MINUTE;
        // Eight live tabs, none idle: two must go to get back to six.
        let activity = activity(&[0, 1, 7, 2, 9, 3, 4, 5], now);
        assert_eq!(
            activity.to_suspend(policy(6), &live(8), Some(0), now),
            [4, 2]
        );
    }

    #[test]
    fn limit_counts_exempt_tabs_but_cannot_suspend_them() {
        let now = Instant::now() + 60 * MINUTE;
        let mut activity = activity(&[0, 9, 1], now);
        activity.set_playing(1, true);
        // Limit 1 with three live tabs: only tab 2 can go.
        assert_eq!(activity.to_suspend(policy(1), &live(3), Some(0), now), [2]);
    }

    #[test]
    fn untracked_tabs_count_as_just_used() {
        let now = Instant::now() + 60 * MINUTE;
        let activity = Activity::default();
        assert!(
            activity
                .to_suspend(policy(6), &[7, 8], Some(7), now)
                .is_empty()
        );
    }

    #[test]
    fn next_deadline_is_the_earliest_idle_time() {
        let now = Instant::now() + 60 * MINUTE;
        let activity = activity(&[0, 5, 15], now);
        let deadline = activity.next_deadline(policy(6), &live(3), Some(0), now);
        assert_eq!(deadline, Some(now + 5 * MINUTE));
    }

    #[test]
    fn no_deadline_without_candidates() {
        let now = Instant::now() + 60 * MINUTE;
        let mut activity = activity(&[0, 5], now);
        activity.set_playing(1, true);
        assert_eq!(
            activity.next_deadline(policy(6), &live(2), Some(0), now),
            None
        );
    }

    #[test]
    fn forgotten_tabs_lose_their_state() {
        let now = Instant::now() + 60 * MINUTE;
        let mut activity = activity(&[0, 50], now);
        activity.set_playing(1, true);
        activity.forget(1);
        // Untracked again: counts as just used, and no longer playing.
        assert!(
            activity
                .to_suspend(policy(6), &live(2), Some(0), now)
                .is_empty()
        );
        assert!(
            activity
                .next_deadline(policy(6), &live(2), Some(0), now)
                .is_some()
        );
    }

    #[test]
    fn playing_is_reported_until_it_stops_or_the_tab_closes() {
        let mut activity = Activity::default();
        activity.set_playing(1, true);
        assert!(activity.is_playing(1));
        activity.set_playing(1, false);
        assert!(!activity.is_playing(1));
        activity.set_playing(2, true);
        activity.forget(2);
        assert!(!activity.is_playing(2));
    }
}
