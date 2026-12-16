//! Routes internal page API calls to the page that owns them.

use vb_engine::{ApiCall, ApiReply, InternalApi};

use crate::history::History;
use crate::settings_api::SettingsApi;

/// Every internal page's API.
#[derive(Debug)]
pub(crate) struct BrowserApi {
    pub(crate) settings: SettingsApi,
    pub(crate) history: History,
}

impl InternalApi for BrowserApi {
    fn call(&self, call: &ApiCall<'_>) -> ApiReply {
        match call.page {
            "settings" => self.settings.call(call),
            "history" => self.history.call(call),
            _ => ApiReply::NotFound,
        }
    }
}
