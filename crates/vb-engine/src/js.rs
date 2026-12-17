//! Text embedded in scripts run in pages. It may come from the web or the
//! user (SEG-03), so it only ever enters a script as an escaped string
//! literal.

/// A JavaScript array literal of `items` as strings.
pub(crate) fn js_string_array(items: &[String]) -> String {
    let mut out = String::with_capacity(items.iter().map(|item| item.len() + 3).sum::<usize>() + 2);
    out.push('[');
    for (index, item) in items.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        push_js_string(&mut out, item);
    }
    out.push(']');
    out
}

/// `text` as a double-quoted JavaScript string literal.
pub(crate) fn js_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    push_js_string(&mut out, text);
    out
}

/// Appends `text` as a double-quoted JavaScript string literal.
fn push_js_string(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            // Control characters, and the two that end a line in JavaScript.
            c if c < ' ' || c == '\u{2028}' || c == '\u{2029}' => {
                out.push_str(&format!("\\u{:04x}", u32::from(c)));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_are_escaped_for_javascript() {
        let items = [
            r#"a[href="x"]"#.to_owned(),
            r"\31 23".to_owned(),
            "line\nbreak\u{2028}\u{1}".to_owned(),
        ];
        assert_eq!(
            js_string_array(&items),
            r#"["a[href=\"x\"]","\\31 23","line\nbreak\u2028\u0001"]"#
        );
    }

    #[test]
    fn empty_lists_make_an_empty_array() {
        assert_eq!(js_string_array(&[]), "[]");
    }
}
