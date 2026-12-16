# 0009: Cosmetic filtering (element hiding) through injected style sheets

- Status: accepted
- Date: 2026-12-15

## Context

Network blocking (ADR 0007) leaves the space reserved for ads empty on the
page. EasyList also has element hiding rules (`##selector`), which `adblock`
answers in two queries: `url_cosmetic_resources(url)` gives the selectors
known from the address (site rules plus generic rules not keyed by a class or
id), and `hidden_class_id_selectors(classes, ids, exceptions)` gives the
generic rules matching the classes and ids a page uses, which are far too many
to send to every page.

Servo 0.9.0's `UserContentManager` injects the same scripts and style sheets
into every page, with no per-site matching. `WebView::evaluate_javascript`
runs a script in the top-level document and returns its value.

## Decision

- EasyList has no element hiding rules for major Brazilian sites (none for
  `globo.com`; g1's feed ad slots stayed as empty boxes), so EasyList
  Portuguese, by the same authors and under the same licenses, is bundled
  too. It adds about 1700 rules (+76 KB of embedded data) and site rules
  such as `g1.globo.com##.bstn-feed-ad`.
- The bundled lists are parsed with all rule types. `vb-shield` exposes
  `Shield::page_selectors` and `Shield::class_id_selectors`, and drops
  selectors that could change how the following rules parse (braces,
  comments, unbalanced brackets or quotes, a trailing backslash).
- `vb-engine` defines an `ElementHider` trait with the same two queries;
  `Engine::new` takes one `blocker` implementing it and `RequestFilter`, which
  the app backs with one `Shield` (ARQ-01, ARQ-02).
- For http(s) top-level pages, in two steps:
  1. `LoadStatus::HeadParsed` (sent when `<body>` is inserted): a script adds
     a `<style data-vbrowser-hide>` with one `{display:none!important}` rule
     per selector, so one selector Servo does not support only drops its own
     rule.
  2. `LoadStatus::Complete`: a script returns the page's classes and ids (at
     most 4000 of each, re-checked on the Rust side as untrusted input) and
     whether step 1's sheet is in effect; the generic matches are hidden the
     same way.
- When the page's Content Security Policy blocks the style element
  (`style.sheet` is null), the script hides the elements present at that
  moment one by one with `element.style.setProperty`, which CSP does not
  restrict; step 2 then also re-applies step 1's selectors.
- Servo runs evaluation callbacks while its evaluator is borrowed, so starting
  an evaluation from one would panic. Steps are queued and started by
  `Engine::spin` after each Servo event loop turn; each is dropped if the page
  no longer shows the address it was queued for.
- Selectors go into the script as escaped JavaScript string literals.
- Constructable style sheets (`adoptedStyleSheets`) would avoid both CSP and a
  visible `<style>` element, but Servo 0.9.0 ships them behind a disabled
  preference (`dom_adoptedstylesheet_enabled`); enabling an experimental
  feature for every page was not worth it.

## Consequences

- Ad slots of ad-heavy pages collapse instead of staying empty. Site and
  generic complex rules apply when the body starts; class and id rules only
  once the page has loaded, so those ads may show briefly.
- Not covered: elements added after the page finished loading (infinite
  scroll, late ad slots; covered since ADR 0017), ads inside frames (only the top-level document is
  scanned), scriptlet rules (`+js(...)`, which need uBlock Origin's resources,
  not bundled) and procedural rules (`:has-text()` and similar).
- The page can see and remove the injected style element and the
  `data-vbrowser-hide` mark; the scripts run in the page's own JavaScript
  world, so a page that replaces `document.querySelectorAll` or `Set` can
  make the scan return nothing.
- EasyList turns generic hiding off for `127.0.0.1` and `localhost`
  (`$generichide`); test pages need another local name, such as
  `vb.localhost`.
- Memory (ARQ-06), measured outside the browser (release build,
  2026-12-15): with EasyList and EasyPrivacy only, the deserialized engine
  grows from 5.0 to 6.3 MiB RSS (+1.3 MiB) and the embedded data from 4.9 to
  6.2 MB; EasyList Portuguese brings it to 6.3 MB. A typical page gets about
  430 selectors (~28 KB of CSS) in step 1 (g1 450, uol 465); the page query
  takes about 0.1 ms. Wikipedia gets none (`$generichide` in EasyList).
- On g1 (debug build, 5 runs of 45 s each), CPU time stayed within noise of
  `main` (median 115 s against 113 s) and peak RSS rose about 8 MiB.
- The blocked counter in the address pill still counts network requests only.
