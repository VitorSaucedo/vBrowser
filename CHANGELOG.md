# Changelog

**English** · [Português (Brasil)](CHANGELOG.pt-BR.md)

Every relevant change to Vbrowser is recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/). While the project is experimental, versions stay
at `0.x.y`.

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

[0.1.2]: https://github.com/VitorSaucedo/vBrowser/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/VitorSaucedo/vBrowser/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/VitorSaucedo/vBrowser/releases/tag/v0.1.0
