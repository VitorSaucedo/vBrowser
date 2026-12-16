# 0022: Site icons, background tabs, tab menu and session restore

- Status: accepted
- Date: 2026-12-16

## Context

Tabs showed only a title. Links opened with a middle click or Ctrl+click
took the user away from the page they were reading. Tabs could not be
reordered and had no menu. Closing the browser lost every open tab.

What Servo 0.9.0 offers:

- `notify_favicon_changed` and `WebView::favicon`. The icon comes already
  decoded, in one of five pixel formats, with premultiplied alpha, at
  whatever size the site serves (vector icons at 250×250).
- Ctrl+click (Cmd on macOS) and a middle click on a link both reach
  `request_create_new`, the same as `target=_blank`. The request does not
  say which of them it was.
- No way to mute a page.
- No way to restore a page's back and forward history.

## Decision

- **Site icons.** The engine converts the icon to RGBA and shrinks it to
  at most 32 px a side, by averaging blocks. A plain average is right for
  premultiplied alpha. It reports `EngineEvent::FaviconChanged`, and
  `Engine::favicon` returns the icon. The app keeps one egui texture per
  tab. A suspended tab keeps its icon.
- **Background tabs.** The engine remembers how the user last pressed in
  each page:
  - a middle button press, or a main button press with Ctrl (Cmd on
    macOS) held, as the last key event reported it, is a "background"
    press. Ctrl is the same key Servo checks;
  - a page that one of these presses opened goes next to its opener,
    without becoming active (`Opening::Background` in
    `EngineEvent::PageOpened`);
  - `target=_blank` and `window.open` after a plain click still open in
    front.

  The decision is part of the pop-up check of ADR 0021, so it shares the
  same 5-second window.
- **Reordering.** Inactive tabs can be dragged along the row; a line marks
  where they would land. The active tab is the address field (ADR 0004),
  which takes text selection, so it is not dragged itself; moving the
  others around it reorders it too. A moved tab no longer groups with the
  tab that opened it.
- **Tab menu**, on a right click on an inactive tab:
  - reload;
  - duplicate;
  - close;
  - close the other tabs;
  - close the tabs to the right;
  - reopen a closed tab.

  Duplicating opens the address again; the history is not copied.
- **Sound indicator.** Tabs whose page reports playback (the
  `MediaPlayback` event that already keeps them from being suspended)
  show a speaker. There is no mute button, since Servo cannot mute.
- **Session restore**, behind a new `startup` setting: `new_tab` (the
  default, per the privacy pillar) or `restore`.
  - The tabs are saved in a new `session_tabs` table (schema version 6):
    address, title and which tab was active. The new tab page is left
    out. Addresses never hold credentials, since `PageState` strips them
    (ADR 0021).
  - Tab events, actions and shortcuts mark the session as changed. One
    save happens at the end of that frame, so a frame with no change
    writes nothing.
  - At startup the saved tabs come back suspended, except the active one,
    so restoring many tabs costs little. Addresses from the command line
    open after them, and the last one is shown.
  - Turning the setting off deletes the saved tabs.
  - A temporary profile's database lives in memory, so it saves nothing
    that outlives it.
- **Bug fixed on the way.** The address field wrapped long addresses onto
  a second line it could not show. The layouter now keeps the address on
  one line and the field clips it.
- **Module splits** keep files under the 400-line guideline:
  - `vb-storage/settings/values.rs`;
  - `vb-engine/input/tests.rs`;
  - `vb-app` `tabs/menu.rs`, `tabs/session.rs`, `running/tab_events.rs`.

## Consequences

- **Memory:** at most 4 KiB of pixels per tab for icons, plus one texture
  each. The session table holds a few rows.
- **Restored tabs** lose their back and forward history and their icon,
  until they load again.
- **Closing the last tab** closes the browser with an empty session. The
  next start then shows a new tab, as it would after closing every tab
  one by one. Closing the window keeps the tabs.
- **No sound yet.** This build uses Servo's dummy media backend
  (`servo-media-dummy`), so `<audio>` and `<video>` do not play and the
  sound indicator never shows. Turning on the GStreamer backend is a
  separate decision: a new system dependency, and memory to measure.
- **Dragging the active tab** directly is not possible.
