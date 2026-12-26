//! Strip well-known marketing and click-tracking query parameters from web URLs.
//!
//! Pure string transformation with zero resident memory ([`MemoryCost::Zero`]).

use crate::{Feature, FeatureId, MemoryCost};

/// Exact query parameter names (matched ASCII case-insensitively) that carry
/// cross-site click or campaign tracking rather than page state.
const TRACKING_NAMES: &[&str] = &[
    "fbclid",
    "gclid",
    "dclid",
    "gbraid",
    "wbraid",
    "msclkid",
    "yclid",
    "mc_cid",
    "mc_eid",
    "_hsenc",
    "_hsmi",
    "mkt_tok",
    "oly_anon_id",
    "oly_enc_id",
    "vero_id",
    "igshid",
];

/// Built-in feature that strips known tracking query parameters from `http(s)`
/// addresses before navigating.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackingParams {
    enabled: bool,
}

impl Default for TrackingParams {
    fn default() -> Self {
        Self { enabled: true }
    }
}

impl Feature for TrackingParams {
    fn id(&self) -> FeatureId {
        FeatureId::TrackingParams
    }

    fn name(&self) -> &'static str {
        "Remove tracking parameters from URLs"
    }

    fn enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn default_enabled(&self) -> bool {
        true
    }

    fn memory_cost(&self) -> MemoryCost {
        MemoryCost::Zero
    }
}

/// Returns `url` with known tracking query parameters removed, or `None` when
/// the URL is not `http(s)` or had nothing to strip.
///
/// ```
/// use vb_features::clean_url;
/// assert_eq!(
///     clean_url("https://example.com/news?id=42&utm_source=x&fbclid=abc#top").as_deref(),
///     Some("https://example.com/news?id=42#top")
/// );
/// assert_eq!(clean_url("https://example.com/news?id=42"), None);
/// ```
pub fn clean_url(url: &str) -> Option<String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return None;
    }
    let (before_fragment, fragment) = match url.split_once('#') {
        Some((head, frag)) => (head, Some(frag)),
        None => (url, None),
    };
    let (base, query) = before_fragment.split_once('?')?;
    if query.is_empty() {
        return None;
    }

    let mut kept: Vec<&str> = Vec::new();
    let mut removed = false;
    for pair in query.split('&') {
        let key = pair.split_once('=').map_or(pair, |(name, _)| name);
        if is_tracking_param(key) {
            removed = true;
        } else {
            kept.push(pair);
        }
    }
    if !removed {
        return None;
    }

    let mut out = String::with_capacity(url.len());
    out.push_str(base);
    if !kept.is_empty() {
        out.push('?');
        for (index, pair) in kept.iter().enumerate() {
            if index > 0 {
                out.push('&');
            }
            out.push_str(pair);
        }
    }
    if let Some(frag) = fragment {
        out.push('#');
        out.push_str(frag);
    }
    Some(out)
}

fn is_tracking_param(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("utm_") || TRACKING_NAMES.contains(&lower.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_utm_and_click_ids_while_preserving_other_params_and_fragment() {
        let input = "https://news.example/article?utm_source=newsletter&id=7&FBCLID=xyz&page=2&gclid=1#comments";
        assert_eq!(
            clean_url(input).as_deref(),
            Some("https://news.example/article?id=7&page=2#comments")
        );
    }

    #[test]
    fn removes_question_mark_when_every_param_was_a_tracker() {
        assert_eq!(
            clean_url("https://example.com/a?utm_medium=social&mc_eid=99#sec").as_deref(),
            Some("https://example.com/a#sec")
        );
        assert_eq!(
            clean_url("https://example.com/a?fbclid=123").as_deref(),
            Some("https://example.com/a")
        );
    }

    #[test]
    fn leaves_clean_and_non_web_urls_unchanged() {
        assert_eq!(clean_url("https://example.com/search?q=utm_source"), None);
        assert_eq!(clean_url("https://example.com/a#utm_source=1"), None);
        assert_eq!(clean_url("vbrowser://settings/?utm_source=1"), None);
        assert_eq!(clean_url("https://example.com/a?"), None);
    }
}
