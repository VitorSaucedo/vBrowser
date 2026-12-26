//! The brand symbol: a single-stroke "V" inside an orange circle, which also
//! opens the browser's main menu so every built-in page is reachable without
//! memorizing shortcuts.

use egui::{Button, Popup, Pos2, RichText, Sense, Stroke, vec2};
use vb_theme::METRICS;

use super::icons::ButtonSize;
use super::style::{self, LINE_WIDTH, color};
use super::{Action, TabInfo};
use crate::i18n::{Strings, Text};

/// Stroke width of the "V", relative to the symbol's diameter.
const STROKE_RATIO: f32 = 0.1;

/// Width of the main menu popup, in logical pixels.
const MENU_WIDTH: f32 = 220.0;

/// Product name and version shown at the bottom of the menu.
const VERSION_LABEL: &str = concat!("Vbrowser ", env!("CARGO_PKG_VERSION"));

/// One entry in the main menu.
struct Entry {
    label: Text,
    shortcut: &'static str,
    action: Action,
}

/// Top section: actions on the current window or page.
fn window_entries() -> [Entry; 4] {
    [
        Entry {
            label: Text::NewTab,
            shortcut: "Ctrl+T",
            action: Action::NewTab,
        },
        Entry {
            label: Text::NewPrivateWindow,
            shortcut: "Ctrl+Shift+N",
            action: Action::NewPrivateWindow,
        },
        Entry {
            label: Text::FindHint,
            shortcut: "Ctrl+F",
            action: Action::OpenFind,
        },
        Entry {
            label: Text::FullScreen,
            shortcut: "F11",
            action: Action::ToggleFullScreen,
        },
    ]
}

/// Second section: the browser's built-in pages.
fn page_entries() -> [Entry; 3] {
    [
        Entry {
            label: Text::Bookmarks,
            shortcut: "Ctrl+Shift+O",
            action: Action::OpenBookmarks,
        },
        Entry {
            label: Text::History,
            shortcut: "Ctrl+H",
            action: Action::OpenHistory,
        },
        Entry {
            label: Text::Settings,
            shortcut: "Ctrl+,",
            action: Action::OpenSettings,
        },
    ]
}

/// Draws the brand button at the current cursor position and opens the main
/// menu when clicked.
pub(super) fn show(
    ui: &mut egui::Ui,
    active: Option<&TabInfo>,
    strings: &Strings,
    actions: &mut Vec<Action>,
) {
    let hit_size = ButtonSize::REGULAR.side;
    let (rect, response) = ui.allocate_exact_size(vec2(hit_size, hit_size), Sense::click());
    let palette = style::palette(ui.ctx());
    let painter = ui.painter();
    let center = rect.center();

    if response.hovered() || response.is_pointer_button_down_on() {
        painter.circle_filled(center, hit_size / 2.0, color(palette.chip));
    }
    if response.has_focus() {
        painter.circle_stroke(
            center,
            hit_size / 2.0 - LINE_WIDTH / 2.0,
            Stroke::new(LINE_WIDTH, color(palette.accent)),
        );
    }

    let size = METRICS.brand_size;
    let radius = size / 2.0;
    painter.circle_filled(center, radius, color(palette.accent));

    // The "V": two strokes meeting below the center, inset from the circle's edge.
    let arm = radius * 0.45;
    let points = vec![
        Pos2::new(center.x - arm, center.y - arm * 0.8),
        Pos2::new(center.x, center.y + arm),
        Pos2::new(center.x + arm, center.y - arm * 0.8),
    ];
    painter.line(
        points,
        Stroke::new(size * STROKE_RATIO, color(palette.on_accent)),
    );

    let response = response.on_hover_text(strings.get(Text::Menu));
    Popup::menu(&response)
        .width(MENU_WIDTH)
        .show(|ui| menu(ui, active, strings, actions));
}

fn menu(ui: &mut egui::Ui, active: Option<&TabInfo>, strings: &Strings, actions: &mut Vec<Action>) {
    show_entries(ui, &window_entries(), strings, actions);
    if let Some(tab) = active {
        let label = if tab.pinned {
            Text::TabUnpin
        } else {
            Text::TabPin
        };
        if ui.add(Button::new(strings.get(label))).clicked() {
            actions.push(Action::TogglePinTab(tab.tab));
            ui.close();
        }
    }
    ui.separator();
    show_entries(ui, &page_entries(), strings, actions);
    ui.separator();
    ui.label(RichText::new(VERSION_LABEL).weak().small());
}

fn show_entries(
    ui: &mut egui::Ui,
    entries: &[Entry],
    strings: &Strings,
    actions: &mut Vec<Action>,
) {
    for entry in entries {
        let button = Button::new(strings.get(entry.label)).shortcut_text(entry.shortcut);
        if ui.add(button).clicked() {
            actions.push(entry.action.clone());
            ui.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_exposes_every_built_in_page_and_version() {
        let pages: Vec<Action> = page_entries().into_iter().map(|e| e.action).collect();
        assert_eq!(
            pages,
            [
                Action::OpenBookmarks,
                Action::OpenHistory,
                Action::OpenSettings,
            ]
        );
        assert!(VERSION_LABEL.starts_with("Vbrowser "));
        assert!(!VERSION_LABEL.ends_with(' '));
    }
}
