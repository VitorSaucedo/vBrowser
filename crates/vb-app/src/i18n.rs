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
    SearchHint,
    GreetingMorning,
    GreetingAfternoon,
    GreetingEvening,
    BlockedOne,
    BlockedMany,
}

impl Text {
    const ALL: [Self; 15] = [
        Self::Back,
        Self::Forward,
        Self::Reload,
        Self::AddressHint,
        Self::Loading,
        Self::NewTab,
        Self::CloseTab,
        Self::Untitled,
        Self::Search,
        Self::SearchHint,
        Self::GreetingMorning,
        Self::GreetingAfternoon,
        Self::GreetingEvening,
        Self::BlockedOne,
        Self::BlockedMany,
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
            Self::SearchHint => "search_hint",
            Self::GreetingMorning => "greeting_morning",
            Self::GreetingAfternoon => "greeting_afternoon",
            Self::GreetingEvening => "greeting_evening",
            Self::BlockedOne => "blocked_one",
            Self::BlockedMany => "blocked_many",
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

    const COMPLETE: &str = "back = B\nforward = F\nreload = R\naddress_hint = A\nloading = L\n\
                            new_tab = N\nclose_tab = C\nuntitled = U\nsearch = S\n\
                            search_hint = H\ngreeting_morning = M\n\
                            greeting_afternoon = T\ngreeting_evening = E\n\
                            blocked_one = O\nblocked_many = M\n";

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
        let source = format!("# comment\n\n   {COMPLETE}");
        let strings = Strings::parse(&source).unwrap();
        assert_eq!(strings.get(Text::Forward), "F");
    }

    #[test]
    fn text_may_contain_equals_sign() {
        let source = COMPLETE.replace("loading = L", "loading = a = b");
        assert_eq!(Strings::parse(&source).unwrap().get(Text::Loading), "a = b");
    }

    #[test]
    fn missing_key_is_an_error() {
        let source = COMPLETE.replace("reload = R\n", "");
        let error = Strings::parse(&source).unwrap_err().to_string();
        assert!(error.contains("reload"), "{error}");
    }

    #[test]
    fn unknown_repeated_and_malformed_lines_are_errors() {
        assert!(Strings::parse(&format!("{COMPLETE}typo = x\n")).is_err());
        assert!(Strings::parse(&format!("{COMPLETE}back = again\n")).is_err());
        assert!(Strings::parse(&format!("{COMPLETE}no separator\n")).is_err());
    }
}
