//! The settings page's API (`vbrowser://settings/api/…`) and the settings it
//! changes while the browser runs.
//!
//! - `GET settings` answers the current settings as JSON.
//! - `POST set?{key}={value}` changes one setting, saves it and answers the
//!   settings now in effect.
//!
//! Every value is a text in the form [`Settings::to_pairs`] gives, so the page
//! needs no knowledge of the rules: the browser validates.

use std::cell::Cell;
use std::fmt::Write as _;
use std::rc::Rc;

use vb_engine::{ApiCall, ApiMethod, ApiReply, InternalApi};
use vb_storage::{Database, Settings};

/// Host of the settings page, whose API this is.
const PAGE: &str = "settings";

/// The settings in effect, saved to the profile as they change.
#[derive(Debug)]
pub(crate) struct SettingsStore {
    settings: Cell<Settings>,
    /// `None` for a temporary profile: changes last until the browser closes.
    database: Option<Database>,
    changed: Cell<bool>,
}

impl SettingsStore {
    pub(crate) fn new(settings: Settings, database: Option<Database>) -> Self {
        Self {
            settings: Cell::new(settings),
            database,
            changed: Cell::new(false),
        }
    }

    /// The settings in effect.
    pub(crate) fn current(&self) -> Settings {
        self.settings.get()
    }

    /// The settings, if they changed since the last call.
    pub(crate) fn take_change(&self) -> Option<Settings> {
        self.changed.replace(false).then(|| self.current())
    }

    /// Validates and saves one change; nothing changes if either fails.
    fn set(&self, key: &str, value: &str) -> Result<Settings, ApiReply> {
        let mut settings = self.current();
        settings.set(key, value).map_err(|_| ApiReply::BadRequest)?;
        if let Some(database) = &self.database
            && let Err(error) = database.save_settings(&settings)
        {
            tracing::error!(%error, key, "could not save a setting");
            return Err(ApiReply::Failed);
        }
        tracing::debug!(key, "setting changed");
        self.settings.set(settings);
        self.changed.set(true);
        Ok(settings)
    }
}

/// Answers the settings page's calls with a shared [`SettingsStore`].
#[derive(Debug, Clone)]
pub(crate) struct SettingsApi(pub(crate) Rc<SettingsStore>);

impl InternalApi for SettingsApi {
    fn call(&self, call: &ApiCall<'_>) -> ApiReply {
        if call.page != PAGE {
            return ApiReply::NotFound;
        }
        match (call.endpoint, call.method) {
            ("settings", ApiMethod::Get) => ApiReply::Json(to_json(self.0.current())),
            ("set", ApiMethod::Post) => match call.params.as_slice() {
                [(key, value)] => self
                    .0
                    .set(key, value)
                    .map_or_else(|reply| reply, |settings| ApiReply::Json(to_json(settings))),
                _ => ApiReply::BadRequest,
            },
            ("settings" | "set", _) => ApiReply::BadRequest,
            _ => ApiReply::NotFound,
        }
    }
}

/// The settings as a JSON object of text values.
fn to_json(settings: Settings) -> String {
    let mut json = String::from("{");
    for (index, (key, value)) in settings.to_pairs().iter().enumerate() {
        if index > 0 {
            json.push(',');
        }
        push_json_string(&mut json, key);
        json.push(':');
        push_json_string(&mut json, value);
    }
    json.push('}');
    json
}

fn push_json_string(json: &mut String, text: &str) {
    json.push('"');
    for character in text.chars() {
        match character {
            '"' => json.push_str("\\\""),
            '\\' => json.push_str("\\\\"),
            // Writing to a String cannot fail.
            control if control.is_control() => {
                let _ = write!(json, "\\u{:04x}", u32::from(control));
            }
            other => json.push(other),
        }
    }
    json.push('"');
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use vb_storage::{Blocking, SearchProvider};

    use super::*;

    fn api(database: Option<Database>) -> SettingsApi {
        SettingsApi(Rc::new(SettingsStore::new(Settings::default(), database)))
    }

    fn call<'a>(
        page: &'a str,
        endpoint: &'a str,
        method: ApiMethod,
        params: &[(&'a str, &'a str)],
    ) -> ApiCall<'a> {
        ApiCall {
            page,
            endpoint,
            method,
            params: params
                .iter()
                .map(|(key, value)| (Cow::Borrowed(*key), Cow::Borrowed(*value)))
                .collect(),
        }
    }

    const DEFAULT_JSON: &str = r#"{"search":"google","blocking":"on","suspend_after_minutes":"20","max_live_tabs":"6","history":"on"}"#;

    #[test]
    fn reads_the_current_settings() {
        let reply = api(None).call(&call(PAGE, "settings", ApiMethod::Get, &[]));
        assert_eq!(reply, ApiReply::Json(DEFAULT_JSON.to_owned()));
    }

    #[test]
    fn a_change_is_applied_saved_and_reported_once() {
        let database = Database::in_memory().unwrap();
        let api = api(Some(database));
        let set = call(PAGE, "set", ApiMethod::Post, &[("search", "duckduckgo")]);
        let ApiReply::Json(json) = api.call(&set) else {
            panic!("expected the new settings");
        };
        assert!(json.contains(r#""search":"duckduckgo""#));
        assert_eq!(api.0.current().search, SearchProvider::DuckDuckGo);
        let saved = api.0.database.as_ref().unwrap().load_settings().unwrap();
        assert_eq!(saved.settings.search, SearchProvider::DuckDuckGo);
        assert_eq!(
            api.0.take_change().map(|s| s.search),
            Some(SearchProvider::DuckDuckGo)
        );
        assert_eq!(api.0.take_change(), None);
    }

    #[test]
    fn a_temporary_profile_applies_changes_without_saving() {
        let api = api(None);
        let set = call(PAGE, "set", ApiMethod::Post, &[("blocking", "off")]);
        assert!(matches!(api.call(&set), ApiReply::Json(_)));
        assert_eq!(api.0.current().blocking, Blocking::Off);
    }

    #[test]
    fn invalid_changes_are_refused_and_change_nothing() {
        let api = api(None);
        for params in [
            &[("search", "altavista")][..],
            &[("theme", "dark")][..],
            &[("max_live_tabs", "0")][..],
            &[][..],
            &[("search", "google"), ("blocking", "off")][..],
        ] {
            let reply = api.call(&call(PAGE, "set", ApiMethod::Post, params));
            assert_eq!(reply, ApiReply::BadRequest, "{params:?}");
        }
        assert_eq!(api.0.current(), Settings::default());
        assert_eq!(api.0.take_change(), None);
    }

    #[test]
    fn wrong_methods_and_unknown_endpoints_are_refused() {
        let api = api(None);
        let get_set = call(PAGE, "set", ApiMethod::Get, &[("blocking", "off")]);
        assert_eq!(api.call(&get_set), ApiReply::BadRequest);
        assert_eq!(api.0.current(), Settings::default());
        let post_read = call(PAGE, "settings", ApiMethod::Post, &[]);
        assert_eq!(api.call(&post_read), ApiReply::BadRequest);
        let unknown = call(PAGE, "passwords", ApiMethod::Get, &[]);
        assert_eq!(api.call(&unknown), ApiReply::NotFound);
        let other_page = call("newtab", "settings", ApiMethod::Get, &[]);
        assert_eq!(api.call(&other_page), ApiReply::NotFound);
    }

    #[test]
    fn json_strings_are_escaped() {
        let mut json = String::new();
        push_json_string(&mut json, "a\"b\\c\n");
        assert_eq!(json, r#""a\"b\\c\u000a""#);
    }
}
