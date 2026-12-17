//! Routes internal page API calls to the page that owns them.

use vb_engine::{ApiCall, ApiReply, InternalApi};

use crate::bookmarks::Bookmarks;
use crate::filters::Filters;
use crate::history::History;
use crate::settings_api::SettingsApi;
use crate::site_exceptions::SiteExceptions;

/// Every internal page's API.
#[derive(Debug)]
pub(crate) struct BrowserApi {
    pub(crate) settings: SettingsApi,
    pub(crate) history: History,
    pub(crate) bookmarks: Bookmarks,
    pub(crate) sites: SiteExceptions,
    pub(crate) filters: Filters,
}

impl InternalApi for BrowserApi {
    fn call(&self, call: &ApiCall<'_>) -> ApiReply {
        match (call.page, call.endpoint) {
            ("settings", "site_exceptions" | "remove_site_exception") => self.sites.call(call),
            ("settings", "filter_lists" | "update_filters") => self.filters.call(call),
            ("settings", _) => self.settings.call(call),
            ("history", _) => self.history.call(call),
            ("bookmarks" | "newtab", _) => self.bookmarks.call(call),
            _ => ApiReply::NotFound,
        }
    }
}
