# 0004: Tabs, with the active tab shown as the address field

- Status: accepted
- Date: 2026-12-14

## Context

Visual C puts tabs and the address in one bar. A separate address field plus
a row of full tabs does not fit a single compact bar on small screens, and
each open page costs memory, so the model must make it easy to suspend idle
tabs later.

## Decision

- **Look ("visual A"):** the active tab *is* the address field: a white pill
  with the URL, the load spinner and a close button. Other tabs are compact
  chips with a truncated title. All tabs share the row equally, so the
  active one never pushes the others to the far end. Below a 280 px share the
  active tab keeps 280 px and the chips split the rest down to 96 px; past
  that the tab row scrolls sideways. Shift+Tab stays with the page (backward
  focus navigation), so tab cycling needs Ctrl.
- **Model:** `vb-tabs::TabStrip<K>` keeps order, the active tab and who opened
  each tab, with no Servo types, so every rule is unit tested. Tabs opened by
  a page go right after their opener and its earlier children; closing the
  active tab activates its right neighbor, else its left one.
- **Engine:** one Servo `WebView` per tab, identified by an opaque
  `vb_engine::PageId`. All pages share one offscreen framebuffer; only the
  active page is shown, painted and receives input. The others are hidden, so
  Servo throttles them. Pages opened or closed by content (`target=_blank`,
  `window.open`, `window.close`) arrive as `EngineEvent`s that the app applies
  to its `TabStrip`.
- **Shortcuts:** Ctrl+T, Ctrl+W, Ctrl+Tab / Ctrl+PageDown, Ctrl+Shift+Tab /
  Ctrl+PageUp and Ctrl+L, handled before keys reach the UI or the page.
  Closing the last tab closes the window.

## Consequences

- Each tab is a live `WebView`. Hidden pages still hold their DOM and layout
  memory until suspension (discarding idle pages, reloading on activation)
  lands in `vb-tabs`.
- Favicons, drag to reorder, reopening closed tabs and a new tab page are not
  done yet; new tabs open the start page.
- Key releases of intercepted shortcuts still reach the page, which never saw
  the press. Pages ignore unmatched key-ups in practice.
