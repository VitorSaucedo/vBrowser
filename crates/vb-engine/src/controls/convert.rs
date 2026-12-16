//! Turns Servo's control and cursor types into this crate's.

use servo::{
    ContextMenuAction, ContextMenuItem, Cursor, DeviceIntRect, EmbedderControl,
    SelectElementOption, SelectElementOptionOrOptgroup, SimpleDialog,
};

use super::{
    ControlKind, DialogKind, FileRequest, MenuAction, MenuItem, SelectEntry, SelectList,
    ViewportRect,
};

/// What a control shows, or `None` for kinds the browser does not show.
pub(super) fn kind(control: &EmbedderControl) -> Option<ControlKind> {
    let kind = match control {
        EmbedderControl::SelectElement(select) => ControlKind::Select(SelectList {
            anchor: rect(select.position()),
            entries: select_entries(select.options()),
            selected: select.selected_options(),
            multiple: select.allow_select_multiple(),
        }),
        EmbedderControl::SimpleDialog(dialog) => {
            let (kind, message) = match dialog {
                SimpleDialog::Alert(alert) => (DialogKind::Alert, alert.message()),
                SimpleDialog::Confirm(confirm) => (DialogKind::Confirm, confirm.message()),
                SimpleDialog::Prompt(prompt) => (
                    DialogKind::Prompt {
                        default: prompt.current_value().to_owned(),
                    },
                    prompt.message(),
                ),
            };
            ControlKind::Dialog {
                kind,
                message: message.to_owned(),
            }
        }
        EmbedderControl::ContextMenu(menu) => ControlKind::Menu {
            anchor: rect(menu.position()),
            items: menu_items(menu.items()),
        },
        EmbedderControl::FilePicker(picker) => ControlKind::Files(FileRequest {
            extensions: picker
                .filter_patterns()
                .iter()
                .map(|pattern| pattern.0.clone())
                .filter(|extension| !extension.is_empty())
                .collect(),
            multiple: picker.allow_select_multiple(),
            folder: picker.select_directory(),
        }),
        EmbedderControl::ColorPicker(picker) => ControlKind::Color {
            anchor: rect(picker.position()),
            current: picker
                .current_color()
                .map(|color| [color.red, color.green, color.blue]),
        },
        EmbedderControl::Tooltip(tooltip) => ControlKind::Tooltip(tooltip.text.clone()),
        // Text entry already works through key events; an on-screen keyboard
        // or composition window is not offered.
        EmbedderControl::InputMethod(_) => return None,
    };
    Some(kind)
}

fn rect(position: DeviceIntRect) -> ViewportRect {
    ViewportRect {
        x: position.min.x as f32,
        y: position.min.y as f32,
        width: position.width() as f32,
        height: position.height() as f32,
    }
}

/// Flattens options and groups into one list, groups as headings.
fn select_entries(options: &[SelectElementOptionOrOptgroup]) -> Vec<SelectEntry> {
    let option = |option: &SelectElementOption, grouped| SelectEntry::Option {
        id: option.id,
        label: option.label.clone(),
        disabled: option.is_disabled,
        grouped,
    };
    let mut entries = Vec::with_capacity(options.len());
    for item in options {
        match item {
            SelectElementOptionOrOptgroup::Option(single) => entries.push(option(single, false)),
            SelectElementOptionOrOptgroup::Optgroup { label, options } => {
                entries.push(SelectEntry::Group(label.clone()));
                entries.extend(options.iter().map(|single| option(single, true)));
            }
        }
    }
    entries
}

/// Servo's menu entries, without its English labels: the app names each
/// action in the interface language.
fn menu_items(items: &[ContextMenuItem]) -> Vec<MenuItem> {
    items
        .iter()
        .map(|item| match item {
            ContextMenuItem::Item {
                action, enabled, ..
            } => MenuItem::Action {
                action: menu_action(*action),
                enabled: *enabled,
            },
            ContextMenuItem::Separator => MenuItem::Separator,
        })
        .collect()
}

fn menu_action(action: ContextMenuAction) -> MenuAction {
    match action {
        ContextMenuAction::GoBack => MenuAction::Back,
        ContextMenuAction::GoForward => MenuAction::Forward,
        ContextMenuAction::Reload => MenuAction::Reload,
        ContextMenuAction::CopyLink => MenuAction::CopyLink,
        ContextMenuAction::OpenLinkInNewWebView => MenuAction::OpenLinkInNewTab,
        ContextMenuAction::CopyImageLink => MenuAction::CopyImageLink,
        ContextMenuAction::OpenImageInNewView => MenuAction::OpenImageInNewTab,
        ContextMenuAction::Cut => MenuAction::Cut,
        ContextMenuAction::Copy => MenuAction::Copy,
        ContextMenuAction::Paste => MenuAction::Paste,
        ContextMenuAction::SelectAll => MenuAction::SelectAll,
    }
}

pub(super) fn servo_action(action: MenuAction) -> ContextMenuAction {
    match action {
        MenuAction::Back => ContextMenuAction::GoBack,
        MenuAction::Forward => ContextMenuAction::GoForward,
        MenuAction::Reload => ContextMenuAction::Reload,
        MenuAction::CopyLink => ContextMenuAction::CopyLink,
        MenuAction::OpenLinkInNewTab => ContextMenuAction::OpenLinkInNewWebView,
        MenuAction::CopyImageLink => ContextMenuAction::CopyImageLink,
        MenuAction::OpenImageInNewTab => ContextMenuAction::OpenImageInNewView,
        MenuAction::Cut => ContextMenuAction::Cut,
        MenuAction::Copy => ContextMenuAction::Copy,
        MenuAction::Paste => ContextMenuAction::Paste,
        MenuAction::SelectAll => ContextMenuAction::SelectAll,
    }
}

/// The pointer shape a page asks for over its content (CSS `cursor`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PageCursor {
    /// No pointer at all (`cursor: none`).
    Hidden,
    /// The usual arrow.
    #[default]
    Default,
    /// The hand over links.
    Pointer,
    /// Arrow with a menu.
    ContextMenu,
    /// Arrow with a question mark.
    Help,
    /// Arrow with a spinner: busy, still usable.
    Progress,
    /// Busy, not usable.
    Wait,
    /// A plus over table cells.
    Cell,
    /// Thin cross for precise picking.
    Crosshair,
    /// The I-beam over text.
    Text,
    /// The I-beam for vertical text.
    VerticalText,
    /// A shortcut will be made.
    Alias,
    /// A copy will be made.
    Copy,
    /// Something will be moved.
    Move,
    /// Cannot drop here.
    NoDrop,
    /// The action is not allowed.
    NotAllowed,
    /// Something can be grabbed.
    Grab,
    /// Something is being dragged.
    Grabbing,
    /// Resize the right edge.
    ResizeEast,
    /// Resize the top edge.
    ResizeNorth,
    /// Resize the top-right corner.
    ResizeNorthEast,
    /// Resize the top-left corner.
    ResizeNorthWest,
    /// Resize the bottom edge.
    ResizeSouth,
    /// Resize the bottom-right corner.
    ResizeSouthEast,
    /// Resize the bottom-left corner.
    ResizeSouthWest,
    /// Resize the left edge.
    ResizeWest,
    /// Resize sideways.
    ResizeEastWest,
    /// Resize up or down.
    ResizeNorthSouth,
    /// Resize along the rising diagonal.
    ResizeNorthEastSouthWest,
    /// Resize along the falling diagonal.
    ResizeNorthWestSouthEast,
    /// Resize a column.
    ResizeColumn,
    /// Resize a row.
    ResizeRow,
    /// Scroll in any direction.
    AllScroll,
    /// Zoom in.
    ZoomIn,
    /// Zoom out.
    ZoomOut,
}

impl From<Cursor> for PageCursor {
    fn from(cursor: Cursor) -> Self {
        match cursor {
            Cursor::None => Self::Hidden,
            Cursor::Default => Self::Default,
            Cursor::Pointer => Self::Pointer,
            Cursor::ContextMenu => Self::ContextMenu,
            Cursor::Help => Self::Help,
            Cursor::Progress => Self::Progress,
            Cursor::Wait => Self::Wait,
            Cursor::Cell => Self::Cell,
            Cursor::Crosshair => Self::Crosshair,
            Cursor::Text => Self::Text,
            Cursor::VerticalText => Self::VerticalText,
            Cursor::Alias => Self::Alias,
            Cursor::Copy => Self::Copy,
            Cursor::Move => Self::Move,
            Cursor::NoDrop => Self::NoDrop,
            Cursor::NotAllowed => Self::NotAllowed,
            Cursor::Grab => Self::Grab,
            Cursor::Grabbing => Self::Grabbing,
            Cursor::EResize => Self::ResizeEast,
            Cursor::NResize => Self::ResizeNorth,
            Cursor::NeResize => Self::ResizeNorthEast,
            Cursor::NwResize => Self::ResizeNorthWest,
            Cursor::SResize => Self::ResizeSouth,
            Cursor::SeResize => Self::ResizeSouthEast,
            Cursor::SwResize => Self::ResizeSouthWest,
            Cursor::WResize => Self::ResizeWest,
            Cursor::EwResize => Self::ResizeEastWest,
            Cursor::NsResize => Self::ResizeNorthSouth,
            Cursor::NeswResize => Self::ResizeNorthEastSouthWest,
            Cursor::NwseResize => Self::ResizeNorthWestSouthEast,
            Cursor::ColResize => Self::ResizeColumn,
            Cursor::RowResize => Self::ResizeRow,
            Cursor::AllScroll => Self::AllScroll,
            Cursor::ZoomIn => Self::ZoomIn,
            Cursor::ZoomOut => Self::ZoomOut,
        }
    }
}

#[cfg(test)]
mod tests {
    use servo::{ContextMenuAction as Servo, DeviceIntPoint};

    use super::*;

    fn option(id: usize, label: &str) -> SelectElementOption {
        SelectElementOption {
            id,
            label: label.to_owned(),
            is_disabled: id == 3,
        }
    }

    #[test]
    fn groups_become_headings_over_indented_options() {
        let options = [
            SelectElementOptionOrOptgroup::Option(option(0, "Nenhum")),
            SelectElementOptionOrOptgroup::Optgroup {
                label: "Frutas".to_owned(),
                options: vec![option(1, "Maçã"), option(3, "Pera")],
            },
        ];
        assert_eq!(
            select_entries(&options),
            [
                SelectEntry::Option {
                    id: 0,
                    label: "Nenhum".to_owned(),
                    disabled: false,
                    grouped: false
                },
                SelectEntry::Group("Frutas".to_owned()),
                SelectEntry::Option {
                    id: 1,
                    label: "Maçã".to_owned(),
                    disabled: false,
                    grouped: true
                },
                SelectEntry::Option {
                    id: 3,
                    label: "Pera".to_owned(),
                    disabled: true,
                    grouped: true
                },
            ]
        );
    }

    #[test]
    fn menu_keeps_order_state_and_separators_but_not_labels() {
        let items = [
            ContextMenuItem::Item {
                label: "Copy Link".to_owned(),
                action: Servo::CopyLink,
                enabled: true,
            },
            ContextMenuItem::Separator,
            ContextMenuItem::Item {
                label: "Paste".to_owned(),
                action: Servo::Paste,
                enabled: false,
            },
        ];
        assert_eq!(
            menu_items(&items),
            [
                MenuItem::Action {
                    action: MenuAction::CopyLink,
                    enabled: true
                },
                MenuItem::Separator,
                MenuItem::Action {
                    action: MenuAction::Paste,
                    enabled: false
                },
            ]
        );
    }

    #[test]
    fn every_menu_action_goes_back_to_servo_unchanged() {
        let all = [
            Servo::GoBack,
            Servo::GoForward,
            Servo::Reload,
            Servo::CopyLink,
            Servo::OpenLinkInNewWebView,
            Servo::CopyImageLink,
            Servo::OpenImageInNewView,
            Servo::Cut,
            Servo::Copy,
            Servo::Paste,
            Servo::SelectAll,
        ];
        for action in all {
            assert_eq!(servo_action(menu_action(action)), action);
        }
    }

    #[test]
    fn element_rectangles_keep_position_and_size() {
        let position =
            DeviceIntRect::new(DeviceIntPoint::new(10, 20), DeviceIntPoint::new(110, 50));
        assert_eq!(
            rect(position),
            ViewportRect {
                x: 10.0,
                y: 20.0,
                width: 100.0,
                height: 30.0
            }
        );
    }

    #[test]
    fn links_text_and_hidden_cursors_map() {
        assert_eq!(PageCursor::from(Cursor::Pointer), PageCursor::Pointer);
        assert_eq!(PageCursor::from(Cursor::Text), PageCursor::Text);
        assert_eq!(PageCursor::from(Cursor::None), PageCursor::Hidden);
        assert_eq!(PageCursor::from(Cursor::default()), PageCursor::Default);
        assert_eq!(
            PageCursor::from(Cursor::NwseResize),
            PageCursor::ResizeNorthWestSouthEast
        );
    }
}
