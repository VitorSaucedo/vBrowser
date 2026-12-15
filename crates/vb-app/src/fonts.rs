//! Fonts bundled in the binary (WEB-04), shared by the native UI and internal pages.

/// Inter, the interface font.
pub(crate) const INTER: &[u8] = include_bytes!("../../../resources/fonts/inter/Inter-Regular.ttf");

/// Space Grotesk Medium, for titles on internal pages.
pub(crate) const SPACE_GROTESK_MEDIUM: &[u8] =
    include_bytes!("../../../resources/fonts/space-grotesk/SpaceGrotesk-Medium.ttf");
