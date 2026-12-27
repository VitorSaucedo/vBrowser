# Changelog

**English** · [Português (Brasil)](CHANGELOG.pt-BR.md)

Every relevant change to Vbrowser is recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/). While the project is experimental, versions stay
at `0.x.y`.

## [0.2.1] - 2026-12-26

### Security

- Updated `serde_json` (`1.0.154` → `1.0.157`) in `Cargo.lock` to address `RUSTSEC-2026-0649`,
  `RUSTSEC-2026-0650` and `RUSTSEC-2026-0659`.

### Fixed

- Fixed `cargo-deny` CI policy in `deny.toml` (`allow-wildcard-paths = true` for internal
  workspace path crates, removed unused `libfuzzer-sys` exception, and documented the two
  transitive `servo 0.9.0` advisories that cannot be upgraded until a Servo update).

## [0.2.0] - 2026-12-26

### Added

- **Main menu on the brand "V" button:** quick access to new tab, new private window,
  bookmarks, history, find in page, full screen, settings and the version number.
- **Private window from the interface:** `Ctrl+Shift+N` or the main menu opens an isolated
  `--temporary-profile` window that keeps nothing on disk.
- **Pinned tabs:** pin or unpin tabs from the tab menu; pinned tabs sit on the left as
  compact icon-only chips, stay protected from "Close other tabs" and "Close tabs to the
  right", and come back pinned when session restore is enabled.
- **Manual tab suspension:** suspend a tab or all other tabs on demand from the tab context
  menu, with a subtle visual indicator and tooltip on suspended tabs.
- **Built-in features (`vb-features`):** toggleable features in `vbrowser://settings` with
  stated memory costs (ADR 0030):
  - **Tracking parameter cleaner** (on by default, 0 KB): strips `utm_*`, `fbclid`, `gclid`
    and similar marketing parameters from web addresses before navigating.
  - **Forced dark mode on light sites** (off by default, ~16 KB): inverts light-only web
    pages when the browser is in dark mode while leaving pages that declare `color-scheme:
    dark` and media elements natural.
- **More privacy-friendly search engines:** Startpage, Brave Search and Qwant alongside
  Google and DuckDuckGo.
- **Bookmarks import and export:** import and export standard Netscape HTML bookmark files
  from `vbrowser://bookmarks` using native file dialogs.
- **Accent-insensitive search in history, bookmarks and address bar suggestions:** typing
  "cafe" or "programacao" now matches "Café" and "Programação".
- **Single-instance profile protection (ADR 0028):** clicking a link in another application
  forwards it as a new tab to the already running window instead of starting a second Servo
  process on the same profile.
- **CLI options:** `--help`, `--version` and `--profile <DIR>` to choose a custom profile
  directory.
- **Insecure connection indicator:** a warning icon in the address bar on remote unencrypted
  `http://` pages.
- **Extra shortcuts:** `Alt+D` and `F6` to focus the address bar; `Ctrl+G` and
  `Ctrl+Shift+G` for next/previous find match.

### Changed

- **Filter list updater follows HTTPS redirects:** up to 3 HTTPS-only redirects are followed
  when checking for list updates, while downgrades to plain HTTP are refused.
- **`scripts/compare-memory.sh`** now builds and runs in `--release` mode by default.
- Added GitHub Actions CI for pure-crate checks and a `deny.toml` policy for `cargo-deny`.

### Performance

- **Dropped Servo's unused `devtools` feature (ADR 0029):** smaller compile surface and no
  unused devtools hooks in Servo's net, script and constellation threads.
- **Faster history & session storage:** added a composite `(url, visited_at)` SQLite index
  and deduplicated session writes so typing and non-tab UI actions no longer trigger
  redundant disk writes.

### Security

- **Content-Security-Policy on internal `vbrowser://` pages:** locks internal HTML pages to
  bundled `vbrowser:` scripts, styles, fonts and API endpoints with no inline scripts or
  external network access.

## [0.1.2] - 2026-12-20

### Security

- **`--temporary-profile` no longer leaves data behind.** In 0.1.0 and 0.1.1, data that sites
  keep in IndexedDB stayed in a `bottles/` directory wherever the browser was started, and the
  page cache could stay in `/tmp/cache.sqlite3`. If you used this option, delete both. The
  normal profile was not affected.

## [0.1.1] - 2026-12-20

### Added

- **Interface in English,** with a language choice (English or Brazilian Portuguese) in
  `vbrowser://settings` that applies without restarting.

### Changed

- **English is now the default language.** Those who already used Vbrowser see it in English
  after updating: to go back to Portuguese, open the settings (Ctrl+,) and choose
  "Português (Brasil)" under "Language / Idioma".
- The README and this changelog are in English, with versions in Brazilian Portuguese.

## [0.1.0] - 2026-12-17

First public version, built on Servo 0.9.0.

### Added

- **Ad and tracker blocking** on by default, with the EasyList, EasyPrivacy and EasyList
  Portuguese lists. The lists update themselves and are verified before being used.
- **A shield in the address bar:** shows how many items were blocked and turns blocking off
  for the current site only.
- **Pop-up window blocking,** with permission per site.
- **Tabs:** idle tabs suspended to free memory, a limit on active tabs, reopening the last
  closed tab, reordering with the mouse, opening links in the background, a tab menu and
  restoring the tabs from last time (off by default).
- **A single bar** with tabs and address on the same line, and suggestions that come only
  from history and bookmarks.
- **Bookmarks** (Ctrl+D) and a bookmarks page.
- **History** with search, which deletes visits older than 90 days by itself and can be
  turned off.
- **Find in page** (Ctrl+F), which ignores accents and case.
- **Light and dark themes, or the same as the system.**
- **Zoom per site,** full screen and keyboard shortcuts.
- **Settings** at `vbrowser://settings`: search engine (Google or DuckDuckGo), theme,
  blocking, tabs, history and blocking lists.
- **Password prompt** for sites that use HTTP authentication, without keeping what is typed.
- **Temporary profile** with `--temporary-profile`.
- **Linux packages:** an AppImage and an Arch package, with an applications menu entry.

### Known limitations

Video and audio do not play, downloads do not work and complex sites may fail. The full list
is in the README's [Limitations](README.md#limitations) section.

[0.2.1]: https://github.com/VitorSaucedo/vBrowser/compare/d5bb121...v0.2.1
[0.2.0]: https://github.com/VitorSaucedo/vBrowser/compare/v0.1.2...d5bb121
[0.1.2]: https://github.com/VitorSaucedo/vBrowser/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/VitorSaucedo/vBrowser/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/VitorSaucedo/vBrowser/releases/tag/v0.1.0
