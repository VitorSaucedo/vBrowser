//! Inactive tabs drawn as compact chips, and the width rules shared with the active tab.

use egui::text::{LayoutJob, TextWrapping};
use egui::{CornerRadius, FontId, Rect, Sense, Spinner, Stroke, StrokeKind, Vec2, pos2, vec2};
use vb_engine::{LoadState, PageState};
use vb_tabs::TabId;
use vb_theme::{METRICS, TYPOGRAPHY};

use super::icons::{self, ButtonSize, Icon};
use super::style::{LINE_WIDTH, color};
use super::{Action, TabInfo};
use crate::i18n::{Strings, Text};

/// Side of the loading spinner on a chip.
const SPINNER_SIZE: f32 = 12.0;

/// Widths of the active tab (address field) and of each inactive chip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Widths {
    pub(super) active: f32,
    pub(super) chip: f32,
}

/// Splits `available` width between the active tab and `inactive` chips.
///
/// Every tab gets an equal share, so the active tab never pushes the others
/// to the far end. When a share is too narrow for the address field, the
/// active tab keeps its minimum and the chips split the rest. When even
/// minimum sizes do not fit, the total exceeds `available` and the row scrolls.
pub(super) fn widths(available: f32, inactive: usize, spacing: f32) -> Widths {
    // Tab counts are tiny, so the conversion is exact.
    let count = inactive as f32;
    let without_gaps = available - spacing * count;
    let share = without_gaps / (count + 1.0);
    if share >= METRICS.address_min_width {
        return Widths {
            active: share,
            chip: share,
        };
    }
    let active = METRICS.address_min_width;
    let chip = if inactive == 0 {
        0.0
    } else {
        ((without_gaps - active) / count).max(METRICS.tab_min_width)
    };
    Widths { active, chip }
}

/// The text shown on a tab: its title, else its address without the scheme.
pub(super) fn label(state: Option<&PageState>) -> Option<String> {
    let state = state?;
    if let Some(title) = state.title.as_deref().map(str::trim)
        && !title.is_empty()
    {
        return Some(title.to_owned());
    }
    let url = state.url.as_deref()?;
    let without_scheme = url.split_once("://").map_or(url, |(_, rest)| rest);
    let label = without_scheme.trim_end_matches('/');
    (!label.is_empty()).then(|| label.to_owned())
}

/// Draws an inactive tab. Click activates it; the "×" or a middle click closes it.
pub(super) fn chip(
    ui: &mut egui::Ui,
    width: f32,
    tab: &TabInfo,
    strings: &Strings,
    actions: &mut Vec<Action>,
) {
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, METRICS.control_height), Sense::click());
    let close_center = pos2(
        rect.right() - f32::from(METRICS.pill_radius),
        rect.center().y,
    );
    let close_rect = Rect::from_center_size(close_center, Vec2::splat(ButtonSize::SMALL.side));
    let close = ui.interact(close_rect, close_id(tab.tab), Sense::click());
    let hovered = response.hovered() || close.hovered();

    let palette = super::style::palette(ui.ctx());
    let painter = ui.painter();
    let radius = CornerRadius::same(METRICS.pill_radius);
    let fill = if hovered {
        palette.border
    } else {
        palette.chip
    };
    painter.rect_filled(rect, radius, color(fill));
    if response.has_focus() {
        let ring = Stroke::new(LINE_WIDTH, color(palette.accent));
        painter.rect_stroke(rect, radius, ring, StrokeKind::Inside);
    }

    let text = label(tab.state.as_ref());
    let text = text.as_deref().unwrap_or(strings.get(Text::Untitled));
    let ink = color(if hovered {
        palette.text
    } else {
        palette.text_muted
    });
    let mut left = rect.left() + f32::from(METRICS.field_padding);
    let right = close_rect.left() - ui.spacing().item_spacing.x / 2.0;
    let loading = tab
        .state
        .as_ref()
        .is_some_and(|state| state.load == LoadState::Loading);
    if loading {
        let spinner = Rect::from_min_size(
            pos2(left, rect.center().y - SPINNER_SIZE / 2.0),
            Vec2::splat(SPINNER_SIZE),
        );
        Spinner::new()
            .color(color(palette.accent))
            .paint_at(ui, spinner);
        left += SPINNER_SIZE + ui.spacing().item_spacing.x;
    }
    let mut job = LayoutJob::simple_singleline(
        text.to_owned(),
        FontId::proportional(TYPOGRAPHY.body_size),
        ink,
    );
    job.wrap = TextWrapping::truncate_at_width((right - left).max(0.0));
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let top = rect.center().y - galley.size().y / 2.0;
    painter.galley(pos2(left, top), galley, ink);

    if hovered {
        if close.hovered() {
            painter.circle_filled(
                close_center,
                ButtonSize::SMALL.side / 2.0,
                color(palette.chip),
            );
        }
        let stroke = Stroke::new(METRICS.icon_stroke, color(palette.text));
        icons::paint(
            painter,
            Icon::Close,
            close_center,
            ButtonSize::SMALL.icon,
            stroke,
        );
    }

    if close.clicked() || response.middle_clicked() {
        actions.push(Action::CloseTab(tab.tab));
    } else if response.clicked() {
        actions.push(Action::ActivateTab(tab.tab));
    }
    close.on_hover_text(strings.get(Text::CloseTab));
    response.on_hover_text(text);
}

fn close_id(tab: TabId) -> egui::Id {
    egui::Id::new(("close_tab", tab))
}

#[cfg(test)]
mod tests {
    use vb_engine::LoadState;

    use super::*;

    const SPACING: f32 = 6.0;

    fn state(title: Option<&str>, url: Option<&str>) -> PageState {
        PageState {
            url: url.map(str::to_owned),
            title: title.map(str::to_owned),
            load: LoadState::Loaded,
            can_go_back: false,
            can_go_forward: false,
            blocked: 0,
        }
    }

    fn total(widths: Widths, inactive: usize) -> f32 {
        let count = inactive as f32;
        widths.active + count * (widths.chip + SPACING)
    }

    #[test]
    fn single_tab_takes_all_the_room() {
        let widths = widths(1000.0, 0, SPACING);
        assert_eq!(widths.active, 1000.0);
    }

    #[test]
    fn tabs_share_a_wide_row_equally() {
        let widths = widths(1700.0, 1, SPACING);
        assert_eq!(widths.active, widths.chip);
        assert!((total(widths, 1) - 1700.0).abs() < 1e-3);
    }

    #[test]
    fn narrow_share_keeps_the_address_usable() {
        let widths = widths(1000.0, 5, SPACING);
        assert_eq!(widths.active, METRICS.address_min_width);
        assert!(widths.chip < widths.active);
        assert!(widths.chip >= METRICS.tab_min_width);
        assert!((total(widths, 5) - 1000.0).abs() < 1e-3);
    }

    #[test]
    fn crowded_row_keeps_minimums_and_overflows() {
        let widths = widths(500.0, 10, SPACING);
        assert_eq!(widths.chip, METRICS.tab_min_width);
        assert_eq!(widths.active, METRICS.address_min_width);
        assert!(total(widths, 10) > 500.0);
    }

    #[test]
    fn row_narrower_than_the_address_minimum() {
        let widths = widths(100.0, 0, SPACING);
        assert_eq!(widths.active, METRICS.address_min_width);
    }

    #[test]
    fn label_prefers_the_title() {
        let state = state(Some("  Rust  "), Some("https://rust-lang.org/"));
        assert_eq!(label(Some(&state)).as_deref(), Some("Rust"));
    }

    #[test]
    fn label_falls_back_to_address_without_scheme() {
        let blank_title = state(Some("   "), Some("https://servo.org/"));
        assert_eq!(label(Some(&blank_title)).as_deref(), Some("servo.org"));
        let about = state(None, Some("about:blank"));
        assert_eq!(label(Some(&about)).as_deref(), Some("about:blank"));
    }

    #[test]
    fn label_is_none_without_title_or_address() {
        assert_eq!(label(None), None);
        assert_eq!(label(Some(&state(None, None))), None);
        assert_eq!(label(Some(&state(None, Some("https://")))), None);
    }
}
