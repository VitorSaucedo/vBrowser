//! Filter list parsing shared by the build script and the library.

use adblock::lists::{FilterSet, ParseOptions};

/// A filter set with the network and cosmetic (element hiding) rules of
/// `lists`, in Adblock Plus syntax. Lines that do not parse are skipped.
pub(crate) fn filter_set(lists: &[&str]) -> FilterSet {
    let mut filters = FilterSet::new(false);
    for list in lists {
        filters.add_filter_list((*list).to_owned(), ParseOptions::default());
    }
    filters
}
