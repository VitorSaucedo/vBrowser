# Security Policy

## Supported versions

While Vbrowser is in the `0.x` experimental phase, security fixes are applied to the latest
release only.

| Version | Supported |
|---|---|
| `0.2.x` | Yes |
| `< 0.2.0` | No |

## Reporting a vulnerability

Please **do not** report security vulnerabilities through public GitHub issues or discussions.

Instead, report them privately using
[GitHub Security Advisories](https://github.com/VitorSaucedo/vBrowser/security/advisories/new).

Include as much detail as possible:

- Vbrowser version and how it was installed (AppImage, Arch package or source build)
- Operating system and architecture
- Steps to reproduce or a minimal proof of concept
- Potential impact

You can expect an acknowledgement within a few days, followed by coordination on a fix and
disclosure timeline.

## Scope: Vbrowser vs. Servo

- **Report to Vbrowser:** issues in profile isolation or `--temporary-profile`, the filter
  list updater (HTTPS / integrity checks), internal `vbrowser://` pages and their
  Content-Security-Policy, single-instance IPC, storage, or Linux packaging.
- **Report to Servo:** vulnerabilities in the underlying web rendering engine (HTML/CSS
  parsing, layout, networking stack, SpiderMonkey JavaScript engine) should be reported
  upstream via [Servo's security policy](https://github.com/servo/servo/security/policy).

## Dependency advisories

CI runs `cargo-deny` weekly against the RustSec advisory database (see `deny.toml` and
`.github/workflows/ci.yml`).
