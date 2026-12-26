//! The values each setting can take, and their text form.

/// The search used for address field text that is not an address.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SearchProvider {
    /// Google (`busca_padrao`).
    #[default]
    Google,
    /// DuckDuckGo.
    DuckDuckGo,
    /// Startpage.
    Startpage,
    /// Brave Search.
    Brave,
    /// Qwant.
    Qwant,
}

/// Whether ads and trackers are blocked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Blocking {
    /// Block them (pillar 2: on by default).
    #[default]
    On,
    /// Load everything; the filter engine is not even loaded.
    Off,
}

/// Whether visited pages are added to the history.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HistoryRecording {
    /// Record visits, as browsers usually do.
    #[default]
    On,
    /// Record nothing; what is already recorded stays until deleted.
    Off,
}

/// Whether the address field suggests bookmarks and visited pages while
/// typing. Suggestions are local only: what is typed never leaves the
/// computer until it is opened.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AddressSuggestions {
    /// Suggest from bookmarks and history.
    #[default]
    On,
    /// Show only what Enter would do with the typed text.
    Off,
}

/// Whether the filter lists are updated by download when they expire.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FilterUpdates {
    /// Check for new versions on the lists' own schedule (a few days).
    #[default]
    On,
    /// Keep the lists in use until updated by hand or by a new version of
    /// the browser.
    Off,
}

/// Light or dark look, for the browser and for pages that offer both.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Appearance {
    /// Follow the system's light or dark preference.
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

/// Minutes an inactive tab may stay unused before it is suspended, from 1 to
/// 1440 (a day).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdleMinutes(u16);

impl IdleMinutes {
    const MAX: u16 = 24 * 60;

    /// `minutes` if it is in range.
    pub fn new(minutes: u16) -> Option<Self> {
        (1..=Self::MAX).contains(&minutes).then_some(Self(minutes))
    }

    /// The number of minutes.
    pub fn get(self) -> u16 {
        self.0
    }
}

impl Default for IdleMinutes {
    /// 20 minutes, as `vb_tabs::SuspensionPolicy::DEFAULT`.
    fn default() -> Self {
        Self(20)
    }
}

/// Most tabs kept live (not suspended) at once, from 1 to 50.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiveTabs(u8);

impl LiveTabs {
    const MAX: u8 = 50;

    /// `tabs` if it is in range.
    pub fn new(tabs: u8) -> Option<Self> {
        (1..=Self::MAX).contains(&tabs).then_some(Self(tabs))
    }

    /// The number of tabs.
    pub fn get(self) -> u8 {
        self.0
    }
}

impl Default for LiveTabs {
    /// 6 tabs, sized for 4 GB machines, as `vb_tabs::SuspensionPolicy::DEFAULT`.
    fn default() -> Self {
        Self(6)
    }
}

/// What the browser shows when it starts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Startup {
    /// A new tab, as if nothing had been open (pillar 2: off by default).
    #[default]
    NewTab,
    /// The tabs open when it last closed, all but the active one suspended.
    Restore,
}

/// The language of the browser's interface and its own pages.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Language {
    /// English (`idioma_interface`).
    #[default]
    English,
    /// Brazilian Portuguese.
    BrazilianPortuguese,
}

impl Language {
    /// Every language, the default first.
    pub const ALL: [Self; 2] = [Self::English, Self::BrazilianPortuguese];

    /// The BCP 47 tag, as stored and as HTML's `lang` takes it.
    pub fn tag(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::BrazilianPortuguese => "pt-BR",
        }
    }
}

/// Whether known tracking query parameters are stripped from web URLs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TrackingParamsSetting {
    /// Strip `utm_*`, `fbclid`, `gclid`, etc. (pillar 2: on by default).
    #[default]
    On,
    /// Leave URLs untouched.
    Off,
}

/// Whether light-only web pages are inverted while the browser is in dark mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ForceDarkSetting {
    /// Respect pages' own colors (ADR 0019, ARQ-06: off by default).
    #[default]
    Off,
    /// Invert light-only pages when dark mode is active.
    On,
}

pub(super) fn parse_tracking_params(value: &str) -> Option<TrackingParamsSetting> {
    match value {
        "on" => Some(TrackingParamsSetting::On),
        "off" => Some(TrackingParamsSetting::Off),
        _ => None,
    }
}

pub(super) fn parse_force_dark(value: &str) -> Option<ForceDarkSetting> {
    match value {
        "on" => Some(ForceDarkSetting::On),
        "off" => Some(ForceDarkSetting::Off),
        _ => None,
    }
}

pub(super) fn parse_search(value: &str) -> Option<SearchProvider> {
    match value {
        "google" => Some(SearchProvider::Google),
        "duckduckgo" => Some(SearchProvider::DuckDuckGo),
        "startpage" => Some(SearchProvider::Startpage),
        "brave" => Some(SearchProvider::Brave),
        "qwant" => Some(SearchProvider::Qwant),
        _ => None,
    }
}

pub(super) fn parse_blocking(value: &str) -> Option<Blocking> {
    match value {
        "on" => Some(Blocking::On),
        "off" => Some(Blocking::Off),
        _ => None,
    }
}

pub(super) fn parse_history(value: &str) -> Option<HistoryRecording> {
    match value {
        "on" => Some(HistoryRecording::On),
        "off" => Some(HistoryRecording::Off),
        _ => None,
    }
}

pub(super) fn parse_suggestions(value: &str) -> Option<AddressSuggestions> {
    match value {
        "on" => Some(AddressSuggestions::On),
        "off" => Some(AddressSuggestions::Off),
        _ => None,
    }
}

pub(super) fn parse_filter_updates(value: &str) -> Option<FilterUpdates> {
    match value {
        "on" => Some(FilterUpdates::On),
        "off" => Some(FilterUpdates::Off),
        _ => None,
    }
}

pub(super) fn parse_appearance(value: &str) -> Option<Appearance> {
    match value {
        "system" => Some(Appearance::System),
        "light" => Some(Appearance::Light),
        "dark" => Some(Appearance::Dark),
        _ => None,
    }
}

pub(super) fn parse_startup(value: &str) -> Option<Startup> {
    match value {
        "new_tab" => Some(Startup::NewTab),
        "restore" => Some(Startup::Restore),
        _ => None,
    }
}

pub(super) fn parse_language(value: &str) -> Option<Language> {
    Language::ALL
        .into_iter()
        .find(|language| language.tag() == value)
}
