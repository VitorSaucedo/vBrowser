//! The single top bar: brand, navigation buttons, address field and load indicator.

use egui::text::{CCursor, CCursorRange, LayoutJob, TextFormat};
use egui::text_edit::TextEditState;
use egui::{
    Align, Button, CornerRadius, FontId, Frame, Id, Key, Layout, Margin, Response, RichText,
    Spinner, Stroke, TextBuffer, TextEdit,
};
use vb_engine::{LoadState, PageState, SearchEngine};
use vb_theme::{LIGHT, METRICS, TYPOGRAPHY};

use super::style::{LINE_WIDTH, color};
use super::{Action, brand, omnibox};
use crate::i18n::{Strings, Text};

/// The search used for address field text that is not an address (`busca_padrao`).
const SEARCH: SearchEngine = SearchEngine::Google;

/// State the bar keeps between frames.
#[derive(Debug, Default)]
pub(super) struct Toolbar {
    /// Text in the address field.
    address: String,
    /// The user is editing, so page URL changes must not overwrite the field.
    editing: bool,
}

impl Toolbar {
    /// Draws the bar and appends what the user asked for to `actions`.
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        page: Option<&PageState>,
        strings: &Strings,
        actions: &mut Vec<Action>,
    ) {
        if !self.editing {
            self.address = page.and_then(|page| page.url.clone()).unwrap_or_default();
        }
        let can_go_back = page.is_some_and(|page| page.can_go_back);
        let can_go_forward = page.is_some_and(|page| page.can_go_forward);
        let loading = page.is_some_and(|page| page.load == LoadState::Loading);

        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            brand::show(ui);
            ui.add_space(METRICS.spacing);
            if icon_button(ui, "⏴", can_go_back, strings.get(Text::Back)).clicked() {
                self.navigate(actions, Action::Back);
            }
            if icon_button(ui, "⏵", can_go_forward, strings.get(Text::Forward)).clicked() {
                self.navigate(actions, Action::Forward);
            }
            if icon_button(ui, "↻", page.is_some(), strings.get(Text::Reload)).clicked() {
                self.navigate(actions, Action::Reload);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if loading {
                    ui.add(Spinner::new().color(color(LIGHT.accent)))
                        .on_hover_text(strings.get(Text::Loading));
                }
                self.address_field(ui, strings, actions);
            });
        });
    }

    /// The address "pill": chip background, no border, accent ring while focused.
    fn address_field(&mut self, ui: &mut egui::Ui, strings: &Strings, actions: &mut Vec<Action>) {
        let id = Id::new("address_field");
        let focused = ui.memory(|memory| memory.has_focus(id));
        let ring = if focused {
            Stroke::new(LINE_WIDTH, color(LIGHT.accent))
        } else {
            Stroke::NONE
        };
        let pill = Frame::NONE
            .fill(color(LIGHT.chip))
            .corner_radius(CornerRadius::same(METRICS.pill_radius))
            .stroke(ring)
            .inner_margin(Margin::symmetric(METRICS.field_padding, 0));
        let mut layouter = |ui: &egui::Ui, text: &dyn TextBuffer, wrap_width: f32| {
            let mut job = address_layout(text.as_str());
            job.wrap.max_width = wrap_width;
            ui.fonts_mut(|fonts| fonts.layout_job(job))
        };

        let size = egui::vec2(ui.available_width(), METRICS.control_height);
        let field = ui.add_sized(
            size,
            TextEdit::singleline(&mut self.address)
                .id(id)
                .hint_text(strings.get(Text::AddressHint))
                .frame(pill)
                .vertical_align(Align::Center)
                .layouter(&mut layouter),
        );

        if field.gained_focus() {
            select_all(ui.ctx(), id, &self.address);
        }
        if field.changed() {
            self.editing = true;
        }
        if field.lost_focus() {
            if ui.input(|input| input.key_pressed(Key::Enter))
                && let Some(address) = omnibox::resolve(&self.address, SEARCH)
            {
                actions.push(Action::Open(address));
            }
            // Escape, Enter or clicking away all go back to following the page URL.
            self.editing = false;
        }
    }

    fn navigate(&mut self, actions: &mut Vec<Action>, action: Action) {
        self.editing = false;
        actions.push(action);
    }
}

/// A round, frameless button that shows a chip background on hover.
fn icon_button(ui: &mut egui::Ui, icon: &str, enabled: bool, label: &str) -> Response {
    let side = METRICS.control_height;
    let button = Button::new(RichText::new(icon).size(TYPOGRAPHY.icon_size))
        .frame(true)
        .frame_when_inactive(false)
        .corner_radius(CornerRadius::same(METRICS.pill_radius))
        .min_size(egui::vec2(side, side));
    ui.add_enabled(enabled, button).on_hover_text(label)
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

/// Address text with a muted scheme and the rest in the main text color.
fn address_layout(address: &str) -> LayoutJob {
    let font = FontId::proportional(TYPOGRAPHY.body_size);
    let (scheme, rest) = split_scheme(address);
    let mut job = LayoutJob::default();
    job.append(
        scheme,
        0.0,
        TextFormat::simple(font.clone(), color(LIGHT.text_muted)),
    );
    job.append(rest, 0.0, TextFormat::simple(font, color(LIGHT.text)));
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
        let job = address_layout("https://ação.br");
        assert_eq!(job.text, "https://ação.br");
        assert_eq!(job.sections.len(), 2);
    }
}
