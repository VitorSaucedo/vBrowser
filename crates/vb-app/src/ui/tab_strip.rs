//! Inactive tabs drawn as compact chips, and the width rules shared with the active tab.

use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Button, Color32, CornerRadius, FontId, Image, Rect, Response, Sense, Spinner, Stroke,
    StrokeKind, Vec2, pos2, vec2,
};
use vb_engine::{LoadState, PageState};
use vb_tabs::TabId;
use vb_theme::{METRICS, TYPOGRAPHY};

use super::icons::{self, ButtonSize, Icon};
use super::style::{LINE_WIDTH, color};
use super::{Action, TabInfo};
use crate::i18n::{Strings, Text};

/// Side of the loading spinner on a chip.
const SPINNER_SIZE: f32 = 12.0;
/// Side of the site icon on a chip.
const FAVICON_SIZE: f32 = 16.0;
/// Side of the "playing sound" icon on a chip.
const SPEAKER_SIZE: f32 = 13.0;
/// Fixed width of an inactive pinned tab chip (icon only).
pub(super) const PINNED_WIDTH: f32 = 36.0;

/// Widths of the active tab (address field) and of each inactive unpinned chip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Widths {
    pub(super) active: f32,
    pub(super) chip: f32,
}

/// Splits `available` width between pinned chips (fixed [`PINNED_WIDTH`]), the
/// active tab and `inactive_unpinned` chips.
pub(super) fn widths(
    available: f32,
    inactive_pinned: usize,
    inactive_unpinned: usize,
    spacing: f32,
) -> Widths {
    let pinned_space = if inactive_pinned == 0 {
        0.0
    } else {
        inactive_pinned as f32 * (PINNED_WIDTH + spacing)
    };
    let remaining = (available - pinned_space).max(0.0);
    // Tab counts are tiny, so the conversion is exact.
    let count = inactive_unpinned as f32;
    let without_gaps = remaining - spacing * count;
    let share = without_gaps / (count + 1.0);
    if share >= METRICS.address_min_width {
        return Widths {
            active: share,
            chip: share,
        };
    }
    let active = METRICS.address_min_width;
    let chip = if inactive_unpinned == 0 {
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

/// Where a dragged tab lands when dropped at `x`: the number of other tabs
/// whose middle is left of it, which is its index once taken out of the row.
pub(super) fn drop_index(other_middles: &[f32], x: f32) -> usize {
    other_middles.iter().filter(|middle| **middle < x).count()
}

/// Draws an inactive tab. Click activates it; the "×" or a middle click
/// closes it; a right click opens the tab menu. Returns the chip's
/// response, which the row follows for dragging.
pub(super) fn chip(
    ui: &mut egui::Ui,
    width: f32,
    tab: &TabInfo,
    strings: &Strings,
    actions: &mut Vec<Action>,
) -> Response {
    let (rect, response) =
        ui.allocate_exact_size(vec2(width, METRICS.control_height), Sense::click_and_drag());
    let close_center = pos2(
        rect.right() - f32::from(METRICS.pill_radius),
        rect.center().y,
    );
    let close_rect = Rect::from_center_size(close_center, Vec2::splat(ButtonSize::SMALL.side));
    let close = (!tab.pinned).then(|| ui.interact(close_rect, close_id(tab.tab), Sense::click()));
    let hovered = response.hovered() || close.as_ref().is_some_and(Response::hovered);

    let palette = super::style::palette(ui.ctx());
    let painter = ui.painter();
    let radius = CornerRadius::same(METRICS.pill_radius);
    let fill = if hovered {
        palette.border
    } else if tab.suspended {
        palette.background
    } else {
        palette.chip
    };
    painter.rect_filled(rect, radius, color(fill));
    if tab.suspended && !hovered {
        let outline = Stroke::new(LINE_WIDTH, color(palette.border));
        painter.rect_stroke(rect, radius, outline, StrokeKind::Inside);
    }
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
    let loading = tab
        .state
        .as_ref()
        .is_some_and(|state| state.load == LoadState::Loading);

    if tab.pinned {
        let center_square = |side: f32| Rect::from_center_size(rect.center(), Vec2::splat(side));
        if loading {
            Spinner::new()
                .color(color(palette.accent))
                .paint_at(ui, center_square(SPINNER_SIZE));
        } else if let Some(favicon) = tab.favicon {
            let mut image = Image::new((favicon, Vec2::splat(FAVICON_SIZE)));
            if tab.suspended && !hovered {
                image = image.tint(Color32::from_white_alpha(160));
            }
            image.paint_at(ui, center_square(FAVICON_SIZE));
        } else {
            let initial = text
                .chars()
                .next()
                .map_or('?', |ch| ch.to_uppercase().next().unwrap_or(ch));
            let job = LayoutJob::simple_singleline(
                initial.to_string(),
                FontId::proportional(TYPOGRAPHY.body_size),
                ink,
            );
            let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
            painter.galley(rect.center() - galley.size() / 2.0, galley, ink);
        }
    } else {
        let mut left = rect.left() + f32::from(METRICS.field_padding);
        let right = close_rect.left() - ui.spacing().item_spacing.x / 2.0;
        let gap = ui.spacing().item_spacing.x;
        let square = |left: f32, side: f32| {
            Rect::from_min_size(pos2(left, rect.center().y - side / 2.0), Vec2::splat(side))
        };
        if loading {
            Spinner::new()
                .color(color(palette.accent))
                .paint_at(ui, square(left, SPINNER_SIZE));
            left += SPINNER_SIZE + gap;
        } else if let Some(favicon) = tab.favicon {
            let size = Vec2::splat(FAVICON_SIZE);
            let mut image = Image::new((favicon, size));
            if tab.suspended && !hovered {
                image = image.tint(Color32::from_white_alpha(160));
            }
            image.paint_at(ui, square(left, FAVICON_SIZE));
            left += FAVICON_SIZE + gap;
        }
        if tab.playing {
            let stroke = Stroke::new(METRICS.icon_stroke * 0.8, ink);
            let center = square(left, SPEAKER_SIZE).center();
            icons::paint(painter, Icon::Speaker, center, SPEAKER_SIZE, stroke);
            left += SPEAKER_SIZE + gap;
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
            if close.as_ref().is_some_and(Response::hovered) {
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
    }

    let close_clicked = close.as_ref().is_some_and(Response::clicked);
    if close_clicked || (!tab.pinned && response.middle_clicked()) {
        actions.push(Action::CloseTab(tab.tab));
    } else if response.clicked() {
        actions.push(Action::ActivateTab(tab.tab));
    }
    if let Some(close) = close {
        close.on_hover_text(strings.get(Text::CloseTab));
    }
    let response = response.on_hover_text(tooltip_text(text, tab.playing, tab.suspended, strings));
    response.context_menu(|ui| menu(ui, tab, strings, actions));
    response
}

fn tooltip_text(title: &str, playing: bool, suspended: bool, strings: &Strings) -> String {
    if playing {
        format!("{title}\n{}", strings.get(Text::TabPlaying))
    } else if suspended {
        format!("{title}\n{}", strings.get(Text::TabSuspended))
    } else {
        title.to_owned()
    }
}

/// The tab menu, on a right click.
fn menu(ui: &mut egui::Ui, tab: &TabInfo, strings: &Strings, actions: &mut Vec<Action>) {
    let id = tab.tab;
    let pin_label = if tab.pinned {
        Text::TabUnpin
    } else {
        Text::TabPin
    };
    let items = [
        (Text::TabReload, Action::ReloadTab(id), true),
        (Text::TabDuplicate, Action::DuplicateTab(id), true),
        (pin_label, Action::TogglePinTab(id), true),
        (
            Text::TabSuspend,
            Action::SuspendTab(id),
            !tab.suspended && !tab.playing,
        ),
        (Text::TabSuspendOthers, Action::SuspendOtherTabs(id), true),
        (Text::CloseTab, Action::CloseTab(id), true),
        (Text::TabCloseOthers, Action::CloseOtherTabs(id), true),
        (Text::TabCloseRight, Action::CloseTabsToRight(id), true),
        (Text::TabReopenClosed, Action::ReopenClosedTab, true),
    ];
    for (label, action, enabled) in items {
        if ui
            .add_enabled(enabled, Button::new(strings.get(label)))
            .clicked()
        {
            actions.push(action);
            ui.close();
        }
    }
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
        let widths = widths(1000.0, 0, 0, SPACING);
        assert_eq!(widths.active, 1000.0);
    }

    #[test]
    fn tabs_share_a_wide_row_equally() {
        let widths = widths(1700.0, 0, 1, SPACING);
        assert_eq!(widths.active, widths.chip);
        assert!((total(widths, 1) - 1700.0).abs() < 1e-3);
    }

    #[test]
    fn narrow_share_keeps_the_address_usable() {
        let widths = widths(1000.0, 0, 5, SPACING);
        assert_eq!(widths.active, METRICS.address_min_width);
        assert!(widths.chip < widths.active);
        assert!(widths.chip >= METRICS.tab_min_width);
        assert!((total(widths, 5) - 1000.0).abs() < 1e-3);
    }

    #[test]
    fn crowded_row_keeps_minimums_and_overflows() {
        let widths = widths(500.0, 0, 10, SPACING);
        assert_eq!(widths.chip, METRICS.tab_min_width);
        assert_eq!(widths.active, METRICS.address_min_width);
        assert!(total(widths, 10) > 500.0);
    }

    #[test]
    fn row_narrower_than_the_address_minimum() {
        let widths = widths(100.0, 0, 0, SPACING);
        assert_eq!(widths.active, METRICS.address_min_width);
    }

    #[test]
    fn pinned_tabs_reserve_fixed_width_before_splitting_the_rest() {
        let widths = widths(1000.0, 2, 1, SPACING);
        let pinned_space = 2.0 * (PINNED_WIDTH + SPACING);
        assert!((total(widths, 1) + pinned_space - 1000.0).abs() < 1e-3);
    }

    #[test]
    fn dropped_tabs_land_between_the_middles_they_pass() {
        let middles = [50.0, 150.0, 250.0];
        assert_eq!(drop_index(&middles, 10.0), 0);
        assert_eq!(drop_index(&middles, 100.0), 1);
        assert_eq!(drop_index(&middles, 249.0), 2);
        assert_eq!(drop_index(&middles, 900.0), 3);
        assert_eq!(drop_index(&[], 42.0), 0);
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

    #[test]
    fn tooltip_mentions_playing_or_suspended_state() {
        let strings = Strings::load(vb_storage::Language::English).unwrap();
        assert_eq!(tooltip_text("Servo", false, false, &strings), "Servo");
        assert!(tooltip_text("Servo", false, true, &strings).contains("Suspended"));
        assert!(tooltip_text("Servo", true, false, &strings).contains("Playing"));
    }
}
