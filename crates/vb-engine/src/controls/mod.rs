//! Page controls: what a page asks the browser to show for it (a `<select>`
//! list, an `alert()`, a right-click menu, a file picker...) and the user's
//! answer, in types of this crate so the app never sees Servo's (ARQ-01).
//!
//! Servo hands each control over as an object that must be answered once;
//! dropping it answers with the default (nothing chosen). [`Controls`] keeps
//! them until the app answers, the page withdraws them or the page closes.

mod convert;

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use servo::{EmbedderControl, EmbedderControlId, RgbColor, SimpleDialog, WebViewId};

pub use self::convert::PageCursor;
use crate::PageId;

/// Identifies one control a page asked to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ControlId(u64);

/// A rectangle in the page, in physical pixels from its top-left corner:
/// where the element that asked for a control is, to place the control.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportRect {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

/// A control a page asked to show.
#[derive(Debug, Clone, PartialEq)]
pub struct PageControl {
    /// Answer it with [`crate::Engine::answer_control`].
    pub id: ControlId,
    /// The page that asked.
    pub page: PageId,
    /// What to show.
    pub kind: ControlKind,
}

/// What kind of control a page asked for, with what it shows.
#[derive(Debug, Clone, PartialEq)]
pub enum ControlKind {
    /// The list of a `<select>` element.
    Select(SelectList),
    /// `alert()`, `confirm()` or `prompt()`. The message comes from the page:
    /// show it so it cannot be mistaken for the browser's own.
    Dialog {
        /// Which of the three.
        kind: DialogKind,
        /// The page's message.
        message: String,
    },
    /// The right-click menu.
    Menu {
        /// Where the click was.
        anchor: ViewportRect,
        /// The entries, in order.
        items: Vec<MenuItem>,
    },
    /// The file picker of an `<input type=file>`.
    Files(FileRequest),
    /// The picker of an `<input type=color>`.
    Color {
        /// Where the element is.
        anchor: ViewportRect,
        /// Its current color.
        current: Option<[u8; 3]>,
    },
    /// A `title` attribute under the pointer. Needs no answer.
    Tooltip(String),
}

impl ControlKind {
    /// A short name for logs, without anything the page wrote.
    fn name(&self) -> &'static str {
        match self {
            Self::Select(_) => "select",
            Self::Dialog { .. } => "dialog",
            Self::Menu { .. } => "menu",
            Self::Files(_) => "files",
            Self::Color { .. } => "color",
            Self::Tooltip(_) => "tooltip",
        }
    }
}

/// The list of a `<select>` element.
#[derive(Debug, Clone, PartialEq)]
pub struct SelectList {
    /// Where the element is.
    pub anchor: ViewportRect,
    /// Options and group headings, in order.
    pub entries: Vec<SelectEntry>,
    /// Ids of the options selected now.
    pub selected: Vec<usize>,
    /// Whether several options can be selected.
    pub multiple: bool,
}

/// One line of a `<select>` list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelectEntry {
    /// An `<optgroup>` heading, not selectable.
    Group(String),
    /// An `<option>`.
    Option {
        /// What to answer when it is chosen.
        id: usize,
        /// Its text.
        label: String,
        /// Disabled options are shown but cannot be chosen.
        disabled: bool,
        /// Whether it belongs to the group above it (shown indented).
        grouped: bool,
    },
}

/// Which simple dialog a page opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialogKind {
    /// `alert()`: a message and an OK button.
    Alert,
    /// `confirm()`: OK or Cancel.
    Confirm,
    /// `prompt()`: a text field, OK or Cancel.
    Prompt {
        /// The text the field starts with.
        default: String,
    },
}

/// One entry of the right-click menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuItem {
    /// An action, greyed out when not `enabled`.
    Action {
        /// What it does.
        action: MenuAction,
        /// Whether it can be chosen now.
        enabled: bool,
    },
    /// A line between groups of entries.
    Separator,
}

/// What a right-click menu entry does. The engine carries it out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    /// Go back in the page's history.
    Back,
    /// Go forward in the page's history.
    Forward,
    /// Reload the page.
    Reload,
    /// Copy the link's address.
    CopyLink,
    /// Open the link in a new tab.
    OpenLinkInNewTab,
    /// Copy the image's address.
    CopyImageLink,
    /// Open the image in a new tab.
    OpenImageInNewTab,
    /// Cut the selected text.
    Cut,
    /// Copy the selected text.
    Copy,
    /// Paste into the field.
    Paste,
    /// Select all text.
    SelectAll,
}

/// What an `<input type=file>` accepts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRequest {
    /// File extensions the page prefers (`png`, `pdf`), without the dot.
    /// Empty: any file.
    pub extensions: Vec<String>,
    /// Whether several files can be chosen.
    pub multiple: bool,
    /// Whether a folder is asked for instead of files.
    pub folder: bool,
}

/// The user's answer to a control. An answer that does not fit the control
/// (a color for a dialog) dismisses it.
#[derive(Debug, Clone, PartialEq)]
pub enum ControlAnswer {
    /// Closed without choosing: Cancel, Esc or a click elsewhere.
    Dismiss,
    /// OK on an alert or a confirm.
    Confirm,
    /// OK on a prompt, with the field's text.
    Prompt(String),
    /// The `<select>` options now selected, by id.
    Select(Vec<usize>),
    /// A menu entry.
    Menu(MenuAction),
    /// The files chosen; empty means none.
    Files(Vec<PathBuf>),
    /// The color chosen.
    Color([u8; 3]),
}

/// A control appearing or going away, for the app to follow.
#[derive(Debug, Clone, PartialEq)]
pub enum ControlChange {
    /// A page asked to show a control.
    Shown(PageControl),
    /// A control must no longer be shown: the page withdrew it or closed.
    Hidden(ControlId),
}

/// How soon after appearing a `<select>` list may be withdrawn for it to
/// count as closed by the focus that followed the click (see
/// [`Controls::take_select_reopen`]).
const REOPEN_WITHIN: Duration = Duration::from_millis(300);

/// A control waiting for the user, still holding Servo's object.
struct Waiting {
    id: ControlId,
    page: WebViewId,
    servo_id: EmbedderControlId,
    control: EmbedderControl,
    shown_at: Instant,
}

/// The controls pages asked for and the user has not answered yet.
#[derive(Default)]
pub(crate) struct Controls {
    next_id: Cell<u64>,
    waiting: RefCell<Vec<Waiting>>,
    changes: RefCell<Vec<ControlChange>>,
    /// A page whose `<select>` list closed as soon as it opened.
    reopen: Cell<Option<WebViewId>>,
}

impl Controls {
    /// Takes in a control a page asked for. Kinds the browser does not show
    /// (input method requests) are dropped, which answers them by default.
    pub(crate) fn show(&self, page: WebViewId, control: EmbedderControl) {
        let Some(kind) = convert::kind(&control) else {
            return;
        };
        tracing::debug!(control = kind.name(), "page asked for a control");
        let id = ControlId(self.next_id.get());
        self.next_id.set(id.0 + 1);
        let servo_id = control.id();
        self.waiting.borrow_mut().push(Waiting {
            id,
            page,
            servo_id,
            control,
            shown_at: Instant::now(),
        });
        let page = PageId(page);
        self.changes
            .borrow_mut()
            .push(ControlChange::Shown(PageControl { id, page, kind }));
    }

    /// The page withdrew a control (it lost focus, the page navigated...).
    pub(crate) fn hide(&self, servo_id: EmbedderControlId) {
        let position = self
            .waiting
            .borrow()
            .iter()
            .position(|waiting| waiting.servo_id == servo_id);
        if let Some(position) = position {
            let waiting = self.waiting.borrow_mut().remove(position);
            let select = matches!(waiting.control, EmbedderControl::SelectElement(_));
            if closed_by_focus(select, waiting.shown_at.elapsed()) {
                self.reopen.set(Some(waiting.page));
            }
            self.changes
                .borrow_mut()
                .push(ControlChange::Hidden(waiting.id));
        }
    }

    /// Drops every control of a closed page.
    pub(crate) fn forget_page(&self, page: WebViewId) {
        let mut gone = Vec::new();
        self.waiting.borrow_mut().retain(|waiting| {
            let keep = waiting.page != page;
            if !keep {
                gone.push(ControlChange::Hidden(waiting.id));
            }
            keep
        });
        self.changes.borrow_mut().extend(gone);
    }

    /// Sends the user's answer to the page. Unknown ids (already withdrawn)
    /// are ignored.
    pub(crate) fn answer(&self, id: ControlId, answer: ControlAnswer) {
        let position = self
            .waiting
            .borrow()
            .iter()
            .position(|waiting| waiting.id == id);
        let Some(position) = position else {
            return;
        };
        let waiting = self.waiting.borrow_mut().remove(position);
        respond(waiting.control, answer);
    }

    /// A page whose `<select>` list was withdrawn right after it opened, if
    /// any since the last call.
    ///
    /// Servo 0.9.0 opens the list on `mousedown`, then focuses the element,
    /// and its focus handler withdraws the list
    /// (`HTMLSelectElement::handle_event`): the first click on a `<select>`
    /// without focus shows nothing. Repeating the click once the element has
    /// focus opens it for good.
    pub(crate) fn take_select_reopen(&self) -> Option<WebViewId> {
        self.reopen.take()
    }

    /// Controls shown or hidden since the last call.
    pub(crate) fn take_changes(&self) -> Vec<ControlChange> {
        std::mem::take(&mut *self.changes.borrow_mut())
    }
}

/// Answers Servo's object. Answers that do not fit are dropped with it,
/// which dismisses the control.
fn respond(control: EmbedderControl, answer: ControlAnswer) {
    match (control, answer) {
        (EmbedderControl::SimpleDialog(dialog), ControlAnswer::Confirm) => dialog.confirm(),
        (
            EmbedderControl::SimpleDialog(SimpleDialog::Prompt(mut prompt)),
            ControlAnswer::Prompt(text),
        ) => {
            prompt.set_current_value(&text);
            prompt.confirm();
        }
        (EmbedderControl::SimpleDialog(dialog), _) => dialog.dismiss(),
        (EmbedderControl::SelectElement(mut select), ControlAnswer::Select(ids)) => {
            select.select(ids);
            select.submit();
        }
        (EmbedderControl::ContextMenu(menu), ControlAnswer::Menu(action)) => {
            menu.select(convert::servo_action(action));
        }
        (EmbedderControl::ContextMenu(menu), _) => menu.dismiss(),
        (EmbedderControl::FilePicker(mut picker), ControlAnswer::Files(paths))
            if !paths.is_empty() =>
        {
            picker.select(&paths);
            picker.submit();
        }
        (EmbedderControl::FilePicker(picker), _) => picker.dismiss(),
        (EmbedderControl::ColorPicker(mut picker), ControlAnswer::Color([red, green, blue])) => {
            picker.select(Some(RgbColor { red, green, blue }));
            picker.submit();
        }
        // Dropping Servo's object answers with "nothing chosen".
        _ => {}
    }
}

/// Whether a withdrawn control is a `<select>` list closed by Servo's focus
/// handling, rather than by the page.
fn closed_by_focus(select: bool, shown_for: Duration) -> bool {
    select && shown_for < REOPEN_WITHIN
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_select_lists_withdrawn_at_once_are_reopened() {
        let soon = Duration::from_millis(20);
        assert!(closed_by_focus(true, soon));
        assert!(!closed_by_focus(true, REOPEN_WITHIN));
        assert!(!closed_by_focus(false, soon));
    }
}
