//! The active tab: an address field in a pill, with a load spinner and a close button.

use egui::text::{CCursor, CCursorRange, LayoutJob, TextFormat};
use egui::text_edit::TextEditState;
use egui::{
    Align, CornerRadius, FontId, Frame, Id, Key, Layout, Margin, Response, Spinner, Stroke,
    TextBuffer, TextEdit,
};
use vb_engine::LoadState;
use vb_tabs::TabId;
use vb_theme::{METRICS, Palette, TYPOGRAPHY};

use super::badge::Badge;
use super::icons::{self, ButtonSize, Icon};
use super::popup_badge::PopupBadge;
use super::style::{self, LINE_WIDTH, color};
use super::zoom_badge::ZoomBadge;
use super::{Action, TabInfo};
use crate::i18n::{Strings, Text};
use crate::pages;

/// Space between the close button and the pill's right edge.
const END_PADDING: i8 = 4;

/// Diameter of the load spinner inside the pill.
const SPINNER_SIZE: f32 = 14.0;

/// What the address field keeps between frames.
#[derive(Debug, Default)]
pub(super) struct AddressField {
    /// Text in the field.
    text: String,
    /// The user is editing, so page URL changes must not overwrite the text.
    editing: bool,
    /// The tab the field showed last frame, to notice tab switches.
    tab: Option<TabId>,
    /// Focus the field on the next frame (Ctrl+L, new tab).
    focus_requested: bool,
}

impl AddressField {
    /// Focuses the field and selects its text on the next frame.
    pub(super) fn request_focus(&mut self) {
        self.focus_requested = true;
    }

    /// Goes back to following the page URL (after back, forward, reload).
    pub(super) fn stop_editing(&mut self) {
        self.editing = false;
    }

    /// Draws the pill for `tab`, `width` logical pixels wide.
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        width: f32,
        info: &TabInfo,
        strings: &Strings,
        actions: &mut Vec<Action>,
    ) -> Response {
        let (tab, state) = (info.tab, info.state.as_ref());
        let switched = self.tab != Some(tab);
        if switched {
            self.tab = Some(tab);
            self.editing = false;
        }
        if !self.editing {
            self.text = state
                .and_then(|state| state.url.clone())
                // The new tab page shows an empty field ready for typing.
                .filter(|url| !pages::is_new_tab(url))
                .unwrap_or_default();
        }
        let loading = state.is_some_and(|state| state.load == LoadState::Loading);

        let id = Id::new("address_field");
        let focused = ui.memory(|memory| memory.has_focus(id));
        let palette = style::palette(ui.ctx());
        let outline = if focused {
            palette.accent
        } else {
            palette.border
        };
        let frame = Frame::NONE
            .fill(color(palette.surface))
            .stroke(Stroke::new(LINE_WIDTH, color(outline)))
            .corner_radius(CornerRadius::same(METRICS.pill_radius))
            .inner_margin(Margin {
                left: METRICS.field_padding,
                right: END_PADDING,
                top: 0,
                bottom: 0,
            });
        let margins = f32::from(METRICS.field_padding) + f32::from(END_PADDING) + 2.0 * LINE_WIDTH;

        let response = frame
            .show(ui, |ui| {
                ui.set_width((width - margins).max(0.0));
                ui.set_height(METRICS.control_height - 2.0 * LINE_WIDTH);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let blocked = state.map_or(0, |state| state.blocked);
                    let badge = Badge::new(ui, blocked, info.site.as_ref());
                    let zoom = ZoomBadge::new(ui, info.zoom);
                    let popups = PopupBadge::new(ui, info.popups);
                    let spacing = ui.spacing().item_spacing.x;
                    let badges_width = badge.as_ref().map_or(0.0, |badge| badge.width() + spacing)
                        + zoom.as_ref().map_or(0.0, |zoom| zoom.width() + spacing)
                        + popups
                            .as_ref()
                            .map_or(0.0, |popups| popups.width() + spacing);
                    self.field(ui, id, loading, badges_width, strings, actions);
                    if let Some(zoom) = zoom {
                        zoom.show(ui, strings, actions);
                    }
                    if let Some(popups) = popups {
                        popups.show(ui, strings, actions);
                    }
                    if let Some(badge) = badge {
                        badge.show(ui, strings, actions);
                    }
                    if loading {
                        ui.add(
                            Spinner::new()
                                .size(SPINNER_SIZE)
                                .color(color(palette.accent)),
                        )
                        .on_hover_text(strings.get(Text::Loading));
                    }
                    let close = strings.get(Text::CloseTab);
                    if icons::button(ui, Icon::Close, true, close, ButtonSize::SMALL).clicked() {
                        actions.push(Action::CloseTab(tab));
                    }
                });
            })
            .response;
        if switched {
            response.scroll_to_me(None);
        }
        response
    }

    fn field(
        &mut self,
        ui: &mut egui::Ui,
        id: Id,
        loading: bool,
        badge_width: f32,
        strings: &Strings,
        actions: &mut Vec<Action>,
    ) {
        let spacing = ui.spacing().item_spacing.x;
        let spinner = if loading { SPINNER_SIZE + spacing } else { 0.0 };
        let trailing = ButtonSize::SMALL.side + spacing + spinner + badge_width;
        let mut layouter =
            |ui: &egui::Ui, text: &dyn TextBuffer, _wrap_width: f32| one_line(ui, text.as_str());
        let field = ui.add(
            TextEdit::singleline(&mut self.text)
                .id(id)
                .hint_text(strings.get(Text::AddressHint))
                .frame(Frame::NONE)
                .desired_width((ui.available_width() - trailing).max(0.0))
                .vertical_align(Align::Center)
                .layouter(&mut layouter),
        );

        if std::mem::take(&mut self.focus_requested) {
            field.request_focus();
        }
        if field.gained_focus() {
            select_all(ui.ctx(), id, &self.text);
        }
        if field.changed() {
            self.editing = true;
        }
        if field.lost_focus() {
            if ui.input(|input| input.key_pressed(Key::Enter)) {
                actions.push(Action::Go(self.text.clone()));
            }
            // Escape, Enter or clicking away all go back to following the page URL.
            self.editing = false;
        }
    }
}

/// Selects the whole field so typing replaces the current address.
fn select_all(ctx: &egui::Context, id: Id, text: &str) {
    if let Some(mut state) = TextEditState::load(ctx, id) {
        let end = CCursor::new(text.chars().count());
        state
            .cursor
            .set_char_range(Some(CCursorRange::two(CCursor::new(0), end)));
        state.store(ctx, id);
    }
}

/// Splits `http://` or `https://` off the front, so it can be shown muted.
fn split_scheme(address: &str) -> (&str, &str) {
    ["https://", "http://"]
        .into_iter()
        .find(|scheme| address.starts_with(scheme))
        .map_or(("", address), |scheme| address.split_at(scheme.len()))
}

/// The address laid out on one line, however long: the field clips what
/// does not fit. egui hands the layouter the field's width, but wrapping at
/// it would break a long address onto a second line the field cannot show.
fn one_line(ui: &egui::Ui, address: &str) -> std::sync::Arc<egui::Galley> {
    let job = address_layout(address, style::palette(ui.ctx()));
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

/// Address text with a muted scheme and the rest in the main text color.
fn address_layout(address: &str, palette: &Palette) -> LayoutJob {
    let font = FontId::proportional(TYPOGRAPHY.body_size);
    let (scheme, rest) = split_scheme(address);
    let mut job = LayoutJob::default();
    job.append(
        scheme,
        0.0,
        TextFormat::simple(font.clone(), color(palette.text_muted)),
    );
    job.append(rest, 0.0, TextFormat::simple(font, color(palette.text)));
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scheme_is_split_off() {
        assert_eq!(
            split_scheme("https://servo.org/a"),
            ("https://", "servo.org/a")
        );
        assert_eq!(split_scheme("http://x.y"), ("http://", "x.y"));
    }

    #[test]
    fn text_without_web_scheme_stays_whole() {
        assert_eq!(split_scheme("rust lang"), ("", "rust lang"));
        assert_eq!(split_scheme("about:blank"), ("", "about:blank"));
        assert_eq!(split_scheme("https:/"), ("", "https:/"));
        assert_eq!(split_scheme(""), ("", ""));
    }

    #[test]
    fn layout_keeps_every_character() {
        let job = address_layout("https://ação.br", &vb_theme::LIGHT);
        assert_eq!(job.text, "https://ação.br");
        assert_eq!(job.sections.len(), 2);
    }

    #[test]
    fn long_addresses_stay_on_one_line() {
        let ctx = egui::Context::default();
        let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
            let long = format!("https://example.com/{}", "segment/".repeat(40));
            assert_eq!(one_line(ui, &long).rows.len(), 1);
        });
    }
}
