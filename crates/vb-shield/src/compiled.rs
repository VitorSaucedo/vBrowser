//! Filter engines as bytes: built from list texts on any thread, stored on
//! disk, and loaded into a [`Shield`] on the UI thread.

use std::fmt;
use std::time::Duration;

use adblock::Engine;

use crate::header::{FilterList, ListVersion};
use crate::update::ListFacts;
use crate::{Shield, ShieldError, rules};

/// The engine for the bundled lists, built and serialized by `build.rs`.
/// See `resources/filters/README.md` for the lists' source and license.
const BUNDLED_ENGINE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/bundled.dat"));

/// What `build.rs` read from a bundled list's header.
struct BundledList {
    version: u64,
    rules: u32,
    expires_secs: u64,
}

/// The bundled lists, in [`FilterList::ALL`] order.
const BUNDLED_LISTS: [BundledList; 3] = include!(concat!(env!("OUT_DIR"), "/bundled_lists.rs"));

/// The version and size of the copy of `list` bundled in the binary.
pub fn bundled_facts(list: FilterList) -> ListFacts {
    let bundled = bundled(list);
    ListFacts {
        // `build.rs` only writes versions `ListVersion` accepted.
        version: ListVersion::new(bundled.version).expect("build.rs checked the version"),
        rules: bundled.rules,
    }
}

/// How long the copy of `list` bundled in the binary stays current.
pub fn bundled_expires(list: FilterList) -> Duration {
    Duration::from_secs(bundled(list).expires_secs)
}

fn bundled(list: FilterList) -> &'static BundledList {
    match list {
        FilterList::Ads => &BUNDLED_LISTS[0],
        FilterList::Trackers => &BUNDLED_LISTS[1],
        FilterList::PortugueseAds => &BUNDLED_LISTS[2],
    }
}

/// A filter engine built from filter lists, as bytes: unlike a [`Shield`],
/// it can be built on another thread, sent and stored.
#[derive(Clone, PartialEq, Eq)]
pub struct CompiledEngine(Vec<u8>);

impl CompiledEngine {
    /// Builds an engine with the network and element hiding rules of
    /// `lists`, one text per [`FilterList::ALL`] entry, in that order.
    /// Parsing EasyList and friends takes a fraction of a second in a
    /// release build: run it off the UI thread.
    pub fn compile(lists: &[&str]) -> Self {
        Self(Engine::new_with_filter_set(rules::filter_set(lists)).serialize())
    }

    /// An engine stored earlier with [`CompiledEngine::as_bytes`]. It is
    /// checked when loaded ([`Shield::load`]).
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// The engine as bytes, to store.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

impl fmt::Debug for CompiledEngine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("CompiledEngine")
            .field(&format_args!("{} bytes", self.0.len()))
            .finish()
    }
}

impl Shield {
    /// A shield with the bundled lists (see `resources/filters/`), loaded from the
    /// engine `build.rs` prepared, so no list is parsed at startup.
    pub fn bundled() -> Result<Self, ShieldError> {
        Self::deserialize(BUNDLED_ENGINE).map_err(ShieldError::BundledEngine)
    }

    /// A shield with an engine compiled from downloaded lists. Truncated or
    /// corrupt bytes, and bytes from an incompatible `adblock` version, are
    /// refused: compile the lists again then.
    ///
    /// `adblock` trusts bytes it wrote itself (same crate version, matching
    /// checksum) without verifying their structure; a file rewritten on
    /// purpose by someone who can already write the user's profile is
    /// outside what this protects against.
    pub fn load(engine: &CompiledEngine) -> Result<Self, ShieldError> {
        Self::deserialize(&engine.0).map_err(ShieldError::CompiledEngine)
    }

    fn deserialize(bytes: &[u8]) -> Result<Self, String> {
        let mut engine = Engine::default();
        engine
            .deserialize(bytes)
            .map_err(|error| format!("{error:?}"))?;
        Ok(Self { engine })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Decision, ResourceKind};

    const PAGE: &str = "https://news.example/";

    #[test]
    fn a_compiled_engine_loads_into_a_shield() {
        let engine = CompiledEngine::compile(&["||ads.example^", "||tracker.example^", ""]);
        let stored = CompiledEngine::from_bytes(engine.as_bytes().to_vec());
        let shield = Shield::load(&stored).unwrap();
        for url in ["https://ads.example/a.js", "https://tracker.example/p"] {
            assert_eq!(
                shield.check(url, PAGE, ResourceKind::Script),
                Decision::Block
            );
        }
        assert!(format!("{engine:?}").contains("bytes"));
    }

    #[test]
    fn damaged_engines_are_refused() {
        let engine = CompiledEngine::compile(&["||ads.example^"]);
        let mut bytes = engine.as_bytes().to_vec();
        let last = bytes.len() - 1;
        bytes[last] ^= 0xff;
        let damaged = CompiledEngine::from_bytes(bytes);
        assert!(matches!(
            Shield::load(&damaged),
            Err(ShieldError::CompiledEngine(_))
        ));
        let cut = CompiledEngine::from_bytes(engine.as_bytes()[..10].to_vec());
        assert!(Shield::load(&cut).is_err());
        assert!(Shield::load(&CompiledEngine::from_bytes(Vec::new())).is_err());
    }

    #[test]
    fn bundled_lists_are_described() {
        for list in FilterList::ALL {
            let facts = bundled_facts(list);
            assert!(facts.version.get() >= 202612150000, "{list:?}");
            assert!(facts.rules > 1000, "{list:?}");
            let expires = bundled_expires(list);
            assert!(expires >= Duration::from_secs(24 * 3600), "{list:?}");
        }
        assert!(
            bundled_facts(FilterList::Ads).rules > bundled_facts(FilterList::PortugueseAds).rules
        );
    }
}
