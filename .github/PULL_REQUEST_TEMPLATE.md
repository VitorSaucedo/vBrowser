## Summary

<!-- Describe what changed and why. -->

## Related issues / ADRs

<!-- Link any related issue, discussion or ADR in docs/adr/. -->

## Manual testing

<!-- For UI, engine or packaging changes, list the steps and expected results. -->

## Checklist

- [ ] `cargo fmt --all --check` passes
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` (or pure-crate clippy if Servo crates were untouched) passes
- [ ] `cargo test --workspace` (or pure-crate tests) passes
- [ ] User-facing text / documentation updated in both English and Brazilian Portuguese (`pt-BR`) when applicable
- [ ] No new external network requests or telemetry introduced
