//! Page controls: what a page asks the browser to show for it (a `<select>`
//! list, an `alert()`, a right-click menu, a file picker...) and the user's
//! answer, in types of this crate so the app never sees Servo's (ARQ-01).
//!
//! Servo hands each control over as an object that must be answered once;
//! dropping it answers with the default (nothing chosen). [`Controls`] keeps
//! them until the app answers, the page withdraws them or the page closes.

mod convert;
mod pending;

use std::fmt;
use std::path::PathBuf;

pub use self::convert::PageCursor;
pub(crate) use self::pending::Controls;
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
    /// A site asks for a username and password (HTTP authentication).
    Credentials {
        /// The host asking, as the address shows it. From the network:
        /// untrusted, but only a host name.
        host: String,
        /// Whether a proxy asks, rather than the site.
        proxy: bool,
    },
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
            Self::Credentials { .. } => "credentials",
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
#[derive(Clone, PartialEq)]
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
    /// A username and password for HTTP authentication. Never logged.
    Credentials {
        /// The username.
        username: String,
        /// The password.
        password: String,
    },
}

/// Debug output never shows credentials.
impl fmt::Debug for ControlAnswer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Dismiss => f.write_str("Dismiss"),
            Self::Confirm => f.write_str("Confirm"),
            Self::Prompt(text) => f.debug_tuple("Prompt").field(text).finish(),
            Self::Select(ids) => f.debug_tuple("Select").field(ids).finish(),
            Self::Menu(action) => f.debug_tuple("Menu").field(action).finish(),
            Self::Files(paths) => f.debug_tuple("Files").field(paths).finish(),
            Self::Color(color) => f.debug_tuple("Color").field(color).finish(),
            Self::Credentials { .. } => f.write_str("Credentials { .. }"),
        }
    }
}

/// A control appearing or going away, for the app to follow.
#[derive(Debug, Clone, PartialEq)]
pub enum ControlChange {
    /// A page asked to show a control.
    Shown(PageControl),
    /// A control must no longer be shown: the page withdrew it or closed.
    Hidden(ControlId),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credentials_never_show_in_debug_output() {
        let answer = ControlAnswer::Credentials {
            username: "ana".to_owned(),
            password: "segredo".to_owned(),
        };
        let shown = format!("{answer:?}");
        assert!(
            !shown.contains("ana") && !shown.contains("segredo"),
            "{shown}"
        );
    }
}
