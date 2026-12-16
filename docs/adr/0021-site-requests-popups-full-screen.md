# 0021: What sites ask for: passwords, permissions, pop-ups and full screen

- Status: accepted
- Date: 2026-12-16

## Context

Servo hands some decisions to the embedder through `WebViewDelegate`. The
browser answered none of these:

- `request_authentication`: a site asks for a username and password (HTTP
  Basic or Digest), or a proxy does. Unanswered, the page loads without
  them and shows the server's error.
- `request_permission`: location, notifications, camera, persistent
  storage... Unanswered, Servo denies.
- `notify_crashed`: a page's script thread panicked. Servo already swaps
  in its own crash page.
- `notify_fullscreen_state_changed`: a page (a video, a game) entered or
  left full screen. Unanswered, the page only fills the area below the
  bar.
- `request_create_new`: a page opens another (`window.open`, a link with
  `target=_blank`). Every request opened a tab, even one a page made on its
  own while loading.

What Servo 0.9.0 does not do:

- Its own pop-up blocker is a TODO (`windowproxy.rs`), and the request
  does not say whether the user acted.
- After authentication, it writes the credentials into the request's URL,
  as the Fetch standard says. The document then keeps
  `http://user:password@host/` as its address.
- Error pages (no connection, bad certificate) and the crash page are in
  English. They come from Servo's resources: one global reader, registered
  through `inventory`. The `servo-default-resources` crate, a dependency
  of `servo`, registers itself. A second reader of ours would compete with
  it, and which one wins is not defined.

## Decision

- **Passwords.** A dialog over the page asks for the username and
  password. It shows the host and whether a proxy is asking.
  - Nothing typed is kept. `ControlAnswer`'s `Debug` hides the
    credentials, so they never reach a log.
  - Cancel lets the page load without them. A wrong password makes the
    site ask again.
  - It is a page control (ADR 0018), so it waits for its tab like the
    others.
- **Credentials leave every address.** `PageState::url` and suspended
  pages strip the username and password from the page's address. The
  address bar, the history, closed tabs and the logs never see them. A
  suspended page asks again when it comes back.
- **Permissions** are denied, explicitly and with a debug log of the
  feature. Most of these features are off in Servo 0.9.0; asking for them
  waits until enough of them work.
- **Crashes** are logged with `warn` (the reason only at `debug`) and a
  redraw is requested. Servo's crash page stays.
- **Pop-ups.** A page may open another only:
  - within 5 seconds of the user pressing a mouse button or a key (other
    than Esc) in it, like HTML's "transient activation"; or
  - on a site where the user allowed pop-ups.

  Otherwise the request is dropped, so `window.open` returns `null`, and the
  engine reports `EngineEvent::PopupBlocked`.
  - The address field then shows a pop-up badge with how many were
    blocked since the page's address changed.
  - Its menu allows pop-ups on the site until the browser closes, or blocks
    them again. The site key is the host in lower case, without `www.`.
  - The decision and the key are pure functions in `vb-engine/popups.rs`,
    with tests.
- **Full screen requested by a page.**
  - The engine reports `EngineEvent::FullScreen`. The app makes the window
    full screen (borderless) and hides the bar.
  - Esc or F11 takes the page out of full screen with
    `WebView::exit_fullscreen`. The window then returns to how it was
    before, staying full screen if F11 had made it so.
  - The page also leaves full screen when it stops being the active one.
    This is checked every frame, so every path is covered: switching tabs,
    a new tab, closing it.
  - A background page cannot take the screen.
- **Error pages stay Servo's.** Translating them means one of two things:
  - replace `servo-default-resources` with a reader of our own;
  - or vendor all of its files, including a 1.9 MB binary HSTS preload
    map. That conflicts with GIT-05 (no large binaries in the repo).

  Revisit when upgrading Servo.
- **Module splits** keep files under the 400-line guideline:
  - `controls/pending.rs` (waiting controls) and
    `pages/internal_load.rs` in the engine;
  - `running/frame.rs` and `running/page_events.rs` in the app.

## Consequences

- **Memory:** negligible. One timestamp per page, a set of site names for
  the session, and a counter per tab.
- **Pop-ups from timers.** A page that opens a window over 5 seconds after
  a click, or from a timer, is blocked. The user can allow its site.
- **Allowed sites are forgotten** when the browser closes, by design.
  Keeping them would need a table and a page to manage them.
- **Error and crash pages are in English** until the resources question is
  settled.
- **Permissions** that a site really needs (location on a map, for
  example) do not work. Asking with "allow on this site" is future work.
- **Credentials in the URL.** The page's own `location.href` still
  contains them, because Servo keeps them in the document's address; only
  the browser's surfaces drop them.
