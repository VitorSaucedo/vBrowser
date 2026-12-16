//! Routes internal page API calls to the page that owns them.

use vb_engine::{ApiCall, ApiReply, InternalApi};

use crate::history::History;
use crate::settings_api::SettingsApi;
use crate::site_exceptions::SiteExceptions;

/// Every internal page's API.
#[derive(Debug)]
pub(crate) struct BrowserApi {
    pub(crate) settings: SettingsApi,
    pub(crate) history: History,
    pub(crate) sites: SiteExceptions,
}

impl InternalApi for BrowserApi {
    fn call(&self, call: &ApiCall<'_>) -> ApiReply {
        match (call.page, call.endpoint) {
            ("settings", "site_exceptions" | "remove_site_exception") => self.sites.call(call),
            ("settings", _) => self.settings.call(call),
            ("history", _) => self.history.call(call),
            _ => ApiReply::NotFound,
        }
    }
}
