//! Writes the JSON that internal page APIs answer with. Text may come from
//! the web (page titles, addresses), so every string is escaped.

use std::fmt::Write as _;

/// Appends `text` as a JSON string, quotes included.
pub(crate) fn push_string(json: &mut String, text: &str) {
    json.push('"');
    for character in text.chars() {
        match character {
            '"' => json.push_str("\\\""),
            '\\' => json.push_str("\\\\"),
            // Control characters, and the two separators some parsers treat
            // as line ends.
            escaped if escaped.is_control() || matches!(escaped, '\u{2028}' | '\u{2029}') => {
                // Writing to a String cannot fail.
                let _ = write!(json, "\\u{:04x}", u32::from(escaped));
            }
            other => json.push(other),
        }
    }
    json.push('"');
}

/// Appends `"key":` for the next member of an object.
pub(crate) fn push_key(json: &mut String, key: &str) {
    push_string(json, key);
    json.push(':');
}

#[cfg(test)]
mod tests {
    use super::*;

    fn string(text: &str) -> String {
        let mut json = String::new();
        push_string(&mut json, text);
        json
    }

    #[test]
    fn quotes_backslashes_and_controls_are_escaped() {
        assert_eq!(string("a\"b\\c\n"), r#""a\"b\\c\u000a""#);
        assert_eq!(string("\u{2028}"), r#""\u2028""#);
        assert_eq!(string("ação </script>"), "\"ação </script>\"");
    }

    #[test]
    fn keys_end_with_a_colon() {
        let mut json = String::new();
        push_key(&mut json, "id");
        assert_eq!(json, r#""id":"#);
    }
}
