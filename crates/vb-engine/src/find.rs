//! Find in page: Servo 0.9.0 offers the embedder no way to search a page, so
//! a script does it in the page and selects the match it lands on. Servo
//! paints the document selection, so the match shows without changing the
//! page's DOM.
//!
//! The script keeps nothing in the page between calls: it finds every match
//! again each time, and the app says which one to select.

use servo::JSValue;

use crate::js::js_string;

/// Most matches counted; past this the count says "more than".
pub const MAX_MATCHES: usize = 1000;

/// Most characters of page text searched, bounding the work an enormous
/// page can cause.
const MAX_TEXT: usize = 2_000_000;

/// Which match to select.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindTarget {
    /// The first match at or below the top of the view, for new text: the
    /// page does not jump back to its start.
    FromView,
    /// The match at this position, 0 the first. Positions past either end
    /// wrap around, so `-1` is the last match.
    At(i64),
}

/// Identifies one find request, so the app can drop answers to older ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FindRequest(pub u64);

/// How a search went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FindMatches {
    /// The selected match, 0 the first; meaningless when `total` is 0.
    pub current: usize,
    /// How many matches were counted, at most [`MAX_MATCHES`].
    pub total: usize,
    /// More matches exist than were counted.
    pub more: bool,
}

/// The script that finds `query` in the page and selects the `target` match.
/// It answers `[current, total, more]`.
pub(crate) fn find_script(query: &str, target: FindTarget) -> String {
    let wanted = match target {
        FindTarget::FromView => "null".to_owned(),
        FindTarget::At(position) => position.to_string(),
    };
    format!(
        "(({function})({query}, {wanted}, {MAX_MATCHES}, {MAX_TEXT}))",
        function = with_shared_part(FIND),
        query = js_string(query),
    )
}

/// The script that removes the selection a search left, if it still selects
/// `query` (the user may have selected something else since).
pub(crate) fn clear_script(query: &str) -> String {
    format!(
        "(({function})({query}, {MAX_TEXT}))",
        function = with_shared_part(CLEAR),
        query = js_string(query)
    )
}

/// Reads the find script's answer; `None` when it is not what the script
/// returns (a page can interfere with scripts run in it).
pub(crate) fn parse_matches(value: JSValue) -> Option<FindMatches> {
    let JSValue::Array(items) = value else {
        return None;
    };
    let [current, total, more] = <[JSValue; 3]>::try_from(items).ok()?;
    let count = |value: JSValue| match value {
        JSValue::Number(number) if number >= 0.0 && number.fract() == 0.0 => {
            // Counts are at most MAX_MATCHES, far below f64's exact range.
            Some(number as usize)
        }
        _ => None,
    };
    let total = count(total)?.min(MAX_MATCHES);
    let current = count(current)?;
    if total > 0 && current >= total {
        return None;
    }
    let JSValue::Boolean(more) = more else {
        return None;
    };
    Some(FindMatches {
        current,
        total,
        more,
    })
}

/// `function` with [`FOLD_AND_COLLECT`] pasted in at its placeholder.
fn with_shared_part(function: &str) -> String {
    function.replacen("/*COLLECT*/", FOLD_AND_COLLECT, 1)
}

/// Shared by the find and clear scripts, pasted in at their `/*COLLECT*/`:
/// folds text for matching (case and accents ignored, white space
/// collapsed) and lists the page's visible text one character at a time,
/// keeping where each character came from. Text in different blocks is
/// kept apart, so a match never joins the end of one paragraph to the next.
const FOLD_AND_COLLECT: &str = r#"
  const foldCache = new Map();
  const fold = (ch) => {
    let folded = foldCache.get(ch);
    if (folded !== undefined) return folded;
    if (/\s/.test(ch)) {
      folded = " ";
    } else {
      folded = ch.toLowerCase();
      try {
        const bare = ch.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
        if (bare.length === 1) folded = bare;
      } catch (_) {}
      if (folded.length !== 1) folded = ch;
    }
    foldCache.set(ch, folded);
    return folded;
  };
  const foldQuery = (text) => {
    let out = "";
    for (const ch of String(text)) {
      for (let i = 0; i < ch.length; i++) out += fold(ch[i]);
    }
    return out.replace(/ +/g, " ").trim();
  };
  const collect = (maxText) => {
    const skipped = new Set(["SCRIPT", "STYLE", "NOSCRIPT", "TEMPLATE", "TEXTAREA", "SELECT"]);
    const shown = new Map();
    const visible = (element) => {
      let seen = shown.get(element);
      if (seen === undefined) {
        seen = element.getClientRects().length > 0;
        shown.set(element, seen);
      }
      return seen;
    };
    const blocks = new Map();
    const blockOf = (element) => {
      let at = element;
      while (at && at !== document.body) {
        let block = blocks.get(at);
        if (block === undefined) {
          const display = getComputedStyle(at).display;
          block = !display.startsWith("inline") && display !== "contents";
          blocks.set(at, block);
        }
        if (block) return at;
        at = at.parentElement;
      }
      return document.body;
    };
    const nodes = [];
    const chars = [];
    const nodeOf = [];
    const offsetOf = [];
    let lastBlock = null;
    let lastSpace = true;
    const root = document.body || document.documentElement;
    if (!root) return { nodes, text: "", nodeOf, offsetOf };
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const parent = node.parentElement;
      if (!parent || skipped.has(parent.tagName) || parent.closest("script,style,noscript,template,textarea,select")) continue;
      if (!visible(parent)) continue;
      const block = blockOf(parent);
      if (lastBlock !== null && block !== lastBlock) {
        chars.push("\u0000");
        nodeOf.push(-1);
        offsetOf.push(-1);
        lastSpace = true;
      }
      lastBlock = block;
      const index = nodes.push(node) - 1;
      const data = node.data;
      for (let i = 0; i < data.length && chars.length < maxText; i++) {
        const folded = fold(data[i]);
        if (folded === " " && lastSpace) continue;
        lastSpace = folded === " ";
        chars.push(folded);
        nodeOf.push(index);
        offsetOf.push(i);
      }
      if (chars.length >= maxText) break;
    }
    return { nodes, text: chars.join(""), nodeOf, offsetOf };
  };
"#;

/// See [`find_script`].
const FIND: &str = concat!(
    "(query, wanted, maxMatches, maxText) => {",
    r#"
  const NONE = [0, 0, false];
"#,
    "/*COLLECT*/",
    r#"
  const needle = foldQuery(query);
  const selection = window.getSelection();
  if (!needle) return NONE;
  const page = collect(maxText);
  const starts = [];
  let more = false;
  for (let at = page.text.indexOf(needle); at !== -1; at = page.text.indexOf(needle, at + 1)) {
    if (starts.length === maxMatches) { more = true; break; }
    starts.push(at);
  }
  if (starts.length === 0) {
    if (selection) selection.removeAllRanges();
    return NONE;
  }
  const rangeOf = (start) => {
    const end = start + needle.length - 1;
    const range = document.createRange();
    range.setStart(page.nodes[page.nodeOf[start]], page.offsetOf[start]);
    range.setEnd(page.nodes[page.nodeOf[end]], page.offsetOf[end] + 1);
    return range;
  };
  // Where a match is on screen. Servo 0.9.0's `Range.getBoundingClientRect`
  // is wrong (empty outside the view, and covering the content after the
  // range inside it), so the element holding the text stands in for it.
  const rectOf = (range) => {
    const holder = range.startContainer.parentElement;
    return holder ? holder.getBoundingClientRect() : range.getBoundingClientRect();
  };
  let current = 0;
  if (wanted === null) {
    for (let i = 0; i < starts.length; i++) {
      if (rectOf(rangeOf(starts[i])).bottom >= 0) { current = i; break; }
    }
  } else {
    current = ((wanted % starts.length) + starts.length) % starts.length;
  }
  const range = rangeOf(starts[current]);
  if (selection) {
    selection.removeAllRanges();
    selection.addRange(range);
  }
  const holder = range.startContainer.parentElement;
  if (holder) holder.scrollIntoView({ block: "nearest", inline: "nearest" });
  // `nearest` scrolls inner scrolling boxes as little as needed; then the
  // page is scrolled so the match sits mid-view unless it is already well
  // inside it.
  // The target is computed in page coordinates and kept within the page.
  // A holder taller than half the view has its top part centered.
  const rect = rectOf(range);
  const view = window.innerHeight;
  const edge = view * 0.15;
  if (rect.top < edge || rect.bottom > view - edge) {
    const shown = Math.min(rect.height, view / 2);
    const middle = window.scrollY + rect.top + shown / 2 - view / 2;
    const end = Math.max(0, document.documentElement.scrollHeight - view);
    window.scrollTo(window.scrollX, Math.min(end, Math.max(0, middle)));
  }
  return [current, starts.length, more];
}"#
);

/// See [`clear_script`].
const CLEAR: &str = concat!(
    "(query, maxText) => {",
    "/*COLLECT*/",
    r#"
  const selection = window.getSelection();
  if (!selection || selection.rangeCount === 0) return false;
  if (foldQuery(selection.toString()) !== foldQuery(query)) return false;
  selection.removeAllRanges();
  return true;
}"#
);

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(current: f64, total: f64, more: bool) -> JSValue {
        JSValue::Array(vec![
            JSValue::Number(current),
            JSValue::Number(total),
            JSValue::Boolean(more),
        ])
    }

    #[test]
    fn answers_are_read() {
        assert_eq!(
            parse_matches(answer(2.0, 12.0, false)),
            Some(FindMatches {
                current: 2,
                total: 12,
                more: false
            })
        );
        assert_eq!(
            parse_matches(answer(0.0, 0.0, false)),
            Some(FindMatches {
                current: 0,
                total: 0,
                more: false
            })
        );
    }

    #[test]
    fn odd_answers_are_refused() {
        for odd in [
            answer(12.0, 12.0, false),
            answer(-1.0, 3.0, false),
            answer(0.5, 3.0, false),
            JSValue::Array(vec![JSValue::Number(0.0), JSValue::Number(1.0)]),
            JSValue::String("[0,1,false]".to_owned()),
            JSValue::Undefined,
        ] {
            assert_eq!(parse_matches(odd.clone()), None, "{odd:?}");
        }
    }

    #[test]
    fn counts_never_exceed_the_cap() {
        let matches = parse_matches(answer(0.0, 5000.0, true)).unwrap();
        assert_eq!(matches.total, MAX_MATCHES);
    }

    #[test]
    fn the_query_is_embedded_as_an_escaped_string() {
        let script = find_script("\"); alert(1); (\"", FindTarget::At(-1));
        assert!(
            script.ends_with(r#"("\"); alert(1); (\"", -1, 1000, 2000000))"#),
            "{script}"
        );
        let script = find_script("a", FindTarget::FromView);
        assert!(
            script.ends_with(r#"("a", null, 1000, 2000000))"#),
            "{script}"
        );
        assert!(clear_script("a\nb").ends_with(r#"("a\nb", 2000000))"#));
    }

    #[test]
    fn the_shared_part_is_pasted_in() {
        for script in [find_script("a", FindTarget::FromView), clear_script("a")] {
            assert!(!script.contains("/*COLLECT*/"));
            assert!(script.contains("const collect"));
        }
    }
}
