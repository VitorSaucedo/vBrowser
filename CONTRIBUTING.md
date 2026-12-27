# Contributing to Vbrowser

Thank you for your interest in Vbrowser! Vbrowser is a personal, experimental desktop browser
built around three priorities, in this order:

1. **Lightness** — runs comfortably on modest hardware (4 GB RAM, dual-core CPU).
2. **Privacy** — ads and trackers blocked by default, zero telemetry.
3. **Simplicity** — small set of built-in toggleable features, no extensions or sync.

## Ways to contribute

### Report bugs & site compatibility

- **Vbrowser bugs** (toolbar UI, tabs, bookmarks, history, settings, ad/tracker shield,
  packaging): open a [Bug report](https://github.com/VitorSaucedo/vBrowser/issues/new?template=bug_report.yml).
- **Broken websites:** check [Limitations](README.md#limitations) first. Try clicking the
  shield icon to see if ad/tracker blocking caused the breakage:
  - If disabling the shield fixes the site, open a [Site compatibility](https://github.com/VitorSaucedo/vBrowser/issues/new?template=site_compatibility.yml) issue.
  - If the site still fails with the shield off, it is likely a Servo engine limitation —
    share it in [Discussions](https://github.com/VitorSaucedo/vBrowser/discussions/categories/site-compatibility)
    or report it upstream to [Servo](https://github.com/servo/servo/issues).
- **Questions and ideas:** start a thread in [GitHub Discussions](https://github.com/VitorSaucedo/vBrowser/discussions).

### Translations

Interface strings live in `resources/i18n/`, one file per language. New or updated user-facing
text should always keep both English (`en`) and Brazilian Portuguese (`pt-BR`) in sync.

### Code contributions

Vbrowser is structured as a Cargo workspace where only `vb-engine` depends on `servo`:

```
vb-app → (vb-engine, vb-tabs, vb-shield, vb-features) → (vb-storage, vb-theme)
```

Dependencies only flow downward, and no crate outside `vb-engine` may import `servo`.
Architectural decisions are documented in [`docs/adr/`](docs/adr/).

#### Fast workflow (no Servo build required)

If you are working on `vb-theme`, `vb-tabs`, `vb-storage`, `vb-shield` or `vb-features`, you
can check formatting, clippy and unit tests in seconds without compiling Servo:

```bash
cargo fmt --all --check
cargo clippy -p vb-theme -p vb-tabs -p vb-storage -p vb-shield -p vb-features --all-targets -- -D warnings
cargo test -p vb-theme -p vb-tabs -p vb-storage -p vb-shield -p vb-features
```

#### Full build & verification

To build and test the full workspace (including `vb-engine` and `vb-app`), install Rust and
Servo's system dependencies for your distribution (see [Servo's guide](https://book.servo.org)),
then run:

```bash
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```

The first full build takes tens of minutes because Servo is compiled from source; subsequent
rebuilds of `vb-*` crates are fast.

## Coding guidelines

- **Rust 2024**, toolchain pinned in `rust-toolchain.toml`.
- **No `unsafe`** code (`unsafe_code = "deny"` at the workspace level).
- **No `unwrap()` / `expect()`** outside tests (except impossible invariants with an
  explanatory `expect("reason")`).
- **Tests:** pure logic must have unit tests; bug fixes should include a regression test;
  UI changes should describe manual test steps in the pull request.
- **No external network** in internal `vbrowser://` pages or tests.
- **Commits:** use [Conventional Commits](https://www.conventionalcommits.org/) in English
  (e.g., `fix(shield): handle trailing dots in site exception host`).

## License

By contributing, you agree that your contributions will be licensed under the
[Mozilla Public License 2.0](LICENSE).
