# 0026: English by default, Brazilian Portuguese as an option

- Status: accepted
- Date: 2026-12-20

## Context

The interface existed only in Brazilian Portuguese, in one strings file
checked at startup (ADR 0003, ADR 0005). The project now wants English as its
default language, in the interface and in the documentation, and keeps
Brazilian Portuguese as the second one.

## Decision

- `vb-storage` gains a `language` setting (`Language`), stored as a BCP 47
  tag: `en` (default) or `pt-BR`. The system's language is not consulted:
  the default is English everywhere.
- Each language is one file in `resources/i18n/`, embedded in the binary.
  Every file must have exactly the keys `Text` declares, which the tests
  check for each language, so there is no fallback between languages.
- The language applies at once. The native UI swaps its `Strings`. The
  internal pages are rendered in every language at startup, as the new tab
  page already was per search engine, and `SharedChoices` picks the set to
  serve. The settings page reloads itself after the change; other internal
  pages already open change when reloaded.
- `{{lang}}` fills in each page's `lang` attribute. Dates follow the
  language through the `date_format` text: `2026-12-20` in English, which
  no reader mistakes for another order, and `20/12/2026` in Portuguese.
- The setting's heading reads "Language / Idioma" in both languages, and it
  comes first on the page, so nobody is stuck in a language they cannot read.
- `README.md` and `CHANGELOG.md` are in English, each with a `.pt-BR.md`
  version. Both are updated together.

## Consequences

- Who already used Vbrowser in Portuguese sees English after updating, until
  they choose Portuguese. The changelog says so.
- Memory: the pages' HTML is kept once per language, a few tens of KB.
- **Sites follow the system's language, not this setting.** Servo 0.9.0
  takes `Accept-Language` from the system's locale. Its
  `intl_locale_override` preference could change that, but Servo reads it
  only once per run, so it could not follow the setting live; and with
  English as the default, it would turn sites to English for people whose
  system is in another language. It is left unset.
- The engine's error pages stay in English.
- A new text needs a line in both files, and a new language needs a file, a
  `Language` variant and an option on the settings page.
