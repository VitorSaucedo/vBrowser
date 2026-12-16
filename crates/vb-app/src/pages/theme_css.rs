//! `vbrowser://shared/theme.css`: the `--vb-*` variables of internal pages,
//! generated from the `vb-theme` tokens so pages and native UI never drift (WEB-02).

use std::fmt::Write as _;

use vb_theme::{Palette, Rgb, TYPOGRAPHY};

/// Stylesheet with font faces, `--vb-*` variables for `palette` and base page styles.
pub(super) fn theme_css(palette: &Palette) -> String {
    let colors = [
        ("background", palette.background),
        ("surface", palette.surface),
        ("chip", palette.chip),
        ("border", palette.border),
        ("text", palette.text),
        ("text-muted", palette.text_muted),
        ("accent", palette.accent),
        ("accent-strong", palette.accent_strong),
        ("on-accent", Rgb::WHITE),
    ];
    let mut css = String::from(FONT_FACES);
    css.push_str(":root {\n");
    for (name, color) in colors {
        // Writing to a String cannot fail.
        let _ = writeln!(css, "  --vb-{name}: {};", hex(color));
    }
    let _ = writeln!(css, "  --vb-font-size: {}px;", TYPOGRAPHY.body_size);
    let _ = writeln!(css, "  --vb-spacing: {}px;", vb_theme::METRICS.spacing);
    css.push_str("  --vb-font-ui: \"Inter\", sans-serif;\n");
    css.push_str("  --vb-font-display: \"Space Grotesk\", \"Inter\", sans-serif;\n");
    css.push_str("}\n");
    css.push_str(BASE);
    css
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
    use vb_theme::LIGHT;

    use super::*;

    #[test]
    fn hex_is_lowercase_and_padded() {
        assert_eq!(hex(Rgb::from_hex(0x0A0B0C)), "#0a0b0c");
        assert_eq!(hex(LIGHT.accent), "#e2572b");
    }

    #[test]
    fn every_palette_color_becomes_a_variable() {
        let css = theme_css(&LIGHT);
        assert!(css.contains("--vb-background: #fbf7f2;"));
        assert!(css.contains("--vb-text-muted: #6b6158;"));
        assert!(css.contains("--vb-accent-strong: #c64a20;"));
        assert!(css.contains("--vb-on-accent: #ffffff;"));
    }

    #[test]
    fn braces_are_balanced() {
        let css = theme_css(&LIGHT);
        assert_eq!(css.matches('{').count(), css.matches('}').count());
    }
}
