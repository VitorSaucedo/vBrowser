//! Import and export of bookmarks in the standard Netscape Bookmark HTML
//! format (`<!DOCTYPE NETSCAPE-Bookmark-file-1>`), used by Firefox, Chrome
//! and Edge.
//!
//! Imported files are untrusted (SEG-03): only `http://` and `https://` links
//! are accepted, sizes and counts are bounded, and all exported text is
//! HTML-escaped.

use std::collections::HashSet;
use std::fmt::Write as _;

use crate::{Bookmark, Timestamp};

/// Largest HTML file accepted for import, in bytes (10 MiB).
pub const MAX_BOOKMARKS_HTML_BYTES: usize = 10 * 1024 * 1024;

/// Most bookmarks accepted from one import file.
pub const MAX_IMPORT_BOOKMARKS: usize = 10_000;

/// Longest imported bookmark title kept, in characters.
const MAX_TITLE_CHARS: usize = 300;

/// A bookmark parsed from an HTML bookmarks file, ready to be inserted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedBookmark {
    /// The `http://` or `https://` address.
    pub url: String,
    /// Its display name (falls back to `url` when empty in the file).
    pub title: String,
    /// When the bookmark was originally added, if `ADD_DATE` was valid.
    pub added_at: Option<Timestamp>,
}

/// Serializes `bookmarks` as a Netscape Bookmark HTML document.
pub fn export_bookmarks_html(bookmarks: &[Bookmark]) -> String {
    let mut out = String::from(
        "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n\
         <!-- This is an automatically generated file.\n\
              It will be read and overwritten.\n\
              DO NOT EDIT! -->\n\
         <META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n\
         <TITLE>Bookmarks</TITLE>\n\
         <H1>Bookmarks</H1>\n\
         <DL><p>\n",
    );
    for bookmark in bookmarks {
        let secs = bookmark.added_at.0.div_euclid(1000).max(0);
        out.push_str("    <DT><A HREF=\"");
        push_escaped(&mut out, &bookmark.url, true);
        let _ = write!(out, "\" ADD_DATE=\"{secs}\">");
        push_escaped(&mut out, &bookmark.title, false);
        out.push_str("</A>\n");
    }
    out.push_str("</DL><p>\n");
    out
}

/// Parses `http://` and `https://` links from a Netscape Bookmark HTML file.
///
/// Folders and non-web schemes (`javascript:`, `file:`, `data:`, `place:`)
/// are ignored, duplicates within the file are skipped (first wins), and at
/// most [`MAX_IMPORT_BOOKMARKS`] entries are returned.
pub fn parse_bookmarks_html(html: &str) -> Vec<ImportedBookmark> {
    let html = html.strip_prefix('\u{feff}').unwrap_or(html);
    let lower = html.to_ascii_lowercase();
    let mut seen = HashSet::new();
    let mut results = Vec::new();
    let mut cursor = 0;

    while results.len() < MAX_IMPORT_BOOKMARKS {
        let Some(rel_start) = find_anchor_start(&lower[cursor..]) else {
            break;
        };
        let tag_start = cursor + rel_start;
        let Some(rel_end) = find_tag_end(&html[tag_start..]) else {
            break;
        };
        let attrs_start = tag_start + 2;
        let tag_end = tag_start + rel_end;
        let attrs = &html[attrs_start..tag_end];
        let content_start = tag_end + 1;
        let Some(rel_close) = lower[content_start..].find("</a>") else {
            cursor = content_start;
            continue;
        };
        let content_end = content_start + rel_close;
        cursor = content_end + 4;

        let Some(raw_href) = attribute(attrs, "href") else {
            continue;
        };
        let url = decode_entities(raw_href).trim().to_owned();
        if !is_web_url(&url) || !seen.insert(url.clone()) {
            continue;
        }
        let added_at = attribute(attrs, "add_date")
            .and_then(|value| value.trim().parse::<i64>().ok())
            .filter(|&secs| secs >= 0)
            .map(|secs| Timestamp(secs.saturating_mul(1000)));
        let raw_title = strip_tags(&html[content_start..content_end]);
        let decoded = decode_entities(&raw_title);
        let title = clean_title(&decoded).unwrap_or_else(|| url.clone());
        results.push(ImportedBookmark {
            url,
            title,
            added_at,
        });
    }

    results
}

fn push_escaped(out: &mut String, text: &str, attribute: bool) {
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attribute => out.push_str("&quot;"),
            other => out.push(other),
        }
    }
}

/// Finds the next `<a` followed by ASCII whitespace in lowercased HTML.
fn find_anchor_start(lower: &str) -> Option<usize> {
    let mut offset = 0;
    while let Some(pos) = lower[offset..].find("<a") {
        let index = offset + pos;
        let next = lower.as_bytes().get(index + 2).copied();
        if next.is_some_and(|byte| byte.is_ascii_whitespace()) {
            return Some(index);
        }
        offset = index + 2;
    }
    None
}

/// Finds the closing `>` of a start tag, ignoring `>` inside quoted values.
fn find_tag_end(slice: &str) -> Option<usize> {
    let mut quote = None;
    for (index, byte) in slice.bytes().enumerate() {
        match (quote, byte) {
            (Some(q), b) if b == q => quote = None,
            (Some(_), _) => {}
            (None, b'"' | b'\'') => quote = Some(byte),
            (None, b'>') => return Some(index),
            (None, _) => {}
        }
    }
    None
}

/// Reads an HTML attribute value (case-insensitive name) from a tag's attribute
/// slice. Supports double-quoted, single-quoted and unquoted values.
fn attribute<'a>(attrs: &'a str, wanted: &str) -> Option<&'a str> {
    let bytes = attrs.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let name_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' {
            i += 1;
        }
        let name = &attrs[name_start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let value = match bytes[i] {
            q @ (b'"' | b'\'') => {
                i += 1;
                let start = i;
                while i < bytes.len() && bytes[i] != q {
                    i += 1;
                }
                let val = &attrs[start..i];
                if i < bytes.len() {
                    i += 1;
                }
                val
            }
            _ => {
                let start = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                &attrs[start..i]
            }
        };
        if name.eq_ignore_ascii_case(wanted) {
            return Some(value);
        }
    }
    None
}

fn is_web_url(url: &str) -> bool {
    let has_scheme = url
        .get(..8)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("https://"))
        || url
            .get(..7)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("http://"));
    has_scheme && !url.chars().any(|c| c.is_control() || c.is_whitespace())
}

fn strip_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut inside = false;
    for ch in text.chars() {
        match ch {
            '<' => inside = true,
            '>' if inside => inside = false,
            _ if !inside => out.push(ch),
            _ => {}
        }
    }
    out
}

fn clean_title(text: &str) -> Option<String> {
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| trimmed.chars().take(MAX_TITLE_CHARS).collect())
}

fn decode_entities(text: &str) -> String {
    if !text.contains('&') {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';')
            && semi <= 12
            && let Some(decoded) = decode_entity(&after[..semi])
        {
            out.push(decoded);
            rest = &after[semi + 1..];
            continue;
        }
        out.push('&');
        rest = after;
    }
    out.push_str(rest);
    out
}

fn decode_entity(entity: &str) -> Option<char> {
    match entity {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => {
            let numeric = entity.strip_prefix('#')?;
            let code = if let Some(hex) = numeric
                .strip_prefix('x')
                .or_else(|| numeric.strip_prefix('X'))
            {
                u32::from_str_radix(hex, 16).ok()?
            } else {
                numeric.parse::<u32>().ok()?
            };
            char::from_u32(code).filter(|&ch| ch != '\0')
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BookmarkId;

    fn bookmark(id: i64, url: &str, title: &str, added_at_ms: i64) -> Bookmark {
        Bookmark {
            id: BookmarkId(id),
            url: url.to_owned(),
            title: title.to_owned(),
            added_at: Timestamp(added_at_ms),
        }
    }

    #[test]
    fn exported_bookmarks_round_trip_with_special_characters() {
        let items = [
            bookmark(
                1,
                "https://example.com/?a=1&b=2",
                "A & B <tag> \"quoted\"",
                1_700_000_000_000,
            ),
            bookmark(2, "https://servo.org/", "Servo", 1_700_001_000_000),
        ];
        let html = export_bookmarks_html(&items);
        assert!(html.starts_with("<!DOCTYPE NETSCAPE-Bookmark-file-1>"));
        assert!(html.contains("&amp;b=2"));
        assert!(html.contains("A &amp; B &lt;tag&gt; \"quoted\""));

        let parsed = parse_bookmarks_html(&html);
        assert_eq!(
            parsed,
            [
                ImportedBookmark {
                    url: "https://example.com/?a=1&b=2".to_owned(),
                    title: "A & B <tag> \"quoted\"".to_owned(),
                    added_at: Some(Timestamp(1_700_000_000_000)),
                },
                ImportedBookmark {
                    url: "https://servo.org/".to_owned(),
                    title: "Servo".to_owned(),
                    added_at: Some(Timestamp(1_700_001_000_000)),
                },
            ]
        );
    }

    #[test]
    fn parses_firefox_and_chrome_exports_and_ignores_unsafe_schemes() {
        let html = "\u{feff}<!DOCTYPE NETSCAPE-Bookmark-file-1>
        <DL><p>
          <DT><H3 ADD_DATE=\"1700000000\">Folder</H3>
          <DL><p>
            <DT><A HREF=\"https://rust-lang.org/\" ADD_DATE=\"1700000100\" ICON=\"data:image/png;base64,abc\">Rust &#39;Lang&#x21;</A>
            <DT><A HREF=\"javascript:alert(1)\">Bookmarklet</A>
            <DT><A HREF=\"file:///etc/passwd\">Local</A>
            <DT><A HREF=\"place:sort=8\">Firefox smart</A>
            <DT><a href='http://example.org/'>   </a>
            <DT><A HREF=\"https://rust-lang.org/\">Duplicate</A>
          </DL><p>
        </DL><p>";
        let parsed = parse_bookmarks_html(html);
        assert_eq!(
            parsed,
            [
                ImportedBookmark {
                    url: "https://rust-lang.org/".to_owned(),
                    title: "Rust 'Lang!".to_owned(),
                    added_at: Some(Timestamp(1_700_000_100_000)),
                },
                ImportedBookmark {
                    url: "http://example.org/".to_owned(),
                    title: "http://example.org/".to_owned(),
                    added_at: None,
                },
            ]
        );
    }

    #[test]
    fn malformed_entities_and_tags_are_handled_safely() {
        assert_eq!(
            decode_entities("a & b &unknown; &#0; &amp;"),
            "a & b &unknown; &#0; &"
        );
        let html = "<a href=\"https://a.example/\" title=\"x>y\"><b>Bold</b> title</a>";
        let parsed = parse_bookmarks_html(html);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].title, "Bold title");
    }
}
