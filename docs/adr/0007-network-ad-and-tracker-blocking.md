# 0007: Network ad and tracker blocking with adblock-rust

- Status: accepted
- Date: 2026-12-15

## Context

Pillar 2 asks for ads and trackers blocked by default. ARQ-03 places the
block in Servo's resource loading delegate, with the decision logic in
`vb-shield`, testable without Servo.

## Decision

- `vb-shield` uses Brave's `adblock` crate (0.13.7, MPL-2.0) with its default
  `single-thread` feature: smaller and faster, and Servo calls the delegate on
  the UI thread anyway.
- EasyList and EasyPrivacy are bundled (`resources/filters/`) and parsed with
  `RuleTypes::NetworkOnly`, since cosmetic rules are not used yet (since
  ADR 0009, all rule types, with EasyList Portuguese added; the embedded
  data is 6.3 MB). Parsing
  happens at compile time: `vb-shield`'s `build.rs` builds the engine and
  embeds `Engine::serialize()` output (4.9 MB); startup only deserializes it,
  which takes about 0.01 s in a release build instead of 0.12 s for parsing.
  Build script and library use the same `adblock` version, which the format
  requires, so the load skips re-verifying the data.
- `vb-engine` defines its own `RequestFilter` trait and request type; the app
  adapts `vb_shield::Shield` to it (ARQ-02: neither crate imports the other).
- `WebViewDelegate::load_web_resource` asks the filter about every
  subresource; blocked loads are cancelled with
  `WebResourceLoad::intercept(..).cancel()`, which the page sees as a network
  error. Requests with destination `document` are never filtered: Servo
  marks every document navigation as main frame, so they cannot be told apart
  from the page the user opened. `vbrowser:`, `data:` and `blob:` are never
  filtered.
- Third-party rules compare against the URL of the page shown, falling back
  to the referrer, which referrer policy may trim.
- Each page counts blocked requests since its last navigation started; the
  address pill shows the count next to a shield.

## Consequences

- Space reserved for blocked ads stays empty on the page until cosmetic
  filtering (element hiding) is added. Done in ADR 0009.
- Ad frames loaded as documents are not blocked by `$subdocument` rules if
  Servo reports them as `document`; their scripts and images still are.
  Tested in ADR 0017: Servo 0.9.0 reports frames as `iframe`, so
  `$subdocument` rules apply; blocked frames get an empty document there,
  since a cancelled frame load kept its page from finishing.
- Memory (ARQ-06), measured with `scripts/compare-memory.sh` (8 sites,
  debug build, 3 runs each, engine built at compile time, 2026-12-15):
  - mostly ad-free sites (the script's default): settled PSS median 477 →
    489 MiB (+12 MiB, the engine's own cost); RSS 603 → 648 MiB;
  - ad-heavy Brazilian news portals (`scripts/sites/news-br.txt`): settled PSS
    median 4572 → 2015 MiB (−56%); RSS 4827 → 2207 MiB. Without blocking, 8
    such tabs needed more than a 4 GB machine has.
- Lists only change with a new build until verified updates (SEG-04) exist.
  Done in ADR 0016: the bundled lists are now only where a profile starts.
- Every subresource now waits for a decision on the UI thread. A busy UI
  thread delays requests; matching itself is fast.
- The lists are GPL-3.0-or-later / CC BY-SA 3.0; the project license, still
  undecided, must allow distributing them alongside the binary.
