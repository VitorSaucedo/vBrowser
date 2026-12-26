//! The user's settings, as typed values, and their text form on disk.
//!
//! Every setting has a default, so a missing, unknown or invalid stored value
//! never stops the browser: it falls back to the default and is reported.

mod values;

pub use self::values::{
    AddressSuggestions, Appearance, Blocking, FilterUpdates, ForceDarkSetting, HistoryRecording,
    IdleMinutes, Language, LiveTabs, SearchProvider, Startup, TrackingParamsSetting,
};
use self::values::{
    parse_appearance, parse_blocking, parse_filter_updates, parse_force_dark, parse_history,
    parse_language, parse_search, parse_startup, parse_suggestions, parse_tracking_params,
};

/// Everything the user can set.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Settings {
    /// Search for address field text.
    pub search: SearchProvider,
    /// Ad and tracker blocking.
    pub blocking: Blocking,
    /// When idle tabs are suspended.
    pub suspend_after: IdleMinutes,
    /// How many tabs stay live.
    pub max_live_tabs: LiveTabs,
    /// Whether visits are recorded.
    pub history: HistoryRecording,
    /// Whether filter lists are updated by download.
    pub filter_updates: FilterUpdates,
    /// Light or dark look.
    pub appearance: Appearance,
    /// What shows when the browser starts.
    pub startup: Startup,
    /// Whether the address field suggests pages while typing.
    pub suggestions: AddressSuggestions,
    /// The language of the interface.
    pub language: Language,
    /// Whether known tracking query parameters are removed from URLs.
    pub tracking_params: TrackingParamsSetting,
    /// Whether light-only sites get forced dark mode in dark theme.
    pub force_dark: ForceDarkSetting,
}

/// Storage keys. Renaming one loses the stored value: add a new key instead.
const SEARCH: &str = "search";
const BLOCKING: &str = "blocking";
const SUSPEND_AFTER: &str = "suspend_after_minutes";
const MAX_LIVE_TABS: &str = "max_live_tabs";
const HISTORY: &str = "history";
const FILTER_UPDATES: &str = "filter_updates";
const APPEARANCE: &str = "appearance";
const STARTUP: &str = "startup";
const SUGGESTIONS: &str = "suggestions";
const LANGUAGE: &str = "language";
const TRACKING_PARAMS: &str = "tracking_params";
const FORCE_DARK: &str = "force_dark";

/// Why [`Settings::set`] refused a change.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SettingError {
    /// No setting has this key.
    #[error("unknown setting")]
    UnknownKey,
    /// The value is not one this setting accepts.
    #[error("invalid value for this setting")]
    InvalidValue,
}

impl Settings {
    /// The settings as `(key, value)` text pairs, as stored and as
    /// [`Settings::set`] accepts them.
    ///
    /// ```
    /// use vb_storage::Settings;
    /// let pairs = Settings::default().to_pairs();
    /// assert_eq!(pairs[0], ("search", "google".to_owned()));
    /// ```
    pub fn to_pairs(self) -> [(&'static str, String); 12] {
        let search = match self.search {
            SearchProvider::Google => "google",
            SearchProvider::DuckDuckGo => "duckduckgo",
            SearchProvider::Startpage => "startpage",
            SearchProvider::Brave => "brave",
            SearchProvider::Qwant => "qwant",
        };
        let blocking = match self.blocking {
            Blocking::On => "on",
            Blocking::Off => "off",
        };
        let history = match self.history {
            HistoryRecording::On => "on",
            HistoryRecording::Off => "off",
        };
        let filter_updates = match self.filter_updates {
            FilterUpdates::On => "on",
            FilterUpdates::Off => "off",
        };
        let appearance = match self.appearance {
            Appearance::System => "system",
            Appearance::Light => "light",
            Appearance::Dark => "dark",
        };
        let startup = match self.startup {
            Startup::NewTab => "new_tab",
            Startup::Restore => "restore",
        };
        let suggestions = match self.suggestions {
            AddressSuggestions::On => "on",
            AddressSuggestions::Off => "off",
        };
        let tracking_params = match self.tracking_params {
            TrackingParamsSetting::On => "on",
            TrackingParamsSetting::Off => "off",
        };
        let force_dark = match self.force_dark {
            ForceDarkSetting::On => "on",
            ForceDarkSetting::Off => "off",
        };
        [
            (SEARCH, search.to_owned()),
            (BLOCKING, blocking.to_owned()),
            (SUSPEND_AFTER, self.suspend_after.get().to_string()),
            (MAX_LIVE_TABS, self.max_live_tabs.get().to_string()),
            (HISTORY, history.to_owned()),
            (FILTER_UPDATES, filter_updates.to_owned()),
            (APPEARANCE, appearance.to_owned()),
            (STARTUP, startup.to_owned()),
            (SUGGESTIONS, suggestions.to_owned()),
            (LANGUAGE, self.language.tag().to_owned()),
            (TRACKING_PARAMS, tracking_params.to_owned()),
            (FORCE_DARK, force_dark.to_owned()),
        ]
    }

    /// Changes the setting `key` to the text `value`. Nothing changes when
    /// either is not valid.
    ///
    /// ```
    /// use vb_storage::{SearchProvider, SettingError, Settings};
    /// let mut settings = Settings::default();
    /// settings.set("search", "duckduckgo").unwrap();
    /// assert_eq!(settings.search, SearchProvider::DuckDuckGo);
    /// assert_eq!(settings.set("search", "altavista"), Err(SettingError::InvalidValue));
    /// ```
    pub fn set(&mut self, key: &str, value: &str) -> Result<(), SettingError> {
        let valid = match key {
            SEARCH => parse_search(value).map(|v| self.search = v),
            BLOCKING => parse_blocking(value).map(|v| self.blocking = v),
            SUSPEND_AFTER => value
                .parse()
                .ok()
                .and_then(IdleMinutes::new)
                .map(|v| self.suspend_after = v),
            MAX_LIVE_TABS => value
                .parse()
                .ok()
                .and_then(LiveTabs::new)
                .map(|v| self.max_live_tabs = v),
            HISTORY => parse_history(value).map(|v| self.history = v),
            FILTER_UPDATES => parse_filter_updates(value).map(|v| self.filter_updates = v),
            APPEARANCE => parse_appearance(value).map(|v| self.appearance = v),
            STARTUP => parse_startup(value).map(|v| self.startup = v),
            SUGGESTIONS => parse_suggestions(value).map(|v| self.suggestions = v),
            LANGUAGE => parse_language(value).map(|v| self.language = v),
            TRACKING_PARAMS => parse_tracking_params(value).map(|v| self.tracking_params = v),
            FORCE_DARK => parse_force_dark(value).map(|v| self.force_dark = v),
            _ => return Err(SettingError::UnknownKey),
        };
        valid.ok_or(SettingError::InvalidValue)
    }

    /// Settings from stored text pairs. Missing keys keep their default;
    /// unknown keys (from a newer version) are ignored; invalid values keep
    /// the default and their key is returned, so the caller can report it.
    pub(crate) fn from_pairs<K, V>(pairs: impl IntoIterator<Item = (K, V)>) -> (Self, Vec<String>)
    where
        K: AsRef<str>,
        V: AsRef<str>,
    {
        let mut settings = Self::default();
        let mut invalid = Vec::new();
        for (key, value) in pairs {
            let key = key.as_ref();
            if settings.set(key, value.as_ref()) == Err(SettingError::InvalidValue) {
                invalid.push(key.to_owned());
            }
        }
        (settings, invalid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn custom() -> Settings {
        Settings {
            search: SearchProvider::DuckDuckGo,
            blocking: Blocking::Off,
            suspend_after: IdleMinutes::new(45).unwrap(),
            max_live_tabs: LiveTabs::new(3).unwrap(),
            history: HistoryRecording::Off,
            filter_updates: FilterUpdates::Off,
            appearance: Appearance::Dark,
            startup: Startup::Restore,
            suggestions: AddressSuggestions::Off,
            language: Language::BrazilianPortuguese,
            tracking_params: TrackingParamsSetting::Off,
            force_dark: ForceDarkSetting::On,
        }
    }

    #[test]
    fn defaults_match_the_project_configuration() {
        let defaults = Settings::default();
        assert_eq!(defaults.search, SearchProvider::Google);
        assert_eq!(defaults.blocking, Blocking::On);
        assert_eq!(defaults.history, HistoryRecording::On);
        assert_eq!(defaults.filter_updates, FilterUpdates::On);
        assert_eq!(defaults.appearance, Appearance::System);
        assert_eq!(defaults.startup, Startup::NewTab);
        assert_eq!(defaults.suggestions, AddressSuggestions::On);
        assert_eq!(defaults.language, Language::English);
        assert_eq!(defaults.tracking_params, TrackingParamsSetting::On);
        assert_eq!(defaults.force_dark, ForceDarkSetting::Off);
        assert_eq!(defaults.suspend_after.get(), 20);
        assert_eq!(defaults.max_live_tabs.get(), 6);
    }

    #[test]
    fn every_setting_round_trips_through_text() {
        let (back, invalid) = Settings::from_pairs(custom().to_pairs());
        assert_eq!(back, custom());
        assert!(invalid.is_empty());
        let (back, _) = Settings::from_pairs(Settings::default().to_pairs());
        assert_eq!(back, Settings::default());
        for provider in [
            SearchProvider::Google,
            SearchProvider::DuckDuckGo,
            SearchProvider::Startpage,
            SearchProvider::Brave,
            SearchProvider::Qwant,
        ] {
            let settings = Settings {
                search: provider,
                ..Settings::default()
            };
            let (back, invalid) = Settings::from_pairs(settings.to_pairs());
            assert_eq!(back.search, provider);
            assert!(invalid.is_empty());
        }
    }

    #[test]
    fn missing_keys_keep_their_defaults() {
        let (settings, invalid) = Settings::from_pairs([("search", "duckduckgo")]);
        assert_eq!(settings.search, SearchProvider::DuckDuckGo);
        assert_eq!(settings.blocking, Blocking::On);
        assert!(invalid.is_empty());
    }

    #[test]
    fn invalid_values_keep_the_default_and_are_reported() {
        let (settings, invalid) = Settings::from_pairs([
            ("search", "altavista"),
            ("blocking", "ON"),
            ("suspend_after_minutes", "0"),
            ("max_live_tabs", "-1"),
            ("appearance", "sepia"),
            ("startup", "yesterday"),
            ("suggestions", "maybe"),
            ("language", "pt"),
        ]);
        assert_eq!(settings, Settings::default());
        assert_eq!(
            invalid,
            [
                "search",
                "blocking",
                "suspend_after_minutes",
                "max_live_tabs",
                "appearance",
                "startup",
                "suggestions",
                "language"
            ]
        );
    }

    #[test]
    fn unknown_keys_from_newer_versions_are_ignored() {
        let (settings, invalid) = Settings::from_pairs([("theme", "dark")]);
        assert_eq!(settings, Settings::default());
        assert!(invalid.is_empty());
    }

    #[test]
    fn set_changes_one_setting_or_nothing() {
        let mut settings = Settings::default();
        settings.set("max_live_tabs", "12").unwrap();
        assert_eq!(settings.max_live_tabs.get(), 12);
        let before = settings;
        assert_eq!(
            settings.set("max_live_tabs", "0"),
            Err(SettingError::InvalidValue)
        );
        assert_eq!(
            settings.set("blocking", ""),
            Err(SettingError::InvalidValue)
        );
        assert_eq!(settings.set("theme", "dark"), Err(SettingError::UnknownKey));
        assert_eq!(settings, before);
    }

    #[test]
    fn ranges_are_enforced() {
        assert!(IdleMinutes::new(0).is_none());
        assert_eq!(IdleMinutes::new(1).unwrap().get(), 1);
        assert_eq!(IdleMinutes::new(1440).unwrap().get(), 1440);
        assert!(IdleMinutes::new(1441).is_none());
        assert!(LiveTabs::new(0).is_none());
        assert_eq!(LiveTabs::new(50).unwrap().get(), 50);
        assert!(LiveTabs::new(51).is_none());
        // Out of range numbers that do not even fit the type.
        let (_, invalid) = Settings::from_pairs([("suspend_after_minutes", "99999999")]);
        assert_eq!(invalid, ["suspend_after_minutes"]);
    }
}
