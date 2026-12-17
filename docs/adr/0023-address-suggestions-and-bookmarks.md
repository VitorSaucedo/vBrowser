# 0023: Address field suggestions and bookmarks

- Status: accepted
- Date: 2026-12-16

## Context

The address field only told an address from a search (`ui/omnibox.rs`).
Typing part of a page visited yesterday meant searching for it again.
There was no way to keep a page for later: no bookmarks table, no page,
no shortcut.

Other browsers send each typed letter to the search engine for
suggestions. That leaks what the user types before they choose to send
it, which goes against the privacy pillar.

## Decision

- **Storage (`vb-storage`, schema version 7).**
  - A `bookmarks` table holds one row per address (`url UNIQUE`) with a
    name and the date it was saved. The list is flat, with no folders,
    per the simplicity pillar.
  - `Database::visited_pages` groups the history by address, with its
    visit count, last visit and newest title.
  - Both searches match every typed word (at most six) in the address or
    the title. The words are bound as `LIKE` parameters with their
    wildcards escaped (`text_search.rs`, shared with the history page).
- **Suggestions are local only.** While the user types, the field shows:
  - first, what Enter does with the text: open it as an address, or
    search for it with the configured engine;
  - then up to five bookmarks and visited pages.

  Nothing typed is sent anywhere until the user opens something. A new
  `suggestions` setting (on by default) turns the list off, leaving only
  the first row. A temporary profile has no database, so it shows only
  the first row.
- **Ranking** is a pure function (`vb-app/suggestions.rs`). The order of
  importance:
  1. how well the text matches: the address (without the scheme and
     `www.`) starting with it beats a word starting with it, which beats a
     match inside a word;
  2. bookmarks;
  3. visit count (up to 20) and how recent the last visit is.

  Ties go to the most recent visit, then to the address, so the order is
  always the same.
- **Data flow.** The UI stays a view (ADR 0003): when the text changes it
  sends `Action::AddressTyped`. The app queries the database once per
  change, never per frame, and hands the result back in `Chrome`, with
  the text it was found for. The list shows only while the field still
  holds that text, so stale suggestions never flash.
- **Keys and pointer.** ↑ and ↓ choose a row; the field takes them before
  the text edit sees them. Enter opens the chosen row, and Esc closes the
  list. A row opens on the pointer *press*, because by the release the
  field has lost focus and the list is gone.
- **Bookmarks.**
  - A star in the address field shows whether the page is a bookmark and
    toggles it, as does Ctrl+D. Only web pages (`http`, `https`) can be
    bookmarked.
  - The name is the page title, cut to 300 characters, or the address
    when the page has no title.
  - Whether the active page is a bookmark is remembered for its address,
    so drawing the star does not query the database every frame. Any
    change, from the bar or from the bookmarks page, forgets it.
- **`vbrowser://bookmarks`** (Ctrl+Shift+O) lists, searches, renames and
  deletes bookmarks through its own API, like the history page
  (ADR 0013). Names are shown with `textContent` only.
- **New tab page.** It shows the eight newest bookmarks as shortcuts
  (`vbrowser://newtab/api/bookmarks`), and links to the bookmarks page.
  Each shortcut shows the site's initial instead of its icon: site icons
  only live in memory while a tab is open (ADR 0022), and fetching them
  from the new tab page would reach the network.

## Consequences

- **Memory:** negligible. The list has at most six rows of text, and the
  bookmarks table is a few rows per page saved.
- **Cost per keystroke:** a `LIKE '%…%'` scan of the history, which keeps
  90 days at most (ADR 0014), on the UI thread. Measured with the
  `sqlite3` shell on a synthetic history of 20 000 visits to 3 000
  addresses:
  - 6–7 ms for a specific word;
  - about 16 ms for a single letter, which matches nearly every address;
  - 2–5 ms with 5 000 visits.

  The first version looked up the newest title for every matching
  address and took 100–175 ms. It now picks the 40 addresses first and
  looks up only their titles. An index on `url` made specific searches
  slower (the planner walks it instead of the table), so there is none.
  If a much larger history ever makes typing lag, the next steps are a
  full-text index (FTS5) or querying only after a short pause.
- **Case:** `LIKE` ignores case only for ASCII letters, so "AÇÃO" does
  not find "ação". The history page has the same limit.
- **Not done:**
  - completing the address inside the field itself while typing (inline
    autocomplete);
  - bookmark folders;
  - importing bookmarks from other browsers.
