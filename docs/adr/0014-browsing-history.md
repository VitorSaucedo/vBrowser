# 0014: Browsing history

- Status: accepted
- Date: 2026-12-16

## Context

The browser kept no record of visited pages. History needs storage (ADR
0012), a page to read and delete it (ADR 0013's internal page API) and a
signal from the engine that a page was visited, while staying light and
private.

## Decision

- **What is recorded:** one visit per document load of an `http`/`https`
  page (`EngineEvent::PageLoaded`), with its title, updated when the page
  reports one later (`EngineEvent::TitleChanged`, applied to the newest visit
  of that address). Internal pages, files and `data:` are never recorded.
  Navigations that only change the address without loading a document
  (single-page apps using `history.pushState`) are not recorded either.
- A reload, meaning the newest visit's address again, moves that visit instead
  of adding one.
- **When:** only with a profile database and while the `history` setting is on
  (the default, as in other browsers). Turning it off stops recording and
  keeps what exists. A temporary profile records nothing.
- **Retention:** visits older than 90 days are deleted at startup.
- **Storage:** a `visits` table (schema version 2), indexed by time, listed
  newest first with keyset paging and `LIKE` search on address and title.
  The database switched to WAL with `synchronous=NORMAL`: a visit is written
  on the UI thread, and this keeps that write from waiting on the disk; a
  power cut may lose the last writes but not corrupt the file.
- **Page:** `vbrowser://history` (Ctrl+H, new tab link) lists visits by day,
  searches, deletes one or all (confirmed in the page: Servo's `confirm()`
  needs a dialog the browser does not have). Addresses and titles come from
  the web, so the page only uses `textContent`, and only `http(s)` addresses
  become links. The API answers only that page (ADR 0013).

## Consequences

- Memory: a write per page load and rows on disk (about 200 bytes per visit);
  the page loads 100 visits at a time.
- Address field suggestions from history are left for a separate change (it
  touches the native UI).
- Single-page app navigations are missing from history until the engine
  reports them as visits.
