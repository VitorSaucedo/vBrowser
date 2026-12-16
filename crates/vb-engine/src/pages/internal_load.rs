//! Requests for internal content (`vbrowser://`) made by a page.

use servo::{WebResourceLoad, WebResourceResponse, WebView};

use super::Pages;
use crate::api::{self, Access, Requested};
use crate::responses::respond;

impl Pages {
    /// Lets an internal request load, answers an API call, or refuses it.
    pub(super) fn load_internal(&self, webview: &WebView, load: WebResourceLoad) {
        let request = load.request();
        let shown = webview.url();
        let reply = {
            let documents = self.documents.borrow();
            let access = api::access(Requested {
                url: request.url.as_url(),
                method: &request.method,
                main_frame: request.is_for_main_frame,
                shown: shown.as_ref(),
                document: documents.get(&webview.id()),
            });
            match access {
                Access::Web | Access::Allow => return,
                Access::Deny => None,
                Access::Api(call) => Some(self.api.call(&call)),
            }
        };
        let url = request.url.as_url().clone();
        match reply {
            Some(reply) => respond(load, url, reply),
            None => {
                tracing::debug!("refused a web page's request for internal content");
                load.intercept(WebResourceResponse::new(url)).cancel();
            }
        }
    }
}
