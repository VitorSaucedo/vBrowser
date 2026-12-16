# 0019: Dark mode and following the system theme

- Status: accepted
- Date: 2026-12-16

## Context

Vbrowser had only the light palette. The browser bar, the internal pages
(`vbrowser://`) and websites were always light, even on a dark desktop.

The design (CLAUDE.md, section 11) already defines a warm dark palette.
Servo lets the embedder say whether the browser is light or dark with
`WebView::notify_theme_change`. Pages see this as `prefers-color-scheme`,
and the change applies without a reload.

How each platform reports its theme:

- Windows: winit 0.30 reports the system theme (`Window::theme`, plus the
  `ThemeChanged` event).
- Linux: winit 0.30 does not. On X11 it returns nothing. On Wayland it
  returns the theme the app itself set. Desktops publish the preference
  through the xdg-desktop-portal setting `org.freedesktop.appearance
  color-scheme`: 0 means no preference, 1 dark, 2 light. The portal
  backends installed decide whether it is available. On the machine where
  this was built (Arch with Hyprland, GTK and Hyprland portal backends), it
  answered `1` while the GNOME setting was `prefer-dark`.

## Decision

- `vb-theme` gains the `DARK` palette, an `on_accent` color (the color of
  marks drawn on the accent: the V, the button text) and `Scheme`
  (`Light`/`Dark`). Contrast tests run on both palettes.
- `vb-storage` gains the `appearance` setting: `system` (the default),
  `light` or `dark`. The settings page shows it as "Aparência".
- `vb-app` picks the scheme with the pure function `appearance::scheme`.
  It applies the scheme in two places:
  - the egui UI: both styles are registered and `Context::set_theme`
    switches between them; widgets read the active palette;
  - the engine: `Engine::set_scheme` calls `notify_theme_change` on every
    page, and on each new page as it is created.
- Internal pages share one `theme.css`. It holds the light variables, then
  the dark ones inside `@media (prefers-color-scheme: dark)`. They follow
  the same switch as websites, with no reload and no second stylesheet.
- On Linux the system preference is read by running
  `busctl --user --timeout=1 call … org.freedesktop.portal.Settings ReadOne`
  (with a fallback to `Read` for older portals), not with a D-Bus library.
  `busctl` ships with systemd on every target distribution, so this adds
  no dependency. The preference is read at startup and each time the
  window regains focus. The busctl call took about 5 ms (measured on that
  machine) and runs only on those two occasions.
- When the preference is unknown (no portal, no busctl, no answer within
  one second), `system` falls back to light.

## Consequences

- The memory cost is negligible: one more egui style and a few CSS
  variables.
- A desktop theme change shows up when the window regains focus, not
  while the window is already focused. Listening for the portal's
  `SettingChanged` signal would need a D-Bus connection kept open, which
  means a new dependency and a thread. It is not worth that for now.
- Websites that offer no dark version stay light. A forced dark mode
  (filters or recoloring) would be a separate, optional feature
  (`vb-features`), off by default.
- Servo 0.9.0 ignores `accent-color` and draws the selected radio button as
  a black dot, which disappears on the dark palette. The shared stylesheet
  therefore restyles radios with `appearance: none`. Servo still draws them
  as circles and does honour the border, so the selected one gets an accent
  ring. Servo paints no fill inside, so there is no center dot.
- Checkboxes keep Servo's own rendering, which stays readable on both
  palettes.
