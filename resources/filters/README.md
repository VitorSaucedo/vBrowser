# Filter lists

Compiled into the binary by `crates/vb-shield/build.rs`, which parses the
network and element hiding rules into a ready blocking engine and records each
list's version and rule count. The lists themselves are not modified. Changing
a file here rebuilds the engine on the next build.

These are the copies a new profile starts with. While the browser runs, newer
versions are downloaded from the same addresses into the profile (ADR 0016).

| File | List | Source | Version | SHA-256 |
|---|---|---|---|---|
| `easylist.txt` | EasyList (ads) | https://easylist.to/easylist/easylist.txt | 202612161819 | `e3ffb01928e9b1b32168a9b73d7e296d859507a7a74c0d730c321e9e1c4810ea` |
| `easyprivacy.txt` | EasyPrivacy (trackers) | https://easylist.to/easylist/easyprivacy.txt | 202612161819 | `d5f18c89b39171fa7e5abca7f8f6849bc5474f6b696c19a29366494cf90db2b5` |
| `easylistportuguese.txt` | EasyList Portuguese (ads on Portuguese-language sites) | https://easylist-downloads.adblockplus.org/easylistportuguese.txt | 202612161812 | `d053f00de6b48d13cbf017c846fd7a6c3cab9f3111a62ceef8e98fe8c093b343` |

Downloaded over HTTPS on 2026-12-16.

## License

All three lists are by The EasyList authors (https://easylist.to/) and are dual
licensed under GPL-3.0-or-later and CC BY-SA 3.0 or later, as stated in each
file's header (https://easylist.to/pages/licence.html).

## Updating

Refresh the bundled copies before a release, so new profiles start current:
download the files again over HTTPS, check that each starts with its
`[Adblock Plus …]` header and its `! Title:`, and update the version and
SHA-256 above (`sha256sum resources/filters/*.txt`). `build.rs` refuses a file
whose header is not the expected list's.

The addresses above are also in `vb_shield::FilterList::url`, which the
browser downloads from; change both together.
