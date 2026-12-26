//! Bookmarks: the star in the address field, and the API of the bookmarks
//! page (`vbrowser://bookmarks/api/…`) and of the new tab page's shortcuts
//! (`vbrowser://newtab/api/…`):
//!
//! - `GET bookmarks/api/list?text=…` lists bookmarks matching the text,
//!   newest first;
//! - `POST bookmarks/api/rename?id=…&title=…` renames one;
//! - `POST bookmarks/api/delete?id=…` deletes one;
//! - `GET bookmarks/api/transfer` reports import/export dialog progress;
//! - `POST bookmarks/api/import` opens a file dialog to import `bookmarks.html`;
//! - `POST bookmarks/api/export` opens a save dialog to export `bookmarks.html`;
//! - `GET newtab/api/bookmarks` lists the newest [`NEW_TAB_SHORTCUTS`].
//!
//! Only web pages (`http`, `https`) can be bookmarked. Nothing is saved
//! without a profile database.

use std::cell::RefCell;
use std::rc::Rc;

use vb_engine::{ApiCall, ApiMethod, ApiReply, InternalApi, Url};
use vb_storage::{Bookmark, BookmarkId, Database, StorageError, Timestamp};

use crate::bookmarks_transfer::BookmarkTransfer;
use crate::json;
use crate::settings_api::SettingsStore;

/// Host of the bookmarks page.
const PAGE: &str = "bookmarks";

/// Host of the new tab page, which shows bookmarks as shortcuts.
const NEW_TAB: &str = "newtab";

/// Most bookmarks the bookmarks page lists at once.
const LIST_LIMIT: u32 = 1000;

/// Bookmarks shown as shortcuts on the new tab page.
const NEW_TAB_SHORTCUTS: u32 = 8;

/// Longest name kept, in characters: page titles come from the web.
const TITLE_MAX_CHARS: usize = 300;

/// Whether `url` can be bookmarked: web pages only, not internal pages,
/// files or `data:` addresses.
fn bookmarkable(url: &str) -> bool {
    Url::parse(url).is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
}

/// `title` trimmed and cut to [`TITLE_MAX_CHARS`]; `None` when blank.
fn clean_title(title: &str) -> Option<String> {
    let title = title.trim();
    (!title.is_empty()).then(|| title.chars().take(TITLE_MAX_CHARS).collect())
}

/// Whether one address is a bookmark, remembered so the star in the bar
/// does not read the database on every frame.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Known {
    url: String,
    bookmarked: bool,
}

/// The saved bookmarks. Clones share the database and what they remember.
#[derive(Debug, Clone)]
pub(crate) struct Bookmarks {
    /// `None` for a temporary profile: nothing can be bookmarked.
    database: Option<Rc<Database>>,
    settings: Rc<SettingsStore>,
    known: Rc<RefCell<Option<Known>>>,
    transfer: Rc<RefCell<BookmarkTransfer>>,
}

impl Bookmarks {
    pub(crate) fn new(database: Option<Rc<Database>>, settings: Rc<SettingsStore>) -> Self {
        Self {
            database,
            settings,
            known: Rc::default(),
            transfer: Rc::default(),
        }
    }

    /// Whether `url` is a bookmark; `None` when it cannot be one, so the bar
    /// shows no star.
    pub(crate) fn is_bookmarked(&self, url: &str) -> Option<bool> {
        let database = self.database.as_deref()?;
        if !bookmarkable(url) {
            return None;
        }
        if let Some(known) = self.known.borrow().as_ref()
            && known.url == url
        {
            return Some(known.bookmarked);
        }
        let bookmarked = match database.bookmark_for(url) {
            Ok(found) => found.is_some(),
            Err(error) => {
                tracing::warn!(%error, "could not read a bookmark");
                return None;
            }
        };
        *self.known.borrow_mut() = Some(Known {
            url: url.to_owned(),
            bookmarked,
        });
        Some(bookmarked)
    }

    /// Bookmarks `url` with `title` (or its address, when it has none), or
    /// removes its bookmark if it has one.
    pub(crate) fn toggle(&self, url: &str, title: Option<&str>, now: Timestamp) {
        let Some(database) = self.database.as_deref() else {
            return;
        };
        if !bookmarkable(url) {
            return;
        }
        let result = match database.bookmark_for(url) {
            Ok(Some(id)) => database.delete_bookmark(id),
            Ok(None) => {
                let title = title
                    .and_then(clean_title)
                    .unwrap_or_else(|| url.to_owned());
                database.add_bookmark(url, &title, now).map(drop)
            }
            Err(error) => Err(error),
        };
        if let Err(error) = result {
            tracing::error!(%error, "could not change a bookmark");
        }
        self.forget();
    }

    /// Drops what is remembered after a change.
    fn forget(&self) {
        self.known.borrow_mut().take();
    }

    fn list(&self, text: &str, limit: u32) -> ApiReply {
        let Some(database) = &self.database else {
            return ApiReply::Json(bookmarks_json(&[]));
        };
        match database.bookmarks(text, limit) {
            Ok(bookmarks) => ApiReply::Json(bookmarks_json(&bookmarks)),
            Err(error) => failed(&error),
        }
    }

    fn change(&self, change: impl FnOnce(&Database) -> Result<(), StorageError>) -> ApiReply {
        let result = self.database.as_deref().map_or(Ok(()), change);
        self.forget();
        match result {
            Ok(()) => ApiReply::Json("{}".to_owned()),
            Err(error) => failed(&error),
        }
    }

    fn page_call(&self, call: &ApiCall<'_>) -> ApiReply {
        let id = || {
            param(call, "id")
                .and_then(|id| id.parse().ok())
                .map(BookmarkId)
        };
        match (call.endpoint, call.method) {
            ("list", ApiMethod::Get) => self.list(param(call, "text").unwrap_or(""), LIST_LIMIT),
            ("rename", ApiMethod::Post) => {
                match (id(), param(call, "title").and_then(clean_title)) {
                    (Some(id), Some(title)) => {
                        self.change(|database| database.rename_bookmark(id, &title))
                    }
                    _ => ApiReply::BadRequest,
                }
            }
            ("delete", ApiMethod::Post) => match id() {
                Some(id) => self.change(|database| database.delete_bookmark(id)),
                None => ApiReply::BadRequest,
            },
            ("transfer", ApiMethod::Get) => self.transfer_status(),
            ("import", ApiMethod::Post) => self.start_import(),
            ("export", ApiMethod::Post) => self.start_export(),
            ("list" | "rename" | "delete" | "transfer" | "import" | "export", _) => {
                ApiReply::BadRequest
            }
            _ => ApiReply::NotFound,
        }
    }

    fn transfer_status(&self) -> ApiReply {
        let mut transfer = self.transfer.borrow_mut();
        if transfer.poll(self.database.as_deref()) {
            self.forget();
        }
        ApiReply::Json(transfer.status_json(self.database.is_some()))
    }

    fn start_import(&self) -> ApiReply {
        let mut transfer = self.transfer.borrow_mut();
        if self.database.is_some() {
            transfer.start_import(self.settings.current().language);
        }
        ApiReply::Json(transfer.status_json(self.database.is_some()))
    }

    fn start_export(&self) -> ApiReply {
        let mut transfer = self.transfer.borrow_mut();
        if let Some(database) = self.database.as_deref() {
            transfer.start_export(database, self.settings.current().language);
        }
        ApiReply::Json(transfer.status_json(self.database.is_some()))
    }
}

impl InternalApi for Bookmarks {
    fn call(&self, call: &ApiCall<'_>) -> ApiReply {
        match (call.page, call.endpoint, call.method) {
            (PAGE, _, _) => self.page_call(call),
            (NEW_TAB, "bookmarks", ApiMethod::Get) => self.list("", NEW_TAB_SHORTCUTS),
            (NEW_TAB, "bookmarks", _) => ApiReply::BadRequest,
            _ => ApiReply::NotFound,
        }
    }
}

fn failed(error: &StorageError) -> ApiReply {
    tracing::error!(%error, "bookmarks request failed");
    ApiReply::Failed
}

fn param<'a>(call: &'a ApiCall<'_>, name: &str) -> Option<&'a str> {
    call.params
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_ref())
}

fn bookmarks_json(bookmarks: &[Bookmark]) -> String {
    let mut out = String::from("{\"bookmarks\":[");
    for (index, bookmark) in bookmarks.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push('{');
        json::push_key(&mut out, "id");
        out.push_str(&bookmark.id.0.to_string());
        out.push(',');
        json::push_key(&mut out, "url");
        json::push_string(&mut out, &bookmark.url);
        out.push(',');
        json::push_key(&mut out, "title");
        json::push_string(&mut out, &bookmark.title);
        out.push('}');
    }
    out.push_str("]}");
    out
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::*;

    const URL: &str = "https://a.example/";

    fn bookmarks() -> Bookmarks {
        let database = Rc::new(Database::in_memory().unwrap());
        let store = Rc::new(SettingsStore::new(
            vb_storage::Settings::default(),
            Some(Rc::clone(&database)),
        ));
        Bookmarks::new(Some(database), store)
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

    fn json(reply: ApiReply) -> String {
        match reply {
            ApiReply::Json(json) => json,
            other => panic!("expected JSON, got {other:?}"),
        }
    }

    fn listed(bookmarks: &Bookmarks, text: &str) -> String {
        json(bookmarks.call(&call(PAGE, "list", ApiMethod::Get, &[("text", text)])))
    }

    #[test]
    fn toggling_adds_then_removes_the_bookmark() {
        let bookmarks = bookmarks();
        assert_eq!(bookmarks.is_bookmarked(URL), Some(false));
        bookmarks.toggle(URL, Some("  A page "), Timestamp(1));
        assert_eq!(bookmarks.is_bookmarked(URL), Some(true));
        assert_eq!(
            listed(&bookmarks, ""),
            format!(r#"{{"bookmarks":[{{"id":1,"url":"{URL}","title":"A page"}}]}}"#)
        );
        bookmarks.toggle(URL, Some("A page"), Timestamp(2));
        assert_eq!(bookmarks.is_bookmarked(URL), Some(false));
    }

    #[test]
    fn untitled_pages_are_named_by_their_address() {
        let bookmarks = bookmarks();
        bookmarks.toggle(URL, Some("   "), Timestamp(1));
        assert!(listed(&bookmarks, "").contains(&format!(r#""title":"{URL}""#)));
    }

    #[test]
    fn long_titles_are_cut() {
        let bookmarks = bookmarks();
        bookmarks.toggle(URL, Some(&"x".repeat(1000)), Timestamp(1));
        let stored = bookmarks
            .database
            .as_ref()
            .unwrap()
            .bookmarks("", 1)
            .unwrap();
        assert_eq!(stored[0].title.chars().count(), TITLE_MAX_CHARS);
    }

    #[test]
    fn only_web_pages_can_be_bookmarked() {
        let bookmarks = bookmarks();
        for url in [
            "vbrowser://settings/",
            "file:///etc/passwd",
            "data:,x",
            "nonsense",
        ] {
            assert_eq!(bookmarks.is_bookmarked(url), None, "{url}");
            bookmarks.toggle(url, None, Timestamp(1));
        }
        assert_eq!(listed(&bookmarks, ""), r#"{"bookmarks":[]}"#);
    }

    #[test]
    fn a_temporary_profile_has_no_star() {
        let store = Rc::new(SettingsStore::new(vb_storage::Settings::default(), None));
        let bookmarks = Bookmarks::new(None, store);
        assert_eq!(bookmarks.is_bookmarked(URL), None);
        bookmarks.toggle(URL, None, Timestamp(1));
        assert_eq!(listed(&bookmarks, ""), r#"{"bookmarks":[]}"#);
        assert_eq!(
            json(bookmarks.call(&call(PAGE, "transfer", ApiMethod::Get, &[]))),
            r#"{"available":false,"state":"idle","result":null}"#
        );
    }

    #[test]
    fn the_page_renames_and_deletes() {
        let bookmarks = bookmarks();
        bookmarks.toggle(URL, Some("A"), Timestamp(1));
        assert!(bookmarks.is_bookmarked(URL) == Some(true));
        let rename = call(
            PAGE,
            "rename",
            ApiMethod::Post,
            &[("id", "1"), ("title", "B")],
        );
        json(bookmarks.call(&rename));
        assert!(listed(&bookmarks, "").contains(r#""title":"B""#));
        json(bookmarks.call(&call(PAGE, "delete", ApiMethod::Post, &[("id", "1")])));
        // The star follows a change made on the page.
        assert_eq!(bookmarks.is_bookmarked(URL), Some(false));
    }

    #[test]
    fn bad_requests_are_refused() {
        let bookmarks = bookmarks();
        let refused = [
            call(
                PAGE,
                "rename",
                ApiMethod::Post,
                &[("id", "1"), ("title", "  ")],
            ),
            call(PAGE, "rename", ApiMethod::Post, &[("title", "B")]),
            call(PAGE, "delete", ApiMethod::Post, &[("id", "x")]),
            call(PAGE, "delete", ApiMethod::Get, &[("id", "1")]),
            call(NEW_TAB, "bookmarks", ApiMethod::Post, &[]),
        ];
        for request in refused {
            assert!(
                matches!(bookmarks.call(&request), ApiReply::BadRequest),
                "{request:?}"
            );
        }
        assert!(matches!(
            bookmarks.call(&call(PAGE, "nothing", ApiMethod::Get, &[])),
            ApiReply::NotFound
        ));
    }

    #[test]
    fn the_new_tab_page_gets_the_newest_shortcuts() {
        let bookmarks = bookmarks();
        for at in 1..=10 {
            let url = format!("https://{at}.example/");
            bookmarks.toggle(&url, Some("x"), Timestamp(at));
        }
        let shortcuts = json(bookmarks.call(&call(NEW_TAB, "bookmarks", ApiMethod::Get, &[])));
        assert_eq!(
            shortcuts.matches("\"id\"").count(),
            NEW_TAB_SHORTCUTS as usize
        );
        assert!(shortcuts.starts_with(r#"{"bookmarks":[{"id":10,"#));
    }

    #[test]
    fn untrusted_titles_are_escaped() {
        let bookmarks = bookmarks();
        bookmarks.toggle(URL, Some("\"</script>"), Timestamp(1));
        assert!(listed(&bookmarks, "").contains(r#""title":"\"</script>""#));
    }
}
