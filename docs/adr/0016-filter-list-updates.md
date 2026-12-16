# 0016: Updating filter lists by verified download

- Status: accepted
- Date: 2026-12-16

## Context

The filter lists (ADR 0007, 0009) were compiled into the binary and only
changed with a new build. EasyList and EasyPrivacy publish a new version
several times a day and declare `! Expires: 4 days`; EasyList Portuguese
declares one day. A browser used for weeks blocks less and less. SEG-04 asks
for updates by verified download: HTTPS and an integrity check.

The lists' authors publish no signature. EasyList Portuguese still carries an
Adblock Plus `! Checksum:` line, an MD5 of the text that anyone changing the
file can recompute; EasyList and EasyPrivacy dropped it.

`adblock` 0.13.7 serializes an engine with a magic number, a format version
and a (non-cryptographic) checksum; for files written by the same crate
version it skips verifying the structure when loading, and its
documentation puts a file rewritten on purpose outside its threat model.

RUST-12 asks for an ADR before any async runtime runs alongside Servo's.

## Decision

- **Verification** (`vb_shield::verify`, pure and tested): a download
  replaces the copy in use only if it is UTF-8 text of at most 10 MB,
  starts with `[Adblock Plus`, has the expected `! Title:` and a plausible
  `! Version:` (`yyyymmddhhmm`) not older than the copy in use, and keeps at
  least 80% of its rules. An older version is refused (a stale mirror or a
  replayed copy); the same version is not stored again. Together with HTTPS
  (`https_only`, Mozilla's roots from `webpki-roots`, as Servo uses) this is
  what integrity can mean without a publisher signature. The SHA-256 of
  each accepted list is recorded, and the MD5 checksum is ignored.
- **Storage:** accepted lists are written to `<profile>/filters/` through a
  temporary file and a rename, the engine built from them to
  `filters/engine.dat`, and each list's version, rule count, SHA-256,
  `ETag`, `Last-Modified`, expiry and check times to the `filter_lists`
  table (schema version 4). The stored engine is a cache of the stored
  lists: when it is missing or cannot be loaded, it is built again from them,
  without downloading.
- **Which engine is used:** at startup, and when blocking is turned back on,
  the stored engine is used if every list has a stored copy at least as new
  as the bundled one; otherwise the bundled engine (a newer browser may
  bundle newer lists than the profile has). Lists older than the bundled
  copy are downloaded again without validators.
- **When:** a list is due when its stored copy expires (`! Expires:`, kept
  between one and seven days), or at once when it has no usable copy. The
  first automatic check waits 30 s after startup so it never competes with
  the first pages; a failed list is retried after an hour. The event loop
  wakes for the next due time (`ControlFlow::WaitUntil`), like idle tab
  suspension, so there is no polling timer. Checks are conditional
  (`If-None-Match`, `If-Modified-Since`): an unchanged list costs a `304`.
  No redirect is followed: the three addresses answer directly.
- **Setting:** `filter_updates`, on by default. Off, lists change only with
  "Atualizar agora" on the settings page or a new browser version. Nothing
  is checked while blocking is off, nor with a temporary profile (no place
  to keep the lists). Requests carry `User-Agent: Vbrowser` and nothing that
  identifies the user (SEG-01).
- **Threads:** a round runs on one worker thread, started with the first
  round and parked between rounds. It downloads with `hyper` 1.12,
  `hyper-rustls` 0.27 and `hyper-util` 0.1 on a single-thread `tokio`
  runtime that exists only during the round, checks the lists, writes them
  and compiles the engine (`vb_shield::CompiledEngine`, plain bytes, since
  `adblock`'s engine is not `Send`). The UI thread receives the report
  through a channel woken by the event loop proxy, records the lists and
  swaps the engine in (`Shield::load`, about 10 ms); it frees the old engine
  first, which is safe because requests are only checked on that same
  thread. An engine that cannot be loaded falls back to the bundled one.
- **Dependencies:** those crates and `sha2` 0.10.9 are already in Servo's
  dependency tree. They are declared with a subset of the features Servo
  enables (`hyper-rustls` without its own `aws-lc-rs` feature, for one),
  since a new feature would rebuild Servo; `Cargo.lock` gains no crate.

## Consequences

- Blocking keeps up with the lists without a new build; the first check of a
  new profile replaces all three lists (about 3.7 MB) within a second on a
  home connection, later checks usually get `304`s.
- The browser now makes requests of its own: to easylist.to and
  easylist-downloads.adblockplus.org, every one to four days. They reveal
  the user's IP address and that they run an EasyList user agent, as any ad
  blocker's updates do. The settings page says so next to the switch.
- A compromised list server, or a certificate authority trusted by
  `webpki-roots`, could serve a list that passes every check. A list can
  only block or hide content, not run code, so the damage is bounded to
  breaking or unblocking sites, and an "Atualizar agora" after a fixed list
  is published repairs it.
- Someone who can rewrite the user's profile can also rewrite
  `engine.dat`, which `adblock` loads without verifying its structure. The
  profile directory is private to the user (ADR 0010), the same protection
  cookies have.
- Memory (ARQ-06), release build, fresh profile, RSS sampled every 100 ms,
  3 runs (2026-12-16): the first round peaks 18–29 MiB above the level
  before it (download buffers, list texts and the engine being compiled),
  and the browser settles 15–17 MiB higher (the new engine, the TLS and name
  resolution code now in use, one allocator arena for the worker). Later
  rounds add nothing: six builds in a row left the resident memory
  unchanged. With a new thread per round, each round grew it by about
  13 MiB, because Servo's threads already use as many glibc arenas as
  allowed and every new thread reused a different one, leaving the freed
  compile memory behind in each.
- The disk holds about 10 MB more per profile (three lists and the engine).
- The binary is built with glibc's allocator: Servo's `servo-allocator`
  installs the system allocator unless its `use-jemalloc` feature is on,
  which servoshell enables. Whether jemalloc would lower the browser's
  memory as a whole is a separate question, not measured here.
