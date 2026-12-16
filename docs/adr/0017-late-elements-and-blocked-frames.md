# 0017: Late ad slots, blocked frames and the gaps left

- Status: accepted
- Date: 2026-12-16

## Context

ADR 0007 and 0009 left blocking gaps:

1. Generic element hiding rules (`##.ad-box`) were matched against the
   classes and ids a page had when it finished loading. Ad slots added later
   (infinite scroll, ad scripts that run after `load`) stayed visible.
2. ADR 0007 feared that ad frames escaped `$subdocument` rules if Servo
   reported them as documents.
3. Scriptlet rules (`+js(...)`), procedural rules (`:has-text()` and
   similar) and element hiding inside frames were not covered.

A test page at `vb.localhost` with an `<iframe src="/topad.html">`
(EasyList has `/topad.html$subdocument`) showed that gap 2 does not exist in
Servo 0.9.0: frames load with the `iframe` destination, `vb-engine` maps it
to `Subdocument`, and the frame is blocked. It also showed a worse problem:
a cancelled frame load never finishes, so the page holding the frame never
fires `load` nor reaches `LoadStatus::Complete`. Site scripts waiting for
`load` stalled, and step 2 of element hiding never ran on those pages.

## Decision

- **Blocked frames** are answered with an empty, uncached HTML document
  instead of a network error, so their page finishes loading. Other blocked
  requests are still cancelled. The engine then hides the frame's element
  (`display: none` set inline on the `<iframe>` whose resolved `src`, without
  fragment, is the blocked address), so it leaves no empty box. Inline
  styles are not subject to the page's Content Security Policy.
- **Late elements:** step 2's scan script also starts a `MutationObserver`
  on the document, once per document. It keeps the class and id names that
  appear later and were not reported yet (added elements, their
  descendants, and `class`/`id` changes), up to 20 000 names per page,
  after which it disconnects. A third step, the rescan, fetches and clears
  those names, and hides what generic rules match through the same style
  sheet path as step 2.
- **When rescans run:** 1, 3, 7, 15 and 31 s after the page loads, and about
  a second after each click, scroll or key press on it (pointer moves do not
  count). An interaction brings a pending rescan closer but never pushes it
  back. `Engine::next_deadline` gives the next one to the event loop, which
  waits for it (`ControlFlow::WaitUntil`), like tab suspension and filter
  updates: an idle page costs no work.
- The observer's state lives in the page's `window` under a non-enumerable
  name drawn at random per browser run.

## Consequences

- Pages with blocked ad frames now finish loading, and their ads are hidden
  by class and id rules as on other pages.
- Generic rules now reach ad slots added after load, at worst 16 s after
  they appear on an untouched page, and about a second after an interaction.
  Site rules (`example.com##.slot`) already reached them: they are in the
  step 1 style sheet, which applies to later elements too.
- On g1 (release build, 3 runs of 45 s each, 2026-12-16), CPU time and peak
  memory stayed within noise of `main`: 9.2–9.4 s against 9.1–9.3 s, peak
  RSS 510–520 MiB for both. Each run found 10–110 new names per rescan and
  none matched a generic rule: g1's ad slots fall under site rules.
- On pages whose Content Security Policy blocks the style element, late
  elements are only hidden for the generic rules that match their new names
  (one by one, inline); the site rules applied at load are not applied to
  them again.
- The page can see the observer's effects and the `window` property, and
  can make it report nothing, as with the scan (ADR 0009).
- Still not covered, on purpose:
  - **Scriptlet rules** (`+js(...)`) need uBlock Origin's scriptlet library,
    which is not bundled; EasyList, EasyPrivacy and EasyList Portuguese
    barely use them.
  - **Procedural rules** (`:has-text()`, `:upward()`...) need a matcher
    written in JavaScript running on every change.
  - **Element hiding inside frames:** `WebView::evaluate_javascript` only
    reaches the top-level document in Servo 0.9.0. Ad frames themselves are
    blocked by network rules; content frames (embedded videos, comments)
    keep their ads.
