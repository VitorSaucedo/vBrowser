# 0003: egui toolbar with the page composited from an offscreen framebuffer

- Status: accepted
- Date: 2026-12-14

## Context

Visual C needs a single top bar (navigation and address now, tabs next) with
the page below it. Servo can render into the window directly or into an
offscreen framebuffer; the UI toolkit must share Servo's OpenGL context.

## Decision

- Use egui (`egui`, `egui-winit`, `egui_glow`) pinned to `=0.34.3`, the version
  servoshell uses with servo 0.9.0. It shares `glow` 0.17 and `winit` 0.30 with
  Servo, so both draw into the same GL context.
- Follow servoshell's model: Servo paints the page into an
  `OffscreenRenderingContext`; egui draws the bar into the window context and
  adds a `PaintCallback` that blits the page into the area below the bar.
- `vb-engine` hides the Servo types: `Engine::paint_page`, `page_compositor`
  (a `PageCompositor` drawing into a `PageRect`), `present`, `resize_window`,
  `resize_page` and `page_state` (`PageState`).
- Events go to egui first. Pointer events also reach the page, offset by the
  bar's height; keys go to the address field only while it has focus.
- Colors and sizes come from `vb-theme`; UI text comes from
  `resources/i18n/pt-BR.txt` (`key = text`, validated at startup and in tests).
- egui-winit is built without `accesskit` for now to keep the binary small.

## Consequences

- One extra full-window blit per frame (the offscreen copy). Measure before
  optimizing (RUST-10).
- Upgrading egui past 0.34 is a separate, deliberate step.
- Screen reader support for the bar needs the `accesskit` feature later.
- `accent_strong` (#C64A20) has 4.47:1 on `background` and 4.07:1 on `chip`, below
  WEB-01's 4.5:1; it may only be used on `surface` or behind white text until the
  palette is adjusted. `vb-theme` tests enforce the allowed pairs.
