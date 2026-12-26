# 0028: One running instance per profile

- Status: accepted
- Date: 2026-12-26

## Context

The Linux desktop entry (`packaging/linux/vbrowser.desktop`) registers
Vbrowser as a handler for `http` and `https` links (`Exec=vbrowser %U`).
Opening a link from another application while Vbrowser is already running
started a second full Servo process pointed at the same `<profile>/web/`
directory and `vbrowser.sqlite` database.

Running two instances on one profile has two problems:

- **Memory (pillar 1):** a second Servo instance duplicates hundreds of
  megabytes on machines with 4 GB of RAM.
- **Data corruption:** Servo writes cookies and HSTS to `<profile>/web/` at
  shutdown and is not designed for concurrent processes sharing a
  `config_dir`.

At the same time, `--temporary-profile` runs must stay independent so users
and `scripts/compare-memory.sh` can run temporary sessions alongside the
normal browser.

## Decision

- Before creating the window, event loop or database connection, a normal
  profile startup acquires an exclusive advisory lock on
  `<profile>/in-use.lock` using `std::fs::File::try_lock` (the same
  standard-library mechanism ADR 0027 uses for temporary directories).
- **Primary instance (lock acquired):**
  - On Unix, removes any stale `<profile>/instance.sock` left by a crash
    (safe because the lock is already held) and binds a `UnixListener`
    inside the mode-`0700` profile directory, so only the same OS user can
    connect.
  - Accepts connections on a small background thread, validates a bounded
    `VB1\0`-prefixed NUL-delimited list of non-option arguments (at most
    64 KiB and 64 arguments, with a 2-second I/O timeout, SEG-03), replies
    with a 1-byte acknowledgment, queues the arguments and wakes the UI
    event loop via `EngineWake`.
  - The UI resolves the forwarded arguments with its current search engine,
    opens each address in a new tab, marks the session changed and focuses
    the window.
  - The lock and socket are dropped **after** `Engine` in `Running`, so a
    new instance cannot touch `<profile>/web/` until Servo finishes writing
    cookies and HSTS.
- **Secondary instance (lock already held):**
  - On Unix, connects to `<profile>/instance.sock` (with brief retries for
    startup races), sends its non-option arguments, waits for the
    acknowledgment and exits with status 0 without starting Servo or
    opening SQLite.
  - If forwarding fails (unresponsive primary, or non-Unix platforms that
    do not have Unix sockets yet), the second process exits with an error
    instead of opening a second instance on the same profile.
- **`--temporary-profile`:** skips the profile lock completely and keeps
  its own isolated temporary directory.
- Written with the standard library, with no new dependency and no
  `unsafe`.

## Consequences

- Clicking links in other apps opens new tabs in the running browser in
  milliseconds instead of launching another Servo process.
- No network port is opened and no firewall prompt is triggered.
- On Windows, the file lock already prevents profile corruption; forwarding
  URLs to the existing window will need a Windows named-pipe transport once
  Windows support is tested.
- If the filesystem hosting the profile does not support file locks, the
  browser logs a warning and starts normally rather than refusing to run.
