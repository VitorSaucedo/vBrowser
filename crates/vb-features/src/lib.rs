//! Vbrowser built-in toggleable features (ARQ-04, ARQ-06).
//!
//! Each feature implements [`Feature`] with a stable [`FeatureId`], a default
//! state and an estimated [`MemoryCost`], and can be toggled independently
//! without affecting other features or depending on Servo.

mod force_dark;
mod tracking_params;

pub use force_dark::{FORCE_DARK_CSS, ForceDark};
pub use tracking_params::{TrackingParams, clean_url};

/// Identifies a built-in toggleable feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FeatureId {
    /// Strip known marketing and click-tracking parameters from URLs.
    TrackingParams,
    /// Invert light-only web pages when the browser is in dark mode.
    ForceDark,
}

impl FeatureId {
    /// Stable storage key for this feature.
    pub const fn key(self) -> &'static str {
        match self {
            Self::TrackingParams => "tracking_params",
            Self::ForceDark => "force_dark",
        }
    }
}

/// Estimated memory impact of keeping a feature enabled (ARQ-06).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryCost {
    /// Pure logic with no resident state.
    Zero,
    /// Small resident or per-page state, in KiB.
    Kilobytes(u16),
    /// Larger resident state, in MiB.
    Megabytes(u16),
}

/// Common contract for every built-in feature (ARQ-04).
pub trait Feature {
    /// Stable identifier.
    fn id(&self) -> FeatureId;
    /// Short human-readable English name (diagnostics/docs; UI uses i18n).
    fn name(&self) -> &'static str;
    /// Whether this feature is currently enabled.
    fn enabled(&self) -> bool;
    /// Enables or disables this feature independently of others.
    fn set_enabled(&mut self, enabled: bool);
    /// Whether this feature starts enabled in a fresh profile.
    fn default_enabled(&self) -> bool;
    /// Estimated memory cost when enabled (ARQ-06).
    fn memory_cost(&self) -> MemoryCost;
}

/// Holds every built-in feature and lets the app toggle or query each one
/// independently (ARQ-04).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureRegistry {
    tracking_params: TrackingParams,
    force_dark: ForceDark,
}

impl Default for FeatureRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl FeatureRegistry {
    /// A registry with every built-in feature at its default state.
    pub fn new() -> Self {
        Self {
            tracking_params: TrackingParams::default(),
            force_dark: ForceDark::default(),
        }
    }

    /// Whether `id` is currently enabled.
    ///
    /// ```
    /// use vb_features::{FeatureId, FeatureRegistry};
    /// let mut features = FeatureRegistry::new();
    /// assert!(features.is_enabled(FeatureId::TrackingParams));
    /// assert!(!features.is_enabled(FeatureId::ForceDark));
    /// features.set_enabled(FeatureId::ForceDark, true);
    /// assert!(features.is_enabled(FeatureId::ForceDark));
    /// ```
    pub fn is_enabled(&self, id: FeatureId) -> bool {
        self.feature(id).enabled()
    }

    /// Turns `id` on or off without affecting any other feature.
    pub fn set_enabled(&mut self, id: FeatureId, enabled: bool) {
        self.feature_mut(id).set_enabled(enabled);
    }

    /// Every built-in feature, for inspection or memory budgeting.
    pub fn all(&self) -> [&dyn Feature; 2] {
        [&self.tracking_params, &self.force_dark]
    }

    fn feature(&self, id: FeatureId) -> &dyn Feature {
        match id {
            FeatureId::TrackingParams => &self.tracking_params,
            FeatureId::ForceDark => &self.force_dark,
        }
    }

    fn feature_mut(&mut self, id: FeatureId) -> &mut dyn Feature {
        match id {
            FeatureId::TrackingParams => &mut self.tracking_params,
            FeatureId::ForceDark => &mut self.force_dark,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn features_toggle_independently_and_report_memory_cost() {
        let mut registry = FeatureRegistry::new();
        assert_eq!(registry.all().len(), 2);
        assert!(registry.is_enabled(FeatureId::TrackingParams));
        assert!(!registry.is_enabled(FeatureId::ForceDark));

        registry.set_enabled(FeatureId::ForceDark, true);
        assert!(registry.is_enabled(FeatureId::ForceDark));
        assert!(registry.is_enabled(FeatureId::TrackingParams));

        registry.set_enabled(FeatureId::TrackingParams, false);
        assert!(!registry.is_enabled(FeatureId::TrackingParams));
        assert!(registry.is_enabled(FeatureId::ForceDark));

        for feature in registry.all() {
            assert!(!feature.name().is_empty());
            assert!(!feature.id().key().is_empty());
        }
        assert_eq!(
            registry.feature(FeatureId::TrackingParams).memory_cost(),
            MemoryCost::Zero
        );
        assert_eq!(
            registry.feature(FeatureId::ForceDark).memory_cost(),
            MemoryCost::Kilobytes(16)
        );
    }
}
