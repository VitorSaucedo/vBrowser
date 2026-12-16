//! The zoom indicator in the address pill: shown while the page is not at
//! 100%; a click puts it back.

use std::sync::Arc;

use egui::text::LayoutJob;
use egui::{CornerRadius, FontId, Galley, Pos2, Sense, vec2};
use vb_storage::ZoomPercent;
use vb_theme::{METRICS, TYPOGRAPHY};

use super::Action;
use super::style::{self, color};
use crate::i18n::{Strings, Text};

/// Space on each side of the percentage, inside its hover background.
const PADDING: f32 = 5.0;

/// A laid-out indicator, measured before the address field takes the rest
/// of the pill.
pub(super) struct ZoomBadge {
    label: Arc<Galley>,
}

impl ZoomBadge {
    /// The indicator for `zoom`, or `None` at 100%.
    pub(super) fn new(ui: &egui::Ui, zoom: Option<ZoomPercent>) -> Option<Self> {
        let zoom = zoom.filter(|zoom| *zoom != ZoomPercent::DEFAULT)?;
        let job = LayoutJob::simple_singleline(
            format!("{}%", zoom.get()),
            FontId::proportional(TYPOGRAPHY.small_size),
            color(style::palette(ui.ctx()).text_muted),
        );
        let label = ui.fonts_mut(|fonts| fonts.layout_job(job));
        Some(Self { label })
    }

    /// Width the indicator takes in the pill.
    pub(super) fn width(&self) -> f32 {
        self.label.size().x + 2.0 * PADDING
    }

    /// Draws the indicator at the current position; a click asks to go
    /// back to 100%.
    pub(super) fn show(self, ui: &mut egui::Ui, strings: &Strings, actions: &mut Vec<Action>) {
        let height = self.label.size().y + PADDING;
        let (rect, response) = ui.allocate_exact_size(vec2(self.width(), height), Sense::click());
        let palette = style::palette(ui.ctx());
        if response.hovered() {
            let radius = CornerRadius::same(METRICS.pill_radius);
            ui.painter().rect_filled(rect, radius, color(palette.chip));
        }
        let top_left = Pos2::new(
            rect.left() + PADDING,
            rect.center().y - self.label.size().y / 2.0,
        );
        ui.painter()
            .galley(top_left, self.label, color(palette.text_muted));
        if response
            .on_hover_text(strings.get(Text::ResetZoom))
            .clicked()
        {
            actions.push(Action::ResetZoom);
        }
    }
}
