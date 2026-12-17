# 0025: Downloads wait for Servo

- Status: accepted
- Date: 2026-12-16

## Context

The usability review before v0.1 (2026-12-16) found that links to files
(a `.zip`, an installer, a PDF served as an attachment) do nothing
visible. Downloads are the largest gap left that the browser cannot fix
directly.

What Servo 0.9.0 offers, checked in its code:

- **No download API.** Neither the `WebViewDelegate`, the
  `ServoDelegate` nor the embedder traits mention downloads.
- **`load_web_resource` sees only the request**: method, headers, URL,
  destination, referrer and whether it is for the main frame. A response
  header such as `Content-Disposition: attachment` arrives after this
  point, so the delegate cannot tell a download from a page.
- **The `download` attribute of `<a>`** is commented out in Servo's
  `HTMLAnchorElement.webidl`.
- **`WebResourceLoad::intercept`** lets the embedder answer a request
  itself, streaming the body.
- The app already ships an HTTPS client (`hyper` with `rustls`), which it
  uses for filter lists (ADR 0016).

## Options

1. **Download by ourselves.** Intercept main-frame navigations that look
   like files, fetch them with the app's own client, and save them with a
   native "save as" dialog (`rfd`, already used for uploads).
   - Telling a file from a page needs the response, which the delegate
     never sees. The browser would have to guess from the URL (an
     extension such as `.zip`), or fetch every main-frame navigation
     itself and hand the pages back to Servo. The first guess is wrong
     often: many download links have no extension, and many page
     addresses do. The second means running the network twice, or
     replacing Servo's networking for every page.
   - The app's client does not have Servo's cookies, HTTP
     authentication, cache or the form data of a `POST`. Downloads behind
     a login, or produced by a form, would fail or fetch the wrong thing.
   - It adds a downloads list, progress, cancelling, partial files and
     disk errors: a large surface for a light browser.
2. **Wait for Servo** to report downloads to the embedder. Until then,
   document the gap.

## Decision

Option 2: no download code now. Option 1 would be a large, fragile
feature that fails exactly where users need it (logged-in sites, forms)
and guesses wrong elsewhere. It would go against simplicity, and against
leaving Servo's job to Servo (ARQ-01).

Every Servo upgrade (GIT-07) checks the changelog and the embedder API
for download support. When it lands, the feature gets its own ADR: the
"save as" dialog, a short list of recent downloads, no automatic
opening.

## Consequences

- Links to files still do nothing visible in v0.1. The v0.1 release
  notes should say so plainly, with the workaround: copy the link
  (right-click menu) and download it with another tool.
- No new dependency and no new memory cost.
