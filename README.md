<p align="center">
  <img src="packaging/linux/vbrowser.svg" width="88" alt="Vbrowser's symbol: a white V in an orange circle">
</p>

<h1 align="center">Vbrowser</h1>

<p align="center">
  A light, private browser made for simple computers.<br>
  Built on <a href="https://servo.org">Servo</a>, the independent web engine written in Rust.
</p>

<p align="center">
  <b>English</b> · <a href="README.pt-BR.md">Português (Brasil)</a>
</p>

<p align="center">
  <a href="https://github.com/VitorSaucedo/vBrowser/actions/workflows/ci.yml"><img src="https://github.com/VitorSaucedo/vBrowser/actions/workflows/ci.yml/badge.svg" alt="CI status"></a>
  <a href="https://github.com/VitorSaucedo/vBrowser/releases/latest"><img src="https://img.shields.io/github/v/release/VitorSaucedo/vBrowser?color=E2572B" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MPL--2.0-6B6158" alt="License: MPL-2.0"></a>
  <a href="https://servo.org"><img src="https://img.shields.io/badge/engine-Servo%200.9.0-24201C" alt="Engine: Servo 0.9.0"></a>
  <a href="#platforms"><img src="https://img.shields.io/badge/platform-Linux%20x86__64-24201C" alt="Platform: Linux x86_64"></a>
  <a href="https://github.com/VitorSaucedo/vBrowser/discussions"><img src="https://img.shields.io/github/discussions/VitorSaucedo/vBrowser?color=C64A20" alt="GitHub Discussions"></a>
</p>

<p align="center">
  <a href="https://github.com/VitorSaucedo/vBrowser/releases/latest"><b>Download latest release</b></a> ·
  <a href="#what-it-already-does">Features</a> ·
  <a href="#limitations">Limitations</a> ·
  <a href="#architecture">Architecture</a> ·
  <a href="#roadmap">Roadmap</a> ·
  <a href="https://github.com/VitorSaucedo/vBrowser/discussions">Discussions</a>
</p>

<p align="center">
  <img src="docs/images/page.png" alt="Vbrowser showing Servo's website, with two tabs in the bar and the shield reporting 2 blocked items">
</p>

> **Experimental project.** Vbrowser is a personal project at an early stage. It is already
> good for reading, searching and browsing much of the web, but it does **not replace**
> Firefox, Chrome or Edge yet. Read [Limitations](#limitations) before installing it.

## At a glance

| Pillar | What Vbrowser does |
|---|---|
| **Lightness** | Idle tab suspension (automatic & on demand), active tab cap, and built-in blocking that cut memory use by more than half on 8 ad-heavy news tabs (~2 GB vs. ~4.5 GB, reproducible with [`scripts/compare-memory.sh`](scripts/compare-memory.sh)). |
| **Privacy** | EasyList + EasyPrivacy + EasyList Portuguese enabled out of the box, tracking parameter cleaner (`utm_*`, `fbclid`, `gclid`), private windows, zero telemetry, local-only suggestions. |
| **Simplicity** | Single compact bar combining tabs and address, small set of toggleable built-in features with stated memory cost, no extensions, no account. |
| **Independence** | Powered by **Servo 0.9.0** in Rust (`winit` + `egui` UI) — not Chromium, not Gecko. |

## What it is

Vbrowser is a desktop browser designed for three things, in this order:

1. **Being light.** It has to run well on a PC with 4 GB of memory and a dual-core
   processor, the kind of machine where common browsers get slow.
2. **Respecting your privacy.** Ads and trackers are blocked from the start. There is no
   telemetry and no account to create, and nothing you do is sent to the project.
3. **Being simple.** What you need is built in and can be turned on or off. There are no
   extensions and no extension store to manage.

Underneath, it uses **Servo**, an independent web engine: it is neither Chromium (used by
Chrome, Edge, Brave and Opera) nor Gecko (used by Firefox). Servo is an open project hosted
by Linux Foundation Europe.

## Who it is for

- People with an **older or modest computer** who want to browse without choking it.
- People who want **privacy by default**, without installing and configuring blockers.
- People who prefer a **small, direct** tool, with few options, all of them clear.
- People who are **curious about Servo** and want to follow a browser built with it.

It is **not yet for** anyone who depends on video and music in the browser (YouTube, Netflix,
Spotify), on downloads or on very complex sites. See the [limitations](#limitations).

## Philosophy

- **Less is more.** Every new feature has to justify what it costs in memory. When in doubt,
  it starts turned off.
- **Your data stays on your computer.** History, bookmarks and settings are kept only on your
  machine. Address bar suggestions come from your own history and bookmarks: what you type
  goes to no server before you open the page.
- **The only connection the browser makes on its own** is to download updated blocking lists
  straight from their authors (easylist.to). It sends none of your data and can be turned off.
- **Honesty about what does not work.** When the engine cannot do something yet, Vbrowser
  says so instead of hiding it behind workarounds.
- **In your language.** The interface is in English, with Brazilian Portuguese one click away
  in the settings.

## What it already does

<p align="center">
  <img src="docs/images/new-tab-themes.png" alt="Vbrowser's new tab page in the light and dark themes, side by side">
</p>

### Privacy and blocking

- **Ads and trackers blocked** from the first launch, with the EasyList, EasyPrivacy and
  EasyList Portuguese lists.
- **A shield in the address bar** shows how many items were blocked on the page. One click
  turns blocking off for that site only, if something stops working.
- **Lists always up to date:** they update themselves every few days, over a secure
  connection and with verification, before replacing the ones in use.
- **Pop-up windows blocked,** unless you have just clicked on the page or have allowed the
  site.
- **Tracking parameter cleaner:** strips `utm_*`, `fbclid`, `gclid` and similar campaign
  parameters from addresses before opening them (toggleable in settings).
- **Insecure HTTP indicator:** shows a warning icon in the address bar on unencrypted remote
  `http://` pages.
- **History under your control:** visits older than 90 days are deleted automatically, and
  the history can be turned off or cleared at once.
- **Private windows & temporary profiles:** press `Ctrl+Shift+N` (or use `--temporary-profile`)
  to open an isolated window that keeps nothing.

### Lightness

- **Idle tabs sleep — automatically or on demand.** A tab unused for 20 minutes is suspended
  and frees its memory, and you can also suspend any tab or all other tabs from its menu. It
  comes back when clicked. There is also a limit on tabs active at the same time (6 by
  default). Both values can be changed.
- **One browser process per profile.** Clicking links in other apps opens a new tab in the
  running window instead of launching a second Servo instance.
- **Blocking saves memory too.** On news sites full of ads, eight open tabs used less than
  half the memory with blocking on (about 2 GB instead of 4.5 GB, as measured by the
  project).
- **No extra processes.** There are no extensions, no sync and no services running in the
  background.

### Everyday browsing

<p align="center">
  <img src="docs/images/find-in-page.png" alt="Find in page open in the top right corner, showing match 2 of 5 for the word server on a Wikipedia page">
</p>

- **A single, compact bar:** tabs, address and a quick "V" main menu on the same line,
  leaving more room for the page.
- **Find in page** (Ctrl+F), which ignores accents and case: "cafe" finds "Café".
- **Bookmarks** with the star in the bar or Ctrl+D, a page to organize them, and HTML
  import/export.
- **Accent-insensitive search & suggestions** in history, bookmarks and the address bar.
- **Light theme, dark theme, or the same as the system.** In the dark theme, sites that have
  a dark version use it too, with an optional forced dark mode for light-only sites in
  settings.
- **Zoom per site:** the zoom you choose for a site is remembered.
- **Tabs:** pin important tabs as compact icon chips, suspend tabs on demand, reopen the
  last one closed (Ctrl+Shift+T), drag to reorder, open links in the background with the
  middle button, and go back to the tabs from last time, if you want.
- **Search with Google, DuckDuckGo, Startpage, Brave Search or Qwant,** as you choose.
- **English or Brazilian Portuguese,** switched in the settings without restarting.

<p align="center">
  <img src="docs/images/settings.png" width="720" alt="Vbrowser's settings page, with the Language, Search and Appearance sections">
</p>

### Shortcuts

| Shortcut | Action |
|---|---|
| Ctrl+T / Ctrl+W | New tab / close tab |
| Ctrl+Shift+N | New private window |
| Ctrl+Shift+T | Reopen the last closed tab |
| Ctrl+Tab / Ctrl+Shift+Tab | Next tab / previous tab |
| Ctrl+1 … Ctrl+8, Ctrl+9 | Go to a tab by number / to the last one |
| Ctrl+L, Alt+D, F6 | Go to the address bar |
| Ctrl+F, F3 or Ctrl+G / Shift+F3 or Ctrl+Shift+G | Find in page / next match / previous match |
| Ctrl+D | Add to or remove from bookmarks |
| Ctrl+Shift+O / Ctrl+H | Bookmarks / history |
| Ctrl+, | Settings |
| F5 or Ctrl+R / Esc | Reload / stop loading |
| Alt+← / Alt+→ | Back / forward |
| Ctrl+= / Ctrl+- / Ctrl+0 | Zoom in / zoom out / reset zoom |
| F11 | Full screen |

## Limitations

Vbrowser depends on Servo, and Servo is still under development. Much of what the big
browsers do does not exist in it yet, and Vbrowser does not try to hide that.

### Does not work yet

- **Video and audio.** No video or sound plays for now: not YouTube, not Netflix, not
  Spotify, not players embedded in other sites. Media in Servo depends on GStreamer, which
  Vbrowser leaves out for now. Even with it, YouTube would need features that Servo does not
  implement yet, so the decision was to wait for the engine to move forward.
- **Protected content (DRM),** such as paid streaming services. It is not planned.
- **Downloads.** Clicking a link to a file (a `.zip`, an installer) does nothing visible. For
  now, copy the link and download it with another program.
- **3D graphics (WebGL),** used by some maps, games and online editors. This feature was
  turned off on purpose, to save memory.
- **Camera, microphone, location and notifications.** Sites that ask for these permissions
  get a "no".
- **Passwords.** The browser neither keeps nor fills in passwords.
- **Extensions and sync between computers.** Left out on purpose.

### May fail

- **Complex sites** (social networks, large stores, banks, online office tools) may load
  halfway, look broken or not load at all. Sites for reading, such as encyclopedias, blogs,
  documentation and news, usually work well.
- **Icons** on some sites appear as squares.
- **The engine's error pages** (no connection, address not found) are always in English, even
  with the interface in Portuguese.
- **The language setting does not reach sites.** The engine tells them your system's
  language, whatever language Vbrowser's interface is in.

### Depending on Servo

Vbrowser uses a fixed version of Servo (today, 0.9.0) and updates it only with care, one
version at a time, testing everything. This means that:

- **many improvements arrive when Servo moves forward,** not when Vbrowser wants them. Video,
  downloads and compatibility with more sites are examples;
- with each new Servo version, Vbrowser reviews what it can gain, and the list above tends to
  shrink over time;
- if a site does not work, the reason is almost always in the engine. It is worth reporting
  to [Servo](https://github.com/servo/servo/issues) itself.

## Platforms

- **Linux:** where Vbrowser is developed (Arch Linux). The AppImage was tested on Arch,
  Ubuntu 22.04 and Debian 12, and should run on any distribution with glibc 2.35 or newer:
  Linux Mint 21 or newer, Ubuntu 22.04 or newer, Debian 12 or newer, Fedora.
- **Windows:** planned, but not tested yet.
- **macOS:** optional. Android and iOS are out of scope.

## Installing

Download the latest Linux packages from the
[latest release](https://github.com/VitorSaucedo/vBrowser/releases/latest)
(all releases include a `SHA256SUMS` file):

**Any Linux distribution (AppImage).** Download `Vbrowser-0.2.1-x86_64.AppImage`, make it
executable and open it:

```bash
chmod +x Vbrowser-0.2.1-x86_64.AppImage
./Vbrowser-0.2.1-x86_64.AppImage
```

To have it in the applications menu, use an AppImage manager, such as Gear Lever.

**Arch Linux and derivatives.** Download `vbrowser-0.2.1-1-x86_64.pkg.tar.zst` and install
it with:

```bash
sudo pacman -U vbrowser-0.2.1-1-x86_64.pkg.tar.zst
```

Vbrowser appears in the applications menu. You can also build the package from source, with
the `PKGBUILD` in `packaging/arch/`.

## Architecture

Vbrowser is organized as a small Cargo workspace with strict one-way dependencies. Only
`vb-engine` imports `servo`, keeping the rest of the browser insulated from engine API
changes and testable in seconds:

```text
vb-app (winit + egui desktop shell)
 ├─ vb-engine    the ONLY crate that depends on `servo`
 ├─ vb-shield    ad/tracker blocking (adblock-rust), filter list updates
 ├─ vb-tabs      tab model, idle suspension policy, active tab cap
 ├─ vb-features  toggleable built-in features with stated memory cost
 └─ shared base: vb-storage (SQLite history, bookmarks, settings) · vb-theme (design tokens)
```

- **Architecture Decision Records:** 30 short ADRs explaining the trade-offs behind each
  subsystem live in [`docs/adr/`](docs/adr/).
- **Fast tests without compiling Servo:**
  ```bash
  cargo test -p vb-theme -p vb-tabs -p vb-storage -p vb-shield -p vb-features
  ```
- **Reproducible memory benchmarks:** [`scripts/compare-memory.sh`](scripts/compare-memory.sh)
  measures settled RSS/PSS across two git refs in alternating runs.

### Building from source

For those who want to work on the code:

1. Install [Rust](https://rustup.rs) and Servo's system dependencies for your distribution
   (see [Servo's guide](https://book.servo.org)).
2. Download this repository and, inside it, run:

   ```bash
   cargo run --release -p vb-app
   ```

The first build takes long (tens of minutes) and several GB, because all of Servo is compiled
along with it. The next ones are quick. The AppImage is built with
`packaging/appimage/build.sh`, which uses podman.

The interface texts are in `resources/i18n/`, one file per language.

## Roadmap

Vbrowser evolves carefully, keeping memory usage low and reviewing what each new Servo
release unlocks:

- **Engine upgrades:** track newer Servo versions on dedicated branches, verifying every
  feature and memory benchmark before upgrading.
- **File downloads:** enable browser downloads once exposed cleanly by the pinned Servo
  version (see [ADR 0025](docs/adr/0025-downloads.md)).
- **Windows support:** test, package and publish Windows builds alongside Linux.
- **Memory & polish:** keep shrinking idle and multi-tab memory usage, and expand opt-in
  built-in features in `vb-features`.

## Contributing & community

- Have a question, idea, or website test result? Join
  [GitHub Discussions](https://github.com/VitorSaucedo/vBrowser/discussions).
- Found a bug or want to send a patch or translation? Read [CONTRIBUTING.md](CONTRIBUTING.md).
- Found a security issue? Please report it privately — see [SECURITY.md](SECURITY.md).

## License

Vbrowser is free software, distributed under the [Mozilla Public License 2.0](LICENSE), the
same as Servo's. You may use, study, modify and redistribute the code. Anyone distributing
modified versions of Vbrowser's files must keep those files open, under the same license.

Vbrowser includes third-party material, each with its own license:

- the EasyList, EasyPrivacy and EasyList Portuguese blocking lists (GPL-3.0 or CC BY-SA 3.0);
- the Inter and Space Grotesk fonts (SIL Open Font License, in `resources/fonts/`);
- the Servo engine (MPL-2.0).
