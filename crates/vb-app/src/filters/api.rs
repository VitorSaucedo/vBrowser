//! The settings page's view of filter list updates
//! (`vbrowser://settings/api/…`):
//!
//! - `GET filter_lists` answers the lists in use and how updates stand:
//!   `{"state":"idle"|"checking"|"unavailable","source":"bundled"|"downloaded",
//!   "lists":[{"title","version","checked","last"}]}`, where `checked` is
//!   the last successful check in milliseconds since the epoch (or `null`)
//!   and `last` how this session's last check went (`updated`, `unchanged`,
//!   `failed` or empty).
//! - `POST update_filters` checks every list now and answers the same.
//!
//! Turning automatic updates on or off is the `filter_updates` setting.

use std::fmt::Write as _;

use vb_engine::{ApiCall, ApiMethod, ApiReply, InternalApi};
use vb_shield::FilterList;

use super::schedule::{LastCheck, Source};
use super::{Filters, State};
use crate::json;

impl State {
    fn to_json(&self) -> String {
        let state = match (&self.round, &self.dir) {
            (Some(_), _) => "checking",
            (None, Some(_)) => "idle",
            (None, None) => "unavailable",
        };
        let source = match self.source {
            Source::Bundled => "bundled",
            Source::Downloaded => "downloaded",
        };
        let mut out = String::from("{");
        json::push_key(&mut out, "state");
        json::push_string(&mut out, state);
        out.push(',');
        json::push_key(&mut out, "source");
        json::push_string(&mut out, source);
        out.push(',');
        json::push_key(&mut out, "lists");
        out.push('[');
        for (index, list) in FilterList::ALL.into_iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            self.push_list(&mut out, list);
        }
        out.push_str("]}");
        out
    }

    fn push_list(&self, out: &mut String, list: FilterList) {
        let facts = self.lists.in_effect(list, self.source);
        let last = match self.lists.last(list) {
            Some(LastCheck::Updated) => "updated",
            Some(LastCheck::Unchanged) => "unchanged",
            Some(LastCheck::Failed) => "failed",
            None => "",
        };
        out.push('{');
        json::push_key(out, "title");
        json::push_string(out, list.title());
        out.push(',');
        json::push_key(out, "version");
        json::push_string(out, &facts.version.to_string());
        out.push(',');
        json::push_key(out, "checked");
        match self.lists.checked_at(list) {
            Some(at) => {
                // Writing to a `String` cannot fail.
                let _ = write!(out, "{}", at.0);
            }
            None => out.push_str("null"),
        }
        out.push(',');
        json::push_key(out, "last");
        json::push_string(out, last);
        out.push('}');
    }
}

impl InternalApi for Filters {
    fn call(&self, call: &ApiCall<'_>) -> ApiReply {
        self.poll();
        match (call.endpoint, call.method) {
            ("filter_lists", ApiMethod::Get) => ApiReply::Json(self.0.borrow().to_json()),
            ("update_filters", ApiMethod::Post) => {
                let mut state = self.0.borrow_mut();
                if state.dir.is_none() {
                    return ApiReply::Failed;
                }
                state.start_round(true);
                ApiReply::Json(state.to_json())
            }
            ("filter_lists" | "update_filters", _) => ApiReply::BadRequest,
            _ => ApiReply::NotFound,
        }
    }
}
