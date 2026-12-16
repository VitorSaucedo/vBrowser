//! User-facing strings, loaded from `resources/i18n/` (`idioma_interface`).

use std::collections::HashMap;

use anyhow::{Context as _, bail};

/// The Brazilian Portuguese strings, embedded in the binary.
const PT_BR: &str = include_str!("../../../resources/i18n/pt-BR.txt");

/// Every string the native UI shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Text {
    Back,
    Forward,
    Reload,
    AddressHint,
    Loading,
    NewTab,
    CloseTab,
    Untitled,
    Search,
    SearchHintGoogle,
    SearchHintDuckDuckGo,
    GreetingMorning,
    GreetingAfternoon,
    GreetingEvening,
    BlockedOne,
    BlockedMany,
    Settings,
    SettingsSearch,
    SettingsSearchEngine,
    EngineGoogle,
    EngineDuckDuckGo,
    SettingsPrivacy,
    SettingsBlocking,
    SettingsBlockingHint,
    SettingsTabs,
    SettingsSuspendAfter,
    SettingsMaxLiveTabs,
    SettingsTabsHint,
    SettingsSaved,
    SettingsInvalid,
    SettingsSaveFailed,
    SettingsLoadFailed,
    History,
    HistorySearch,
    HistoryEmpty,
    HistoryNoResults,
    HistoryToday,
    HistoryYesterday,
    HistoryDelete,
    HistoryClear,
    HistoryClearConfirm,
    HistoryClearYes,
    HistoryCancel,
    HistoryMore,
    HistoryLoadFailed,
    HistoryActionFailed,
    SettingsHistory,
    SettingsHistoryHint,
    SiteBlockingOn,
    SiteBlockingOffHere,
    SiteBlockingOffEverywhere,
    SiteBlockingTurnOff,
    SiteBlockingTurnOn,
    SettingsSiteExceptions,
    SettingsSiteExceptionsEmpty,
    SettingsSiteExceptionsHint,
    SettingsSiteExceptionRemove,
    SettingsFilters,
    SettingsFilterUpdates,
    SettingsFilterUpdatesHint,
    SettingsFilterUpdateNow,
    SettingsFilterChecking,
    SettingsFilterVersion,
    SettingsFilterChecked,
    SettingsFilterNever,
    SettingsFilterUpdated,
    SettingsFilterUnchanged,
    SettingsFilterFailed,
    SettingsFilterBundled,
    SettingsFilterDownloaded,
    SettingsFilterUnavailable,
    DialogTitle,
    DialogOk,
    DialogCancel,
    MenuCopyLink,
    MenuOpenLinkInNewTab,
    MenuCopyImageLink,
    MenuOpenImageInNewTab,
    MenuCut,
    MenuCopy,
    MenuPaste,
    MenuSelectAll,
    FilePickerTitle,
    FilePickerFilter,
    ColorPickerTitle,
    SettingsAppearance,
    SettingsAppearanceTheme,
    AppearanceSystem,
    AppearanceLight,
    AppearanceDark,
    SettingsAppearanceHint,
    Stop,
    ResetZoom,
}

impl Text {
    const ALL: [Self; 93] = [
        Self::Back,
        Self::Forward,
        Self::Reload,
        Self::AddressHint,
        Self::Loading,
        Self::NewTab,
        Self::CloseTab,
        Self::Untitled,
        Self::Search,
        Self::SearchHintGoogle,
        Self::SearchHintDuckDuckGo,
        Self::GreetingMorning,
        Self::GreetingAfternoon,
        Self::GreetingEvening,
        Self::BlockedOne,
        Self::BlockedMany,
        Self::Settings,
        Self::SettingsSearch,
        Self::SettingsSearchEngine,
        Self::EngineGoogle,
        Self::EngineDuckDuckGo,
        Self::SettingsPrivacy,
        Self::SettingsBlocking,
        Self::SettingsBlockingHint,
        Self::SettingsTabs,
        Self::SettingsSuspendAfter,
        Self::SettingsMaxLiveTabs,
        Self::SettingsTabsHint,
        Self::SettingsSaved,
        Self::SettingsInvalid,
        Self::SettingsSaveFailed,
        Self::SettingsLoadFailed,
        Self::History,
        Self::HistorySearch,
        Self::HistoryEmpty,
        Self::HistoryNoResults,
        Self::HistoryToday,
        Self::HistoryYesterday,
        Self::HistoryDelete,
        Self::HistoryClear,
        Self::HistoryClearConfirm,
        Self::HistoryClearYes,
        Self::HistoryCancel,
        Self::HistoryMore,
        Self::HistoryLoadFailed,
        Self::HistoryActionFailed,
        Self::SettingsHistory,
        Self::SettingsHistoryHint,
        Self::SiteBlockingOn,
        Self::SiteBlockingOffHere,
        Self::SiteBlockingOffEverywhere,
        Self::SiteBlockingTurnOff,
        Self::SiteBlockingTurnOn,
        Self::SettingsSiteExceptions,
        Self::SettingsSiteExceptionsEmpty,
        Self::SettingsSiteExceptionsHint,
        Self::SettingsSiteExceptionRemove,
        Self::SettingsFilters,
        Self::SettingsFilterUpdates,
        Self::SettingsFilterUpdatesHint,
        Self::SettingsFilterUpdateNow,
        Self::SettingsFilterChecking,
        Self::SettingsFilterVersion,
        Self::SettingsFilterChecked,
        Self::SettingsFilterNever,
        Self::SettingsFilterUpdated,
        Self::SettingsFilterUnchanged,
        Self::SettingsFilterFailed,
        Self::SettingsFilterBundled,
        Self::SettingsFilterDownloaded,
        Self::SettingsFilterUnavailable,
        Self::DialogTitle,
        Self::DialogOk,
        Self::DialogCancel,
        Self::MenuCopyLink,
        Self::MenuOpenLinkInNewTab,
        Self::MenuCopyImageLink,
        Self::MenuOpenImageInNewTab,
        Self::MenuCut,
        Self::MenuCopy,
        Self::MenuPaste,
        Self::MenuSelectAll,
        Self::FilePickerTitle,
        Self::FilePickerFilter,
        Self::ColorPickerTitle,
        Self::SettingsAppearance,
        Self::SettingsAppearanceTheme,
        Self::AppearanceSystem,
        Self::AppearanceLight,
        Self::AppearanceDark,
        Self::SettingsAppearanceHint,
        Self::Stop,
        Self::ResetZoom,
    ];

    fn key(self) -> &'static str {
        match self {
            Self::Back => "back",
            Self::Forward => "forward",
            Self::Reload => "reload",
            Self::AddressHint => "address_hint",
            Self::Loading => "loading",
            Self::NewTab => "new_tab",
            Self::CloseTab => "close_tab",
            Self::Untitled => "untitled",
            Self::Search => "search",
            Self::SearchHintGoogle => "search_hint_google",
            Self::SearchHintDuckDuckGo => "search_hint_duckduckgo",
            Self::GreetingMorning => "greeting_morning",
            Self::GreetingAfternoon => "greeting_afternoon",
            Self::GreetingEvening => "greeting_evening",
            Self::BlockedOne => "blocked_one",
            Self::BlockedMany => "blocked_many",
            Self::Settings => "settings",
            Self::SettingsSearch => "settings_search",
            Self::SettingsSearchEngine => "settings_search_engine",
            Self::EngineGoogle => "engine_google",
            Self::EngineDuckDuckGo => "engine_duckduckgo",
            Self::SettingsPrivacy => "settings_privacy",
            Self::SettingsBlocking => "settings_blocking",
            Self::SettingsBlockingHint => "settings_blocking_hint",
            Self::SettingsTabs => "settings_tabs",
            Self::SettingsSuspendAfter => "settings_suspend_after",
            Self::SettingsMaxLiveTabs => "settings_max_live_tabs",
            Self::SettingsTabsHint => "settings_tabs_hint",
            Self::SettingsSaved => "settings_saved",
            Self::SettingsInvalid => "settings_invalid",
            Self::SettingsSaveFailed => "settings_save_failed",
            Self::SettingsLoadFailed => "settings_load_failed",
            Self::History => "history",
            Self::HistorySearch => "history_search",
            Self::HistoryEmpty => "history_empty",
            Self::HistoryNoResults => "history_no_results",
            Self::HistoryToday => "history_today",
            Self::HistoryYesterday => "history_yesterday",
            Self::HistoryDelete => "history_delete",
            Self::HistoryClear => "history_clear",
            Self::HistoryClearConfirm => "history_clear_confirm",
            Self::HistoryClearYes => "history_clear_yes",
            Self::HistoryCancel => "history_cancel",
            Self::HistoryMore => "history_more",
            Self::HistoryLoadFailed => "history_load_failed",
            Self::HistoryActionFailed => "history_action_failed",
            Self::SettingsHistory => "settings_history",
            Self::SettingsHistoryHint => "settings_history_hint",
            Self::SiteBlockingOn => "site_blocking_on",
            Self::SiteBlockingOffHere => "site_blocking_off_here",
            Self::SiteBlockingOffEverywhere => "site_blocking_off_everywhere",
            Self::SiteBlockingTurnOff => "site_blocking_turn_off",
            Self::SiteBlockingTurnOn => "site_blocking_turn_on",
            Self::SettingsSiteExceptions => "settings_site_exceptions",
            Self::SettingsSiteExceptionsEmpty => "settings_site_exceptions_empty",
            Self::SettingsSiteExceptionsHint => "settings_site_exceptions_hint",
            Self::SettingsSiteExceptionRemove => "settings_site_exception_remove",
            Self::SettingsFilters => "settings_filters",
            Self::SettingsFilterUpdates => "settings_filter_updates",
            Self::SettingsFilterUpdatesHint => "settings_filter_updates_hint",
            Self::SettingsFilterUpdateNow => "settings_filter_update_now",
            Self::SettingsFilterChecking => "settings_filter_checking",
            Self::SettingsFilterVersion => "settings_filter_version",
            Self::SettingsFilterChecked => "settings_filter_checked",
            Self::SettingsFilterNever => "settings_filter_never",
            Self::SettingsFilterUpdated => "settings_filter_updated",
            Self::SettingsFilterUnchanged => "settings_filter_unchanged",
            Self::SettingsFilterFailed => "settings_filter_failed",
            Self::SettingsFilterBundled => "settings_filter_bundled",
            Self::SettingsFilterDownloaded => "settings_filter_downloaded",
            Self::SettingsFilterUnavailable => "settings_filter_unavailable",
            Self::DialogTitle => "dialog_title",
            Self::DialogOk => "dialog_ok",
            Self::DialogCancel => "dialog_cancel",
            Self::MenuCopyLink => "menu_copy_link",
            Self::MenuOpenLinkInNewTab => "menu_open_link_in_new_tab",
            Self::MenuCopyImageLink => "menu_copy_image_link",
            Self::MenuOpenImageInNewTab => "menu_open_image_in_new_tab",
            Self::MenuCut => "menu_cut",
            Self::MenuCopy => "menu_copy",
            Self::MenuPaste => "menu_paste",
            Self::MenuSelectAll => "menu_select_all",
            Self::FilePickerTitle => "file_picker_title",
            Self::FilePickerFilter => "file_picker_filter",
            Self::ColorPickerTitle => "color_picker_title",
            Self::SettingsAppearance => "settings_appearance",
            Self::SettingsAppearanceTheme => "settings_appearance_theme",
            Self::AppearanceSystem => "appearance_system",
            Self::AppearanceLight => "appearance_light",
            Self::AppearanceDark => "appearance_dark",
            Self::SettingsAppearanceHint => "settings_appearance_hint",
            Self::Stop => "stop",
            Self::ResetZoom => "reset_zoom",
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|text| text.key() == key)
    }
}

/// A complete set of UI strings for one language.
#[derive(Debug)]
pub(crate) struct Strings(HashMap<Text, String>);

impl Strings {
    /// The strings for the interface language.
    pub(crate) fn load() -> anyhow::Result<Self> {
        Self::parse(PT_BR).context("invalid pt-BR strings file")
    }

    /// Parses `key = text` lines; blank lines and `#` comments are skipped.
    /// Unknown, repeated or missing keys are errors, so typos never reach the UI.
    fn parse(source: &str) -> anyhow::Result<Self> {
        let mut values = HashMap::new();
        for (index, line) in source.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let number = index + 1;
            let Some((key, value)) = line.split_once('=') else {
                bail!("line {number}: expected `key = text`");
            };
            let key = key.trim();
            let Some(text) = Text::from_key(key) else {
                bail!("line {number}: unknown key `{key}`");
            };
            if values.insert(text, value.trim().to_owned()).is_some() {
                bail!("line {number}: repeated key `{key}`");
            }
        }
        if let Some(missing) = Text::ALL
            .into_iter()
            .find(|text| !values.contains_key(text))
        {
            bail!("missing key `{}`", missing.key());
        }
        Ok(Self(values))
    }

    /// The text for a key as written in the strings file, for page templates.
    pub(crate) fn lookup(&self, key: &str) -> Option<&str> {
        Text::from_key(key).map(|text| self.get(text))
    }

    /// The text for `id`.
    pub(crate) fn get(&self, id: Text) -> &str {
        // `parse` rejects files that miss any key, so every `Text` is present.
        self.0.get(&id).map_or("", String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file with every key, each text being its key in upper case.
    fn complete() -> String {
        Text::ALL
            .into_iter()
            .map(|text| format!("{} = {}\n", text.key(), text.key().to_uppercase()))
            .collect()
    }

    #[test]
    fn shipped_pt_br_is_complete() {
        let strings = Strings::load().unwrap();
        assert_eq!(strings.get(Text::Back), "Voltar");
        assert_eq!(
            strings.get(Text::AddressHint),
            "Pesquisar ou digitar endereço"
        );
    }

    #[test]
    fn comments_blank_lines_and_spaces_are_ignored() {
        let source = format!("# comment\n\n   {}", complete());
        let strings = Strings::parse(&source).unwrap();
        assert_eq!(strings.get(Text::Forward), "FORWARD");
    }

    #[test]
    fn text_may_contain_equals_sign() {
        let source = complete().replace("loading = LOADING", "loading = a = b");
        assert_eq!(Strings::parse(&source).unwrap().get(Text::Loading), "a = b");
    }

    #[test]
    fn missing_key_is_an_error() {
        let source = complete().replace("reload = RELOAD\n", "");
        let error = Strings::parse(&source).unwrap_err().to_string();
        assert!(error.contains("reload"), "{error}");
    }

    #[test]
    fn unknown_repeated_and_malformed_lines_are_errors() {
        let complete = complete();
        assert!(Strings::parse(&format!("{complete}typo = x\n")).is_err());
        assert!(Strings::parse(&format!("{complete}back = again\n")).is_err());
        assert!(Strings::parse(&format!("{complete}no separator\n")).is_err());
    }
}
