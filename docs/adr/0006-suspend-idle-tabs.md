# 0006: Suspend idle tabs by closing their page

- Status: accepted
- Date: 2026-12-15

## Context

Every tab is a live Servo `WebView`. Hidden pages are throttled but keep
their DOM, layout and script memory, which does not fit the 4 GB target
(pillar 1). Servo 0.9 has no API to freeze or discard a page: the only way
to free one is to drop its `WebView`, which closes it in the constellation.

## Decision

- A suspended tab keeps only its last address and title
  (`vb_engine::SuspendedPage`); its `WebView` is dropped. Activating the tab
  opens a new `WebView` at that address.
- Tabs get a stable `vb_tabs::TabId`, since a restored tab gets a new page.
- Policy (`vb_tabs::Activity`, pure and tested): suspend inactive tabs unused
  for 20 minutes, and the least recently used ones whenever more than 6 tabs
  are live. The active tab and tabs playing media (from
  `notify_media_session_event`) are never suspended.
- No polling timer: before the event loop sleeps it applies the policy and
  sleeps until the next tab can become idle (`ControlFlow::WaitUntil`).
- On by default, since it only saves memory. It becomes a toggle (ARQ-04)
  once settings exist.

## Consequences

- A restored tab loses its back/forward history, scroll position and form
  input, and reloads from the network.
- Media that does not go through media sessions (for example Web Audio) is
  not detected, so such tabs can be suspended while playing.
- Measured with `scripts/compare-memory.sh` (8 sites, debug build, 3 runs
  each, 2026-12-15): settled PSS went from 513–521 MiB to 454–471 MiB
  (median 517 → 470, about −9%), and RSS from a median of 835 to 672 MiB.
  With the 6-tab limit that is roughly 20–25 MiB of PSS per suspended tab.
