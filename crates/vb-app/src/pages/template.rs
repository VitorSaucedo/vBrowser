//! Fills `{{key}}` placeholders in internal page HTML, escaping every value.

use anyhow::{Context as _, bail};

/// Replaces each `{{key}}` in `template` with `lookup(key)`, HTML-escaped.
///
/// Unknown keys and unclosed placeholders are errors, so a typo in a page
/// fails at startup instead of showing `{{...}}` to the user.
pub(super) fn render<'a>(
    template: &str,
    lookup: impl Fn(&str) -> Option<&'a str>,
) -> anyhow::Result<String> {
    let mut output = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        output.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let end = after.find("}}").context("unclosed `{{` placeholder")?;
        let key = after[..end].trim();
        let Some(value) = lookup(key) else {
            bail!("unknown placeholder `{key}`");
        };
        escape_into(&mut output, value);
        rest = &after[end + 2..];
    }
    output.push_str(rest);
    Ok(output)
}

/// Escapes text for HTML element content and quoted attribute values.
fn escape_into(output: &mut String, text: &str) {
    for character in text.chars() {
        match character {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' => output.push_str("&quot;"),
            '\'' => output.push_str("&#39;"),
            other => output.push(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lookup(key: &str) -> Option<&'static str> {
        match key {
            "name" => Some("Vbrowser"),
            "tricky" => Some(r#"<b>"A" & 'B'</b>"#),
            _ => None,
        }
    }

    #[test]
    fn placeholders_are_replaced() {
        let html = render("<h1>{{name}}</h1><p>{{ name }}</p>", lookup).unwrap();
        assert_eq!(html, "<h1>Vbrowser</h1><p>Vbrowser</p>");
    }

    #[test]
    fn values_are_escaped() {
        let html = render(r#"<p title="{{tricky}}">x</p>"#, lookup).unwrap();
        assert_eq!(
            html,
            r#"<p title="&lt;b&gt;&quot;A&quot; &amp; &#39;B&#39;&lt;/b&gt;">x</p>"#
        );
    }

    #[test]
    fn text_without_placeholders_is_unchanged() {
        assert_eq!(render("a { b } c", lookup).unwrap(), "a { b } c");
        assert_eq!(render("", lookup).unwrap(), "");
    }

    #[test]
    fn unknown_key_is_an_error() {
        assert!(render("{{nope}}", lookup).is_err());
    }

    #[test]
    fn unclosed_placeholder_is_an_error() {
        assert!(render("<p>{{name</p>", lookup).is_err());
    }
}
