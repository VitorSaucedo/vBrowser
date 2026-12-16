//! The native file picker for `<input type=file>` (ADR 0018): the
//! xdg-desktop-portal on Linux, the system dialog on Windows.
//!
//! The dialog blocks the thread that opens it, so each one runs on a thread
//! of its own while the window keeps drawing; the answer comes back through a
//! channel and wakes the event loop. Pickers are rare, so a short-lived
//! thread is fine.

use std::panic::AssertUnwindSafe;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};

use vb_engine::{ControlId, FileRequest};

/// What the dialog asks the user to choose.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Pick {
    File,
    Files,
    Folder,
}

/// The dialog to open for a page's request.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Plan {
    pick: Pick,
    /// Extensions to offer as a filter, without dots, no repeats.
    extensions: Vec<String>,
}

impl Plan {
    fn of(request: &FileRequest) -> Self {
        let pick = match (request.folder, request.multiple) {
            (true, _) => Pick::Folder,
            (false, true) => Pick::Files,
            (false, false) => Pick::File,
        };
        let mut extensions: Vec<String> = Vec::new();
        for extension in &request.extensions {
            let extension = extension.trim().trim_start_matches('.').to_lowercase();
            let valid = !extension.is_empty()
                && extension
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '+'));
            if valid && !extensions.contains(&extension) {
                extensions.push(extension);
            }
        }
        Self { pick, extensions }
    }
}

/// Texts of the dialog, in the interface language.
pub(crate) struct Labels {
    pub(crate) title: String,
    pub(crate) filter: String,
}

/// Opens native file pickers, one at a time.
pub(crate) struct FilePicker {
    sender: Sender<(ControlId, Vec<PathBuf>)>,
    results: Receiver<(ControlId, Vec<PathBuf>)>,
    wake: std::sync::Arc<dyn Fn() + Send + Sync>,
    /// A dialog is open: a second one would pile up behind it.
    busy: bool,
}

impl FilePicker {
    /// `wake` is called from the dialog's thread once the user answered.
    pub(crate) fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        let (sender, results) = mpsc::channel();
        Self {
            sender,
            results,
            wake: std::sync::Arc::new(wake),
            busy: false,
        }
    }

    /// Opens a dialog for control `id`. Returns `false` when it cannot (one
    /// is already open, or no thread could start): dismiss the control then.
    pub(crate) fn open(&mut self, id: ControlId, request: &FileRequest, labels: Labels) -> bool {
        if self.busy {
            return false;
        }
        let plan = Plan::of(request);
        let sender = self.sender.clone();
        let wake = std::sync::Arc::clone(&self.wake);
        let spawned = std::thread::Builder::new()
            .name("file-picker".to_owned())
            .spawn(move || {
                // A panic in the dialog must still answer, or no picker
                // would open again.
                let paths = std::panic::catch_unwind(AssertUnwindSafe(|| run(&plan, &labels)))
                    .unwrap_or_default();
                tracing::debug!(chosen = paths.len(), "file picker closed");
                // The receiver only goes away when the browser is closing.
                if sender.send((id, paths)).is_ok() {
                    wake();
                }
            });
        match spawned {
            Ok(_) => {
                self.busy = true;
                true
            }
            Err(error) => {
                tracing::warn!(%error, "could not open the file picker");
                false
            }
        }
    }

    /// Answers from dialogs closed since the last call: the files chosen for
    /// each control, empty when the user cancelled.
    pub(crate) fn take_results(&mut self) -> Vec<(ControlId, Vec<PathBuf>)> {
        let results: Vec<_> = self.results.try_iter().collect();
        if !results.is_empty() {
            self.busy = false;
        }
        results
    }
}

/// Shows the dialog and waits for the user.
fn run(plan: &Plan, labels: &Labels) -> Vec<PathBuf> {
    let mut dialog = rfd::FileDialog::new().set_title(&labels.title);
    if !plan.extensions.is_empty() && plan.pick != Pick::Folder {
        dialog = dialog.add_filter(&labels.filter, &plan.extensions);
    }
    match plan.pick {
        Pick::File => dialog.pick_file().into_iter().collect(),
        Pick::Files => dialog.pick_files().unwrap_or_default(),
        Pick::Folder => dialog.pick_folder().into_iter().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(extensions: &[&str], multiple: bool, folder: bool) -> FileRequest {
        FileRequest {
            extensions: extensions.iter().map(|e| (*e).to_owned()).collect(),
            multiple,
            folder,
        }
    }

    #[test]
    fn folder_requests_win_over_multiple_files() {
        assert_eq!(Plan::of(&request(&[], false, false)).pick, Pick::File);
        assert_eq!(Plan::of(&request(&[], true, false)).pick, Pick::Files);
        assert_eq!(Plan::of(&request(&[], true, true)).pick, Pick::Folder);
    }

    #[test]
    fn extensions_are_cleaned_and_deduplicated() {
        let plan = Plan::of(&request(
            &[".PNG", "png", " jpg ", "", "tar.gz", "a/b"],
            false,
            false,
        ));
        assert_eq!(plan.extensions, ["png", "jpg"]);
    }

    #[test]
    fn mime_derived_extensions_pass() {
        let plan = Plan::of(&request(
            &["jpeg", "jpe", "svg+xml", "x-icon"],
            false,
            false,
        ));
        assert_eq!(plan.extensions, ["jpeg", "jpe", "svg+xml", "x-icon"]);
    }
}
