//! Turns the stored settings (`vb-storage`) into the engine's and the tabs'
//! own types (ARQ-02: those crates do not know about storage).

use std::time::Duration;

use vb_engine::SearchEngine;
use vb_storage::{SearchProvider, Settings};
use vb_tabs::SuspensionPolicy;

/// The search engine for address field text that is not an address.
pub(crate) fn search_engine(provider: SearchProvider) -> SearchEngine {
    match provider {
        SearchProvider::Google => SearchEngine::Google,
        SearchProvider::DuckDuckGo => SearchEngine::DuckDuckGo,
    }
}

/// When idle tabs are suspended.
pub(crate) fn suspension_policy(settings: &Settings) -> SuspensionPolicy {
    SuspensionPolicy {
        idle_after: Duration::from_secs(u64::from(settings.suspend_after.get()) * 60),
        max_live: usize::from(settings.max_live_tabs.get()),
    }
}

#[cfg(test)]
mod tests {
    use vb_storage::{IdleMinutes, LiveTabs};

    use super::*;

    #[test]
    fn default_settings_keep_the_previous_behavior() {
        let defaults = Settings::default();
        assert_eq!(search_engine(defaults.search), SearchEngine::Google);
        assert_eq!(suspension_policy(&defaults), SuspensionPolicy::DEFAULT);
    }

    #[test]
    fn settings_map_to_engine_and_tab_types() {
        assert_eq!(
            search_engine(SearchProvider::DuckDuckGo),
            SearchEngine::DuckDuckGo
        );
        let settings = Settings {
            suspend_after: IdleMinutes::new(90).unwrap(),
            max_live_tabs: LiveTabs::new(2).unwrap(),
            ..Settings::default()
        };
        let policy = suspension_policy(&settings);
        assert_eq!(policy.idle_after, Duration::from_secs(90 * 60));
        assert_eq!(policy.max_live, 2);
    }
}
