# 0020: More shortcuts, zoom per site and stopping a load

- Status: accepted
- Date: 2026-12-16

## Context

The browser had only seven shortcuts, all with Ctrl: new tab, close tab,
next tab, previous tab, the address field, settings and history. People
expect a few more:

- reload and stop;
- back and forward;
- reopen a closed tab;
- go to a tab by number;
- zoom;
- full screen.

Pages could not be zoomed. While a page loaded, nothing in the bar offered
to stop it, and inactive tabs did not show that they were loading.

What Servo 0.9.0 offers:

- `WebView::set_page_zoom` and `page_zoom`. Servo clamps the zoom to
  10%–1000% and keeps it on the web view across navigations.
- No method to stop a load and no reload that skips the cache.
- `window.stop()` in the page aborts what the document still lacks and
  reports the load complete. Servo does not yet cancel a navigation still
  waiting for the server's response (a TODO in its code).

## Decision

- **Shortcuts.** Shortcuts were Ctrl-only. These keys join them:
  - F5 and Ctrl+R reload. Ctrl+Shift+R and Shift+F5 also reload, but
    without skipping the cache, which Servo cannot do.
  - Esc stops a load, but only while the active page is loading and the
    keyboard belongs to the page. Otherwise Esc reaches the page, so pages
    can still close their own dialogs.
  - Alt+Left and Alt+Right go back and forward, and so do the mouse's side
    buttons.
  - Ctrl+Shift+T reopens the last closed tab.
  - Ctrl+1 to Ctrl+8 go to that tab; Ctrl+9 goes to the last one.
  - Ctrl+= (or Ctrl++), Ctrl+- and Ctrl+0 zoom, and so does Ctrl+wheel
    over the page.
  - F11 toggles the window's full screen, keeping the bar.

  Super combinations and Ctrl+Alt still go to the page.
- **Zoom levels.** Zooming steps through fixed levels: 30, 50, 67, 80, 90,
  100, 110, 125, 150, 175, 200, 250 and 300%. A touchpad's pixel scrolling
  makes one step every 50 px.
- **Zoom per site.** The zoom belongs to the site, using the same host key
  as the blocking exceptions.
  - Changing it on a web page also changes it in that site's other open
    tabs.
  - It is saved in a new `site_zoom` table (schema version 5), storing
    whole percentages; 100% deletes the row.
  - A temporary profile keeps it only in memory.
  - Internal pages can be zoomed, but they return to 100% when they load
    again.
  - The engine reports `EngineEvent::AddressChanged` when a page moves to
    another address. The app then applies that site's zoom, so the page
    does not wait for its images to finish.
  - While the zoom is not 100%, the address field shows it. A click on it
    goes back to 100%.
- **Stop.** While the active page loads, the reload button becomes a stop
  button. `Engine::stop` runs `window.stop()` in the page with
  `evaluate_javascript`.
- **Reopening a closed tab.** The last ten closed tabs are remembered for
  the session: their address and position, but not the empty new tab
  page. Reopening one puts it back in its old position. It does not get
  its back and forward history back, because Servo cannot restore it.
- **Inactive tabs** show a spinner while they load.
- **Module split.** Navigation moved into `engine/navigation.rs`, to keep
  `engine.rs` under the 400-line guideline.

## Consequences

- **Memory:** negligible. Ten addresses, one small table and a map
  loaded at startup.
- **Stop is partial.** If the server has not answered yet, Esc or the stop
  button does not cancel the navigation. A page can also replace
  `window.stop` with its own function, which would then run instead; that
  only affects the page itself.
- **Zoom on load.** A page opens at the zoom its tab had, then switches to
  its site's zoom as soon as its address changes. A brief flash at the
  old zoom is possible.
- **Full screen requested by a page** (video) is not handled here. It
  comes with the page-errors branch, together with hiding the bar.
- **Edited profiles.** A stored zoom outside 10–1000% is ignored. A value
  between the levels (or above 300%) moves to the nearest level on the
  next step.
