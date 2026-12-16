//! `vbrowser://shared/theme.css`: the `--vb-*` variables of internal pages,
//! generated from the `vb-theme` tokens so pages and native UI never drift (WEB-02).

use std::fmt::Write as _;

use vb_theme::{DARK, LIGHT, Palette, Rgb, TYPOGRAPHY};

/// Stylesheet with font faces, `--vb-*` variables and base page styles. The
/// colors are the light palette, or the dark one when the engine tells pages
/// the browser is dark (`prefers-color-scheme`), so pages follow the theme
/// without reloading.
pub(super) fn theme_css() -> String {
    let mut css = String::from(FONT_FACES);
    css.push_str(":root {\n  color-scheme: light dark;\n");
    push_colors(&mut css, &LIGHT);
    let _ = writeln!(css, "  --vb-font-size: {}px;", TYPOGRAPHY.body_size);
    let _ = writeln!(css, "  --vb-spacing: {}px;", vb_theme::METRICS.spacing);
    css.push_str("  --vb-font-ui: \"Inter\", sans-serif;\n");
    css.push_str("  --vb-font-display: \"Space Grotesk\", \"Inter\", sans-serif;\n");
    css.push_str("}\n");
    css.push_str("@media (prefers-color-scheme: dark) {\n  :root {\n");
    push_colors(&mut css, &DARK);
    css.push_str("  }\n}\n");
    css.push_str(BASE);
    css
}

/// One `--vb-*` variable per palette color.
fn push_colors(css: &mut String, palette: &Palette) {
    let colors = [
        ("background", palette.background),
        ("surface", palette.surface),
        ("chip", palette.chip),
        ("border", palette.border),
        ("text", palette.text),
        ("text-muted", palette.text_muted),
        ("accent", palette.accent),
        ("accent-strong", palette.accent_strong),
        ("on-accent", palette.on_accent),
    ];
    for (name, color) in colors {
        // Writing to a String cannot fail.
        let _ = writeln!(css, "  --vb-{name}: {};", hex(color));
    }
}

/// `#rrggbb` for a color.
fn hex(color: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r, color.g, color.b)
}

/// Relative URLs resolve against `vbrowser://shared/`.
const FONT_FACES: &str = r#"@font-face {
  font-family: "Inter";
  font-weight: 400;
  src: url("fonts/Inter-Regular.ttf") format("truetype");
}
@font-face {
  font-family: "Space Grotesk";
  font-weight: 500;
  src: url("fonts/SpaceGrotesk-Medium.ttf") format("truetype");
}
"#;

const BASE: &str = "html, body {
  margin: 0;
  background: var(--vb-background);
  color: var(--vb-text);
  font-family: var(--vb-font-ui);
  font-size: var(--vb-font-size);
}
/* Servo ignores `accent-color` and draws the chosen radio as a black dot,
   which the dark palette hides. With `appearance: none` it still draws its
   own radio shape, but takes the border: the chosen radio gets an accent
   ring. (It paints no background or shadow inside, so that is all.) */
input[type=radio] {
  appearance: none;
  box-sizing: border-box;
  width: 16px;
  height: 16px;
  margin: 0 4px 0 0;
  vertical-align: -3px;
  border: 2px solid var(--vb-text-muted);
  border-radius: 50%;
}
input[type=radio]:checked {
  border-color: var(--vb-accent);
}
input[type=radio]:focus-visible {
  outline: 2px solid var(--vb-accent);
  outline-offset: 2px;
}
/* Page styles that set `display` must not show elements marked hidden. */
[hidden] {
  display: none !important;
}
.visually-hidden {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip: rect(0 0 0 0);
  white-space: nowrap;
}
";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_is_lowercase_and_padded() {
        assert_eq!(hex(Rgb::from_hex(0x0A0B0C)), "#0a0b0c");
        assert_eq!(hex(LIGHT.accent), "#e2572b");
    }

    #[test]
    fn every_palette_color_becomes_a_variable() {
        let css = theme_css();
        assert!(css.contains("--vb-background: #fbf7f2;"));
        assert!(css.contains("--vb-text-muted: #6b6158;"));
        assert!(css.contains("--vb-accent-strong: #c64a20;"));
        assert!(css.contains("--vb-on-accent: #ffffff;"));
    }

    #[test]
    fn dark_colors_apply_only_when_pages_are_told_dark() {
        let css = theme_css();
        let dark = css
            .split("@media (prefers-color-scheme: dark)")
            .nth(1)
            .unwrap_or_default();
        assert!(dark.contains("--vb-background: #1c1814;"));
        assert!(dark.contains("--vb-on-accent: #1c1814;"));
        assert!(
            !css.split("@media")
                .next()
                .unwrap_or_default()
                .contains("#1c1814")
        );
    }

    #[test]
    fn braces_are_balanced() {
        let css = theme_css();
        assert_eq!(css.matches('{').count(), css.matches('}').count());
    }
}
