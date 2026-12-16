# 0018: Page controls, pointer cursor and link status

- Status: accepted
- Date: 2026-12-16

## Context

Servo draws page content but not the controls a page asks the browser for.
It hands them to the embedder through `WebViewDelegate::show_embedder_control`
and expects one answer each:

- `<select>` lists;
- `alert()`, `confirm()` and `prompt()`;
- the right-click menu;
- file and color pickers;
- tooltips;
- input method requests.

Vbrowser did not implement that method, nor `notify_cursor_changed` and
`notify_status_text_changed`. As a result:

- dropdowns never opened;
- `confirm()` always returned `false`;
- uploads were impossible;
- right-clicking did nothing;
- the pointer stayed an arrow over links;
- hovering a link did not show where it goes.

## Decision

- **Engine:** `vb-engine` takes each control in and converts it to its own
  types (`PageControl`, `ControlKind`, `ControlAnswer`, `PageCursor`), so the
  app never sees Servo's (ARQ-01).
  - It keeps Servo's object until the app answers through
    `Engine::answer_control`, the page withdraws it (`ControlChange::Hidden`)
    or the page closes.
  - Dropping Servo's object answers "nothing chosen", so a control can never
    be left hanging.
  - Input method requests are dropped: typing already works through key
    events.
- **Drawing:** the app draws the controls with egui over the page
  (`ui/page_controls`), one at a time, and only for the active tab.
  - Controls of background tabs wait for their tab.
  - While one is open, the page gets no input and a scrim covers it.
  - Dialogs are headed "Mensagem da página", sit inside the page area, and
    cap the page's message at 2000 characters, so they cannot pass for the
    browser's own.
  - Menu entries are named by the app in pt-BR from Servo's actions, which
    Servo then carries out itself (copy link, open in new tab, paste...).
- **File picker:** a native dialog, via the `rfd` crate (MIT): the
  xdg-desktop-portal on Linux, the system dialog on Windows.
  - With its default features it adds only `rfd` and `pollster` on Linux
    (plus one macOS-only crate), with no GTK and no D-Bus library.
  - Adding it did not rebuild Servo (the release build took 9 s).
  - The dialog blocks its thread, so it runs on a short-lived thread of its
    own and wakes the event loop when done.
  - One dialog at a time; a second request is dismissed.
- **Cursor and link status:**
  - The cursor and status text are read from the active page each frame and
    given to egui, which sets the window's cursor while the pointer is over
    the page.
  - The link address shows in the page's bottom-left corner, cut to 60% of
    the page's width.
- **Workaround: first click on a `<select>`.**
  - In Servo 0.9.0 a `<select>` without focus opens its list on `mousedown`,
    then takes focus, and its focus handler withdraws the list at once
    (`HTMLSelectElement::handle_event`). So the first click on a dropdown
    showed nothing.
  - When a list is withdrawn less than 300 ms after it appeared, the engine
    repeats the user's last click once (if it is under a second old). The
    element has focus by then, so the list stays.
  - The page sees one extra `mousedown`/`mouseup`/`click` on the `<select>`.

## Consequences

- Dropdowns, dialogs, uploads, the context menu, color inputs and image
  tooltips work.
  - Checked end to end on 2026-12-16 with a local test page, driving clicks
    through `Engine::handle_input` and answering every control kind.
  - The page received the option chosen, `confirm()` true, the `prompt()`
    text, an uploaded file with its size, and a color value.
  - "Open link in new tab" opened a tab.
- The pointer becomes a hand over links and an I-beam over text, and the
  link's address appears in the corner.
- Memory: the controls are small structures that live only while open. The
  file picker's thread lives only while its dialog is open.
- Limits of Servo 0.9.0:
  - Tooltips exist only for images' `alt` text: `title` attributes show no
    tooltip.
  - A color chosen in the picker sets the input's value but fires no
    `input` or `change` event.
  - The context menu's "Select all" selected nothing in a `<textarea>` in
    the test. Servo carries out that action itself.
- On Wayland the file dialog is not attached to the browser window (no
  parent is passed), so the compositor may place it anywhere.
