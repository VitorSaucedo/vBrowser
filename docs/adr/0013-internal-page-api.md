# 0013: How internal pages call the browser

- Status: accepted
- Date: 2026-12-15

## Context

The settings page (`vbrowser://settings`) must read and change settings, so
an internal page needs a way to call the browser. Until now internal pages
were static files, and any web page could `fetch()` them: the `vbrowser`
protocol handler is fetchable, which bypasses CORS, and nothing stopped a
site from framing them.

What Servo 0.9.0 gives the browser for each request
(`WebViewDelegate::load_web_resource`, before the scheme handler runs):
URL, method, headers, destination, whether it loads a whole tab and the tab
(`WebView`) it is for. Not the body. The referrer is no help: measured,
`fetch()` from a `vbrowser://` page sends none, and a site can drop its own.

## Decision

- An internal page calls its own API with
  `fetch("vbrowser://{page}/api/{endpoint}?{key}={value}")`, `GET` to read and
  `POST` to change. The answer is JSON, never cached. The engine routes calls
  through the `InternalApi` trait; the app answers them (`settings_api.rs`).
- The engine tracks, per tab, the latest document: the last navigation it
  started or the last URL it reported. A call is answered only when it is not
  a navigation and both the tab's history entry (`WebView::url`) and that
  latest document are the internal page that owns the API. A site in the tab,
  a site framing the page, a site that just navigated the tab to the page, and
  a site loading after the user left the page are all refused.
- Web pages may link to internal pages, but every other request for
  `vbrowser://` content from a tab whose latest document is not internal is
  refused: no framing, no reading their files.
- The settings API validates every value in Rust (`Settings::set`); the page
  only shows what the browser answers. A change is saved before it is applied;
  if saving fails, nothing changes.
- Changes apply at once: search (address field and new tab page, rendered
  once per engine), tab suspension, and blocking (the filter engine is loaded
  or dropped). Already loaded pages keep what was blocked.

## Consequences

- The model relies on Servo reporting the tab and a navigation before the
  new document's scripts run, which held in every test; the two checks cover
  the moments when one of them lags.
- Opening the settings page: its address, Ctrl+, or the new tab page link.
- Future internal pages with data (history, bookmarks) reuse the same API
  and rules. Since request bodies are not visible, calls carry small values
  in the query; larger data needs another decision.
- Memory: one URL per tab. Turning blocking off frees the filter engine.
