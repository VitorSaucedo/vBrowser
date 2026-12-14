//! The single top bar: navigation buttons, address field and load indicator.

use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditState;
use egui::{Align, Button, Id, Key, Layout, Response, Spinner, TextEdit};
use vb_engine::{LoadState, PageState, SearchEngine};
use vb_theme::METRICS;

use super::Action;
use super::omnibox;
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
                    ui.add(Spinner::new())
                        .on_hover_text(strings.get(Text::Loading));
                }
                self.address_field(ui, strings, actions);
            });
        });
    }

    fn address_field(&mut self, ui: &mut egui::Ui, strings: &Strings, actions: &mut Vec<Action>) {
        let id = Id::new("address_field");
        let size = egui::vec2(ui.available_width(), METRICS.control_height);
        let field = ui.add_sized(
            size,
            TextEdit::singleline(&mut self.address)
                .id(id)
                .hint_text(strings.get(Text::AddressHint))
                .vertical_align(Align::Center),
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

fn icon_button(ui: &mut egui::Ui, icon: &str, enabled: bool, label: &str) -> Response {
    let side = METRICS.control_height;
    let button = Button::new(icon)
        .frame(false)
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
