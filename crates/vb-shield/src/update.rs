//! Checks a downloaded filter list before it may replace the one in use
//! (SEG-04).
//!
//! The lists' authors publish no signature, so a download is accepted only
//! when it came over HTTPS (the caller's part) and looks like a genuine,
//! complete, newer copy of the same list: right header and title, a later
//! version, a size and a number of rules close to the copy in use.

use std::fmt;
use std::time::Duration;

use sha2::{Digest as _, Sha256};

use crate::header::{FilterList, HeaderError, ListVersion, parse_header, rule_count};

/// Largest list accepted, in bytes. EasyList, the largest, is about 2 MB.
pub const MAX_LIST_BYTES: usize = 10 * 1024 * 1024;

/// A download must have at least this share of the rules of the copy in
/// use, in percent: fewer means a cut or emptied file, not a new version.
const MIN_RULES_PERCENT: u64 = 80;

/// The copy of a list in use, which a download is judged against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListFacts {
    /// Its version.
    pub version: ListVersion,
    /// How many rules it has.
    pub rules: u32,
}

/// A downloaded list that passed every check.
#[derive(Clone, PartialEq, Eq)]
pub struct VerifiedList {
    /// The list's text.
    pub text: String,
    /// Its version.
    pub version: ListVersion,
    /// How many rules it has.
    pub rules: u32,
    /// How long it stays current.
    pub expires: Duration,
    /// SHA-256 of its bytes, in lower case hexadecimal, to record what was
    /// accepted.
    pub sha256: String,
}

impl fmt::Debug for VerifiedList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VerifiedList")
            .field("version", &self.version)
            .field("rules", &self.rules)
            .field("expires", &self.expires)
            .field("sha256", &self.sha256)
            .finish_non_exhaustive()
    }
}

/// What a download is, compared with the copy in use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// A newer version: it may replace the copy in use.
    Newer(VerifiedList),
    /// The same version as the copy in use: nothing to replace, though the
    /// text may still be kept when there is no copy of it yet.
    Same(VerifiedList),
}

/// Why a download was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ListError {
    /// Larger than [`MAX_LIST_BYTES`].
    #[error("the list is too large ({0} bytes)")]
    TooLarge(usize),
    /// Not UTF-8 text.
    #[error("the list is not text")]
    NotText,
    /// Its header is not the expected list's.
    #[error("{0}")]
    Header(HeaderError),
    /// An older version than the copy in use: a stale or replayed copy.
    #[error("version {found} is older than the version in use, {current}")]
    Older {
        /// The downloaded version.
        found: ListVersion,
        /// The version in use.
        current: ListVersion,
    },
    /// Far fewer rules than the copy in use: likely cut short.
    #[error("only {found} rules, fewer than the {minimum} expected")]
    TooFewRules {
        /// Rules in the download.
        found: u32,
        /// The fewest accepted.
        minimum: u32,
    },
}

/// Checks `body`, downloaded as `list`, against the copy in use.
///
/// ```
/// use vb_shield::{FilterList, ListFacts, ListVersion, Verdict, verify};
/// let current = ListFacts { version: ListVersion::parse("202612150000").unwrap(), rules: 1 };
/// let body = b"[Adblock Plus 2.0]\n! Title: EasyList\n! Version: 202612160000\n||ads.example^\n";
/// let verdict = verify(FilterList::Ads, body.to_vec(), current).unwrap();
/// assert!(matches!(verdict, Verdict::Newer(_)));
/// ```
pub fn verify(list: FilterList, body: Vec<u8>, current: ListFacts) -> Result<Verdict, ListError> {
    if body.len() > MAX_LIST_BYTES {
        return Err(ListError::TooLarge(body.len()));
    }
    let sha256 = hex(&Sha256::digest(&body));
    let text = String::from_utf8(body).map_err(|_| ListError::NotText)?;
    let header = parse_header(list, &text).map_err(ListError::Header)?;
    if header.version < current.version {
        return Err(ListError::Older {
            found: header.version,
            current: current.version,
        });
    }
    let rules = rule_count(&text);
    let minimum = minimum_rules(current.rules);
    if rules < minimum {
        return Err(ListError::TooFewRules {
            found: rules,
            minimum,
        });
    }
    let verified = VerifiedList {
        text,
        version: header.version,
        rules,
        expires: header.expires,
        sha256,
    };
    if header.version == current.version {
        Ok(Verdict::Same(verified))
    } else {
        Ok(Verdict::Newer(verified))
    }
}

fn minimum_rules(current: u32) -> u32 {
    let minimum = u64::from(current) * MIN_RULES_PERCENT / 100;
    // At most `current`, which fits.
    u32::try_from(minimum).unwrap_or(current)
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(char::from(DIGITS[usize::from(byte >> 4)]));
        out.push(char::from(DIGITS[usize::from(byte & 0xf)]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(text: &str) -> ListVersion {
        ListVersion::parse(text).unwrap()
    }

    fn current() -> ListFacts {
        ListFacts {
            version: version("202612150000"),
            rules: 10,
        }
    }

    fn body(title: &str, version: &str, rules: usize) -> Vec<u8> {
        let mut text = format!("[Adblock Plus 2.0]\n! Title: {title}\n! Version: {version}\n");
        for index in 0..rules {
            text.push_str(&format!("||ads{index}.example^\n"));
        }
        text.into_bytes()
    }

    #[test]
    fn a_newer_complete_list_is_accepted() {
        let Verdict::Newer(verified) = verify(
            FilterList::Ads,
            body("EasyList", "202612160000", 10),
            current(),
        )
        .unwrap() else {
            panic!("expected a newer list");
        };
        assert_eq!(verified.version, version("202612160000"));
        assert_eq!(verified.rules, 10);
        assert!(verified.text.starts_with("[Adblock Plus 2.0]"));
        assert_eq!(verified.sha256.len(), 64);
        assert!(!format!("{verified:?}").contains("ads0"), "no text in logs");
    }

    #[test]
    fn the_hash_is_the_sha256_of_the_bytes() {
        // `printf '[Adblock Plus 2.0]\n! Title: EasyList\n! Version: 202612160000\n' | sha256sum`
        let Verdict::Newer(verified) = verify(
            FilterList::Ads,
            body("EasyList", "202612160000", 0),
            ListFacts {
                version: version("202612150000"),
                rules: 0,
            },
        )
        .unwrap() else {
            panic!("expected a newer list");
        };
        assert_eq!(
            verified.sha256,
            "ca81fda20207bcaaa8f706bc37983c562043f390a923ea1246ecf3e65e43979f"
        );
    }

    #[test]
    fn the_same_version_is_reported_as_such() {
        let verdict = verify(
            FilterList::Ads,
            body("EasyList", "202612150000", 10),
            current(),
        );
        let Ok(Verdict::Same(verified)) = verdict else {
            panic!("expected the same version, got {verdict:?}");
        };
        assert_eq!(verified.version, version("202612150000"));
        // A cut copy of the same version is still refused.
        let verdict = verify(
            FilterList::Ads,
            body("EasyList", "202612150000", 3),
            current(),
        );
        assert!(matches!(verdict, Err(ListError::TooFewRules { .. })));
    }

    #[test]
    fn older_versions_are_refused() {
        let verdict = verify(
            FilterList::Ads,
            body("EasyList", "202612140000", 10),
            current(),
        );
        assert_eq!(
            verdict,
            Err(ListError::Older {
                found: version("202612140000"),
                current: version("202612150000"),
            })
        );
    }

    #[test]
    fn lists_with_far_fewer_rules_are_refused() {
        let verdict = verify(
            FilterList::Ads,
            body("EasyList", "202612160000", 7),
            current(),
        );
        assert_eq!(
            verdict,
            Err(ListError::TooFewRules {
                found: 7,
                minimum: 8
            })
        );
        // Exactly the minimum is enough.
        let verdict = verify(
            FilterList::Ads,
            body("EasyList", "202612160000", 8),
            current(),
        );
        assert!(matches!(verdict, Ok(Verdict::Newer(_))));
    }

    #[test]
    fn other_lists_pages_and_binary_data_are_refused() {
        let refused = [
            (
                body("EasyPrivacy", "202612160000", 10),
                ListError::Header(HeaderError::WrongTitle),
            ),
            (
                b"<html><body>502 Bad Gateway</body></html>".to_vec(),
                ListError::Header(HeaderError::NotAList),
            ),
            (vec![0xff, 0xfe, 0x00], ListError::NotText),
            (Vec::new(), ListError::Header(HeaderError::NotAList)),
        ];
        for (body, error) in refused {
            assert_eq!(verify(FilterList::Ads, body, current()), Err(error));
        }
    }

    #[test]
    fn oversized_downloads_are_refused_before_reading() {
        let body = vec![b'!'; MAX_LIST_BYTES + 1];
        assert_eq!(
            verify(FilterList::Ads, body, current()),
            Err(ListError::TooLarge(MAX_LIST_BYTES + 1))
        );
    }

    #[test]
    fn the_rule_minimum_does_not_overflow() {
        assert_eq!(minimum_rules(0), 0);
        assert_eq!(minimum_rules(10), 8);
        assert_eq!(minimum_rules(u32::MAX), 3_435_973_836);
    }
}
