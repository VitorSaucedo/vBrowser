//! The scripts element hiding runs in pages, and reading what they return.
//!
//! They run in the page's own JavaScript world: a page can see their effects
//! and interfere with them, so everything they return is checked again here.

use servo::JSValue;

use super::PageClasses;

/// Most classes, and most ids, read from one page in one go: bounds the work
/// an untrusted page can cause.
pub(super) const MAX_NAMES: usize = 4000;

/// Most class and id names the observer collects over a page's life, after
/// which it stops watching.
const MAX_OBSERVED: usize = 5 * MAX_NAMES;

/// Longest class or id read from a page; longer names match no rule.
const MAX_NAME_LEN: usize = 256;

/// Marks the style elements this module adds, so the scan can find them.
const STYLE_MARK: &str = "data-vbrowser-hide";

/// What the scan script reports.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Scan {
    pub(super) found: PageClasses,
    /// Whether the style sheet injected in step 1 is in effect; `false` when
    /// there was none or the page's Content Security Policy blocked it.
    pub(super) styled: bool,
}

/// A script that adds a style sheet hiding `selectors`, one rule each so an
/// unsupported selector only drops its own rule. When the page's Content
/// Security Policy blocks it, the elements present now are hidden one by one
/// instead (scripted style changes are not subject to the policy).
pub(super) fn hide_script(selectors: &[String]) -> String {
    format!(
        r#"((selectors) => {{
  const style = document.createElement("style");
  style.setAttribute("{STYLE_MARK}", "");
  style.textContent = selectors.map((s) => s + "{{display:none!important}}").join("\n");
  (document.head || document.documentElement).appendChild(style);
  if (style.sheet) return;
  style.remove();
  for (const selector of selectors) {{
    try {{
      for (const element of document.querySelectorAll(selector)) {{
        element.style.setProperty("display", "none", "important");
      }}
    }} catch (_) {{}}
  }}
}})({})"#,
        js_string_array(selectors)
    )
}

/// A script returning `[classes, ids, styled]` for the page (see [`Scan`]).
///
/// It also starts watching the page, once per document: classes and ids that
/// appear later, and were not reported yet, are kept under `window[key]` for
/// [`rescan_script`], up to [`MAX_OBSERVED`] names.
pub(super) fn scan_script(key: &str) -> String {
    format!(
        r#"((limit, observedLimit, key) => {{
  const classes = new Set();
  const ids = new Set();
  for (const element of document.querySelectorAll("[class],[id]")) {{
    if (element.id && ids.size < limit) ids.add(element.id);
    for (const name of element.classList) {{
      if (classes.size >= limit) break;
      classes.add(name);
    }}
  }}
  if (!Object.prototype.hasOwnProperty.call(window, key)) {{
    const seen = {{ classes: new Set(classes), ids: new Set(ids) }};
    const state = {{ classes: [], ids: [], total: classes.size + ids.size }};
    const note = (element) => {{
      if (element.id && !seen.ids.has(element.id)) {{
        seen.ids.add(element.id);
        state.ids.push(element.id);
        state.total++;
      }}
      for (const name of element.classList) {{
        if (!seen.classes.has(name)) {{
          seen.classes.add(name);
          state.classes.push(name);
          state.total++;
        }}
      }}
    }};
    const observer = new MutationObserver((records) => {{
      for (const record of records) {{
        if (state.total >= observedLimit) break;
        if (record.type === "attributes") {{
          note(record.target);
          continue;
        }}
        for (const node of record.addedNodes) {{
          if (node.nodeType !== 1) continue;
          note(node);
          for (const element of node.querySelectorAll("[class],[id]")) note(element);
        }}
      }}
      if (state.total >= observedLimit) observer.disconnect();
    }});
    observer.observe(document.documentElement, {{
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ["class", "id"],
    }});
    Object.defineProperty(window, key, {{ value: state }});
  }}
  const own = document.querySelector("style[{STYLE_MARK}]");
  return [Array.from(classes), Array.from(ids), !!(own && own.sheet)];
}})({MAX_NAMES}, {MAX_OBSERVED}, {})"#,
        js_string(key)
    )
}

/// A script returning `[classes, ids]` that appeared since the last scan or
/// rescan, or `null` when the page is not being watched (a new document).
pub(super) fn rescan_script(key: &str) -> String {
    format!(
        r#"((limit, key) => {{
  const state = window[key];
  if (!state) return null;
  return [state.classes.splice(0, limit), state.ids.splice(0, limit)];
}})({MAX_NAMES}, {})"#,
        js_string(key)
    )
}

/// A script that hides the frames whose address is one of `urls` (blocked
/// loads, which would leave an empty box). Inline styles, so the page's
/// Content Security Policy does not apply.
pub(super) fn collapse_script(urls: &[String]) -> String {
    format!(
        r##"((urls) => {{
  const blocked = new Set(urls);
  for (const frame of document.querySelectorAll("iframe,frame")) {{
    if (blocked.has(frame.src.split("#")[0])) {{
      frame.style.setProperty("display", "none", "important");
    }}
  }}
}})({})"##,
        js_string_array(urls)
    )
}

/// Reads the scan script's result. The page may have changed the functions it
/// uses, so anything unexpected is dropped and sizes are bounded again.
pub(super) fn parse_scan(value: JSValue) -> Option<Scan> {
    let JSValue::Array(items) = value else {
        return None;
    };
    let [classes, ids, styled] = <[JSValue; 3]>::try_from(items).ok()?;
    Some(Scan {
        found: PageClasses {
            classes: names(classes)?,
            ids: names(ids)?,
        },
        styled: matches!(styled, JSValue::Boolean(true)),
    })
}

/// Reads the rescan script's result: `None` when the page is not watched or
/// answered something unexpected.
pub(super) fn parse_rescan(value: JSValue) -> Option<PageClasses> {
    let JSValue::Array(items) = value else {
        return None;
    };
    let [classes, ids] = <[JSValue; 2]>::try_from(items).ok()?;
    Some(PageClasses {
        classes: names(classes)?,
        ids: names(ids)?,
    })
}

fn names(value: JSValue) -> Option<Vec<String>> {
    let JSValue::Array(items) = value else {
        return None;
    };
    let names = items
        .into_iter()
        .filter_map(|item| match item {
            JSValue::String(name) if !name.is_empty() && name.len() <= MAX_NAME_LEN => Some(name),
            _ => None,
        })
        .take(MAX_NAMES)
        .collect();
    Some(names)
}

/// A JavaScript array literal of `items` as strings.
fn js_string_array(items: &[String]) -> String {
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

fn js_string(text: &str) -> String {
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

    fn strings(items: &[&str]) -> JSValue {
        JSValue::Array(
            items
                .iter()
                .map(|s| JSValue::String((*s).to_owned()))
                .collect(),
        )
    }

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

    #[test]
    fn hide_script_embeds_the_selectors() {
        let script = hide_script(&[".ad".to_owned()]);
        assert!(script.ends_with(r#"})([".ad"])"#), "{script}");
        assert!(script.contains("{display:none!important}"));
        assert!(script.contains(STYLE_MARK));
    }

    #[test]
    fn scan_and_rescan_scripts_share_the_key() {
        let scan = scan_script("__vb_1");
        assert!(scan.ends_with(r#"})(4000, 20000, "__vb_1")"#), "{scan}");
        assert!(scan.contains("MutationObserver"));
        let rescan = rescan_script("__vb_1");
        assert!(rescan.ends_with(r#"})(4000, "__vb_1")"#), "{rescan}");
    }

    #[test]
    fn collapse_script_embeds_the_addresses() {
        let script = collapse_script(&["https://ads.example/f?a=\"1\"".to_owned()]);
        assert!(
            script.ends_with(r#"})(["https://ads.example/f?a=\"1\""])"#),
            "{script}"
        );
    }

    #[test]
    fn scan_results_are_read() {
        let value = JSValue::Array(vec![
            strings(&["ad", "story"]),
            strings(&["top"]),
            JSValue::Boolean(true),
        ]);
        let scan = parse_scan(value).unwrap();
        assert_eq!(scan.found.classes, ["ad", "story"]);
        assert_eq!(scan.found.ids, ["top"]);
        assert!(scan.styled);
    }

    #[test]
    fn unexpected_scan_shapes_are_dropped() {
        assert_eq!(parse_scan(JSValue::Null), None);
        assert_eq!(parse_scan(JSValue::Array(vec![strings(&["a"])])), None);
        let wrong = JSValue::Array(vec![JSValue::Null, strings(&[]), JSValue::Boolean(true)]);
        assert_eq!(parse_scan(wrong), None);
    }

    #[test]
    fn scan_values_other_than_true_mean_not_styled() {
        let value = JSValue::Array(vec![strings(&[]), strings(&[]), JSValue::Number(1.0)]);
        assert!(!parse_scan(value).unwrap().styled);
    }

    #[test]
    fn rescan_results_are_read() {
        let value = JSValue::Array(vec![strings(&["late-ad"]), strings(&[])]);
        let found = parse_rescan(value).unwrap();
        assert_eq!(found.classes, ["late-ad"]);
        assert!(found.ids.is_empty());
        assert_eq!(parse_rescan(JSValue::Null), None);
        assert_eq!(parse_rescan(strings(&["a", "b"])), None);
    }

    #[test]
    fn page_names_are_bounded() {
        let long = "x".repeat(MAX_NAME_LEN + 1);
        let mut items = vec![
            JSValue::String(long),
            JSValue::String(String::new()),
            JSValue::Number(3.0),
        ];
        items.extend((0..MAX_NAMES + 10).map(|i| JSValue::String(format!("c{i}"))));
        let names = names(JSValue::Array(items)).unwrap();
        assert_eq!(names.len(), MAX_NAMES);
        assert_eq!(names[0], "c0");
    }
}
