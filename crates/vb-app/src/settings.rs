//! Turns the stored settings (`vb-storage`) into the engine's and the tabs'
//! own types (ARQ-02: those crates do not know about storage), and applies
//! the changes made on the settings page while the browser runs.

use std::rc::Rc;
use std::time::Duration;

use vb_engine::SearchEngine;
use vb_features::{FeatureId, FeatureRegistry};
use vb_storage::{Blocking, ForceDarkSetting, SearchProvider, Settings, TrackingParamsSetting};
use vb_tabs::SuspensionPolicy;

use crate::filters::Filters;
use crate::pages::SharedChoices;
use crate::settings_api::SettingsStore;
use crate::shield::ShieldBlocker;

/// The settings the settings page changes, and the parts of the browser that
/// follow them without the window's help: the internal pages and the blocker.
#[derive(Debug)]
pub(crate) struct LiveSettings {
    store: Rc<SettingsStore>,
    shield: ShieldBlocker,
    filters: Filters,
    choices: SharedChoices,
}

impl LiveSettings {
    pub(crate) fn new(
        store: Rc<SettingsStore>,
        shield: ShieldBlocker,
        filters: Filters,
        choices: SharedChoices,
    ) -> Self {
        Self {
            store,
            shield,
            filters,
            choices,
        }
    }

    /// The settings in effect.
    pub(crate) fn current(&self) -> Settings {
        self.store.current()
    }

    /// The settings, if the settings page changed them since the last call.
    /// The internal pages and blocking already follow them; the caller applies
    /// the rest.
    pub(crate) fn take_change(&self) -> Option<Settings> {
        let settings = self.store.take_change()?;
        self.choices
            .set(search_engine(settings.search), settings.language);
        self.set_blocking(settings.blocking);
        Some(settings)
    }

    fn set_blocking(&self, blocking: Blocking) {
        match (blocking, self.shield.is_on()) {
            (Blocking::On, false) => match self.filters.start_blocking() {
                Ok(elapsed) => tracing::info!(?elapsed, "filter engine loaded"),
                Err(error) => tracing::error!(%error, "could not turn blocking on"),
            },
            (Blocking::Off, true) => {
                self.shield.set(None);
                tracing::info!("ad and tracker blocking is off");
            }
            (Blocking::On, true) | (Blocking::Off, false) => {}
        }
    }
}

/// The search engine for address field text that is not an address.
pub(crate) fn search_engine(provider: SearchProvider) -> SearchEngine {
    match provider {
        SearchProvider::Google => SearchEngine::Google,
        SearchProvider::DuckDuckGo => SearchEngine::DuckDuckGo,
        SearchProvider::Startpage => SearchEngine::Startpage,
        SearchProvider::Brave => SearchEngine::Brave,
        SearchProvider::Qwant => SearchEngine::Qwant,
    }
}

/// When idle tabs are suspended.
pub(crate) fn suspension_policy(settings: &Settings) -> SuspensionPolicy {
    SuspensionPolicy {
        idle_after: Duration::from_secs(u64::from(settings.suspend_after.get()) * 60),
        max_live: usize::from(settings.max_live_tabs.get()),
    }
}

/// Built-in features enabled by `settings`.
pub(crate) fn features(settings: &Settings) -> FeatureRegistry {
    let mut registry = FeatureRegistry::new();
    registry.set_enabled(
        FeatureId::TrackingParams,
        settings.tracking_params == TrackingParamsSetting::On,
    );
    registry.set_enabled(
        FeatureId::ForceDark,
        settings.force_dark == ForceDarkSetting::On,
    );
    registry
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
        let default_features = features(&defaults);
        assert!(default_features.is_enabled(FeatureId::TrackingParams));
        assert!(!default_features.is_enabled(FeatureId::ForceDark));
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
            tracking_params: TrackingParamsSetting::Off,
            force_dark: ForceDarkSetting::On,
            ..Settings::default()
        };
        let policy = suspension_policy(&settings);
        assert_eq!(policy.idle_after, Duration::from_secs(90 * 60));
        assert_eq!(policy.max_live, 2);
        let mapped = features(&settings);
        assert!(!mapped.is_enabled(FeatureId::TrackingParams));
        assert!(mapped.is_enabled(FeatureId::ForceDark));
    }
}
