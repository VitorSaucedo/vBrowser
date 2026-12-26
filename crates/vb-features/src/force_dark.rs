//! Forced dark appearance for web pages that do not offer a native dark theme
//! (ADR 0019, ARQ-06: off by default).

use crate::{Feature, FeatureId, MemoryCost};

/// Stylesheet injected on light-only web pages when [`ForceDark`] is enabled
/// and the browser is using the dark theme. Images, videos, canvases and SVGs
/// are inverted back so media keeps its natural colors.
pub const FORCE_DARK_CSS: &str = "\
html { filter: invert(0.92) hue-rotate(180deg) !important; background-color: #1c1814 !important; } \
img, video, picture, canvas, svg, iframe { filter: invert(1) hue-rotate(180deg) !important; }";

/// Built-in feature that forces a dark look on light-only sites while the
/// browser is in dark mode. Off by default (ADR 0019, ARQ-06).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ForceDark {
    enabled: bool,
}

impl Feature for ForceDark {
    fn id(&self) -> FeatureId {
        FeatureId::ForceDark
    }

    fn name(&self) -> &'static str {
        "Force dark mode on light sites"
    }

    fn enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    fn default_enabled(&self) -> bool {
        false
    }

    fn memory_cost(&self) -> MemoryCost {
        MemoryCost::Kilobytes(16)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn force_dark_starts_off_and_preserves_media() {
        let feature = ForceDark::default();
        assert!(!feature.enabled());
        assert!(!feature.default_enabled());
        assert!(FORCE_DARK_CSS.contains("invert("));
        assert!(FORCE_DARK_CSS.contains("img, video"));
    }
}
