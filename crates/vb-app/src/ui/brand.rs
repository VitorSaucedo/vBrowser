//! The brand symbol: a single-stroke "V" inside an orange circle.

use egui::{Pos2, Sense, Stroke, vec2};
use vb_theme::METRICS;

use super::style::color;

/// Stroke width of the "V", relative to the symbol's diameter.
const STROKE_RATIO: f32 = 0.1;

/// Draws the symbol at the current cursor position.
pub(super) fn show(ui: &mut egui::Ui) {
    let size = METRICS.brand_size;
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let palette = super::style::palette(ui.ctx());
    let painter = ui.painter();
    let center = rect.center();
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
}
