//! User-facing strings, loaded from `resources/i18n/` (`idioma_interface`).

use std::collections::HashMap;

use anyhow::{Context as _, bail};
use vb_storage::Language;

/// The language files, embedded in the binary.
const EN: &str = include_str!("../../../resources/i18n/en.txt");
const PT_BR: &str = include_str!("../../../resources/i18n/pt-BR.txt");

mod text;

pub(crate) use self::text::Text;

/// A complete set of UI strings for one language.
#[derive(Debug)]
pub(crate) struct Strings {
    language: Language,
    texts: HashMap<Text, String>,
}

impl Strings {
    /// The strings of `language`.
    pub(crate) fn load(language: Language) -> anyhow::Result<Self> {
        let source = match language {
            Language::English => EN,
            Language::BrazilianPortuguese => PT_BR,
        };
        let texts = Self::parse(source)
            .with_context(|| format!("invalid {} strings file", language.tag()))?;
        Ok(Self { language, texts })
    }

    /// The language the strings are in.
    pub(crate) fn language(&self) -> Language {
        self.language
    }

    /// Parses `key = text` lines; blank lines and `#` comments are skipped.
    /// Unknown, repeated or missing keys are errors, so typos never reach the UI.
    fn parse(source: &str) -> anyhow::Result<HashMap<Text, String>> {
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
        if let Some(missing) = Text::ALL.iter().find(|text| !values.contains_key(text)) {
            bail!("missing key `{}`", missing.key());
        }
        Ok(values)
    }

    /// The text for a key as written in the strings file, for page templates,
    /// or the language's tag for `lang`.
    pub(crate) fn lookup(&self, key: &str) -> Option<&str> {
        if key == "lang" {
            return Some(self.language.tag());
        }
        Text::from_key(key).map(|text| self.get(text))
    }

    /// The text for `id`.
    pub(crate) fn get(&self, id: Text) -> &str {
        // `parse` rejects files that miss any key, so every `Text` is present.
        self.texts.get(&id).map_or("", String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file with every key, each text being its key in upper case.
    fn complete() -> String {
        Text::ALL
            .iter()
            .map(|text| format!("{} = {}\n", text.key(), text.key().to_uppercase()))
            .collect()
    }

    #[test]
    fn shipped_languages_are_complete() {
        for (language, back, tag) in [
            (Language::English, "Back", "en"),
            (Language::BrazilianPortuguese, "Voltar", "pt-BR"),
        ] {
            let strings = Strings::load(language).unwrap();
            assert_eq!(strings.language(), language);
            assert_eq!(strings.get(Text::Back), back);
            assert_eq!(strings.lookup("lang"), Some(tag));
            for text in Text::ALL {
                assert!(!strings.get(*text).is_empty(), "{tag}: {}", text.key());
            }
        }
    }

    #[test]
    fn date_formats_name_each_part_once() {
        for language in Language::ALL {
            let strings = Strings::load(language).unwrap();
            for part in ["YYYY", "MM", "DD"] {
                let format = strings.get(Text::DateFormat);
                assert_eq!(format.matches(part).count(), 1, "{format}");
            }
        }
    }

    #[test]
    fn comments_blank_lines_and_spaces_are_ignored() {
        let source = format!("# comment\n\n   {}", complete());
        let strings = Strings::parse(&source).unwrap();
        assert_eq!(strings[&Text::Forward], "FORWARD");
    }

    #[test]
    fn text_may_contain_equals_sign() {
        let source = complete().replace("loading = LOADING", "loading = a = b");
        assert_eq!(Strings::parse(&source).unwrap()[&Text::Loading], "a = b");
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
