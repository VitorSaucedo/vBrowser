//! Element hiding hook (cosmetic filtering): the engine asks an
//! [`ElementHider`] which elements of a page to hide, and hides them with a
//! style sheet injected into the page.
//!
//! Servo only injects the same user content into every page, so per-page
//! styles go through `WebView::evaluate_javascript`, in two steps:
//!
//! 1. when the page's `<head>` is parsed, hide what its address alone tells;
//! 2. when it finished loading, collect the classes and ids it uses and hide
//!    what generic rules say about them.
//!
//! Servo runs evaluation callbacks while its evaluator is borrowed, so no
//! evaluation may start from inside one: every step is queued and started by
//! [`Cosmetics::run`] after Servo's event loop turn.

use std::cell::RefCell;
use std::rc::Rc;

use servo::{JSValue, LoadStatus, WebView, WebViewId};
use url::Url;

/// Most classes, and most ids, read from one page: bounds the work an
/// untrusted page can cause.
const MAX_NAMES: usize = 4000;

/// Longest class or id read from a page; longer names match no rule.
const MAX_NAME_LEN: usize = 256;

/// The classes and ids found in a page, for generic hiding rules.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageClasses {
    /// Distinct `class` names, at most a few thousand.
    pub classes: Vec<String>,
    /// Distinct `id` values, at most a few thousand.
    pub ids: Vec<String>,
}

/// Decides which elements of a page to hide, as CSS selectors. Called on the
/// UI thread at most twice per page load.
///
/// Selectors must be self-contained: each becomes its own `{display: none}`
/// rule, and must not contain braces or comments.
pub trait ElementHider: 'static {
    /// Selectors to hide on the page at `page_url`, known before it loads.
    fn page_selectors(&self, page_url: &Url) -> Vec<String>;

    /// Selectors to hide on the page at `page_url`, given what it contains.
    fn class_id_selectors(&self, page_url: &Url, found: &PageClasses) -> Vec<String>;
}

/// One queued step for a page, valid only while it still shows `url`.
struct Job {
    page: WebViewId,
    url: Url,
    step: Step,
}

enum Step {
    /// Inject a style sheet hiding these selectors.
    Hide(Vec<String>),
    /// Collect the page's classes and ids.
    Scan,
}

/// What the scan script reports.
#[derive(Debug, PartialEq, Eq)]
struct Scan {
    found: PageClasses,
    /// Whether the style sheet injected in step 1 is in effect; `false` when
    /// there was none or the page's Content Security Policy blocked it.
    styled: bool,
}

/// Runs the two hiding steps for every page.
pub(crate) struct Cosmetics {
    hider: Rc<dyn ElementHider>,
    jobs: Rc<RefCell<Vec<Job>>>,
}

impl Cosmetics {
    pub(crate) fn new(hider: Rc<dyn ElementHider>) -> Self {
        Self {
            hider,
            jobs: Rc::default(),
        }
    }

    /// Queues the step that matches a page's new load status.
    pub(crate) fn on_load_status(&self, webview: &WebView, status: LoadStatus) {
        let Some(url) = webview.url().filter(is_web) else {
            return;
        };
        let step = match status {
            LoadStatus::HeadParsed => {
                let selectors = self.hider.page_selectors(&url);
                if selectors.is_empty() {
                    return;
                }
                Step::Hide(selectors)
            }
            LoadStatus::Complete => Step::Scan,
            LoadStatus::Started | LoadStatus::Stopped => return,
        };
        self.jobs.borrow_mut().push(Job {
            page: webview.id(),
            url,
            step,
        });
    }

    /// Starts the queued steps whose page still shows the same address.
    /// Call after each Servo event loop turn, never from a Servo callback.
    pub(crate) fn run(&self, webview_of: impl Fn(WebViewId) -> Option<WebView>) {
        let jobs = std::mem::take(&mut *self.jobs.borrow_mut());
        for job in jobs {
            let Some(webview) = webview_of(job.page) else {
                continue;
            };
            if webview.url().as_ref() != Some(&job.url) {
                continue;
            }
            match job.step {
                Step::Hide(selectors) => {
                    tracing::debug!(selectors = selectors.len(), "hiding page elements");
                    webview.evaluate_javascript(hide_script(&selectors), |result| {
                        if let Err(error) = result {
                            tracing::debug!(?error, "could not hide page elements");
                        }
                    });
                }
                Step::Scan => self.scan(&webview, job.url),
            }
        }
    }

    /// Collects the page's classes and ids, then queues hiding what generic
    /// rules match, plus the address-based selectors if step 1 had no effect.
    fn scan(&self, webview: &WebView, url: Url) {
        let hider = Rc::clone(&self.hider);
        let jobs = Rc::clone(&self.jobs);
        let page = webview.id();
        webview.evaluate_javascript(scan_script(), move |result| {
            let scan = match result {
                Ok(value) => parse_scan(value),
                Err(error) => {
                    tracing::debug!(?error, "could not read page classes");
                    return;
                }
            };
            let Some(scan) = scan else {
                tracing::debug!("page classes came back in an unexpected shape");
                return;
            };
            let mut selectors = hider.class_id_selectors(&url, &scan.found);
            if !scan.styled {
                selectors.extend(hider.page_selectors(&url));
            }
            if !selectors.is_empty() {
                let step = Step::Hide(selectors);
                jobs.borrow_mut().push(Job { page, url, step });
            }
        });
    }
}

/// An element hider that hides nothing.
impl ElementHider for crate::AllowAll {
    fn page_selectors(&self, _page_url: &Url) -> Vec<String> {
        Vec::new()
    }

    fn class_id_selectors(&self, _page_url: &Url, _found: &PageClasses) -> Vec<String> {
        Vec::new()
    }
}

/// Only web pages are filtered; internal and local pages are left alone.
fn is_web(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
}

/// Marks the style elements this module adds, so the scan can find them.
const STYLE_MARK: &str = "data-vbrowser-hide";

/// A script that adds a style sheet hiding `selectors`, one rule each so an
/// unsupported selector only drops its own rule. When the page's Content
/// Security Policy blocks it, the elements present now are hidden one by one
/// instead (scripted style changes are not subject to the policy).
fn hide_script(selectors: &[String]) -> String {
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
fn scan_script() -> String {
    format!(
        r#"((limit) => {{
  const classes = new Set();
  const ids = new Set();
  for (const element of document.querySelectorAll("[class],[id]")) {{
    if (element.id && ids.size < limit) ids.add(element.id);
    for (const name of element.classList) {{
      if (classes.size >= limit) break;
      classes.add(name);
    }}
  }}
  const own = document.querySelector("style[{STYLE_MARK}]");
  return [Array.from(classes), Array.from(ids), !!(own && own.sheet)];
}})({MAX_NAMES})"#
    )
}

/// Reads the scan script's result. The page may have changed the functions it
/// uses, so anything unexpected is dropped and sizes are bounded again.
fn parse_scan(value: JSValue) -> Option<Scan> {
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

    #[test]
    fn only_web_pages_are_filtered() {
        let web = |url: &str| is_web(&Url::parse(url).unwrap());
        assert!(web("https://news.example/"));
        assert!(web("http://news.example/"));
        assert!(!web("vbrowser://newtab"));
        assert!(!web("file:///tmp/a.html"));
        assert!(!web("data:text/html,a"));
    }
}
