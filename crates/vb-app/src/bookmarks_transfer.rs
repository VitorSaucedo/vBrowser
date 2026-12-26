//! Native file dialogs for importing and exporting bookmarks as Netscape HTML
//! (`bookmarks.html`).
//!
//! Dialogs block their thread, so each one runs on a short-lived worker thread
//! (same model as `file_picker.rs`). The bookmarks page polls `GET transfer`
//! while a dialog is open and applies the finished import on the UI thread.

use std::fs::{self, File};
use std::io::Read as _;
use std::panic::AssertUnwindSafe;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use vb_engine::Url;
use vb_storage::{
    Database, ImportedBookmark, Language, MAX_BOOKMARKS_HTML_BYTES, export_bookmarks_html,
    parse_bookmarks_html,
};

use crate::history;
use crate::i18n::{Strings, Text};

/// Default file name offered by the export dialog.
const EXPORT_FILE_NAME: &str = "vbrowser-bookmarks.html";

/// Dialog texts in the current interface language.
struct DialogLabels {
    title: String,
    filter: String,
}

impl DialogLabels {
    fn load(language: Language, title_key: Text) -> Self {
        match Strings::load(language) {
            Ok(strings) => Self {
                title: strings.get(title_key).to_owned(),
                filter: strings.get(Text::BookmarksHtmlFilter).to_owned(),
            },
            Err(_) => Self {
                title: "Bookmarks".to_owned(),
                filter: "HTML".to_owned(),
            },
        }
    }
}

/// Raw outcome sent back by the worker thread.
enum WorkerOutcome {
    Imported(Vec<ImportedBookmark>),
    Exported(usize),
    Cancelled,
    Failed(String),
}

/// Last finished transfer result reported to the bookmarks page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LastResult {
    Imported(usize),
    Exported(usize),
    Cancelled,
    Failed,
}

/// Tracks an in-flight import/export dialog and its latest result.
#[derive(Debug, Default)]
pub(crate) struct BookmarkTransfer {
    pending: Option<Receiver<WorkerOutcome>>,
    last: Option<LastResult>,
}

impl BookmarkTransfer {
    /// Starts an import dialog on a worker thread if none is running.
    pub(crate) fn start_import(&mut self, language: Language) {
        if self.pending.is_some() {
            return;
        }
        let labels = DialogLabels::load(language, Text::BookmarksImportTitle);
        self.spawn("bookmarks-import", move || run_import(&labels));
    }

    /// Exports all bookmarks from `database` and opens a save dialog off the
    /// UI thread.
    pub(crate) fn start_export(&mut self, database: &Database, language: Language) {
        if self.pending.is_some() {
            return;
        }
        let bookmarks = match database.all_bookmarks() {
            Ok(bookmarks) => bookmarks,
            Err(error) => {
                tracing::error!(%error, "could not read bookmarks for export");
                self.last = Some(LastResult::Failed);
                return;
            }
        };
        let count = bookmarks.len();
        let html = export_bookmarks_html(&bookmarks);
        let labels = DialogLabels::load(language, Text::BookmarksExportTitle);
        self.spawn("bookmarks-export", move || {
            run_export(&labels, &html, count)
        });
    }

    /// Polls any in-flight dialog and applies a completed import to `database`.
    /// Returns `true` if new bookmarks may have been added (so caches reset).
    pub(crate) fn poll(&mut self, database: Option<&Database>) -> bool {
        let Some(receiver) = &self.pending else {
            return false;
        };
        match receiver.try_recv() {
            Ok(outcome) => {
                self.pending = None;
                self.finish(outcome, database)
            }
            Err(TryRecvError::Empty) => false,
            Err(TryRecvError::Disconnected) => {
                self.pending = None;
                self.last = Some(LastResult::Failed);
                false
            }
        }
    }

    /// Serializes the transfer status as JSON for `vbrowser://bookmarks/api/transfer`.
    pub(crate) fn status_json(&self, available: bool) -> String {
        let state = if self.pending.is_some() {
            "busy"
        } else {
            "idle"
        };
        let mut out = format!(r#"{{"available":{available},"state":"{state}","result":"#);
        match self.last {
            None => out.push_str("null"),
            Some(LastResult::Imported(count)) => {
                out.push_str(&format!(r#"{{"kind":"imported","count":{count}}}"#));
            }
            Some(LastResult::Exported(count)) => {
                out.push_str(&format!(r#"{{"kind":"exported","count":{count}}}"#));
            }
            Some(LastResult::Cancelled) => out.push_str(r#"{"kind":"cancelled"}"#),
            Some(LastResult::Failed) => out.push_str(r#"{"kind":"failed"}"#),
        }
        out.push('}');
        out
    }

    fn spawn(&mut self, name: &str, work: impl FnOnce() -> WorkerOutcome + Send + 'static) {
        let (sender, receiver) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || {
                let outcome = std::panic::catch_unwind(AssertUnwindSafe(work))
                    .unwrap_or_else(|_| WorkerOutcome::Failed("dialog panicked".to_owned()));
                let _ = sender.send(outcome);
            });
        match spawned {
            Ok(_) => {
                self.pending = Some(receiver);
                self.last = None;
            }
            Err(error) => {
                tracing::error!(%error, "could not start bookmark transfer thread");
                self.last = Some(LastResult::Failed);
            }
        }
    }

    fn finish(&mut self, outcome: WorkerOutcome, database: Option<&Database>) -> bool {
        match outcome {
            WorkerOutcome::Imported(items) => {
                let Some(database) = database else {
                    self.last = Some(LastResult::Failed);
                    return false;
                };
                let valid = filter_valid_urls(items);
                match database.import_bookmarks(&valid, history::now()) {
                    Ok(count) => {
                        tracing::info!(imported = count, "bookmarks imported");
                        self.last = Some(LastResult::Imported(count));
                        count > 0
                    }
                    Err(error) => {
                        tracing::error!(%error, "could not save imported bookmarks");
                        self.last = Some(LastResult::Failed);
                        false
                    }
                }
            }
            WorkerOutcome::Exported(count) => {
                tracing::info!(exported = count, "bookmarks exported");
                self.last = Some(LastResult::Exported(count));
                false
            }
            WorkerOutcome::Cancelled => {
                self.last = Some(LastResult::Cancelled);
                false
            }
            WorkerOutcome::Failed(error) => {
                tracing::warn!(%error, "bookmark transfer failed");
                self.last = Some(LastResult::Failed);
                false
            }
        }
    }
}

fn run_import(labels: &DialogLabels) -> WorkerOutcome {
    let Some(path) = rfd::FileDialog::new()
        .set_title(&labels.title)
        .add_filter(&labels.filter, &["html", "htm"])
        .pick_file()
    else {
        return WorkerOutcome::Cancelled;
    };
    match read_bookmarks_file(&path) {
        Ok(items) => WorkerOutcome::Imported(items),
        Err(error) => WorkerOutcome::Failed(error),
    }
}

fn run_export(labels: &DialogLabels, html: &str, count: usize) -> WorkerOutcome {
    let Some(path) = rfd::FileDialog::new()
        .set_title(&labels.title)
        .set_file_name(EXPORT_FILE_NAME)
        .add_filter(&labels.filter, &["html", "htm"])
        .save_file()
    else {
        return WorkerOutcome::Cancelled;
    };
    match fs::write(&path, html.as_bytes()) {
        Ok(()) => WorkerOutcome::Exported(count),
        Err(error) => WorkerOutcome::Failed(error.to_string()),
    }
}

/// Reads and parses a bookmarks HTML file, rejecting oversized or binary files
/// (SEG-03).
fn read_bookmarks_file(path: &Path) -> Result<Vec<ImportedBookmark>, String> {
    let file = File::open(path).map_err(|error| error.to_string())?;
    let mut bytes = Vec::new();
    let limit = (MAX_BOOKMARKS_HTML_BYTES + 1) as u64;
    file.take(limit)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() > MAX_BOOKMARKS_HTML_BYTES {
        return Err("the bookmarks file is too large".to_owned());
    }
    if bytes.contains(&0) {
        return Err("the selected file is not HTML text".to_owned());
    }
    let text = String::from_utf8_lossy(&bytes);
    Ok(parse_bookmarks_html(&text))
}

/// Keeps only bookmarks whose address parses cleanly as `http` or `https`.
fn filter_valid_urls(items: Vec<ImportedBookmark>) -> Vec<ImportedBookmark> {
    items
        .into_iter()
        .filter(|item| {
            Url::parse(&item.url).is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    struct ScratchFile(PathBuf);

    impl ScratchFile {
        fn new(bytes: &[u8]) -> Self {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("vb-app-bm-import-{}-{n}.html", std::process::id()));
            fs::write(&path, bytes).unwrap();
            Self(path)
        }
    }

    impl Drop for ScratchFile {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    #[test]
    fn reads_valid_html_and_rejects_binary_files() {
        let html = ScratchFile::new(
            b"<DL><DT><A HREF=\"https://servo.org/\">Servo</A><DT><A HREF=\"https://bad host/\">Bad</A></DL>",
        );
        let parsed = filter_valid_urls(read_bookmarks_file(&html.0).unwrap());
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].url, "https://servo.org/");

        let binary = ScratchFile::new(b"\x89PNG\r\n\x1a\n\x00\x00");
        assert!(read_bookmarks_file(&binary.0).is_err());
    }

    #[test]
    fn finished_import_inserts_into_database_and_reports_count() {
        let database = Database::in_memory().unwrap();
        let mut transfer = BookmarkTransfer::default();
        assert_eq!(
            transfer.status_json(true),
            r#"{"available":true,"state":"idle","result":null}"#
        );
        let changed = transfer.finish(
            WorkerOutcome::Imported(vec![ImportedBookmark {
                url: "https://servo.org/".to_owned(),
                title: "Servo".to_owned(),
                added_at: None,
            }]),
            Some(&database),
        );
        assert!(changed);
        assert_eq!(
            transfer.status_json(true),
            r#"{"available":true,"state":"idle","result":{"kind":"imported","count":1}}"#
        );
        assert_eq!(database.all_bookmarks().unwrap().len(), 1);
    }

    #[test]
    fn temporary_profile_reports_unavailable() {
        let transfer = BookmarkTransfer::default();
        assert_eq!(
            transfer.status_json(false),
            r#"{"available":false,"state":"idle","result":null}"#
        );
    }
}
