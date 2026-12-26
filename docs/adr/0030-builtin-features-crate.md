# 0030: Built-in toggleable features crate (`vb-features`)

- Status: accepted
- Date: 2026-12-26

## Context

Vbrowser's third pillar is simplicity: useful browser capabilities come built
in and can be turned on or off independently, without extensions or an
extension store. The architecture (`ARQ-04`, `ARQ-06`) reserved the
`crates/vb-features` crate for this contract, where every built-in feature
implements a shared `Feature` trait (id, name, enabled state, default state,
and estimated memory cost) and stays isolated from Servo (`ARQ-01`, `ARQ-02`).

Until now `crates/vb-features` was a placeholder with no code.

## Decision

- Implement `Feature`, `FeatureId`, `MemoryCost`, and `FeatureRegistry` in
  `crates/vb-features` with zero external dependencies.
- Ship two initial built-in features:
  1. **`TrackingParams` (`tracking_params`, default ON, `MemoryCost::Zero`):**
     pure string transformation (`clean_url`) that strips well-known marketing
     and click-tracking query parameters (`utm_*`, `fbclid`, `gclid`, `dclid`,
     `gbraid`, `wbraid`, `msclkid`, `yclid`, `mc_cid`, `mc_eid`, `_hsenc`,
     `_hsmi`, `mkt_tok`, `oly_anon_id`, `oly_enc_id`, `vero_id`, `igshid`)
     from `http(s)` addresses before navigation in `vb-app`.
  2. **`ForceDark` (`force_dark`, default OFF, `MemoryCost::Kilobytes(16)`):**
     defines `FORCE_DARK_CSS`, injected by `vb-engine` (`Engine::set_force_dark`)
     into `http(s)` pages when both the browser is using `Scheme::Dark` and
     the feature is enabled, skipping pages that declare `color-scheme: dark`
     via CSS or `<meta name="color-scheme">`.
- Persist both toggles in the existing `settings` key-value table in
  `vb-storage` (`tracking_params`, `force_dark`), requiring no SQLite schema
  migration, and expose them in a **Built-in features** section on
  `vbrowser://settings/` showing each feature's estimated memory cost.
- Keep `vb-engine` independent of `vb-features` (`ARQ-02`): `vb-app` passes
  `Option<&str>` CSS into `Engine::set_force_dark`.

## Consequences

- New built-in capabilities have a clear, testable home in `vb-features`
  with explicit memory budgets (`ARQ-06`) and independent toggles (`ARQ-04`).
- `TrackingParams` improves privacy out of the box with zero memory overhead.
- `ForceDark` starts disabled by default (`ARQ-06`, ADR 0019) because CSS
  filter inversion can distort sites with complex custom dark palettes that
  omit `color-scheme: dark`, while giving dark-mode users an opt-in fallback.
- Adding future built-in features follows the same pattern without coupling
  to Servo or adding third-party crates.
