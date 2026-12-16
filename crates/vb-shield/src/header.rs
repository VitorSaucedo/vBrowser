//! The filter lists the browser uses and what their header says about them.
//!
//! Uses only `std`: `build.rs` shares this module to describe the bundled
//! lists.

use std::fmt;
use std::time::Duration;

/// One of the filter lists the browser blocks with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FilterList {
    /// EasyList: ads.
    Ads,
    /// EasyPrivacy: trackers.
    Trackers,
    /// EasyList Portuguese: ads on Portuguese-language sites.
    PortugueseAds,
}

impl FilterList {
    /// Every list, in the order their rules are added to the engine.
    pub const ALL: [Self; 3] = [Self::Ads, Self::Trackers, Self::PortugueseAds];

    /// A stable name, used for its file and in storage.
    pub fn id(self) -> &'static str {
        match self {
            Self::Ads => "easylist",
            Self::Trackers => "easyprivacy",
            Self::PortugueseAds => "easylistportuguese",
        }
    }

    /// The list with this [`FilterList::id`].
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|list| list.id() == id)
    }

    /// Its file name, in `resources/filters/` and in the profile.
    pub fn file_name(self) -> &'static str {
        match self {
            Self::Ads => "easylist.txt",
            Self::Trackers => "easyprivacy.txt",
            Self::PortugueseAds => "easylistportuguese.txt",
        }
    }

    /// The `! Title:` its header must have.
    pub fn title(self) -> &'static str {
        match self {
            Self::Ads => "EasyList",
            Self::Trackers => "EasyPrivacy",
            Self::PortugueseAds => "EasyList Portuguese",
        }
    }

    /// Where its authors publish it, over HTTPS.
    pub fn url(self) -> &'static str {
        match self {
            Self::Ads => "https://easylist.to/easylist/easylist.txt",
            Self::Trackers => "https://easylist.to/easylist/easyprivacy.txt",
            Self::PortugueseAds => {
                "https://easylist-downloads.adblockplus.org/easylistportuguese.txt"
            }
        }
    }
}

/// A list version as its header writes it: the UTC time it was built, as
/// `yyyymmddhhmm` (`202612151557`). Later versions compare greater.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ListVersion(u64);

impl ListVersion {
    /// The version written as `text`, if it is a plausible `yyyymmddhhmm`.
    ///
    /// ```
    /// use vb_shield::ListVersion;
    /// assert_eq!(ListVersion::parse("202612151557").unwrap().get(), 202612151557);
    /// assert!(ListVersion::parse("202613151557").is_none());
    /// ```
    pub fn parse(text: &str) -> Option<Self> {
        if text.len() != 12 || !text.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        Self::new(text.parse().ok()?)
    }

    /// `number` read as `yyyymmddhhmm`, if it is a plausible version.
    pub fn new(number: u64) -> Option<Self> {
        let minute = number % 100;
        let hour = number / 100 % 100;
        let day = number / 10_000 % 100;
        let month = number / 1_000_000 % 100;
        let year = number / 100_000_000;
        let plausible = (2000..=9999).contains(&year)
            && (1..=12).contains(&month)
            && (1..=31).contains(&day)
            && hour < 24
            && minute < 60;
        plausible.then_some(Self(number))
    }

    /// The version as a number.
    pub fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for ListVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// What a list's header says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListHeader {
    /// Its version.
    pub version: ListVersion,
    /// How long it stays current (`! Expires:`), between one and seven days.
    pub expires: Duration,
}

/// Why a text is not the filter list it should be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeaderError {
    /// It does not start with an `[Adblock Plus …]` line: an error page,
    /// say.
    NotAList,
    /// Its `! Title:` is missing or names another list.
    WrongTitle,
    /// Its `! Version:` is missing or not a version.
    NoVersion,
}

impl fmt::Display for HeaderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotAList => "not an Adblock Plus filter list",
            Self::WrongTitle => "the list has another title",
            Self::NoVersion => "the list has no valid version",
        })
    }
}

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// How long a list stays current when its header does not say.
const DEFAULT_EXPIRES: Duration = Duration::from_secs(4 * 24 * 60 * 60);

/// Reads the header of `text`, which must be `list`.
///
/// ```
/// use std::time::Duration;
/// use vb_shield::{FilterList, parse_header};
/// let text = "[Adblock Plus 2.0]\n! Version: 202612151557\n! Title: EasyList\n! Expires: 4 days (update frequency)\n||ads.example^\n";
/// let header = parse_header(FilterList::Ads, text).unwrap();
/// assert_eq!(header.version.get(), 202612151557);
/// assert_eq!(header.expires, Duration::from_secs(4 * 24 * 3600));
/// ```
pub fn parse_header(list: FilterList, text: &str) -> Result<ListHeader, HeaderError> {
    let mut lines = text.lines();
    let first = lines
        .next()
        .unwrap_or_default()
        .trim_start_matches('\u{feff}');
    if !first.trim().starts_with("[Adblock Plus") {
        return Err(HeaderError::NotAList);
    }
    let (mut title, mut version, mut expires) = (None, None, None);
    // The header is the comment block right after the first line.
    for line in lines
        .map(str::trim)
        .take_while(|line| line.starts_with('!'))
    {
        let Some((name, value)) = line.trim_start_matches('!').split_once(':') else {
            continue;
        };
        let value = value.trim();
        match name.trim() {
            "Title" => title = Some(value),
            "Version" => version = ListVersion::parse(value),
            "Expires" => expires = parse_expires(value),
            _ => {}
        }
    }
    if title != Some(list.title()) {
        return Err(HeaderError::WrongTitle);
    }
    Ok(ListHeader {
        version: version.ok_or(HeaderError::NoVersion)?,
        expires: expires.unwrap_or(DEFAULT_EXPIRES).clamp(DAY, 7 * DAY),
    })
}

/// `4 days (update frequency)` or `12 hours`.
fn parse_expires(value: &str) -> Option<Duration> {
    let mut words = value.split_whitespace();
    let count: u64 = words.next()?.parse().ok()?;
    let unit = match words.next()? {
        "day" | "days" => DAY.as_secs(),
        "hour" | "hours" => 60 * 60,
        _ => return None,
    };
    Some(Duration::from_secs(count.saturating_mul(unit)))
}

/// How many rules `text` has: lines that are not blank, comments (`!`) or
/// the `[Adblock Plus …]` line.
pub fn rule_count(text: &str) -> u32 {
    let rules = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('!') && !line.starts_with('['))
        .count();
    u32::try_from(rules).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(header: &str) -> String {
        format!("[Adblock Plus 2.0]\n{header}\n!\n||ads.example^\n##.ad\n")
    }

    #[test]
    fn every_list_has_a_distinct_id_file_and_https_address() {
        for list in FilterList::ALL {
            assert_eq!(FilterList::from_id(list.id()), Some(list));
            assert_eq!(list.file_name(), format!("{}.txt", list.id()));
            assert!(list.url().starts_with("https://"), "{list:?}");
            assert!(list.url().ends_with(list.file_name()), "{list:?}");
        }
        assert_eq!(FilterList::from_id("other"), None);
    }

    #[test]
    fn versions_must_be_plausible_times() {
        assert!(ListVersion::parse("202612151557").is_some());
        assert!(ListVersion::parse("209912312359").is_some());
        for text in [
            "",
            "20261215155",
            "2026121515570",
            "+20261215155",
            "202600151557",
            "202612001557",
            "202612322400",
            "202612152400",
            "202612151560",
            "199912151557",
            "2026-12-15 15",
        ] {
            assert!(ListVersion::parse(text).is_none(), "{text:?}");
        }
        let older = ListVersion::parse("202612151557").unwrap();
        let newer = ListVersion::parse("202612160001").unwrap();
        assert!(older < newer);
        assert_eq!(newer.to_string(), "202612160001");
    }

    #[test]
    fn headers_are_read() {
        let text = list("! Title: EasyPrivacy\n! Version: 202612151557\n! Expires: 1 days");
        let header = parse_header(FilterList::Trackers, &text).unwrap();
        assert_eq!(header.version.get(), 202612151557);
        assert_eq!(header.expires, DAY);
    }

    #[test]
    fn a_byte_order_mark_and_windows_line_ends_are_accepted() {
        let text = "\u{feff}[Adblock Plus 2.0]\r\n! Title: EasyList\r\n! Version: 202612151557\r\n";
        assert!(parse_header(FilterList::Ads, text).is_ok());
    }

    #[test]
    fn expiry_is_kept_between_one_and_seven_days() {
        let expires = |value: &str| {
            let text = list(&format!(
                "! Title: EasyList\n! Version: 202612151557\n! Expires: {value}"
            ));
            parse_header(FilterList::Ads, &text).unwrap().expires
        };
        assert_eq!(expires("4 days (update frequency)"), 4 * DAY);
        assert_eq!(expires("12 hours"), DAY);
        assert_eq!(expires("30 days"), 7 * DAY);
        assert_eq!(expires("99999999999999999999 days"), DEFAULT_EXPIRES);
        assert_eq!(expires("soon"), DEFAULT_EXPIRES);
        assert_eq!(expires("2 weeks"), DEFAULT_EXPIRES);
    }

    #[test]
    fn other_texts_are_refused() {
        let wrong = [
            ("<!DOCTYPE html><html>", HeaderError::NotAList),
            ("", HeaderError::NotAList),
            (
                &list("! Title: EasyPrivacy\n! Version: 202612151557"),
                HeaderError::WrongTitle,
            ),
            (&list("! Version: 202612151557"), HeaderError::WrongTitle),
            (&list("! Title: EasyList"), HeaderError::NoVersion),
            (
                &list("! Title: EasyList\n! Version: yesterday"),
                HeaderError::NoVersion,
            ),
            // Header lines after the first rule do not count.
            (
                "[Adblock Plus 2.0]\n||a.example^\n! Title: EasyList\n! Version: 202612151557",
                HeaderError::WrongTitle,
            ),
        ];
        for (text, error) in wrong {
            assert_eq!(parse_header(FilterList::Ads, text), Err(error), "{text:?}");
        }
    }

    #[test]
    fn rules_are_counted_without_comments_or_blank_lines() {
        let text = list("! Title: EasyList\n! Version: 202612151557");
        assert_eq!(rule_count(&text), 2);
        assert_eq!(rule_count(""), 0);
    }
}
