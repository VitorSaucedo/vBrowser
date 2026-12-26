//! Text searches over stored addresses and titles, as folded SQL `LIKE`
//! patterns that ignore case and common Latin accents.
//!
//! The text comes from the user and the columns from the web (SEG-03): both
//! only ever meet as bound parameters, with `LIKE` wildcards escaped.

/// Most words of a search that are matched; the rest are ignored, so a
/// pasted paragraph cannot build a huge query.
const MAX_TERMS: usize = 6;

/// Lowercases `text` and strips Latin diacritics and combining marks so
/// searches like `"cafe"` match `"Café"` and `"sao"` matches `"São"`.
///
/// ```
/// use vb_storage::fold_text;
/// assert_eq!(fold_text("Café em São Paulo"), "cafe em sao paulo");
/// assert_eq!(fold_text("Ação & MÜNCHEN"), "acao & munchen");
/// ```
pub fn fold_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        // Skip combining diacritical marks (decomposed NFD accents).
        if matches!(character, '\u{0300}'..='\u{036f}') {
            continue;
        }
        if character.is_ascii() {
            out.push(character.to_ascii_lowercase());
            continue;
        }
        for lower in character.to_lowercase() {
            out.push(fold_latin(lower));
        }
    }
    out
}

/// Maps common lowercase Latin letters with diacritics to their ASCII base.
fn fold_latin(character: char) -> char {
    match character {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => 'c',
        'ď' | 'đ' => 'd',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => 'e',
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => 'g',
        'ĥ' | 'ħ' => 'h',
        'ì' | 'í' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => 'i',
        'ĵ' => 'j',
        'ķ' => 'k',
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => 'l',
        'ñ' | 'ń' | 'ņ' | 'ň' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => 'o',
        'ŕ' | 'ŗ' | 'ř' => 'r',
        'ś' | 'ŝ' | 'ş' | 'š' => 's',
        'ţ' | 'ť' | 'ŧ' => 't',
        'ù' | 'ú' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => 'u',
        'ŵ' => 'w',
        'ý' | 'ÿ' | 'ŷ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        other => other,
    }
}

/// Combines folded `url` and optional `title` for storage in `search_text`.
/// Uses `\n` between the two so single-phrase searches cannot span across
/// the end of the URL into the start of the title.
pub(crate) fn search_text(url: &str, title: Option<&str>) -> String {
    let mut folded = fold_text(url);
    if let Some(title) = title
        && !title.is_empty()
    {
        folded.push('\n');
        folded.push_str(&fold_text(title));
    }
    folded
}

/// A `LIKE` pattern matching folded `text` anywhere, with its wildcards escaped.
pub(crate) fn like_pattern(text: &str) -> String {
    let folded = fold_text(text);
    let mut pattern = String::with_capacity(folded.len() + 2);
    pattern.push('%');
    for character in folded.chars() {
        if matches!(character, '%' | '_' | '\\') {
            pattern.push('\\');
        }
        pattern.push(character);
    }
    pattern.push('%');
    pattern
}

/// The words of a search: a row matches when every folded word appears in one
/// of the searched columns.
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
    fn accents_and_case_are_folded() {
        assert_eq!(fold_text("Café"), "cafe");
        assert_eq!(fold_text("São Paulo — Notícias"), "sao paulo — noticias");
        assert_eq!(fold_text("AÇÃO MÜNCHEN naïve"), "acao munchen naive");
        // Decomposed NFD form (`e` + combining acute accent).
        assert_eq!(fold_text("Cafe\u{0301}"), "cafe");
    }

    #[test]
    fn wildcards_are_escaped() {
        assert_eq!(like_pattern("50%_a\\b"), "%50\\%\\_a\\\\b%");
        assert_eq!(like_pattern(""), "%%");
        assert_eq!(like_pattern("Café"), "%cafe%");
    }

    #[test]
    fn words_are_split_on_white_space() {
        let terms = Terms::new("  Rust \t Café ");
        assert_eq!(terms.patterns(), ["%rust%", "%cafe%"]);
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
            terms.condition(&["search_text"]),
            "(search_text LIKE ?1 ESCAPE '\\') AND (search_text LIKE ?2 ESCAPE '\\')"
        );
        assert_eq!(Terms::new("").condition(&["search_text"]), "1");
    }
}
