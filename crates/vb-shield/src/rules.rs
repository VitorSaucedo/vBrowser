//! Filter list parsing shared by the build script and the library.

use adblock::lists::{FilterSet, ParseOptions, RuleTypes};

/// A filter set with only the network rules of `lists` (Adblock Plus syntax).
/// Cosmetic rules are dropped: element hiding is not implemented, and they
/// would only cost memory. Lines that do not parse are skipped.
pub(crate) fn network_rules(lists: &[&str]) -> FilterSet {
    let mut filters = FilterSet::new(false);
    for list in lists {
        let options = ParseOptions {
            rule_types: RuleTypes::NetworkOnly,
            ..ParseOptions::default()
        };
        filters.add_filter_list((*list).to_owned(), options);
    }
    filters
}
