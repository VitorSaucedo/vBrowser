//! Element hiding hook (cosmetic filtering): the engine asks an
//! [`ElementHider`] which elements of a page to hide, and hides them with a
//! style sheet injected into the page.
//!
//! Servo only injects the same user content into every page, so per-page
//! styles go through `WebView::evaluate_javascript`:
//!
//! 1. when the page's `<head>` is parsed, hide what its address alone tells;
//! 2. when it finished loading, collect the classes and ids it uses and hide
//!    what generic rules say about them, and start watching for elements
//!    added later;
//! 3. a few times after loading and after each interaction
//!    ([`schedule`]), hide what generic rules say about the classes and ids
//!    that appeared since.
//!
//! Frames whose load was blocked are hidden as well, so they leave no empty
//! box behind.
//!
//! Servo runs evaluation callbacks while its evaluator is borrowed, so no
//! evaluation may start from inside one: every step is queued and started by
//! [`Cosmetics::run`] after Servo's event loop turn.

mod schedule;
mod scripts;

use std::cell::RefCell;
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher as _;
use std::rc::Rc;
use std::time::Instant;

use servo::{LoadStatus, WebView, WebViewId};
use url::Url;

use self::schedule::Rescans;
use self::scripts::{
    collapse_script, hide_script, parse_rescan, parse_scan, rescan_script, scan_script,
};

/// Most blocked frame addresses remembered per page between two runs.
const MAX_BLOCKED_FRAMES: usize = 64;

/// The classes and ids found in a page, for generic hiding rules.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageClasses {
    /// Distinct `class` names, at most a few thousand.
    pub classes: Vec<String>,
    /// Distinct `id` values, at most a few thousand.
    pub ids: Vec<String>,
}

impl PageClasses {
    fn is_empty(&self) -> bool {
        self.classes.is_empty() && self.ids.is_empty()
    }
}

/// Decides which elements of a page to hide, as CSS selectors. Called on the
/// UI thread when a page loads and when it adds elements.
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
    /// Collect the page's classes and ids, and start watching it.
    Scan,
    /// Collect the classes and ids that appeared since the last look.
    Rescan,
    /// Hide the frames at these addresses, whose load was blocked.
    Collapse(Vec<String>),
}

/// Runs the hiding steps for every page.
pub(crate) struct Cosmetics {
    hider: Rc<dyn ElementHider>,
    jobs: Rc<RefCell<Vec<Job>>>,
    rescans: RefCell<Rescans<WebViewId>>,
    /// Where the scan script keeps what it watches, in each page's `window`:
    /// a name drawn at random per run, so pages cannot rely on it.
    key: String,
}

impl Cosmetics {
    pub(crate) fn new(hider: Rc<dyn ElementHider>) -> Self {
        Self {
            hider,
            jobs: Rc::default(),
            rescans: RefCell::default(),
            key: format!("__vb{:016x}", RandomState::new().hash_one(0_u8)),
        }
    }

    /// Queues the step that matches a page's new load status.
    pub(crate) fn on_load_status(&self, webview: &WebView, status: LoadStatus) {
        if status == LoadStatus::Started {
            self.rescans.borrow_mut().forget(webview.id());
        }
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
            LoadStatus::Complete => {
                self.rescans
                    .borrow_mut()
                    .loaded(webview.id(), url.clone(), Instant::now());
                Step::Scan
            }
            LoadStatus::Started | LoadStatus::Stopped => return,
        };
        self.push(webview.id(), url, step);
    }

    /// The user clicked, scrolled or typed in `webview`, which often makes
    /// it add content: look for new elements soon.
    pub(crate) fn on_interaction(&self, webview: &WebView) {
        if let Some(url) = webview.url().filter(is_web) {
            self.rescans
                .borrow_mut()
                .interacted(webview.id(), url, Instant::now());
        }
    }

    /// A frame of `webview` at `frame` was blocked: hide its element.
    /// Called from Servo's resource callback, so it only queues the step.
    pub(crate) fn on_frame_blocked(&self, webview: &WebView, frame: &Url) {
        let Some(url) = webview.url().filter(is_web) else {
            return;
        };
        let mut frame = frame.clone();
        frame.set_fragment(None);
        let mut jobs = self.jobs.borrow_mut();
        let queued = jobs.iter_mut().find_map(|job| match &mut job.step {
            Step::Collapse(frames) if job.page == webview.id() && job.url == url => Some(frames),
            _ => None,
        });
        match queued {
            Some(frames) if frames.len() < MAX_BLOCKED_FRAMES => frames.push(frame.into()),
            Some(_) => {}
            None => jobs.push(Job {
                page: webview.id(),
                url,
                step: Step::Collapse(vec![frame.into()]),
            }),
        }
    }

    /// Forgets a closed page.
    pub(crate) fn forget(&self, page: WebViewId) {
        self.rescans.borrow_mut().forget(page);
    }

    /// When the next rescan is due, if any.
    pub(crate) fn next_deadline(&self) -> Option<Instant> {
        self.rescans.borrow().next_deadline()
    }

    /// Starts the queued steps, and the rescans due now, whose page still
    /// shows the same address. Call after each Servo event loop turn and
    /// when a deadline passes, never from a Servo callback.
    pub(crate) fn run(&self, webview_of: impl Fn(WebViewId) -> Option<WebView>) {
        let due = self.rescans.borrow_mut().take_due(Instant::now());
        for (page, url) in due {
            self.push(page, url, Step::Rescan);
        }
        let jobs = std::mem::take(&mut *self.jobs.borrow_mut());
        for job in jobs {
            let Some(webview) = webview_of(job.page) else {
                self.forget(job.page);
                continue;
            };
            if webview.url().as_ref() != Some(&job.url) {
                continue;
            }
            match job.step {
                Step::Hide(selectors) => {
                    tracing::debug!(selectors = selectors.len(), "hiding page elements");
                    evaluate(&webview, hide_script(&selectors), "hide page elements");
                }
                Step::Collapse(frames) => {
                    tracing::debug!(frames = frames.len(), "hiding blocked frames");
                    evaluate(&webview, collapse_script(&frames), "hide blocked frames");
                }
                Step::Scan => self.scan(&webview, job.url),
                Step::Rescan => self.rescan(&webview, job.url),
            }
        }
    }

    fn push(&self, page: WebViewId, url: Url, step: Step) {
        self.jobs.borrow_mut().push(Job { page, url, step });
    }

    /// Collects the page's classes and ids, then queues hiding what generic
    /// rules match, plus the address-based selectors if step 1 had no effect.
    fn scan(&self, webview: &WebView, url: Url) {
        let hider = Rc::clone(&self.hider);
        let jobs = Rc::clone(&self.jobs);
        let page = webview.id();
        webview.evaluate_javascript(scan_script(&self.key), move |result| {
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

    /// Collects the classes and ids that appeared since the last look, then
    /// queues hiding what generic rules match.
    fn rescan(&self, webview: &WebView, url: Url) {
        let hider = Rc::clone(&self.hider);
        let jobs = Rc::clone(&self.jobs);
        let page = webview.id();
        webview.evaluate_javascript(rescan_script(&self.key), move |result| {
            let Some(found) = result.ok().and_then(parse_rescan) else {
                return;
            };
            if found.is_empty() {
                return;
            }
            let selectors = hider.class_id_selectors(&url, &found);
            tracing::debug!(
                names = found.classes.len() + found.ids.len(),
                selectors = selectors.len(),
                "new page elements"
            );
            if !selectors.is_empty() {
                let step = Step::Hide(selectors);
                jobs.borrow_mut().push(Job { page, url, step });
            }
        });
    }
}

fn evaluate(webview: &WebView, script: String, what: &'static str) {
    webview.evaluate_javascript(script, move |result| {
        if let Err(error) = result {
            tracing::debug!(?error, "could not {what}");
        }
    });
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_pages_are_filtered() {
        let web = |url: &str| is_web(&Url::parse(url).unwrap());
        assert!(web("https://news.example/"));
        assert!(web("http://news.example/"));
        assert!(!web("vbrowser://newtab"));
        assert!(!web("file:///tmp/a.html"));
        assert!(!web("data:text/html,a"));
    }

    #[test]
    fn found_names_know_when_they_are_empty() {
        assert!(PageClasses::default().is_empty());
        let found = PageClasses {
            classes: Vec::new(),
            ids: vec!["ad".to_owned()],
        };
        assert!(!found.is_empty());
    }
}
