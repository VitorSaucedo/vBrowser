//! Forced dark stylesheet injection for web pages that do not declare a native
//! dark color scheme.
//!
//! Uses `WebView::evaluate_javascript` with the same deferred queue pattern as
//! [`crate::cosmetic::Cosmetics`], so no evaluation starts synchronously inside
//! a Servo delegate callback.

use std::cell::RefCell;

use servo::{LoadStatus, WebView, WebViewId};
use url::Url;

use crate::js::js_string;

/// Element id for the injected `<style>` tag.
const STYLE_ID: &str = "__vb-force-dark";

/// Manages forced-dark CSS injection across open pages.
#[derive(Default)]
pub(crate) struct ForceDarkStyles {
    css: RefCell<Option<String>>,
    jobs: RefCell<Vec<WebViewId>>,
}

impl ForceDarkStyles {
    /// Sets the forced-dark stylesheet (`None` turns it off) and updates every
    /// currently open web page. Returns `true` if the active stylesheet changed.
    ///
    /// Must be called outside Servo delegate callbacks.
    pub(crate) fn set(&self, css: Option<&str>, webviews: &[WebView]) -> bool {
        let next = css.map(str::to_owned);
        {
            let mut current = self.css.borrow_mut();
            if *current == next {
                return false;
            }
            *current = next;
        }
        let script = self.current_script();
        for webview in webviews {
            if webview.url().as_ref().is_some_and(is_web) {
                evaluate(webview, script.clone());
            }
        }
        true
    }

    /// Queues injection when a web page reaches `HeadParsed` or `Complete`
    /// while forced dark mode is active.
    pub(crate) fn on_load_status(&self, webview: &WebView, status: LoadStatus) {
        if !matches!(status, LoadStatus::HeadParsed | LoadStatus::Complete) {
            return;
        }
        if self.css.borrow().is_none() {
            return;
        }
        if !webview.url().as_ref().is_some_and(is_web) {
            return;
        }
        let id = webview.id();
        let mut jobs = self.jobs.borrow_mut();
        if !jobs.contains(&id) {
            jobs.push(id);
        }
    }

    /// Forgets any queued work for a closed page.
    pub(crate) fn forget(&self, page: WebViewId) {
        self.jobs.borrow_mut().retain(|id| *id != page);
    }

    /// Runs queued forced-dark injections after Servo's event loop turn.
    pub(crate) fn run(&self, webview_of: impl Fn(WebViewId) -> Option<WebView>) {
        let jobs = std::mem::take(&mut *self.jobs.borrow_mut());
        if jobs.is_empty() {
            return;
        }
        let script = self.current_script();
        for page in jobs {
            let Some(webview) = webview_of(page) else {
                continue;
            };
            if webview.url().as_ref().is_some_and(is_web) {
                evaluate(&webview, script.clone());
            }
        }
    }

    fn current_script(&self) -> String {
        match self.css.borrow().as_deref() {
            Some(css) => apply_script(css),
            None => remove_script(),
        }
    }
}

fn evaluate(webview: &WebView, script: String) {
    webview.evaluate_javascript(script, |result| {
        if let Err(error) = result {
            tracing::debug!(?error, "could not update forced dark stylesheet");
        }
    });
}

/// Only web pages receive forced dark mode; internal (`vbrowser://`) pages
/// already follow the theme natively.
fn is_web(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
}

/// Script that injects or updates `#__vb-force-dark` unless the page declares
/// dark color-scheme support.
fn apply_script(css: &str) -> String {
    let css = js_string(css);
    format!(
        "(() => {{\
         const id = \"{STYLE_ID}\";\
         const root = document.documentElement;\
         if (!root) return;\
         const meta = document.querySelector('meta[name=\"color-scheme\" i]');\
         const declared = (meta && meta.content ? meta.content : \"\") + \" \" + \
           (getComputedStyle(root).colorScheme || \"\");\
         const existing = document.getElementById(id);\
         if (/\\bdark\\b/i.test(declared)) {{\
           if (existing) existing.remove();\
           return;\
         }}\
         const style = existing || document.createElement(\"style\");\
         style.id = id;\
         style.textContent = {css};\
         if (!existing) (document.head || root).appendChild(style);\
        }})();"
    )
}

/// Script that removes `#__vb-force-dark` when forced dark mode is turned off.
fn remove_script() -> String {
    format!(
        "(() => {{\
         const existing = document.getElementById(\"{STYLE_ID}\");\
         if (existing) existing.remove();\
        }})();"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_script_escapes_css_and_checks_color_scheme() {
        let script = apply_script("html { filter: invert(0.92); }\n/* \"quoted\" */");
        assert!(script.contains(STYLE_ID));
        assert!(script.contains("colorScheme"));
        assert!(script.contains(r#"\"quoted\""#));
        assert!(script.contains(r"\n"));
    }

    #[test]
    fn remove_script_removes_the_style_element() {
        let script = remove_script();
        assert!(script.contains(STYLE_ID));
        assert!(script.contains("existing.remove()"));
    }

    #[test]
    fn only_web_schemes_receive_forced_dark() {
        assert!(is_web(&Url::parse("https://example.com/").unwrap()));
        assert!(is_web(&Url::parse("http://example.com/").unwrap()));
        assert!(!is_web(&Url::parse("vbrowser://settings/").unwrap()));
        assert!(!is_web(&Url::parse("file:///tmp/a.html").unwrap()));
    }
}
