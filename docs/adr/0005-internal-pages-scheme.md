# 0005: Internal pages on a `vbrowser://` scheme

- Status: accepted
- Date: 2026-12-15

## Context

The browser needs its own pages (new tab now; settings and history later),
written in HTML, CSS and JS and rendered by Servo (section 7). They must not
load anything from the network (WEB-04) and must use the `vb-theme` tokens
(WEB-02).

## Decision

- Register a `vbrowser` scheme with Servo's `ProtocolRegistry`
  (`ServoBuilder::protocol_registry`). The handler lives in `vb-engine`
  (ARQ-01) and only routes `vbrowser://{host}/{path}`; the content comes
  from an `InternalPages` trait the app implements, so pages are testable
  without Servo.
- Files in `resources/pages/` are embedded with `include_str!`/`include_bytes!`.
  HTML uses `{{key}}` placeholders, filled once at startup from the i18n
  strings with HTML escaping; an unknown key fails at startup.
- `vbrowser://shared/theme.css` is generated from `vb-theme` as `--vb-*`
  variables plus `@font-face` rules for the bundled fonts.
- Responses carry an explicit `Content-Type`, which needs the `http` crate
  (already in Servo's tree) in `vb-engine`: Servo refuses module scripts and
  stylesheets without one.
- The handler reports `is_fetchable() = true`. `vbrowser://` URLs have an
  opaque origin and module scripts load in CORS mode, so without it a page
  could not load its own modules.
- `vbrowser://newtab` is the start page and the page of every new tab. Its
  address is hidden in the address field, which stays empty and focused.

## Consequences

- Because the scheme is fetchable, any website can read `vbrowser://` files.
  Today they are static and hold no user data. Pages that show user data
  (history, settings) must not be served this way as-is: they need another
  channel (for example privileged paths or messages from the engine).
- Websites can also link to `vbrowser://` pages. They have no privileges, so
  this is harmless for now.
- Pages are served from memory; editing a page needs a rebuild.
