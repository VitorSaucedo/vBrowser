//! Built-in toggleable features (`vb-features`): URL tracking cleanup and
//! forced dark appearance on light-only sites.

use vb_engine::WebAddress;
use vb_features::{FORCE_DARK_CSS, FeatureId};
use vb_storage::Settings;
use vb_theme::Scheme;

use super::Running;
use crate::settings;

impl Running {
    /// Syncs the built-in feature registry with `settings` and applies live
    /// changes (such as forced dark mode) to open pages.
    pub(super) fn apply_features(&mut self, settings: &Settings) {
        self.features = settings::features(settings);
        self.apply_force_dark();
    }

    /// Applies or removes the forced dark stylesheet based on both the active
    /// color scheme and the `ForceDark` feature flag.
    pub(super) fn apply_force_dark(&self) {
        let active = self.scheme == Scheme::Dark && self.features.is_enabled(FeatureId::ForceDark);
        self.engine.set_force_dark(active.then_some(FORCE_DARK_CSS));
    }

    /// Strips known tracking query parameters from `address` when the
    /// `TrackingParams` feature is enabled.
    pub(super) fn clean_address(&self, address: WebAddress) -> WebAddress {
        clean_address_if(address, self.features.is_enabled(FeatureId::TrackingParams))
    }
}

fn clean_address_if(address: WebAddress, enabled: bool) -> WebAddress {
    if !enabled {
        return address;
    }
    let Some(cleaned) = vb_features::clean_url(address.as_str()) else {
        return address;
    };
    WebAddress::parse(&cleaned).unwrap_or(address)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracking_params_are_stripped_only_when_enabled() {
        let raw = WebAddress::parse("https://example.com/post?id=1&utm_source=x&fbclid=y").unwrap();
        let cleaned = clean_address_if(raw.clone(), true);
        assert_eq!(cleaned.as_str(), "https://example.com/post?id=1");
        let kept = clean_address_if(raw.clone(), false);
        assert_eq!(kept.as_str(), raw.as_str());
    }
}
