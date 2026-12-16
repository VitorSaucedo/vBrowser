# 0015: Turning blocking off on one site

- Status: accepted
- Date: 2026-12-16

## Context

Blocking is on by default (pillar 2). When a site breaks because of it, the
only way out was turning blocking off everywhere in the settings, which
throws away the protection on every other site.

## Decision

- **What a site is:** the host of the page in the tab (the top-level page),
  lower case, without a leading `www.` (`vb_storage::Site`). Other subdomains
  are other sites: an exception follows exactly what the user sees in the
  address bar and never spreads further than they chose.
- **What an exception does:** on pages of that site nothing is blocked and
  nothing is hidden, including third-party requests made by those pages,
  since those are what usually break a site. Every other site keeps blocking.
- **Where it is decided:** `ShieldBlocker` checks the page's host against a
  set of sites before asking the filter engine. The check compares the host
  as text, so it allocates nothing per request (RUST-10).
- **Storage:** a `site_exceptions` table (schema version 3). The sites are
  read once at startup; a temporary profile keeps them in memory only.
- **Interface:** on web pages the shield in the address bar is always shown,
  even with nothing blocked, and a click opens a menu with the site and a
  button to turn blocking off or on there; the tab reloads so the change
  shows at once. A slash marks the shield where blocking is off. The
  settings page lists the sites and turns each back on (ADR 0013's API).
  When blocking is off everywhere, the menu says so and offers nothing.
- Clicks and scrolls on a menu over the page are no longer passed to the page
  underneath.

## Consequences

- Memory: one short string per site with an exception.
- A site that loads its content from a different host still needs the
  exception on the page's own host, which is what the menu offers.
- Sites are matched exactly. Wildcards such as `*.example.com` are not
  supported.
