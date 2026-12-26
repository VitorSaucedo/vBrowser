# 0011: Which of Servo's experimental web features to turn on

- Status: accepted
- Date: 2026-12-15

## Context

GitHub's two-factor page (GitHub Mobile approval) never moved on after the
sign-in was approved. With page console output logged (debug level), its
scripts failed with `IntersectionObserver is not defined`, which stops them
before the code that waits for the approval and submits the form.

Servo 0.9.0 ships 21 web features behind preferences, all off by default;
servoshell turns them all on with
`--enable-experimental-web-platform-features`. `IntersectionObserver` is one
of them (about 1400 lines; open TODOs cover `overflow: clip`, cross-origin
frames and the v2 visibility checks). Two more facts weigh on the choice:

- `navigator.clipboard.readText()` skips the clipboard read permission check
  (a `TODO` in 0.9.0), so with the Clipboard API on, any page could read
  what the user copied, passwords included.
- Without a permission prompt in the embedder, Servo denies every permission
  request (notifications, permissions, protocol handlers), so those APIs
  would exist but always fail.

## Decision

`vb-engine` starts Servo with its defaults plus the 15 features that only
make more sites work (`preferences::servo_preferences`):

- APIs: IntersectionObserver, IndexedDB, CSS Font Loading (FontFace),
  `document.execCommand`, File and Directory Entries, Storage Manager,
  Sanitizer, OffscreenCanvas;
- CSS: `aspect-ratio` on non-replaced boxes, `backdrop-filter`, multi-column
  layout, container queries, elliptical corners, variable fonts, writing
  modes.

Kept off:

- WebGL2: WebGL is compiled out (ADR 0001, README) to save memory (pillar 1)
  and avoid widening the fingerprinting surface (pillar 2).
- Clipboard API: reads the clipboard without permission (pillar 2).
- WebGPU: large GPU and memory cost for few sites (pillar 1).
- Notifications, Permissions API, `registerProtocolHandler`: need a
  permission prompt the browser does not have; reconsider with one.
- `adoptedStyleSheets` (ADR 0009) is not in servoshell's list either and
  stays off.

## Consequences

- GitHub sign-in with GitHub Mobile works; lazy loading, IndexedDB-backed
  sites, editors and newer CSS layouts have a better chance.
- A smoke test on 7 sites (g1, uol, Wikipedia, GitHub, MDN, Hacker News,
  docs.rs; debug build, 30 s each, 2026-12-15) showed no panic, no exit and
  the same console and Servo errors with and without the 15 added features.
  Rendering was not compared.
- Experimental code runs on every page that uses these features: when a site
  breaks, the console log (`RUST_LOG=vb_engine::console=debug`) and this list
  are the first places to look.
- Each Servo update (GIT-07) must recheck this list: features may become
  default (the `they_were_off_by_default` test notices) or get fixed, such as
  the clipboard permission check.
