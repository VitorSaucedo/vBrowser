use vb_shield::{ListError, bundled_expires};

use super::super::round::{Failure, FetchError, KeptList};
use super::*;

const DAY_MS: i64 = 24 * 60 * 60 * 1000;
const NOW: Timestamp = Timestamp(1_800_000_000_000);

/// A stored copy of `list` one day newer than the bundled one, checked at
/// `checked_at` and current for four days.
fn stored(list: FilterList, checked_at: Timestamp) -> StoredList {
    StoredList {
        list: list.id().to_owned(),
        version: newer_version(list).get(),
        rules: bundled_facts(list).rules,
        sha256: "00".repeat(32),
        etag: Some(format!("\"{}\"", list.id())),
        last_modified: None,
        expires_secs: 4 * 24 * 3600,
        downloaded_at: checked_at,
        checked_at,
    }
}

/// A version after the bundled one (its day plus one, kept valid).
fn newer_version(list: FilterList) -> ListVersion {
    let bundled = bundled_facts(list).version.get();
    ListVersion::new(bundled + 1).unwrap_or_else(|| ListVersion::new(bundled + 100).unwrap())
}

fn all_stored(checked_at: Timestamp) -> Lists {
    Lists::new(
        FilterList::ALL
            .into_iter()
            .map(|list| stored(list, checked_at))
            .collect(),
    )
}

fn fetched(plan: &RoundPlan) -> Vec<FilterList> {
    plan.lists
        .iter()
        .filter(|list| list.fetch)
        .map(|list| list.list)
        .collect()
}

#[test]
fn without_stored_lists_everything_is_due_against_the_bundled_copy() {
    let lists = Lists::new(Vec::new());
    assert!(!lists.all_usable());
    assert_eq!(lists.earliest_due(), Timestamp(0));
    let plan = lists
        .plan(Path::new("/p"), NOW, false, true, false)
        .unwrap();
    assert_eq!(fetched(&plan), FilterList::ALL);
    for list in &plan.lists {
        assert_eq!(list.current, bundled_facts(list.list));
        assert!(!list.stored);
        assert_eq!(list.validators, None);
    }
    assert_eq!(
        lists.in_effect(FilterList::Ads, Source::Bundled),
        bundled_facts(FilterList::Ads)
    );
}

#[test]
fn stored_lists_are_due_when_they_expire() {
    let lists = all_stored(NOW);
    assert!(lists.all_usable());
    assert_eq!(lists.earliest_due(), Timestamp(NOW.0 + 4 * DAY_MS));
    assert!(
        lists
            .plan(Path::new("/p"), NOW, false, true, false)
            .is_none()
    );
    let later = Timestamp(NOW.0 + 4 * DAY_MS);
    let plan = lists
        .plan(Path::new("/p"), later, false, true, false)
        .unwrap();
    assert_eq!(fetched(&plan), FilterList::ALL);
    let ads = &plan.lists[0];
    assert!(ads.stored);
    assert_eq!(ads.current.version, newer_version(FilterList::Ads));
    assert_eq!(
        ads.validators.as_ref().unwrap().etag.as_deref(),
        Some("\"easylist\"")
    );
    assert_eq!(
        lists.in_effect(FilterList::Ads, Source::Downloaded).version,
        newer_version(FilterList::Ads)
    );
}

#[test]
fn turned_off_updates_only_run_when_forced_or_to_build() {
    let lists = all_stored(Timestamp(0));
    assert!(
        lists
            .plan(Path::new("/p"), NOW, false, false, false)
            .is_none()
    );
    let forced = lists
        .plan(Path::new("/p"), NOW, true, false, false)
        .unwrap();
    assert_eq!(fetched(&forced), FilterList::ALL);
    let build = lists
        .plan(Path::new("/p"), NOW, false, false, true)
        .unwrap();
    assert!(build.build);
    assert!(fetched(&build).is_empty());
}

#[test]
fn building_needs_every_list() {
    let lists = Lists::new(vec![stored(FilterList::Ads, NOW)]);
    let plan = lists.plan(Path::new("/p"), NOW, false, false, true);
    assert!(plan.is_none());
}

#[test]
fn copies_older_than_the_bundled_one_are_not_used() {
    let mut old = stored(FilterList::Ads, NOW);
    old.version = 202001010000;
    let mut broken = stored(FilterList::Trackers, NOW);
    broken.version = 42;
    let lists = Lists::new(vec![old, broken, stored(FilterList::PortugueseAds, NOW)]);
    assert!(!lists.all_usable());
    let plan = lists
        .plan(Path::new("/p"), NOW, false, true, false)
        .unwrap();
    assert_eq!(fetched(&plan), [FilterList::Ads, FilterList::Trackers]);
    assert!(!plan.lists[0].stored);
    assert_eq!(plan.lists[0].validators, None);
    assert_eq!(
        lists.in_effect(FilterList::Ads, Source::Downloaded),
        bundled_facts(FilterList::Ads)
    );
}

#[test]
fn unknown_lists_are_ignored() {
    let mut other = stored(FilterList::Ads, NOW);
    other.list = "fanboy".to_owned();
    let lists = Lists::new(vec![other]);
    assert_eq!(lists.checked_at(FilterList::Ads), None);
}

#[test]
fn outcomes_update_records_and_due_times() {
    let mut lists = all_stored(Timestamp(0));
    let kept = KeptList {
        version: newer_version(FilterList::Ads),
        rules: 70_000,
        sha256: "ff".repeat(32),
        expires: bundled_expires(FilterList::Ads),
        validators: Validators {
            etag: None,
            last_modified: Some("Wed, 16 Dec 2026 17:38:43 GMT".to_owned()),
        },
        newer: true,
    };
    let new_etag = Validators {
        etag: Some("\"new\"".to_owned()),
        last_modified: None,
    };
    let outcomes = [
        (FilterList::Ads, ListOutcome::Kept(kept)),
        (FilterList::Trackers, ListOutcome::Unchanged(Some(new_etag))),
        (
            FilterList::PortugueseAds,
            ListOutcome::Failed(Failure::Fetch(FetchError::Timeout)),
        ),
    ];
    let changed = lists.apply(&outcomes, NOW);
    assert_eq!(changed.len(), 2);
    assert_eq!(changed[0].rules, 70_000);
    assert_eq!(changed[0].downloaded_at, NOW);
    assert_eq!(changed[0].etag, None);
    assert_eq!(changed[1].etag.as_deref(), Some("\"new\""));
    assert_eq!(
        changed[1].downloaded_at,
        Timestamp(0),
        "not downloaded again"
    );
    assert_eq!(lists.checked_at(FilterList::Trackers), Some(NOW));
    assert_eq!(lists.last(FilterList::Ads), Some(LastCheck::Updated));
    assert_eq!(lists.last(FilterList::Trackers), Some(LastCheck::Unchanged));
    assert_eq!(
        lists.last(FilterList::PortugueseAds),
        Some(LastCheck::Failed)
    );
    // The failed list is retried first, an hour later.
    assert_eq!(lists.earliest_due(), Timestamp(NOW.0 + millis(RETRY_AFTER)));
}

#[test]
fn a_304_keeps_the_validators() {
    let mut lists = all_stored(Timestamp(0));
    let changed = lists.apply(&[(FilterList::Ads, ListOutcome::Unchanged(None))], NOW);
    assert_eq!(changed[0].etag.as_deref(), Some("\"easylist\""));
}

#[test]
fn refused_lists_count_as_failed() {
    let mut lists = Lists::new(Vec::new());
    let refused = ListOutcome::Failed(Failure::Invalid(ListError::TooLarge(1)));
    assert!(lists.apply(&[(FilterList::Ads, refused)], NOW).is_empty());
    assert_eq!(lists.last(FilterList::Ads), Some(LastCheck::Failed));
}

#[test]
fn forgetting_makes_everything_due() {
    let mut lists = all_stored(NOW);
    lists.forget();
    assert!(!lists.all_usable());
    assert_eq!(lists.earliest_due(), Timestamp(0));
}
