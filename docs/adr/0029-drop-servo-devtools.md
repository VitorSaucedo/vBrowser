# 0029: Drop Servo's `devtools` feature

- Status: accepted
- Date: 2026-12-26

## Context

ADR 0001 kept Servo 0.9.0's default features, which include
`default_tooling` (`devtools`). That compiles `servo-devtools` and
`servo-devtools-traits` and wires devtools hooks into `servo-net`,
`servo-script` and `servo-constellation`, even though Vbrowser exposes no
developer tools UI or remote debugging server.

At the same time, enabling `subtlecrypto` (WebCrypto) was evaluated and
deferred because `servo-script-webcrypto` pulls in additional RustCrypto
crates (`aes` and friends) not present in the existing `Cargo.lock`.

## Decision

- Declare `servo = "=0.9.0"` in `Cargo.toml` with `default-features = false`
  and the explicit list of features Vbrowser actually uses:
  `aws-lc-rs`, `bundled`, `clipboard`, `harfrust`, `js_jit`, `multiprocess`.
- Omit `default_tooling` / `devtools`.
- Keep `subtlecrypto` off for now; revisit if real-site testing requires
  WebCrypto and the extra dependencies are reviewed (`FLUXO-04`, `RUST-11`).

## Consequences

- `servo-devtools` and `servo-devtools-traits` are removed from the
  dependency graph and `Cargo.lock`, shrinking compile surface and avoiding
  unused devtools hooks in `net`, `script` and `constellation` (pillar 1).
- No new dependency is added and `Cargo.lock` resolves completely offline.
- On Servo upgrades (GIT-07), check `servo`'s default features list in case
  a new required baseline feature is introduced alongside `default_tooling`.
