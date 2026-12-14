//! Applies the `vb-theme` tokens to egui.

use egui::{Color32, CornerRadius, Stroke, Theme, Visuals};
use vb_theme::{LIGHT, METRICS, Palette, Rgb};

/// Width of borders and focus rings, in logical pixels.
const LINE_WIDTH: f32 = 1.0;

/// Forces the light theme (the only palette so far) and styles every widget with it.
pub(crate) fn apply(ctx: &egui::Context) {
    ctx.set_theme(Theme::Light);
    ctx.set_visuals_of(Theme::Light, visuals(&LIGHT));
    ctx.style_mut_of(Theme::Light, |style| {
        style.spacing.item_spacing = egui::vec2(METRICS.spacing, METRICS.spacing);
        style.spacing.interact_size.y = METRICS.control_height;
    });
}

fn visuals(palette: &Palette) -> Visuals {
    let radius = CornerRadius::same(METRICS.corner_radius);
    let mut visuals = Visuals::light();

    visuals.panel_fill = color(palette.background);
    visuals.window_fill = color(palette.surface);
    visuals.text_edit_bg_color = Some(color(palette.surface));
    visuals.extreme_bg_color = color(palette.surface);
    visuals.override_text_color = Some(color(palette.text));
    visuals.weak_text_color = Some(color(palette.text_muted));
    visuals.hyperlink_color = color(palette.accent_strong);
    visuals.selection.bg_fill = color(palette.chip);
    visuals.selection.stroke = Stroke::new(LINE_WIDTH, color(palette.accent));

    let border = Stroke::new(LINE_WIDTH, color(palette.border));
    let text = Stroke::new(LINE_WIDTH, color(palette.text));
    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_stroke = border;
    widgets.noninteractive.fg_stroke = text;
    widgets.inactive.weak_bg_fill = color(palette.background);
    widgets.inactive.bg_fill = color(palette.surface);
    widgets.inactive.bg_stroke = border;
    widgets.inactive.fg_stroke = text;
    widgets.hovered.weak_bg_fill = color(palette.chip);
    widgets.hovered.bg_fill = color(palette.chip);
    widgets.hovered.bg_stroke = border;
    widgets.hovered.fg_stroke = text;
    widgets.active.weak_bg_fill = color(palette.border);
    widgets.active.bg_fill = color(palette.border);
    widgets.active.bg_stroke = Stroke::new(LINE_WIDTH, color(palette.accent));
    widgets.active.fg_stroke = text;
    for state in [
        &mut widgets.noninteractive,
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
        &mut widgets.open,
    ] {
        state.corner_radius = radius;
    }
    visuals
}

fn color(rgb: Rgb) -> Color32 {
    Color32::from_rgb(rgb.r, rgb.g, rgb.b)
}
