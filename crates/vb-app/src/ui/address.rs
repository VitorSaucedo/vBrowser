//! The active tab: an address field in a pill, with a bookmark star, a load
//! spinner and a close button, and suggestions below it while typing.

use egui::text::{CCursor, CCursorRange, LayoutJob, TextFormat};
use egui::text_edit::TextEditState;
use egui::{
    Align, CornerRadius, FontId, Frame, Id, Key, Layout, Margin, Modifiers, Response, Sense,
    Spinner, Stroke, TextBuffer, TextEdit, vec2,
};
use vb_engine::LoadState;
use vb_tabs::TabId;
use vb_theme::{METRICS, Palette, TYPOGRAPHY};

use super::badge::Badge;
use super::icons::{self, ButtonSize, Icon};
use super::popup_badge::PopupBadge;
use super::style::{self, LINE_WIDTH, color};
use super::suggestion_menu::{self, Row};
use super::zoom_badge::ZoomBadge;
use super::{Action, SuggestionList, TabInfo};
use crate::i18n::{Strings, Text};
use crate::pages;

/// Space between the close button and the pill's right edge.
const END_PADDING: i8 = 4;

/// The address field's egui id.
const FIELD_ID: &str = "address_field";

/// Diameter of the load spinner inside the pill.
const SPINNER_SIZE: f32 = 14.0;

/// Side of the unencrypted HTTP warning icon inside the pill.
const WARNING_SIZE: f32 = 14.0;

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
    /// The suggestion row the arrow keys chose.
    selected: Row,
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
        suggestions: &SuggestionList<'_>,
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

        let id = Id::new(FIELD_ID);
        let focused = ui.memory(|memory| memory.has_focus(id));
        // Suggestions show only for the text they were found for.
        let menu = (focused
            && self.editing
            && suggestions.text == self.text
            && !self.text.trim().is_empty())
        .then_some(suggestions);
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
                    if info.pinned {
                        pinned_indicator(ui, tab, strings, actions);
                    }
                    let insecure = !self.editing
                        && is_insecure_http(state.and_then(|state| state.url.as_deref()));
                    if insecure {
                        insecure_indicator(ui, strings);
                    }
                    let blocked = state.map_or(0, |state| state.blocked);
                    let badge = Badge::new(ui, blocked, info.site.as_ref());
                    let zoom = ZoomBadge::new(ui, info.zoom);
                    let popups = PopupBadge::new(ui, info.popups);
                    let spacing = ui.spacing().item_spacing.x;
                    let star_width = info
                        .bookmarked
                        .map_or(0.0, |_| ButtonSize::SMALL.side + spacing);
                    let badges_width = star_width
                        + badge.as_ref().map_or(0.0, |badge| badge.width() + spacing)
                        + zoom.as_ref().map_or(0.0, |zoom| zoom.width() + spacing)
                        + popups
                            .as_ref()
                            .map_or(0.0, |popups| popups.width() + spacing);
                    let spinner = if loading { SPINNER_SIZE + spacing } else { 0.0 };
                    let trailing = ButtonSize::SMALL.side + spacing + spinner + badges_width;
                    self.field(ui, id, trailing, menu, strings, actions);
                    if let Some(bookmarked) = info.bookmarked {
                        star(ui, bookmarked, strings, actions);
                    }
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
        if let Some(list) = menu {
            let pressed = suggestion_menu::show(
                ui.ctx(),
                response.rect,
                &self.text,
                list,
                self.selected,
                strings,
            );
            if let Some(row) = pressed {
                actions.push(Action::Go(suggestion_menu::target(&self.text, list, row)));
                self.editing = false;
                self.selected = 0;
                ui.memory_mut(|memory| memory.surrender_focus(id));
            }
        }
        response
    }

    /// The text field, leaving `trailing` pixels for what follows it.
    fn field(
        &mut self,
        ui: &mut egui::Ui,
        id: Id,
        trailing: f32,
        menu: Option<&SuggestionList<'_>>,
        strings: &Strings,
        actions: &mut Vec<Action>,
    ) {
        if let Some(list) = menu {
            let rows = list.found.len() + 1;
            let mut moved = |key, down| {
                if ui.input_mut(|input| input.consume_key(Modifiers::NONE, key)) {
                    self.selected = suggestion_menu::step(self.selected, rows, down);
                }
            };
            moved(Key::ArrowDown, true);
            moved(Key::ArrowUp, false);
        }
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
            self.selected = 0;
            actions.push(Action::AddressTyped(self.text.clone()));
        }
        if field.lost_focus() {
            if ui.input(|input| input.key_pressed(Key::Enter)) {
                let target = match menu {
                    Some(list) => suggestion_menu::target(&self.text, list, self.selected),
                    None => self.text.clone(),
                };
                actions.push(Action::Go(target));
            }
            // Escape, Enter or clicking away all go back to following the page URL.
            self.editing = false;
            self.selected = 0;
        }
    }
}

/// Clickable pin shown on the active tab when pinned, to unpin it in one click.
fn pinned_indicator(ui: &mut egui::Ui, tab: TabId, strings: &Strings, actions: &mut Vec<Action>) {
    let size = ButtonSize::SMALL;
    let (rect, response) = ui.allocate_exact_size(vec2(size.side, size.side), Sense::click());
    let palette = style::palette(ui.ctx());
    let painter = ui.painter();
    let center = rect.center();
    if response.hovered() {
        painter.circle_filled(center, size.side / 2.0, color(palette.chip));
    }
    let stroke = Stroke::new(METRICS.icon_stroke * 0.85, color(palette.accent_strong));
    icons::paint(painter, Icon::Pin, center, size.icon, stroke);
    if response
        .on_hover_text(strings.get(Text::TabUnpin))
        .clicked()
    {
        actions.push(Action::TogglePinTab(tab));
    }
}

/// Subtle warning triangle shown on remote unencrypted `http://` pages.
fn insecure_indicator(ui: &mut egui::Ui, strings: &Strings) {
    let (rect, response) =
        ui.allocate_exact_size(vec2(WARNING_SIZE, METRICS.control_height), Sense::hover());
    let palette = style::palette(ui.ctx());
    let stroke = Stroke::new(METRICS.icon_stroke * 0.85, color(palette.accent_strong));
    icons::paint(
        ui.painter(),
        Icon::Warning,
        rect.center(),
        WARNING_SIZE,
        stroke,
    );
    response.on_hover_text(strings.get(Text::ConnectionInsecure));
}

/// Whether `url` is a remote unencrypted `http://` page (loopback excluded).
fn is_insecure_http(url: Option<&str>) -> bool {
    let Some(rest) = url.and_then(|url| url.strip_prefix("http://")) else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host_port = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = if let Some(v6) = host_port.strip_prefix('[') {
        v6.split(']').next().unwrap_or("")
    } else {
        host_port.split(':').next().unwrap_or("")
    };
    !host.is_empty()
        && !host.eq_ignore_ascii_case("localhost")
        && host != "127.0.0.1"
        && host != "::1"
}

/// The star that bookmarks the page, filled when it is a bookmark.
fn star(ui: &mut egui::Ui, bookmarked: bool, strings: &Strings, actions: &mut Vec<Action>) {
    let size = ButtonSize::SMALL;
    let (rect, response) = ui.allocate_exact_size(vec2(size.side, size.side), Sense::click());
    let palette = style::palette(ui.ctx());
    let painter = ui.painter();
    let center = rect.center();
    if response.hovered() {
        painter.circle_filled(center, size.side / 2.0, color(palette.chip));
    }
    let ink = if bookmarked {
        icons::fill_star(painter, center, size.icon, color(palette.accent));
        color(palette.accent_strong)
    } else {
        color(palette.text_muted)
    };
    let stroke = Stroke::new(METRICS.icon_stroke, ink);
    icons::paint(painter, Icon::Star, center, size.icon, stroke);
    let label = if bookmarked {
        Text::BookmarkRemove
    } else {
        Text::BookmarkAdd
    };
    if response.on_hover_text(strings.get(label)).clicked() {
        actions.push(Action::ToggleBookmark);
    }
}

/// Selects the whole field so typing replaces the current address.
pub(super) fn select_all(ctx: &egui::Context, id: Id, text: &str) {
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

    #[test]
    fn insecure_http_flags_remote_http_only() {
        assert!(is_insecure_http(Some("http://example.com/page")));
        assert!(is_insecure_http(Some("http://example.com:8080/a")));
        assert!(!is_insecure_http(Some("https://example.com/")));
        assert!(!is_insecure_http(Some("http://localhost:8080/")));
        assert!(!is_insecure_http(Some("http://127.0.0.1/test")));
        assert!(!is_insecure_http(Some("http://[::1]:3000/")));
        assert!(!is_insecure_http(Some("vbrowser://settings/")));
        assert!(!is_insecure_http(None));
    }
}
