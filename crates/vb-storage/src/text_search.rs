//! Text searches over stored addresses and titles, as SQL `LIKE` patterns.
//!
//! The text comes from the user and the columns from the web (SEG-03): both
//! only ever meet as bound parameters, with `LIKE` wildcards escaped.

/// Most words of a search that are matched; the rest are ignored, so a
/// pasted paragraph cannot build a huge query.
const MAX_TERMS: usize = 6;

/// A `LIKE` pattern matching `text` anywhere, with its wildcards escaped.
pub(crate) fn like_pattern(text: &str) -> String {
    let mut pattern = String::with_capacity(text.len() + 2);
    pattern.push('%');
    for character in text.chars() {
        if matches!(character, '%' | '_' | '\\') {
            pattern.push('\\');
        }
        pattern.push(character);
    }
    pattern.push('%');
    pattern
}

/// The words of a search: a row matches when every word appears in one of
/// the searched columns (ASCII letters in any case).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Terms(Vec<String>);

impl Terms {
    /// The words of `text`, split on white space.
    pub(crate) fn new(text: &str) -> Self {
        Self(
            text.split_whitespace()
                .take(MAX_TERMS)
                .map(like_pattern)
                .collect(),
        )
    }

    /// Whether there is no word to match, so every row matches.
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The patterns to bind, in the order [`Terms::condition`] numbers them.
    pub(crate) fn patterns(&self) -> &[String] {
        &self.0
    }

    /// An SQL condition requiring every word in one of `columns`. The words
    /// are parameters `?1`, `?2`… in order; the next free one is
    /// `patterns().len() + 1`.
    pub(crate) fn condition(&self, columns: &[&str]) -> String {
        if self.0.is_empty() {
            return "1".to_owned();
        }
        let clauses: Vec<String> = (1..=self.0.len())
            .map(|number| {
                let any_column: Vec<String> = columns
                    .iter()
                    .map(|column| format!("{column} LIKE ?{number} ESCAPE '\\'"))
                    .collect();
                format!("({})", any_column.join(" OR "))
            })
            .collect();
        clauses.join(" AND ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wildcards_are_escaped() {
        assert_eq!(like_pattern("50%_a\\b"), "%50\\%\\_a\\\\b%");
        assert_eq!(like_pattern(""), "%%");
    }

    #[test]
    fn words_are_split_on_white_space() {
        let terms = Terms::new("  rust \t docs ");
        assert_eq!(terms.patterns(), ["%rust%", "%docs%"]);
        assert!(Terms::new("   ").is_empty());
    }

    #[test]
    fn only_the_first_words_count() {
        let text = "a b c d e f g h";
        assert_eq!(Terms::new(text).patterns().len(), MAX_TERMS);
    }

    #[test]
    fn condition_numbers_each_word() {
        let terms = Terms::new("a b");
        assert_eq!(
            terms.condition(&["url", "title"]),
            "(url LIKE ?1 ESCAPE '\\' OR title LIKE ?1 ESCAPE '\\') AND \
             (url LIKE ?2 ESCAPE '\\' OR title LIKE ?2 ESCAPE '\\')"
        );
        assert_eq!(Terms::new("").condition(&["url"]), "1");
    }
}
