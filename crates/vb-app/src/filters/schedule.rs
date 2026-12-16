//! The lists kept in the profile, as the UI thread tracks them: which copy
//! of each list is usable, when each is due for a check, what a round should
//! do and what its outcome changes. No threads or files here.

use std::path::Path;
use std::time::Duration;

use vb_shield::{FilterList, ListFacts, ListVersion, bundled_facts};
use vb_storage::{StoredList, Timestamp};

use super::round::{ListOutcome, ListPlan, RoundPlan, Validators};

/// How long to wait before asking again for a list whose update failed.
pub(crate) const RETRY_AFTER: Duration = Duration::from_secs(60 * 60);

/// How the last check of a list in this session went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LastCheck {
    /// A newer version was accepted.
    Updated,
    /// The copy in use is current.
    Unchanged,
    /// The list could not be updated.
    Failed,
}

/// Where the engine in use comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    /// The lists bundled in the binary.
    Bundled,
    /// The lists downloaded into the profile.
    Downloaded,
}

/// Per list: the stored copy, when it is due and how its last check went.
#[derive(Debug)]
pub(crate) struct Lists {
    records: [Option<StoredList>; 3],
    /// When each list should be checked: right away when there is no usable
    /// stored copy.
    due: [Timestamp; 3],
    last: [Option<LastCheck>; 3],
}

impl Default for Lists {
    /// Nothing stored: every list is due at once.
    fn default() -> Self {
        Self {
            records: Default::default(),
            due: [Timestamp(0); 3],
            last: [None; 3],
        }
    }
}

fn index(list: FilterList) -> usize {
    match list {
        FilterList::Ads => 0,
        FilterList::Trackers => 1,
        FilterList::PortugueseAds => 2,
    }
}

fn millis(duration: Duration) -> i64 {
    i64::try_from(duration.as_millis()).unwrap_or(i64::MAX)
}

/// The facts of a stored copy, when it can be used: a valid version, not
/// older than the bundled copy (which a newer browser may have brought).
fn usable_facts(list: FilterList, record: &StoredList) -> Option<ListFacts> {
    let version = ListVersion::new(record.version)?;
    let facts = ListFacts {
        version,
        rules: record.rules,
    };
    (version >= bundled_facts(list).version).then_some(facts)
}

fn due_after_check(record: &StoredList) -> Timestamp {
    let expires = millis(Duration::from_secs(u64::from(record.expires_secs)));
    Timestamp(record.checked_at.0.saturating_add(expires))
}

impl Lists {
    /// The lists recorded in the profile; records of unknown lists are ignored.
    pub(crate) fn new(stored: Vec<StoredList>) -> Self {
        let mut lists = Self::default();
        for record in stored {
            let Some(list) = FilterList::from_id(&record.list) else {
                continue;
            };
            lists.set_record(list, record);
        }
        lists
    }

    fn set_record(&mut self, list: FilterList, record: StoredList) {
        let at = index(list);
        self.due[at] = match usable_facts(list, &record) {
            Some(_) => due_after_check(&record),
            None => Timestamp(0),
        };
        self.records[at] = Some(record);
    }

    fn usable(&self, list: FilterList) -> Option<(&StoredList, ListFacts)> {
        let record = self.records[index(list)].as_ref()?;
        Some((record, usable_facts(list, record)?))
    }

    /// Whether every list has a usable stored copy, so the stored engine can
    /// be used (or built again).
    pub(crate) fn all_usable(&self) -> bool {
        FilterList::ALL
            .into_iter()
            .all(|list| self.usable(list).is_some())
    }

    /// The version and size of `list` in the engine from `source`.
    pub(crate) fn in_effect(&self, list: FilterList, source: Source) -> ListFacts {
        match (source, self.usable(list)) {
            (Source::Downloaded, Some((_, facts))) => facts,
            _ => bundled_facts(list),
        }
    }

    /// When `list` was last checked successfully, if it ever was.
    pub(crate) fn checked_at(&self, list: FilterList) -> Option<Timestamp> {
        self.records[index(list)]
            .as_ref()
            .map(|record| record.checked_at)
    }

    /// How the last check of `list` went in this session.
    pub(crate) fn last(&self, list: FilterList) -> Option<LastCheck> {
        self.last[index(list)]
    }

    /// When the first list is due.
    pub(crate) fn earliest_due(&self) -> Timestamp {
        self.due.iter().copied().min().unwrap_or(Timestamp(0))
    }

    /// The round to run at `now`: every list when `forced`, else those due
    /// (none when `fetch_due` is off). `build` asks for the engine to be
    /// built even if nothing changes. `None` when there is nothing to do.
    pub(crate) fn plan(
        &self,
        dir: &Path,
        now: Timestamp,
        forced: bool,
        fetch_due: bool,
        build: bool,
    ) -> Option<RoundPlan> {
        let lists: Vec<ListPlan> = FilterList::ALL
            .into_iter()
            .map(|list| {
                let usable = self.usable(list);
                let due = self.due[index(list)] <= now;
                ListPlan {
                    list,
                    current: usable.map_or_else(|| bundled_facts(list), |(_, facts)| facts),
                    validators: usable.map(|(record, _)| Validators {
                        etag: record.etag.clone(),
                        last_modified: record.last_modified.clone(),
                    }),
                    stored: usable.is_some(),
                    fetch: forced || (fetch_due && due),
                }
            })
            .collect();
        let build = build && self.all_usable();
        (build || lists.iter().any(|list| list.fetch)).then(|| RoundPlan {
            dir: dir.to_owned(),
            lists,
            build,
        })
    }

    /// Applies what a round found at `now`, and returns the records to save.
    pub(crate) fn apply(
        &mut self,
        outcomes: &[(FilterList, ListOutcome)],
        now: Timestamp,
    ) -> Vec<StoredList> {
        let mut changed = Vec::new();
        for (list, outcome) in outcomes {
            let at = index(*list);
            match outcome {
                ListOutcome::NotAsked => continue,
                ListOutcome::Kept(kept) => {
                    let record = StoredList {
                        list: list.id().to_owned(),
                        version: kept.version.get(),
                        rules: kept.rules,
                        sha256: kept.sha256.clone(),
                        etag: kept.validators.etag.clone(),
                        last_modified: kept.validators.last_modified.clone(),
                        expires_secs: u32::try_from(kept.expires.as_secs()).unwrap_or(u32::MAX),
                        downloaded_at: now,
                        checked_at: now,
                    };
                    self.set_record(*list, record.clone());
                    changed.push(record);
                    self.last[at] = Some(if kept.newer {
                        LastCheck::Updated
                    } else {
                        LastCheck::Unchanged
                    });
                }
                ListOutcome::Unchanged(validators) => {
                    if let Some(mut record) = self.records[at].clone() {
                        record.checked_at = now;
                        if let Some(validators) = validators {
                            record.etag.clone_from(&validators.etag);
                            record.last_modified.clone_from(&validators.last_modified);
                        }
                        self.set_record(*list, record.clone());
                        changed.push(record);
                    }
                    self.last[at] = Some(LastCheck::Unchanged);
                }
                ListOutcome::Failed(_) => {
                    self.due[at] = Timestamp(now.0.saturating_add(millis(RETRY_AFTER)));
                    self.last[at] = Some(LastCheck::Failed);
                }
            }
        }
        changed
    }

    /// Forgets every stored copy, whose files were lost: each list is due
    /// at once and downloaded in full.
    pub(crate) fn forget(&mut self) {
        self.records = Default::default();
        self.due = [Timestamp(0); 3];
    }
}

#[cfg(test)]
#[path = "schedule_tests.rs"]
mod tests;
