# 0024: Find in page

- Status: accepted
- Date: 2026-12-16

## Context

People expect Ctrl+F to find text in the page. Servo 0.9.0 offers the
embedder nothing for it: no find method on `WebView`, and no
`window.find()` for pages.

What it does offer:

- `WebView::evaluate_javascript`, already used to hide page elements
  (ADR 0009) and to stop a load (ADR 0020);
- `Selection` and `Range`. Layout paints the document selection, in a
  fallback color when the page does not have focus;
- `Element.scrollIntoView` with options, and `getBoundingClientRect`.

It lacks the CSS Custom Highlight API and multiple selection ranges, so
only one match at a time can be shown.

## Decision

- **A script searches the page** (`vb-engine/find.rs`) and keeps nothing
  in it between calls. Each call:
  - walks the visible text with a `TreeWalker`. It skips `script`,
    `style`, `noscript`, `template`, `textarea`, `select` and elements
    with no boxes (`display: none`);
  - folds each character: case ignored, accents removed (`ação` matches
    `acao`), and runs of white space collapsed. Folding keeps one
    character per character, so every match maps back to its text nodes;
  - matches across inline tags (`ser<b>vo</b>`), but never across blocks:
    the end of one paragraph does not join the start of the next;
  - selects the wanted match, scrolls to it and answers `[current, total,
    more]`.

  The text searched for enters the script only as an escaped string
  literal (SEG-03). The escaping now lives in `vb-engine/js.rs`, shared
  with element hiding.
- **Bounds.** At most 1000 matches are counted (then the count shows
  "1000+"), and 2 000 000 characters of text are read.
- **Which match.** New text selects the first match at or below the top
  of the view, so the page does not jump back to its start. Next and
  previous ask for the current position ± 1, and the script wraps around
  both ends.
- **Answers arrive later**, as `EngineEvent::FindResult` with the request
  number. The app's `Finder` (pure, tested) drops answers to older
  requests and answers for another page.
- **Scrolling.** `Range.getBoundingClientRect` is wrong in Servo 0.9.0:
  outside the view it is empty, and inside it covers the content after
  the range. So the script uses the box of the element holding the
  match. That element first scrolls into view (`nearest`, which also
  scrolls inner scrolling boxes). Then the page scrolls so the element
  sits mid-view, unless it is already well inside it. The target is
  computed in page coordinates and kept within the page.
- **The bar** is a small box over the page's top right corner: field,
  "3 de 12" or "Nada encontrado", ↑, ↓ and ✕.
  - Keys: Ctrl+F opens or focuses it, with its text selected. Enter and
    F3 go to the next match; Shift+Enter and Shift+F3 to the previous
    one. Esc closes it.
  - Closing removes the selection, unless the user selected something
    else since.
  - Switching tabs closes it. When the page loads another document, the
    search runs again.
- **Also in this branch:** the interface strings are declared once in a
  `texts!` macro, which builds the `Text` enum, the list of every string
  and their keys. `i18n/text.rs` went from 432 to 173 lines.

## Consequences

- **Memory:** nothing resident. The script's arrays live only while it
  runs.
- **Cost:** each keystroke or step reads the page's text again. The
  script does not cache across calls, by design: the page may change in
  between.
- **Limits:**
  - only the current match is highlighted, not all of them;
  - the text of frames and form fields is not searched;
  - in an element taller than half the view (a long paragraph), its top
    part is centered, not the match itself;
  - text hidden by means other than `display: none` (`visibility`,
    clipping, zero size) still counts.
- **A page can interfere.** The script runs in the page's own JavaScript
  world, so a hostile page can change `getSelection` or the DOM methods it
  uses. Its answer is checked again in Rust, and a refused answer shows
  "Não dá para buscar aqui".
