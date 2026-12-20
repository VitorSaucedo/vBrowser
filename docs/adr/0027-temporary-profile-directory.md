# 0027: The browser owns the temporary profile's directory

- Status: accepted
- Date: 2026-12-20

## Context

`--temporary-profile` promises to keep nothing (ADR 0010). It relied on
Servo's `Opts::temporary_storage`, which in 0.9.0 breaks that promise in two
places:

- `servo-storage` drops its temporary directory before its thread uses it
  (`let _ = temp_dir;` does not move it into the closure). Opening the
  registry then fails, Servo falls back to one in memory with an empty base
  path, and sites' IndexedDB data goes to `./bottles/` in the current
  directory and stays there.
- `servo-net` replaces the temporary directory's own name instead of adding
  to it, so the HTTP cache goes to `/tmp/cache.sqlite3`, readable by other
  users, and stays there.

Giving Servo a directory together with `temporary_storage` does not help: it
makes another temporary directory inside, and drops it the same way.

## Decision

- `vb-engine` creates the directory itself and hands it to Servo as a normal,
  persistent one. Servo's `temporary_storage` is never used.
- The directory is in the system's temporary directory, with a random name
  and mode 0700 on Unix. `Engine` deletes it after Servo has shut down, since
  Servo writes cookies and HSTS at that point.
- A killed process cannot delete its directory. Each one holds a locked file,
  and the system releases the lock when the process ends; a new temporary
  profile deletes this user's directories whose lock is free.
- Written with the standard library, with no new dependency.

## Consequences

- With the flag, nothing stays after the browser closes. After a crash or a
  kill, the data stays, readable only by the user, until the next temporary
  profile or until the system clears its temporary directory.
- The HTTP cache of a temporary profile is in memory only, as in a normal
  profile.
- Files that 0.1.0 and 0.1.1 left behind are not deleted: the browser cannot
  know that a `bottles/` directory is its own. The changelog says where to
  look.
- On Servo upgrades (GIT-07), check whether both problems are fixed.
