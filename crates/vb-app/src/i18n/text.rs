//! The names of the strings the native UI shows, and their keys in the
//! language files.

/// Declares [`Text`] with one line per string, `Variant => "key"`, and
/// derives the list of every string and each one's key from it, so the
/// three never fall out of step.
macro_rules! texts {
    ($($variant:ident => $key:literal,)*) => {
        /// Every string the native UI shows.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub(crate) enum Text {
            $($variant,)*
        }

        impl Text {
            /// Every string, in declaration order.
            pub(super) const ALL: &'static [Self] = &[$(Self::$variant,)*];

            /// The string's key in the language files.
            pub(super) fn key(self) -> &'static str {
                match self {
                    $(Self::$variant => $key,)*
                }
            }
        }
    };
}

texts! {
    Back => "back",
    Forward => "forward",
    Reload => "reload",
    AddressHint => "address_hint",
    Loading => "loading",
    NewTab => "new_tab",
    CloseTab => "close_tab",
    Untitled => "untitled",
    Search => "search",
    SearchHintGoogle => "search_hint_google",
    SearchHintDuckDuckGo => "search_hint_duckduckgo",
    GreetingMorning => "greeting_morning",
    GreetingAfternoon => "greeting_afternoon",
    GreetingEvening => "greeting_evening",
    BlockedOne => "blocked_one",
    BlockedMany => "blocked_many",
    Settings => "settings",
    SettingsSearch => "settings_search",
    SettingsSearchEngine => "settings_search_engine",
    EngineGoogle => "engine_google",
    EngineDuckDuckGo => "engine_duckduckgo",
    SettingsPrivacy => "settings_privacy",
    SettingsBlocking => "settings_blocking",
    SettingsBlockingHint => "settings_blocking_hint",
    SettingsTabs => "settings_tabs",
    SettingsSuspendAfter => "settings_suspend_after",
    SettingsMaxLiveTabs => "settings_max_live_tabs",
    SettingsTabsHint => "settings_tabs_hint",
    SettingsSaved => "settings_saved",
    SettingsInvalid => "settings_invalid",
    SettingsSaveFailed => "settings_save_failed",
    SettingsLoadFailed => "settings_load_failed",
    History => "history",
    HistorySearch => "history_search",
    HistoryEmpty => "history_empty",
    HistoryNoResults => "history_no_results",
    HistoryToday => "history_today",
    HistoryYesterday => "history_yesterday",
    HistoryDelete => "history_delete",
    HistoryClear => "history_clear",
    HistoryClearConfirm => "history_clear_confirm",
    HistoryClearYes => "history_clear_yes",
    HistoryCancel => "history_cancel",
    HistoryMore => "history_more",
    HistoryLoadFailed => "history_load_failed",
    HistoryActionFailed => "history_action_failed",
    SettingsHistory => "settings_history",
    SettingsHistoryHint => "settings_history_hint",
    SiteBlockingOn => "site_blocking_on",
    SiteBlockingOffHere => "site_blocking_off_here",
    SiteBlockingOffEverywhere => "site_blocking_off_everywhere",
    SiteBlockingTurnOff => "site_blocking_turn_off",
    SiteBlockingTurnOn => "site_blocking_turn_on",
    SettingsSiteExceptions => "settings_site_exceptions",
    SettingsSiteExceptionsEmpty => "settings_site_exceptions_empty",
    SettingsSiteExceptionsHint => "settings_site_exceptions_hint",
    SettingsSiteExceptionRemove => "settings_site_exception_remove",
    SettingsFilters => "settings_filters",
    SettingsFilterUpdates => "settings_filter_updates",
    SettingsFilterUpdatesHint => "settings_filter_updates_hint",
    SettingsFilterUpdateNow => "settings_filter_update_now",
    SettingsFilterChecking => "settings_filter_checking",
    SettingsFilterVersion => "settings_filter_version",
    SettingsFilterChecked => "settings_filter_checked",
    SettingsFilterNever => "settings_filter_never",
    SettingsFilterUpdated => "settings_filter_updated",
    SettingsFilterUnchanged => "settings_filter_unchanged",
    SettingsFilterFailed => "settings_filter_failed",
    SettingsFilterBundled => "settings_filter_bundled",
    SettingsFilterDownloaded => "settings_filter_downloaded",
    SettingsFilterUnavailable => "settings_filter_unavailable",
    DialogTitle => "dialog_title",
    DialogOk => "dialog_ok",
    DialogCancel => "dialog_cancel",
    MenuCopyLink => "menu_copy_link",
    MenuOpenLinkInNewTab => "menu_open_link_in_new_tab",
    MenuCopyImageLink => "menu_copy_image_link",
    MenuOpenImageInNewTab => "menu_open_image_in_new_tab",
    MenuCut => "menu_cut",
    MenuCopy => "menu_copy",
    MenuPaste => "menu_paste",
    MenuSelectAll => "menu_select_all",
    FilePickerTitle => "file_picker_title",
    FilePickerFilter => "file_picker_filter",
    ColorPickerTitle => "color_picker_title",
    SettingsAppearance => "settings_appearance",
    SettingsAppearanceTheme => "settings_appearance_theme",
    AppearanceSystem => "appearance_system",
    AppearanceLight => "appearance_light",
    AppearanceDark => "appearance_dark",
    SettingsAppearanceHint => "settings_appearance_hint",
    Stop => "stop",
    ResetZoom => "reset_zoom",
    CredentialsSite => "credentials_site",
    CredentialsProxy => "credentials_proxy",
    CredentialsUsername => "credentials_username",
    CredentialsPassword => "credentials_password",
    CredentialsNotKept => "credentials_not_kept",
    CredentialsSignIn => "credentials_sign_in",
    PopupsBlocked => "popups_blocked",
    PopupsWhy => "popups_why",
    PopupsAllow => "popups_allow",
    PopupsAllowedHere => "popups_allowed_here",
    PopupsBlockAgain => "popups_block_again",
    TabReload => "tab_reload",
    TabDuplicate => "tab_duplicate",
    TabCloseOthers => "tab_close_others",
    TabCloseRight => "tab_close_right",
    TabReopenClosed => "tab_reopen_closed",
    TabPlaying => "tab_playing",
    SettingsStartup => "settings_startup",
    StartupNewTab => "startup_new_tab",
    StartupRestore => "startup_restore",
    SettingsStartupHint => "settings_startup_hint",
    BookmarkAdd => "bookmark_add",
    BookmarkRemove => "bookmark_remove",
    SuggestOpenAddress => "suggest_open_address",
    SettingsSuggestions => "settings_suggestions",
    SettingsSuggestionsHint => "settings_suggestions_hint",
    Bookmarks => "bookmarks",
    BookmarksSearch => "bookmarks_search",
    BookmarksEmpty => "bookmarks_empty",
    BookmarksNoResults => "bookmarks_no_results",
    BookmarksName => "bookmarks_name",
    BookmarksRename => "bookmarks_rename",
    BookmarksSave => "bookmarks_save",
    BookmarksCancel => "bookmarks_cancel",
    BookmarksDelete => "bookmarks_delete",
    BookmarksLoadFailed => "bookmarks_load_failed",
    BookmarksActionFailed => "bookmarks_action_failed",
    FindHint => "find_hint",
    FindOf => "find_of",
    FindNone => "find_none",
    FindFailed => "find_failed",
    FindPrevious => "find_previous",
    FindNext => "find_next",
    FindClose => "find_close",
    DateFormat => "date_format",
    SettingsLanguage => "settings_language",
    LanguageEnglish => "language_english",
    LanguagePortuguese => "language_portuguese",
    SettingsLanguageHint => "settings_language_hint",
    Menu => "menu",
    FullScreen => "full_screen",
}

impl Text {
    pub(super) fn from_key(key: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|text| text.key() == key)
    }
}
