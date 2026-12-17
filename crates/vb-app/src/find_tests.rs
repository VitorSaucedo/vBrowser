use super::*;

const PAGE: u32 = 1;
const OTHER: u32 = 2;

fn matches(current: usize, total: usize) -> Option<FindMatches> {
    Some(FindMatches {
        current,
        total,
        more: false,
    })
}

/// A finder open on `PAGE` with `query` typed and its first answer taken.
fn answered(query: &str, current: usize, total: usize) -> Finder<u32> {
    let mut finder = Finder::default();
    finder.open(PAGE);
    let call = finder.typed(query).unwrap();
    assert!(finder.answer(PAGE, call.request, matches(current, total)));
    finder
}

#[test]
fn typing_searches_from_the_view() {
    let mut finder = Finder::default();
    assert_eq!(finder.open(PAGE), None, "nothing typed yet");
    assert_eq!(finder.status(), FindStatus::Empty);
    let call = finder.typed("servo").unwrap();
    assert_eq!(call.page, PAGE);
    assert_eq!(call.query, "servo");
    assert_eq!(call.target, FindTarget::FromView);
    assert_eq!(finder.status(), FindStatus::Searching);
    assert_eq!(finder.typed("servo"), None, "same text, no new search");
}

#[test]
fn steps_move_from_the_current_match() {
    let mut finder = answered("a", 2, 5);
    assert_eq!(finder.step(true).unwrap().target, FindTarget::At(3));
    let mut finder = answered("a", 0, 5);
    // The page wraps -1 around to the last match.
    assert_eq!(finder.step(false).unwrap().target, FindTarget::At(-1));
}

#[test]
fn stepping_without_an_answer_searches_from_the_view() {
    let mut finder = answered("a", 0, 0);
    assert_eq!(finder.step(true).unwrap().target, FindTarget::FromView);
    let mut finder = Finder::default();
    finder.open(PAGE);
    assert_eq!(finder.step(true), None, "nothing to search");
}

#[test]
fn only_the_latest_answer_counts() {
    let mut finder = Finder::default();
    finder.open(PAGE);
    let old = finder.typed("s").unwrap().request;
    let new = finder.typed("se").unwrap().request;
    assert!(!finder.answer(PAGE, old, matches(0, 9)));
    assert_eq!(finder.status(), FindStatus::Searching);
    assert!(!finder.answer(OTHER, new, matches(0, 1)));
    assert!(finder.answer(PAGE, new, matches(0, 3)));
    assert_eq!(finder.status(), FindStatus::Done(matches(0, 3).unwrap()));
    assert!(!finder.answer(PAGE, new, matches(0, 4)), "answered once");
}

#[test]
fn a_page_that_cannot_be_searched_is_reported() {
    let mut finder = Finder::default();
    finder.open(PAGE);
    let call = finder.typed("a").unwrap();
    assert!(finder.answer(PAGE, call.request, None));
    assert_eq!(finder.status(), FindStatus::Failed);
}

#[test]
fn blank_text_clears_the_search() {
    let mut finder = answered("a", 0, 2);
    assert_eq!(finder.typed("   "), None);
    assert_eq!(finder.status(), FindStatus::Empty);
}

#[test]
fn closing_clears_the_selection_and_keeps_the_text() {
    let mut finder = answered("servo", 0, 2);
    assert_eq!(
        finder.close(),
        Some(StopCall {
            page: PAGE,
            query: "servo".to_owned()
        })
    );
    assert!(!finder.is_open());
    assert_eq!(finder.close(), None, "already closed");
    let again = finder.open(PAGE).unwrap();
    assert_eq!(again.query, "servo");
    assert_eq!(again.target, FindTarget::FromView);
}

#[test]
fn switching_tabs_closes_the_bar() {
    let mut finder = answered("a", 0, 2);
    assert_eq!(finder.follow_active(Some(PAGE)), None);
    assert!(finder.is_open());
    assert!(finder.follow_active(Some(OTHER)).is_some());
    assert!(!finder.is_open());
}

#[test]
fn a_new_document_forgets_the_matches() {
    let mut finder = answered("a", 1, 2);
    finder.address_changed(OTHER);
    assert_eq!(finder.status(), FindStatus::Done(matches(1, 2).unwrap()));
    finder.address_changed(PAGE);
    assert_eq!(finder.status(), FindStatus::Searching);
    assert_eq!(finder.step(true).unwrap().target, FindTarget::FromView);
}

#[test]
fn a_loaded_document_is_searched_again() {
    let mut finder = answered("a", 1, 2);
    assert_eq!(finder.page_loaded(PAGE), None, "matches already known");
    finder.address_changed(PAGE);
    let call = finder.page_loaded(PAGE).unwrap();
    assert_eq!(call.target, FindTarget::FromView);
    assert_eq!(finder.page_loaded(PAGE), None, "already waiting");
    assert_eq!(finder.page_loaded(OTHER), None);
}
