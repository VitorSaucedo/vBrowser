//! Vbrowser design tokens for the C visual style ("compact, single bar").
//!
//! This crate is the source of truth for colors and sizes (CLAUDE.md, section 11).
//! Two palettes: [`LIGHT`] and the warm [`DARK`]; [`Scheme`] picks one.

/// An opaque sRGB color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    /// Red channel.
    pub r: u8,
    /// Green channel.
    pub g: u8,
    /// Blue channel.
    pub b: u8,
}

impl Rgb {
    /// Pure white, used for text on strong accent backgrounds.
    pub const WHITE: Self = Self::from_hex(0xFFFFFF);

    /// Builds a color from `0xRRGGBB`.
    ///
    /// ```
    /// use vb_theme::Rgb;
    /// assert_eq!(Rgb::from_hex(0xE2572B), Rgb { r: 0xE2, g: 0x57, b: 0x2B });
    /// ```
    pub const fn from_hex(hex: u32) -> Self {
        // Truncation keeps exactly the byte of each channel.
        Self {
            r: (hex >> 16) as u8,
            g: (hex >> 8) as u8,
            b: hex as u8,
        }
    }

    /// WCAG 2 contrast ratio between two colors, from 1.0 (same) to 21.0 (black on white).
    pub fn contrast_ratio(self, other: Self) -> f64 {
        let (a, b) = (self.relative_luminance(), other.relative_luminance());
        let (light, dark) = if a > b { (a, b) } else { (b, a) };
        (light + 0.05) / (dark + 0.05)
    }

    fn relative_luminance(self) -> f64 {
        fn linear(channel: u8) -> f64 {
            let c = f64::from(channel) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * linear(self.r) + 0.7152 * linear(self.g) + 0.0722 * linear(self.b)
    }
}

/// The colors of one theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// Window and toolbar background.
    pub background: Rgb,
    /// Raised surfaces such as the address field.
    pub surface: Rgb,
    /// Chips and hovered controls.
    pub chip: Rgb,
    /// Borders and separators.
    pub border: Rgb,
    /// Main text.
    pub text: Rgb,
    /// Secondary text and hints.
    pub text_muted: Rgb,
    /// Accent for non-text marks (focus rings, progress). Not for text: below 4.5:1.
    pub accent: Rgb,
    /// Accent for text and buttons. Use only on `surface`, or as a background for
    /// `on_accent` text: on `background` and `chip` it may fall below 4.5:1.
    pub accent_strong: Rgb,
    /// Text and marks drawn on `accent` or `accent_strong`, such as the brand's "V".
    pub on_accent: Rgb,
}

/// Light theme.
pub const LIGHT: Palette = Palette {
    background: Rgb::from_hex(0xFBF7F2),
    surface: Rgb::from_hex(0xFFFFFF),
    chip: Rgb::from_hex(0xF3ECE3),
    border: Rgb::from_hex(0xE6DCD0),
    text: Rgb::from_hex(0x24201C),
    text_muted: Rgb::from_hex(0x6B6158),
    accent: Rgb::from_hex(0xE2572B),
    accent_strong: Rgb::from_hex(0xC64A20),
    on_accent: Rgb::WHITE,
};

/// Warm dark theme. `chip` sits between `surface` and `border`; the accent is
/// light enough to be text, so text on it is dark.
pub const DARK: Palette = Palette {
    background: Rgb::from_hex(0x1C1814),
    surface: Rgb::from_hex(0x27211B),
    chip: Rgb::from_hex(0x312A23),
    border: Rgb::from_hex(0x3A3129),
    text: Rgb::from_hex(0xF2EAE0),
    text_muted: Rgb::from_hex(0xB5A898),
    accent: Rgb::from_hex(0xF07A4A),
    accent_strong: Rgb::from_hex(0xF07A4A),
    on_accent: Rgb::from_hex(0x1C1814),
};

/// Light or dark: which palette the browser uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scheme {
    /// [`LIGHT`].
    #[default]
    Light,
    /// [`DARK`].
    Dark,
}

impl Scheme {
    /// The palette of this scheme.
    ///
    /// ```
    /// use vb_theme::{DARK, Scheme};
    /// assert_eq!(Scheme::Dark.palette(), &DARK);
    /// ```
    pub const fn palette(self) -> &'static Palette {
        match self {
            Self::Light => &LIGHT,
            Self::Dark => &DARK,
        }
    }
}

/// Sizes in logical pixels, shared by every theme.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metrics {
    /// Height of the single top bar.
    pub toolbar_height: f32,
    /// Height of buttons and the address field inside the bar.
    pub control_height: f32,
    /// Corner radius of panels and menus.
    pub corner_radius: u8,
    /// Corner radius that turns a control into a pill or circle (half its height).
    pub pill_radius: u8,
    /// Gap between controls.
    pub spacing: f32,
    /// Horizontal padding inside the address field.
    pub field_padding: i8,
    /// Diameter of the brand symbol (the "V" in an orange circle).
    pub brand_size: f32,
    /// Side of the box toolbar icons are drawn in.
    pub icon_size: f32,
    /// Stroke width of toolbar icons.
    pub icon_stroke: f32,
    /// Side of small buttons, such as a tab's close button.
    pub small_button_size: f32,
    /// Icon box inside small buttons.
    pub small_icon_size: f32,
    /// Narrowest an inactive tab may get before the tab row scrolls.
    pub tab_min_width: f32,
    /// Narrowest the active tab (the address field) may get.
    pub address_min_width: f32,
}

/// The compact metrics of visual C.
pub const METRICS: Metrics = Metrics {
    toolbar_height: 40.0,
    control_height: 28.0,
    corner_radius: 8,
    pill_radius: 14,
    spacing: 6.0,
    field_padding: 12,
    brand_size: 22.0,
    icon_size: 16.0,
    icon_stroke: 1.75,
    small_button_size: 20.0,
    small_icon_size: 10.0,
    tab_min_width: 96.0,
    address_min_width: 280.0,
};

/// Font sizes in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Typography {
    /// Regular interface text, including the address.
    pub body_size: f32,
    /// Secondary text such as tooltips.
    pub small_size: f32,
    /// Titles inside native panels and dialogs.
    pub heading_size: f32,
}

/// Type scale of visual C. Interface text uses Inter (`resources/fonts/`).
pub const TYPOGRAPHY: Typography = Typography {
    body_size: 14.0,
    small_size: 12.0,
    heading_size: 18.0,
};

// Every control must fit inside the bar; checked when the crate compiles.
const _: () = {
    assert!(METRICS.control_height < METRICS.toolbar_height);
    assert!(METRICS.brand_size <= METRICS.control_height);
    assert!(METRICS.icon_size <= METRICS.control_height);
    assert!(METRICS.small_button_size <= METRICS.control_height);
    assert!(METRICS.small_icon_size <= METRICS.small_button_size);
};

#[cfg(test)]
mod tests {
    use super::*;

    /// WEB-01: text needs 4.5:1.
    const TEXT_CONTRAST: f64 = 4.5;
    /// WCAG 1.4.11: focus rings and other UI marks need 3:1.
    const UI_CONTRAST: f64 = 3.0;

    #[test]
    fn contrast_extremes() {
        let black = Rgb::from_hex(0x000000);
        assert!((Rgb::WHITE.contrast_ratio(black) - 21.0).abs() < 1e-9);
        assert!((LIGHT.text.contrast_ratio(LIGHT.text) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn contrast_is_symmetric() {
        assert_eq!(
            LIGHT.text.contrast_ratio(LIGHT.background),
            LIGHT.background.contrast_ratio(LIGHT.text)
        );
    }

    const PALETTES: [&Palette; 2] = [&LIGHT, &DARK];

    #[test]
    fn text_is_readable_on_every_background() {
        for palette in PALETTES {
            for text in [palette.text, palette.text_muted] {
                for background in [palette.background, palette.surface, palette.chip] {
                    let ratio = text.contrast_ratio(background);
                    assert!(
                        ratio >= TEXT_CONTRAST,
                        "{text:?} on {background:?}: {ratio:.2}"
                    );
                }
            }
        }
    }

    #[test]
    fn accent_strong_is_readable_where_allowed() {
        for palette in PALETTES {
            assert!(palette.accent_strong.contrast_ratio(palette.surface) >= TEXT_CONTRAST);
            assert!(palette.on_accent.contrast_ratio(palette.accent_strong) >= TEXT_CONTRAST);
        }
    }

    #[test]
    fn accent_is_visible_as_ui_mark() {
        for palette in PALETTES {
            for background in [palette.background, palette.surface, palette.chip] {
                assert!(palette.accent.contrast_ratio(background) >= UI_CONTRAST);
            }
            // The "V" of the brand symbol on its orange circle.
            assert!(palette.on_accent.contrast_ratio(palette.accent) >= UI_CONTRAST);
        }
    }

    #[test]
    fn dark_scheme_is_the_dark_palette() {
        assert_eq!(Scheme::Light.palette(), &LIGHT);
        assert_eq!(Scheme::Dark.palette(), &DARK);
        assert_eq!(Scheme::default(), Scheme::Light);
    }

    #[test]
    fn pill_radius_is_half_the_control_height() {
        assert_eq!(f32::from(METRICS.pill_radius) * 2.0, METRICS.control_height);
    }
}
