//! Records visited pages and answers the history page's API
//! (`vbrowser://history/api/…`):
//!
//! - `GET visits?text=…&before_time=…&before_id=…` lists visits, newest first,
//!   [`PAGE_SIZE`] at a time; `more` tells whether older ones exist.
//! - `POST delete?id=…` deletes one visit; `POST clear` deletes them all.
//!
//! Only web pages (`http`, `https`) are recorded, and only while the history
//! setting is on. Nothing is recorded without a profile database.

use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use vb_engine::{ApiCall, ApiMethod, ApiReply, InternalApi, PageState, Url};
use vb_storage::{Database, HistoryQuery, HistoryRecording, Timestamp, Visit, VisitId};

use crate::json;
use crate::settings_api::SettingsStore;

/// Host of the history page, whose API this is.
const PAGE: &str = "history";

/// Visits per page of the history list.
const PAGE_SIZE: u32 = 100;

/// Visits older than this many days are deleted at startup.
pub(crate) const RETENTION_DAYS: u32 = 90;

/// The current time.
pub(crate) fn now() -> Timestamp {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis());
    Timestamp(i64::try_from(millis).unwrap_or(i64::MAX))
}

/// Whether visits to `url` are recorded: web pages only, not internal pages,
/// files or `data:` addresses.
fn recordable(url: &str) -> bool {
    Url::parse(url).is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
}

/// The browsing history: what records visits and what the history page reads.
#[derive(Debug, Clone)]
pub(crate) struct History {
    /// `None` for a temporary profile: nothing is recorded or listed.
    database: Option<Rc<Database>>,
    settings: Rc<SettingsStore>,
}

impl History {
    pub(crate) fn new(database: Option<Rc<Database>>, settings: Rc<SettingsStore>) -> Self {
        Self { database, settings }
    }

    /// Deletes visits older than [`RETENTION_DAYS`] before `now`.
    pub(crate) fn prune(&self, now: Timestamp) {
        let Some(database) = &self.database else {
            return;
        };
        match database.prune_history(now.minus_days(RETENTION_DAYS)) {
            Ok(deleted) => tracing::debug!(deleted, "old history pruned"),
            Err(error) => tracing::warn!(%error, "could not prune old history"),
        }
    }

    /// Records the page `state` shows as visited at `now`.
    pub(crate) fn page_loaded(&self, state: &PageState, now: Timestamp) {
        let (Some(database), Some(url)) = (self.recorder(), state.url.as_deref()) else {
            return;
        };
        if !recordable(url) {
            return;
        }
        if let Err(error) = database.add_visit(url, state.title.as_deref(), now) {
            tracing::warn!(%error, "could not record a visit");
        }
    }

    /// Records the title `state` shows for its latest visit.
    pub(crate) fn title_changed(&self, state: &PageState) {
        let (Some(database), Some(url), Some(title)) = (
            self.recorder(),
            state.url.as_deref(),
            state.title.as_deref(),
        ) else {
            return;
        };
        if !recordable(url) {
            return;
        }
        if let Err(error) = database.set_title(url, title) {
            tracing::warn!(%error, "could not record a page title");
        }
    }

    /// The database to record into, if recording is on.
    fn recorder(&self) -> Option<&Database> {
        let on = self.settings.current().history == HistoryRecording::On;
        self.database.as_deref().filter(|_| on)
    }

    fn list(&self, call: &ApiCall<'_>) -> ApiReply {
        let Some(query) = list_query(call) else {
            return ApiReply::BadRequest;
        };
        let Some(database) = &self.database else {
            return ApiReply::Json(visits_json(&[], false));
        };
        let wanted = query.limit;
        let query = HistoryQuery {
            limit: wanted + 1,
            ..query
        };
        match database.visits(&query) {
            Ok(mut visits) => {
                let more = visits.len() > wanted as usize;
                visits.truncate(wanted as usize);
                ApiReply::Json(visits_json(&visits, more))
            }
            Err(error) => failed(&error),
        }
    }

    fn change(
        &self,
        change: impl FnOnce(&Database) -> Result<(), vb_storage::StorageError>,
    ) -> ApiReply {
        match self.database.as_deref().map_or(Ok(()), change) {
            Ok(()) => ApiReply::Json("{}".to_owned()),
            Err(error) => failed(&error),
        }
    }
}

impl InternalApi for History {
    fn call(&self, call: &ApiCall<'_>) -> ApiReply {
        if call.page != PAGE {
            return ApiReply::NotFound;
        }
        match (call.endpoint, call.method) {
            ("visits", ApiMethod::Get) => self.list(call),
            ("delete", ApiMethod::Post) => match param(call, "id").and_then(|id| id.parse().ok()) {
                Some(id) => self.change(|database| database.delete_visit(VisitId(id))),
                None => ApiReply::BadRequest,
            },
            ("clear", ApiMethod::Post) => self.change(Database::clear_history),
            ("visits" | "delete" | "clear", _) => ApiReply::BadRequest,
            _ => ApiReply::NotFound,
        }
    }
}

fn failed(error: &vb_storage::StorageError) -> ApiReply {
    tracing::error!(%error, "history request failed");
    ApiReply::Failed
}

fn param<'a>(call: &'a ApiCall<'_>, name: &str) -> Option<&'a str> {
    call.params
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_ref())
}

/// The list query in `call`: optional `text`, and `before_time` with
/// `before_id` together or not at all.
fn list_query(call: &ApiCall<'_>) -> Option<HistoryQuery> {
    let number = |name| param(call, name).map(str::parse::<i64>);
    let before = match (number("before_time"), number("before_id")) {
        (None, None) => None,
        (Some(Ok(time)), Some(Ok(id))) => Some((Timestamp(time), VisitId(id))),
        _ => return None,
    };
    Some(HistoryQuery {
        text: param(call, "text").map(str::to_owned),
        before,
        limit: PAGE_SIZE,
    })
}

fn visits_json(visits: &[Visit], more: bool) -> String {
    let mut out = String::from("{\"visits\":[");
    for (index, visit) in visits.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push('{');
        json::push_key(&mut out, "id");
        out.push_str(&visit.id.0.to_string());
        out.push(',');
        json::push_key(&mut out, "url");
        json::push_string(&mut out, &visit.url);
        out.push(',');
        json::push_key(&mut out, "title");
        match &visit.title {
            Some(title) => json::push_string(&mut out, title),
            None => out.push_str("null"),
        }
        out.push(',');
        json::push_key(&mut out, "time");
        out.push_str(&visit.visited_at.0.to_string());
        out.push('}');
    }
    out.push_str("],");
    json::push_key(&mut out, "more");
    out.push_str(if more { "true" } else { "false" });
    out.push('}');
    out
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use vb_engine::LoadState;
    use vb_storage::Settings;

    use super::*;

    fn history(recording: HistoryRecording) -> History {
        let settings = Settings {
            history: recording,
            ..Settings::default()
        };
        let database = Rc::new(Database::in_memory().unwrap());
        let store = Rc::new(SettingsStore::new(settings, Some(Rc::clone(&database))));
        History::new(Some(database), store)
    }

    fn state(url: &str, title: Option<&str>) -> PageState {
        PageState {
            url: Some(url.to_owned()),
            title: title.map(str::to_owned),
            load: LoadState::Loaded,
            can_go_back: false,
            can_go_forward: false,
            blocked: 0,
        }
    }

    fn call<'a>(
        endpoint: &'a str,
        method: ApiMethod,
        params: &[(&'a str, &'a str)],
    ) -> ApiCall<'a> {
        ApiCall {
            page: PAGE,
            endpoint,
            method,
            params: params
                .iter()
                .map(|(key, value)| (Cow::Borrowed(*key), Cow::Borrowed(*value)))
                .collect(),
        }
    }

    fn listed(history: &History, params: &[(&str, &str)]) -> String {
        match history.call(&call("visits", ApiMethod::Get, params)) {
            ApiReply::Json(json) => json,
            other => panic!("expected visits, got {other:?}"),
        }
    }

    #[test]
    fn web_pages_are_recorded_with_their_titles() {
        let history = history(HistoryRecording::On);
        history.page_loaded(&state("https://a.example/", None), Timestamp(7));
        history.title_changed(&state("https://a.example/", Some("A \"quoted\"")));
        let id = history
            .database
            .as_ref()
            .unwrap()
            .visits(&HistoryQuery {
                limit: 1,
                ..HistoryQuery::default()
            })
            .unwrap()[0]
            .id
            .0;
        assert_eq!(
            listed(&history, &[]),
            format!(
                r#"{{"visits":[{{"id":{id},"url":"https://a.example/","title":"A \"quoted\"","time":7}}],"more":false}}"#
            )
        );
    }

    #[test]
    fn internal_pages_and_other_schemes_are_not_recorded() {
        let history = history(HistoryRecording::On);
        for url in [
            "vbrowser://newtab/",
            "file:///etc/passwd",
            "data:text/html,x",
            "not a url",
        ] {
            history.page_loaded(&state(url, Some("x")), Timestamp(1));
        }
        assert_eq!(listed(&history, &[]), r#"{"visits":[],"more":false}"#);
    }

    #[test]
    fn nothing_is_recorded_while_the_setting_is_off() {
        let history = history(HistoryRecording::Off);
        history.page_loaded(&state("https://a.example/", None), Timestamp(1));
        assert_eq!(listed(&history, &[]), r#"{"visits":[],"more":false}"#);
    }

    #[test]
    fn a_temporary_profile_records_and_lists_nothing() {
        let store = Rc::new(SettingsStore::new(Settings::default(), None));
        let history = History::new(None, store);
        history.page_loaded(&state("https://a.example/", None), Timestamp(1));
        assert_eq!(listed(&history, &[]), r#"{"visits":[],"more":false}"#);
        let clear = history.call(&call("clear", ApiMethod::Post, &[]));
        assert_eq!(clear, ApiReply::Json("{}".to_owned()));
    }

    #[test]
    fn lists_page_through_older_visits() {
        let history = history(HistoryRecording::On);
        for at in 0..=i64::from(PAGE_SIZE) {
            history.page_loaded(
                &state(&format!("https://{at}.example/"), None),
                Timestamp(at),
            );
        }
        let first = listed(&history, &[]);
        assert!(first.ends_with(r#""more":true}"#));
        assert!(
            !first.contains(r#""time":0}"#),
            "the oldest visit is on the next page"
        );
        let oldest_shown = Timestamp(1);
        let id = history
            .database
            .as_ref()
            .unwrap()
            .visits(&HistoryQuery {
                limit: 200,
                ..HistoryQuery::default()
            })
            .unwrap()
            .into_iter()
            .find(|visit| visit.visited_at == oldest_shown)
            .unwrap()
            .id
            .0
            .to_string();
        let next = listed(&history, &[("before_time", "1"), ("before_id", &id)]);
        assert!(next.contains(r#""time":0}"#) && next.ends_with(r#""more":false}"#));
    }

    #[test]
    fn text_filters_the_list() {
        let history = history(HistoryRecording::On);
        history.page_loaded(&state("https://servo.org/", Some("Servo")), Timestamp(1));
        history.page_loaded(&state("https://rust-lang.org/", None), Timestamp(2));
        let found = listed(&history, &[("text", "servo")]);
        assert!(found.contains("servo.org") && !found.contains("rust-lang"));
    }

    #[test]
    fn visits_are_deleted_one_by_one_or_all() {
        let history = history(HistoryRecording::On);
        history.page_loaded(&state("https://a.example/", None), Timestamp(1));
        history.page_loaded(&state("https://b.example/", None), Timestamp(2));
        let database = history.database.as_ref().unwrap();
        let all = HistoryQuery {
            limit: 10,
            ..HistoryQuery::default()
        };
        let id = database.visits(&all).unwrap()[0].id.0.to_string();
        let delete = history.call(&call("delete", ApiMethod::Post, &[("id", &id)]));
        assert_eq!(delete, ApiReply::Json("{}".to_owned()));
        assert_eq!(database.visits(&all).unwrap().len(), 1);
        history.call(&call("clear", ApiMethod::Post, &[]));
        assert!(database.visits(&all).unwrap().is_empty());
    }

    #[test]
    fn malformed_calls_are_refused() {
        let history = history(HistoryRecording::On);
        for (endpoint, method, params) in [
            ("visits", ApiMethod::Get, &[("before_time", "1")][..]),
            (
                "visits",
                ApiMethod::Get,
                &[("before_time", "x"), ("before_id", "1")][..],
            ),
            ("visits", ApiMethod::Post, &[][..]),
            ("delete", ApiMethod::Post, &[][..]),
            ("delete", ApiMethod::Post, &[("id", "one")][..]),
            ("clear", ApiMethod::Get, &[][..]),
        ] {
            let reply = history.call(&call(endpoint, method, params));
            assert_eq!(reply, ApiReply::BadRequest, "{endpoint} {params:?}");
        }
        let unknown = history.call(&call("export", ApiMethod::Get, &[]));
        assert_eq!(unknown, ApiReply::NotFound);
    }

    #[test]
    fn pruning_keeps_the_last_ninety_days() {
        let history = history(HistoryRecording::On);
        let now = Timestamp(1_000 * 24 * 60 * 60 * 1000);
        history.page_loaded(&state("https://old.example/", None), now.minus_days(91));
        history.page_loaded(&state("https://new.example/", None), now.minus_days(89));
        history.prune(now);
        let left = listed(&history, &[]);
        assert!(left.contains("new.example") && !left.contains("old.example"));
    }
}
