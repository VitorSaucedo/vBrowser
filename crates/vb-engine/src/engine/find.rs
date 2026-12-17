//! Find in page (see [`crate::find`]).

use std::rc::Rc;

use super::Engine;
use crate::find::{clear_script, find_script, parse_matches};
use crate::{EngineEvent, FindRequest, FindTarget, PageId};

impl Engine {
    /// Finds `query` in `page`, selects the `target` match and scrolls to
    /// it. The answer arrives later as [`EngineEvent::FindResult`] carrying
    /// `request`. Case and accents are ignored. Only the page's main
    /// document is searched, not its frames or form fields.
    pub fn find(&self, page: PageId, query: &str, target: FindTarget, request: FindRequest) {
        let Some(webview) = self.pages.get(page) else {
            return;
        };
        let pages = Rc::clone(&self.pages);
        webview.evaluate_javascript(find_script(query, target), move |result| {
            let matches = match result {
                Ok(value) => parse_matches(value),
                Err(error) => {
                    tracing::debug!(?error, "could not search the page");
                    None
                }
            };
            pages.report_event(EngineEvent::FindResult {
                page,
                request,
                matches,
            });
        });
    }

    /// Removes the selection the last search of `query` left in `page`,
    /// unless the user selected something else since.
    pub fn stop_finding(&self, page: PageId, query: &str) {
        if let Some(webview) = self.pages.get(page) {
            webview.evaluate_javascript(clear_script(query), |result| {
                if let Err(error) = result {
                    tracing::debug!(?error, "could not clear the search selection");
                }
            });
        }
    }
}
