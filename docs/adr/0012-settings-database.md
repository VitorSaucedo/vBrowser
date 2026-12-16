# 0012: Settings in a SQLite database in the profile

- Status: accepted
- Date: 2026-12-15

## Context

The search engine, ad blocking and tab suspension were constants in the
code. The upcoming settings page, history and bookmarks all need local
storage that survives crashes and can grow over versions. Servo 0.9.0
already compiles SQLite into the binary (`rusqlite` 0.38, `bundled`) for
its own storage.

## Decision

- `vb-storage` keeps the browser's own data in `<profile>/vbrowser.sqlite`
  through `rusqlite`, with the same version and feature as Servo, so no new
  code is compiled or linked.
- The schema version is SQLite's `user_version`. Each version is one SQL
  migration in `database::MIGRATIONS`, run in a transaction. A database from
  a newer Vbrowser is refused and left untouched, never downgraded.
- Settings are typed in `vb-storage` (`Settings`, enums and range-checked
  newtypes) and stored as key/value text. Missing keys keep their default,
  unknown keys are ignored (an older version reading a newer file) and invalid
  values fall back to their default with a warning.
- `vb-app` reads the settings once at startup and maps them to the engine's
  and the tabs' own types (`settings.rs`), so `vb-engine` and `vb-tabs` do not
  depend on `vb-storage` (ARQ-02).
- Nothing about the profile or the database stops the browser from starting:
  a temporary profile or a failure means default settings, and the error is
  logged.
- First settings: search engine (Google, DuckDuckGo), ad and tracker
  blocking (on or off) and tab suspension (idle minutes, most live tabs).
  With blocking off the filter engine is not loaded at all.

## Consequences

- Until the settings page exists, settings are changed only by writing the
  database (for example with the `sqlite3` tool); changes apply on the next
  start.
- Memory: one SQLite connection, a few hundred KiB at most. With blocking off
  the filter engine's memory is saved.
- History and bookmarks add tables as new migrations.
- The database is not encrypted; passwords (SEG-02) will need their own
  decision.
