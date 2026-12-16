# 0011: Turn on IntersectionObserver in Servo

- Status: accepted
- Date: 2026-12-15

## Context

GitHub's two-factor page (GitHub Mobile approval) never moved on after the
sign-in was approved. With page console output logged (debug level), its
scripts failed with `IntersectionObserver is not defined`, which stops them
before the code that waits for the approval and submits the form.

Servo 0.9.0 implements `IntersectionObserver` (about 1400 lines; open TODOs
cover `overflow: clip`, cross-origin frames and the v2 visibility checks)
behind the `dom_intersection_observer_enabled` preference, off by default.
servoshell turns it on with its other experimental web platform features
(`--enable-experimental-web-platform-features`).

## Decision

- `vb-engine` starts Servo with its default preferences plus
  `dom_intersection_observer_enabled` (`config::servo_preferences`). Further
  preferences are added there, one by one, each with the site problem that
  justified it.
- Experimental features are not turned on wholesale: each one is a
  compatibility and stability risk on every page.
  `dom_adoptedstylesheet_enabled` (ADR 0009) stays off; servoshell does not
  list it among its experimental features either.

## Consequences

- GitHub's scripts run, and so does lazy loading on sites that rely on the
  observer instead of falling back to loading everything.
- Pages that use observers make Servo compute intersections as they render;
  no change in memory or CPU was noticed on the pages tried, but nothing was
  measured.
- Edge cases listed in Servo's TODOs may report wrong intersections (clipped
  content, cross-origin frames).
