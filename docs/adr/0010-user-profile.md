# 0010: One profile directory, with Servo's page storage inside it

- Status: accepted
- Date: 2026-12-15

## Context

Nothing survived a restart: Servo was started without a config directory,
so it kept cookies, `localStorage`, IndexedDB and the HSTS list in a
temporary directory deleted on exit, and every login was lost. Settings,
history and bookmarks (next steps) also need a place on disk.

Servo 0.9.0 takes `Opts::config_dir` and `Opts::temporary_storage`. With a
directory, it writes `cookie_jar.json`, `hsts_list.json` and
`auth_cache.json` when it shuts down cleanly (its `Drop` does), and site
storage in SQLite files and `localstorage.json` as pages use it. It panics
if it cannot create its storage directory.

## Decision

- `vb-storage` owns the profile: `Profile::default_dir` follows each
  platform's convention, reading environment variables only (no new
  dependency):
  - Unix: `$XDG_DATA_HOME/vbrowser`, else `~/.local/share/vbrowser`;
  - Windows: `%APPDATA%\Vbrowser`;
  - macOS: `~/Library/Application Support/Vbrowser`.

  Relative or empty values are ignored, as the XDG specification asks.
- `Profile::open` creates the directory and its `web/` subdirectory before
  Servo starts, private to the user on Unix (mode 0700), since cookies are
  as good as passwords. Servo's files go to `web/`; the browser's own files
  (settings, history) will sit next to it.
- `vb-engine` takes an `EngineConfig` (size, scale and a `WebStorage`:
  `Persistent(dir)` or `Temporary`) and maps it to Servo's options. Bundling
  the size and scale also keeps `Engine::new` at seven parameters.
- If the profile cannot be opened, the browser still starts, with temporary
  storage, and logs an error. The profile path holds the user's name, so it
  is only logged at debug level (RUST-06); `ProfileError` messages leave it
  out.
- `--temporary-profile` keeps nothing (ADR 0027 changes how). `scripts/compare-memory.sh` passes
  it, so runs do not depend on cookies or caches from earlier runs; older
  refs skip it like any unknown option.

## Consequences

- Logins and site data survive restarts.
- Cookies and HSTS are only written on a clean exit: a crash or a killed
  process loses the session's cookie changes. Servo 0.9.0 has no call to
  save them earlier.
- Files inside `web/` are created by Servo with the default mode (0644 on
  most systems); the private profile directory keeps other users out.
- No memory cost to speak of: the same storage existed before, in a
  temporary directory.
- The profile layout is now an interface: renaming or moving files later
  needs a migration.
