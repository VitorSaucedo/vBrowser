//! Applies the `vb-theme` tokens (colors, type, shapes) and the bundled fonts to egui.

use std::sync::Arc;

use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle, Theme,
    Visuals,
};
use vb_theme::{METRICS, Palette, Rgb, Scheme, TYPOGRAPHY};

/// Width of borders and focus rings, in logical pixels.
pub(super) const LINE_WIDTH: f32 = 1.0;

/// Styles every widget with both palettes, starting light.
pub(crate) fn apply(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    for scheme in [Scheme::Light, Scheme::Dark] {
        let theme = egui_theme(scheme);
        ctx.set_visuals_of(theme, visuals(scheme));
        ctx.style_mut_of(theme, sizes);
    }
    set_scheme(ctx, Scheme::Light);
}

/// Switches the UI to the light or dark palette.
pub(crate) fn set_scheme(ctx: &egui::Context, scheme: Scheme) {
    ctx.set_theme(egui_theme(scheme));
}

/// The palette the UI is drawn with now.
pub(crate) fn palette(ctx: &egui::Context) -> &'static Palette {
    match ctx.theme() {
        Theme::Light => Scheme::Light.palette(),
        Theme::Dark => Scheme::Dark.palette(),
    }
}

fn egui_theme(scheme: Scheme) -> Theme {
    match scheme {
        Scheme::Light => Theme::Light,
        Scheme::Dark => Theme::Dark,
    }
}

fn sizes(style: &mut egui::Style) {
    style.spacing.item_spacing = egui::vec2(METRICS.spacing, METRICS.spacing);
    style.spacing.interact_size.y = METRICS.control_height;
    style.text_styles = [
        (TextStyle::Body, FontId::proportional(TYPOGRAPHY.body_size)),
        (
            TextStyle::Button,
            FontId::proportional(TYPOGRAPHY.body_size),
        ),
        (
            TextStyle::Small,
            FontId::proportional(TYPOGRAPHY.small_size),
        ),
        (
            TextStyle::Monospace,
            FontId::monospace(TYPOGRAPHY.body_size),
        ),
        (
            TextStyle::Heading,
            FontId::proportional(TYPOGRAPHY.heading_size),
        ),
    ]
    .into();
}

/// Inter first; egui's bundled fonts stay as fallback for glyphs Inter lacks.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "inter".to_owned(),
        Arc::new(FontData::from_static(crate::fonts::INTER)),
    );
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "inter".to_owned());
    fonts
}

fn visuals(scheme: Scheme) -> Visuals {
    let palette = scheme.palette();
    let mut visuals = match scheme {
        Scheme::Light => Visuals::light(),
        Scheme::Dark => Visuals::dark(),
    };

    visuals.panel_fill = color(palette.background);
    visuals.window_fill = color(palette.surface);
    visuals.window_stroke = Stroke::new(LINE_WIDTH, color(palette.border));
    visuals.text_edit_bg_color = Some(color(palette.chip));
    visuals.extreme_bg_color = color(palette.chip);
    visuals.override_text_color = Some(color(palette.text));
    visuals.weak_text_color = Some(color(palette.text_muted));
    visuals.hyperlink_color = color(palette.accent_strong);
    visuals.selection.bg_fill = color(palette.border);
    visuals.selection.stroke = Stroke::new(LINE_WIDTH, color(palette.accent));
    visuals.text_cursor.stroke = Stroke::new(LINE_WIDTH * 2.0, color(palette.accent));

    let border = Stroke::new(LINE_WIDTH, color(palette.border));
    let text = Stroke::new(LINE_WIDTH, color(palette.text));
    let none = Stroke::NONE;
    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_stroke = border;
    widgets.noninteractive.fg_stroke = text;
    widgets.inactive.weak_bg_fill = color(palette.background);
    widgets.inactive.bg_fill = color(palette.chip);
    widgets.inactive.bg_stroke = none;
    widgets.inactive.fg_stroke = text;
    widgets.hovered.weak_bg_fill = color(palette.chip);
    widgets.hovered.bg_fill = color(palette.chip);
    widgets.hovered.bg_stroke = none;
    widgets.hovered.fg_stroke = text;
    widgets.hovered.expansion = 0.0;
    widgets.active.weak_bg_fill = color(palette.border);
    widgets.active.bg_fill = color(palette.border);
    widgets.active.bg_stroke = none;
    widgets.active.fg_stroke = text;
    widgets.active.expansion = 0.0;
    for state in [
        &mut widgets.noninteractive,
        &mut widgets.inactive,
        &mut widgets.hovered,
        &mut widgets.active,
        &mut widgets.open,
    ] {
        state.corner_radius = CornerRadius::same(METRICS.corner_radius);
    }
    visuals
}

/// Converts a theme color for egui.
pub(super) fn color(rgb: Rgb) -> Color32 {
    Color32::from_rgb(rgb.r, rgb.g, rgb.b)
}
