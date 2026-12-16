//! Controls pages ask for, drawn over the page: `<select>` lists, `alert()`
//! and friends, the right-click menu, the color picker and tooltips. File
//! pickers are native dialogs, opened by `crate::file_picker`.
//!
//! One control at a time is shown, the oldest of the active page; while it is
//! open the page gets no input. Controls of background tabs wait for their
//! tab to be shown again.

mod credentials;
mod draw;

use egui::{CursorIcon, Pos2, Rect, Vec2};
use vb_engine::{
    ControlAnswer, ControlChange, ControlId, ControlKind, DialogKind, MenuAction, PageControl,
    PageCursor, PageId, SelectEntry,
};

use crate::i18n::Text;

/// Most characters of a page's dialog message shown; pages can pass
/// megabytes.
const MAX_MESSAGE_CHARS: usize = 2000;

/// The controls pages asked for and the user has not answered yet.
#[derive(Default)]
pub(crate) struct PageControls {
    open: Vec<Open>,
    tooltip: Option<(ControlId, PageId, String)>,
}

/// An open control and what the user did in it so far.
struct Open {
    control: PageControl,
    state: State,
}

enum State {
    Plain,
    /// The text in a prompt's field; `focused` once it got the keyboard.
    Prompt {
        text: String,
        focused: bool,
    },
    /// The highlighted option (an index into the entries), and the options
    /// chosen so far in a multiple selection.
    Select {
        highlighted: Option<usize>,
        chosen: Vec<usize>,
    },
    Color([u8; 3]),
    /// Where the menu opened: the pointer when it was first drawn.
    Menu(Option<Pos2>),
    /// What was typed in a username and password dialog; `focused` once
    /// the username field got the keyboard.
    Credentials {
        username: String,
        password: String,
        focused: bool,
    },
}

/// Where the page is drawn, for placing controls.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PageView {
    /// The page's rectangle, in egui points.
    pub(crate) rect: Rect,
    /// Physical pixels per point, to convert the page's coordinates.
    pub(crate) pixels_per_point: f32,
    /// The active page, whose controls are shown.
    pub(crate) page: Option<PageId>,
}

impl PageControls {
    /// Follows a control change from the engine. File pickers are not kept
    /// here.
    pub(crate) fn apply(&mut self, change: ControlChange) {
        match change {
            ControlChange::Shown(PageControl {
                id,
                page,
                kind: ControlKind::Tooltip(text),
            }) => self.tooltip = Some((id, page, text)),
            ControlChange::Shown(PageControl {
                kind: ControlKind::Files(_),
                ..
            }) => {}
            ControlChange::Shown(control) => {
                let state = State::new(&control.kind);
                self.open.push(Open { control, state });
            }
            ControlChange::Hidden(id) => {
                self.open.retain(|open| open.control.id != id);
                if self.tooltip.as_ref().is_some_and(|(tip, ..)| *tip == id) {
                    self.tooltip = None;
                }
            }
        }
    }

    /// Whether a control blocks `page` from getting input.
    pub(crate) fn blocks(&self, page: Option<PageId>) -> bool {
        page.is_some_and(|page| self.open.iter().any(|open| open.control.page == page))
    }

    /// Draws the active page's control, if any, and returns the answers the
    /// user gave this frame.
    pub(crate) fn show(
        &mut self,
        ctx: &egui::Context,
        view: PageView,
        strings: &crate::i18n::Strings,
    ) -> Vec<(ControlId, ControlAnswer)> {
        let mut answers = Vec::new();
        let Some(page) = view.page else {
            return answers;
        };
        if let Some(index) = self.open.iter().position(|open| open.control.page == page) {
            let open = &mut self.open[index];
            if let Some(answer) = draw::control(ctx, view, open, strings) {
                answers.push((open.control.id, answer));
                self.open.remove(index);
            }
        } else if let Some((_, tip_page, text)) = &self.tooltip
            && *tip_page == page
        {
            draw::tooltip(ctx, view, text);
        }
        answers
    }
}

impl State {
    fn new(kind: &ControlKind) -> Self {
        match kind {
            ControlKind::Dialog {
                kind: DialogKind::Prompt { default },
                ..
            } => Self::Prompt {
                text: default.clone(),
                focused: false,
            },
            ControlKind::Select(list) => {
                let highlighted = list.entries.iter().position(|entry| {
                    matches!(entry, SelectEntry::Option { id, .. } if list.selected.contains(id))
                });
                Self::Select {
                    highlighted: highlighted.or_else(|| step(&list.entries, None, Step::Next)),
                    chosen: list.selected.clone(),
                }
            }
            ControlKind::Color { current, .. } => Self::Color(current.unwrap_or([0, 0, 0])),
            ControlKind::Menu { .. } => Self::Menu(None),
            ControlKind::Credentials { .. } => Self::Credentials {
                username: String::new(),
                password: String::new(),
                focused: false,
            },
            _ => Self::Plain,
        }
    }
}

/// A key that moves the highlight in a `<select>` list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Next,
    Previous,
    First,
    Last,
}

/// The entry to highlight after `step` from `current`: the nearest option
/// that can be chosen, skipping group headings and disabled options. Stays
/// put at either end.
fn step(entries: &[SelectEntry], current: Option<usize>, step: Step) -> Option<usize> {
    let choosable = |index: &usize| {
        matches!(
            entries[*index],
            SelectEntry::Option {
                disabled: false,
                ..
            }
        )
    };
    let found = match (step, current) {
        (Step::First, _) | (Step::Next, None) => (0..entries.len()).find(choosable),
        (Step::Last, _) | (Step::Previous, None) => (0..entries.len()).rev().find(choosable),
        (Step::Next, Some(current)) => (current + 1..entries.len()).find(choosable),
        (Step::Previous, Some(current)) => (0..current).rev().find(choosable),
    };
    found.or(current)
}

/// Adds `id` to a multiple selection, or removes it if it is there.
fn toggle(chosen: &mut Vec<usize>, id: usize) {
    match chosen.iter().position(|chosen| *chosen == id) {
        Some(position) => {
            chosen.remove(position);
        }
        None => chosen.push(id),
    }
}

/// Where a control of `size` goes: below `anchor` (the element), or above
/// it when there is no room below, kept inside `bounds` (the page).
fn place_below(anchor: Rect, size: Vec2, bounds: Rect) -> Pos2 {
    let below = anchor.bottom();
    let y = if below + size.y <= bounds.bottom() || anchor.top() - size.y < bounds.top() {
        below
    } else {
        anchor.top() - size.y
    };
    let x = anchor
        .left()
        .min(bounds.right() - size.x)
        .max(bounds.left());
    Pos2::new(x, y.min(bounds.bottom() - size.y).max(bounds.top()))
}

/// The page's dialog message, cut to a readable length.
fn message_text(message: &str) -> String {
    match message.char_indices().nth(MAX_MESSAGE_CHARS) {
        Some((end, _)) => format!("{}…", &message[..end]),
        None => message.to_owned(),
    }
}

/// The interface text for a menu action.
fn menu_label(action: MenuAction) -> Text {
    match action {
        MenuAction::Back => Text::Back,
        MenuAction::Forward => Text::Forward,
        MenuAction::Reload => Text::Reload,
        MenuAction::CopyLink => Text::MenuCopyLink,
        MenuAction::OpenLinkInNewTab => Text::MenuOpenLinkInNewTab,
        MenuAction::CopyImageLink => Text::MenuCopyImageLink,
        MenuAction::OpenImageInNewTab => Text::MenuOpenImageInNewTab,
        MenuAction::Cut => Text::MenuCut,
        MenuAction::Copy => Text::MenuCopy,
        MenuAction::Paste => Text::MenuPaste,
        MenuAction::SelectAll => Text::MenuSelectAll,
    }
}

/// The egui pointer shape for what the page asks.
pub(crate) fn cursor_icon(cursor: PageCursor) -> CursorIcon {
    match cursor {
        PageCursor::Hidden => CursorIcon::None,
        PageCursor::Default => CursorIcon::Default,
        PageCursor::Pointer => CursorIcon::PointingHand,
        PageCursor::ContextMenu => CursorIcon::ContextMenu,
        PageCursor::Help => CursorIcon::Help,
        PageCursor::Progress => CursorIcon::Progress,
        PageCursor::Wait => CursorIcon::Wait,
        PageCursor::Cell => CursorIcon::Cell,
        PageCursor::Crosshair => CursorIcon::Crosshair,
        PageCursor::Text => CursorIcon::Text,
        PageCursor::VerticalText => CursorIcon::VerticalText,
        PageCursor::Alias => CursorIcon::Alias,
        PageCursor::Copy => CursorIcon::Copy,
        PageCursor::Move => CursorIcon::Move,
        PageCursor::NoDrop => CursorIcon::NoDrop,
        PageCursor::NotAllowed => CursorIcon::NotAllowed,
        PageCursor::Grab => CursorIcon::Grab,
        PageCursor::Grabbing => CursorIcon::Grabbing,
        PageCursor::ResizeEast => CursorIcon::ResizeEast,
        PageCursor::ResizeNorth => CursorIcon::ResizeNorth,
        PageCursor::ResizeNorthEast => CursorIcon::ResizeNorthEast,
        PageCursor::ResizeNorthWest => CursorIcon::ResizeNorthWest,
        PageCursor::ResizeSouth => CursorIcon::ResizeSouth,
        PageCursor::ResizeSouthEast => CursorIcon::ResizeSouthEast,
        PageCursor::ResizeSouthWest => CursorIcon::ResizeSouthWest,
        PageCursor::ResizeWest => CursorIcon::ResizeWest,
        PageCursor::ResizeEastWest => CursorIcon::ResizeHorizontal,
        PageCursor::ResizeNorthSouth => CursorIcon::ResizeVertical,
        PageCursor::ResizeNorthEastSouthWest => CursorIcon::ResizeNeSw,
        PageCursor::ResizeNorthWestSouthEast => CursorIcon::ResizeNwSe,
        PageCursor::ResizeColumn => CursorIcon::ResizeColumn,
        PageCursor::ResizeRow => CursorIcon::ResizeRow,
        PageCursor::AllScroll => CursorIcon::AllScroll,
        PageCursor::ZoomIn => CursorIcon::ZoomIn,
        PageCursor::ZoomOut => CursorIcon::ZoomOut,
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
