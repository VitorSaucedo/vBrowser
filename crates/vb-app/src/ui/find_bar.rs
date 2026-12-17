//! The find bar (Ctrl+F): a small box over the page's top right corner with
//! the text to find, how many matches there are, and buttons to move
//! between them.

use egui::{
    Align, Align2, Area, CornerRadius, Frame, Id, Key, Layout, Margin, Order, Rect, RichText,
    Stroke, TextEdit, vec2,
};
use vb_theme::METRICS;

use super::Action;
use super::address::select_all;
use super::icons::{self, ButtonSize, Icon};
use super::style::{self, LINE_WIDTH, color};
use crate::find::FindStatus;
use crate::i18n::{Strings, Text};

/// Width of the text field.
const FIELD_WIDTH: f32 = 200.0;

/// Width kept for the match count, so the buttons do not move as it changes.
const COUNT_WIDTH: f32 = 96.0;

/// Distance from the page's top right corner.
const OFFSET: f32 = 8.0;

/// The find bar's own state between frames.
#[derive(Debug, Default)]
pub(super) struct FindField {
    text: String,
    /// Focus the field on the next frame (Ctrl+F, or after Enter).
    focus_requested: bool,
    /// Select its text too, so typing replaces the last search (Ctrl+F).
    select_requested: bool,
}

impl FindField {
    /// Focuses the field and selects its text on the next frame.
    pub(super) fn request_focus(&mut self) {
        self.focus_requested = true;
        self.select_requested = true;
    }

    /// Draws the bar over the top right corner of `page`.
    pub(super) fn show(
        &mut self,
        ctx: &egui::Context,
        page: Rect,
        status: FindStatus,
        strings: &Strings,
        actions: &mut Vec<Action>,
    ) {
        let palette = style::palette(ctx);
        Area::new(Id::new("find_bar"))
            .fixed_pos(page.right_top() + vec2(-OFFSET, OFFSET))
            .pivot(Align2::RIGHT_TOP)
            .order(Order::Foreground)
            .show(ctx, |ui| {
                Frame::NONE
                    .fill(color(palette.surface))
                    .stroke(Stroke::new(LINE_WIDTH, color(palette.border)))
                    .corner_radius(CornerRadius::same(METRICS.corner_radius))
                    .inner_margin(Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            self.field(ui, strings, actions);
                            count(ui, status, strings);
                            self.buttons(ui, status, strings, actions);
                        });
                    });
            });
    }

    fn field(&mut self, ui: &mut egui::Ui, strings: &Strings, actions: &mut Vec<Action>) {
        let id = Id::new("find_field");
        let field = ui.add(
            TextEdit::singleline(&mut self.text)
                .id(id)
                .hint_text(strings.get(Text::FindHint))
                .desired_width(FIELD_WIDTH)
                .vertical_align(Align::Center),
        );
        if std::mem::take(&mut self.focus_requested) {
            field.request_focus();
        }
        if std::mem::take(&mut self.select_requested) {
            select_all(ui.ctx(), id, &self.text);
        }
        if field.changed() {
            actions.push(Action::FindTyped(self.text.clone()));
        }
        if field.lost_focus() {
            let (enter, escape, shift) = ui.input(|input| {
                (
                    input.key_pressed(Key::Enter),
                    input.key_pressed(Key::Escape),
                    input.modifiers.shift,
                )
            });
            if escape {
                actions.push(Action::CloseFind);
            } else if enter {
                actions.push(Action::FindStep(!shift));
                // Enter takes the focus away from a one-line field: keep
                // typing Enter to go through the matches.
                self.focus_requested = true;
            }
        }
    }

    fn buttons(
        &mut self,
        ui: &mut egui::Ui,
        status: FindStatus,
        strings: &Strings,
        actions: &mut Vec<Action>,
    ) {
        let size = ButtonSize::REGULAR;
        let any = matches!(status, FindStatus::Done(matches) if matches.total > 0);
        let previous = strings.get(Text::FindPrevious);
        if icons::button(ui, Icon::Up, any, previous, size).clicked() {
            actions.push(Action::FindStep(false));
        }
        let next = strings.get(Text::FindNext);
        if icons::button(ui, Icon::Down, any, next, size).clicked() {
            actions.push(Action::FindStep(true));
        }
        let close = strings.get(Text::FindClose);
        if icons::button(ui, Icon::Close, true, close, size).clicked() {
            actions.push(Action::CloseFind);
        }
    }
}

/// "3 de 12", "Nada encontrado" or nothing, in a fixed width.
fn count(ui: &mut egui::Ui, status: FindStatus, strings: &Strings) {
    let palette = style::palette(ui.ctx());
    let (text, ink) = match status {
        FindStatus::Empty | FindStatus::Searching => (String::new(), palette.text_muted),
        FindStatus::Done(matches) if matches.total == 0 => (
            strings.get(Text::FindNone).to_owned(),
            palette.accent_strong,
        ),
        FindStatus::Done(matches) => (
            format!(
                "{} {} {}{}",
                matches.current + 1,
                strings.get(Text::FindOf),
                matches.total,
                if matches.more { "+" } else { "" }
            ),
            palette.text_muted,
        ),
        FindStatus::Failed => (strings.get(Text::FindFailed).to_owned(), palette.text_muted),
    };
    ui.allocate_ui_with_layout(
        vec2(COUNT_WIDTH, METRICS.control_height),
        Layout::right_to_left(Align::Center),
        |ui| {
            ui.set_min_width(COUNT_WIDTH);
            ui.label(RichText::new(text).color(color(ink)));
        },
    );
}
