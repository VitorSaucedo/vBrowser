//! The list under the address field while typing: first what Enter does
//! with the typed text (open it or search for it), then suggested pages.
//!
//! Titles and addresses come from the web (SEG-03): they are only ever laid
//! out as plain text.

use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{
    Align2, Area, CornerRadius, FontId, Frame, Id, Margin, Order, Rect, Sense, Stroke, Vec2, vec2,
};
use vb_engine::SearchEngine;
use vb_theme::{METRICS, Palette, TYPOGRAPHY};

use super::SuggestionList;
use super::icons::{self, Icon};
use super::omnibox;
use super::style::{self, LINE_WIDTH, color};
use crate::i18n::{Strings, Text};

/// Height of one row.
const ROW_HEIGHT: f32 = 30.0;

/// Gap between the address field and the list.
const GAP: f32 = 4.0;

/// Space between a row's icon and its text.
const ICON_GAP: f32 = 10.0;

/// Which row is chosen: 0 is the typed text, then the suggestions in order.
pub(super) type Row = usize;

/// The row the arrow keys move to from `selected`, in a list of `rows`
/// rows. Moving past either end stays there.
pub(super) fn step(selected: Row, rows: usize, down: bool) -> Row {
    if down {
        (selected + 1).min(rows.saturating_sub(1))
    } else {
        selected.saturating_sub(1)
    }
}

/// What choosing `row` opens: the typed text itself, or a suggested page's
/// address.
pub(super) fn target(typed: &str, list: &SuggestionList<'_>, row: Row) -> String {
    row.checked_sub(1)
        .and_then(|index| list.found.get(index))
        .map_or_else(|| typed.to_owned(), |suggestion| suggestion.url.clone())
}

/// Draws the list below `field` with `selected` highlighted; returns the
/// row the user pressed with the pointer, if any.
pub(super) fn show(
    ctx: &egui::Context,
    field: Rect,
    typed: &str,
    list: &SuggestionList<'_>,
    selected: Row,
    strings: &Strings,
) -> Option<Row> {
    let palette = style::palette(ctx);
    let mut pressed = None;
    Area::new(Id::new("address_suggestions"))
        .fixed_pos(field.left_bottom() + vec2(0.0, GAP))
        .pivot(Align2::LEFT_TOP)
        .order(Order::Foreground)
        .show(ctx, |ui| {
            Frame::NONE
                .fill(color(palette.surface))
                .stroke(Stroke::new(LINE_WIDTH, color(palette.border)))
                .corner_radius(CornerRadius::same(METRICS.corner_radius))
                .inner_margin(Margin::same(4))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    let width = (field.width() - 8.0 - 2.0 * LINE_WIDTH).max(0.0);
                    let first = first_row(typed, list.search, strings, palette);
                    if row(ui, width, first, selected == 0) {
                        pressed = Some(0);
                    }
                    for (index, suggestion) in list.found.iter().enumerate() {
                        let icon = if suggestion.bookmarked {
                            Icon::Star
                        } else {
                            Icon::Clock
                        };
                        let title = suggestion.title.as_deref().unwrap_or(&suggestion.url);
                        let text = two_part(title, shown_address(&suggestion.url), palette);
                        if row(ui, width, (icon, text), selected == index + 1) {
                            pressed = Some(index + 1);
                        }
                    }
                });
        });
    pressed
}

/// The typed text and what Enter does with it.
fn first_row(
    typed: &str,
    search: SearchEngine,
    strings: &Strings,
    palette: &Palette,
) -> (Icon, LayoutJob) {
    let typed = typed.trim();
    if omnibox::is_address(typed) {
        (
            Icon::Forward,
            two_part(typed, strings.get(Text::SuggestOpenAddress), palette),
        )
    } else {
        let hint = match search {
            SearchEngine::Google => Text::SearchHintGoogle,
            SearchEngine::DuckDuckGo => Text::SearchHintDuckDuckGo,
            SearchEngine::Startpage => Text::SearchHintStartpage,
            SearchEngine::Brave => Text::SearchHintBrave,
            SearchEngine::Qwant => Text::SearchHintQwant,
        };
        (Icon::Search, two_part(typed, strings.get(hint), palette))
    }
}

/// One row; returns whether the pointer was pressed on it. Rows act on the
/// press, not the release: by the release the field has lost focus, and
/// the list would be gone.
fn row(ui: &mut egui::Ui, width: f32, (icon, text): (Icon, LayoutJob), selected: bool) -> bool {
    let palette = style::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(width, ROW_HEIGHT), Sense::click());
    let painter = ui.painter();
    if selected || response.hovered() {
        let radius = CornerRadius::same(METRICS.corner_radius.saturating_sub(2));
        painter.rect_filled(rect, radius, color(palette.chip));
    }
    let icon_center = rect.left_center() + vec2(8.0 + METRICS.icon_size / 2.0, 0.0);
    let ink = Stroke::new(METRICS.icon_stroke, color(palette.text_muted));
    icons::paint(painter, icon, icon_center, METRICS.icon_size, ink);

    let text_left = icon_center.x + METRICS.icon_size / 2.0 + ICON_GAP;
    let mut text = text;
    text.wrap = TextWrapping::truncate_at_width((rect.right() - 8.0 - text_left).max(0.0));
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(text));
    let top = rect.center().y - galley.size().y / 2.0;
    painter.galley(egui::pos2(text_left, top), galley, color(palette.text));

    response.hovered() && ui.input(|input| input.pointer.primary_pressed())
}

/// `main` in the text color, then `muted` after a gap, on one line.
fn two_part(main: &str, muted: &str, palette: &Palette) -> LayoutJob {
    let font = FontId::proportional(TYPOGRAPHY.body_size);
    let mut job = LayoutJob::default();
    job.append(
        main,
        0.0,
        TextFormat::simple(font.clone(), color(palette.text)),
    );
    job.append(
        muted,
        12.0,
        TextFormat::simple(font, color(palette.text_muted)),
    );
    job
}

/// An address as shown in a row: without `https://` and a trailing `/`.
fn shown_address(url: &str) -> &str {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    rest.strip_suffix('/').unwrap_or(rest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::suggestions::Suggestion;

    fn list(found: &[Suggestion]) -> SuggestionList<'_> {
        SuggestionList {
            text: "a",
            found,
            search: SearchEngine::Google,
        }
    }

    fn suggestion(url: &str) -> Suggestion {
        Suggestion {
            url: url.to_owned(),
            title: None,
            bookmarked: false,
        }
    }

    #[test]
    fn arrows_move_within_the_list() {
        assert_eq!(step(0, 3, true), 1);
        assert_eq!(step(1, 3, true), 2);
        assert_eq!(step(2, 3, true), 2);
        assert_eq!(step(2, 3, false), 1);
        assert_eq!(step(0, 3, false), 0);
        assert_eq!(step(0, 1, true), 0);
        assert_eq!(step(0, 0, true), 0);
    }

    #[test]
    fn rows_open_the_typed_text_or_a_page() {
        let found = [
            suggestion("https://a.example/"),
            suggestion("https://b.example/"),
        ];
        let list = list(&found);
        assert_eq!(target("rust lang", &list, 0), "rust lang");
        assert_eq!(target("rust lang", &list, 2), "https://b.example/");
        // A row that no longer exists falls back to the typed text.
        assert_eq!(target("rust lang", &list, 9), "rust lang");
    }

    #[test]
    fn addresses_are_shown_without_scheme_and_final_slash() {
        assert_eq!(shown_address("https://servo.org/"), "servo.org");
        assert_eq!(shown_address("http://a.example/x/"), "a.example/x");
        assert_eq!(shown_address("https://a.example/x?q=1"), "a.example/x?q=1");
    }

    #[test]
    fn two_part_text_keeps_both_parts_on_one_line() {
        let job = two_part("Servo", "servo.org", &vb_theme::LIGHT);
        assert_eq!(job.text, "Servoservo.org");
        assert_eq!(job.sections.len(), 2);
        assert!(job.sections[1].leading_space > 0.0);
    }
}
