# 0002: Engine-neutral input vocabulary

- Status: accepted
- Date: 2026-12-14

## Context

Pages need mouse, wheel and keyboard input. Servo takes `InputEvent`s; the
window layer (winit) produces `WindowEvent`s. Something has to translate one
into the other, and ARQ-01 says only `vb-engine` may touch Servo types.

## Decision

- `vb-engine` defines its own input types (`EngineInput`, `ViewportPoint`,
  `PointerButton`, `ButtonState`, `ScrollDelta`, `KeyInput`) and converts them
  to Servo events internally. `Engine::handle_input` is the single entry point.
- For keys it re-exports the W3C UI Events types from `keyboard-types`
  (`vb_engine::keyboard`) instead of inventing a parallel set; that crate is a
  web standard vocabulary, not Servo code.
- `vb-engine` does not depend on winit. `vb-app` owns the winit translation
  (`input/`), including the large key tables.
- Wheel "lines" become 76 px each, the value servoshell uses.
- The key tables are derived from servoshell's `keyutils.rs` and keep its
  MPL-2.0 header (file-level license).

## Consequences

- Swapping the UI toolkit (for example to `iced`) does not touch `vb-engine`.
- If Servo moves to a new `keyboard-types` version, the key tables in `vb-app`
  may need small updates.
- IME composition, touch, pinch zoom and cursor shape changes are not handled
  yet; each will extend `EngineInput` or the delegate.
