# Filter lists

Compiled into the binary by `crates/vb-shield/build.rs`, which parses the
network and element hiding rules into a ready blocking engine. The lists themselves are not
modified. Changing a file here rebuilds the engine on the next build.

| File | List | Source | Version | SHA-256 |
|---|---|---|---|---|
| `easylist.txt` | EasyList (ads) | https://easylist.to/easylist/easylist.txt | 202612151557 | `75cb6a1c21cc06d7cf7a6350bd134c1972371fa1772c676113cbee91bf3f8c49` |
| `easyprivacy.txt` | EasyPrivacy (trackers) | https://easylist.to/easylist/easyprivacy.txt | 202612151557 | `d84acfc117b4e6aec03fba4e0b1916ec358dbaccaad1a877e8ec301e6c81138a` |
| `easylistportuguese.txt` | EasyList Portuguese (ads on Portuguese-language sites) | https://easylist-downloads.adblockplus.org/easylistportuguese.txt | 202612151742 | `7330ae38f8f4778ea568a499b5a79070eeeb4b70c3446f7c17d3bf059397b1b2` |

Downloaded over HTTPS on 2026-12-15.

## License

All three lists are by The EasyList authors (https://easylist.to/) and are dual
licensed under GPL-3.0-or-later and CC BY-SA 3.0 or later, as stated in each
file's header (https://easylist.to/pages/licence.html).

## Updating

Download the files again over HTTPS, check that each starts with its
`[Adblock Plus …]` header, and update the version and SHA-256 above
(`sha256sum resources/filters/*.txt`). Automatic, verified updates (SEG-04)
are not implemented yet.
