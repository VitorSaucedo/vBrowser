# 0008: Default log filter through Servo's logger

- Status: accepted
- Date: 2026-12-15

## Context

Servo prints its `log` output to the terminal through `env_logger`, which
only reads its filter from `RUST_LOG`. By default it printed one error per
blocked script with the script's full address, tracking parameters included
(against the spirit of RUST-06), while the browser's own `tracing` events
were never printed: no subscriber was installed.

`Servo::setup_logging` also forwards warnings, errors and panics to the
constellation, which builds crash reports from them, so replacing Servo's
logger with our own would lose crash reporting.

## Decision

- Keep Servo's logger. Enable `tracing`'s `log` feature so the browser's
  events go through the same logger.
- When `RUST_LOG` is not set, the first line of `main` sets it to a default:
  errors from Servo, information from the browser's crates, and nothing from
  the two Servo modules that print blocked script addresses. A user-set
  `RUST_LOG` is left untouched.
- `std::env::set_var` is `unsafe` in edition 2024. This is the project's first
  approved `unsafe` exception (RUST-05, approved 2026-12-15), sound because it
  runs before any other thread exists; it carries a `// SAFETY:` comment and a
  local `#[allow(unsafe_code)]`.

## Consequences

- Browser events logged before `Engine::new` are lost, since Servo installs
  the logger there; startup code logs after the engine exists.
- Errors about scripts that fail for other reasons are hidden by default too;
  `RUST_LOG=error` shows them.
