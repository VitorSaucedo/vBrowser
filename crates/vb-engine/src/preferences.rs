//! Which of Servo's off-by-default web features the browser turns on (ADR 0011).
//!
//! Servo 0.9.0 ships 21 features behind preferences that servoshell enables
//! together as "experimental web platform features". The browser turns on
//! those that only make more sites work, and keeps off those that would leak
//! data, cost memory for little gain, or need permission UI it lacks.

use servo::Preferences;

/// Servo's defaults plus the web features listed in the module docs.
pub(crate) fn servo_preferences() -> Preferences {
    Preferences {
        // Compatibility only: layout and APIs that common sites expect.
        // GitHub's two-factor page stalls without IntersectionObserver.
        dom_intersection_observer_enabled: true,
        dom_indexeddb_enabled: true,
        dom_fontface_enabled: true,
        dom_exec_command_enabled: true,
        dom_entries_api_enabled: true,
        dom_storage_manager_api_enabled: true,
        dom_sanitizer_enabled: true,
        dom_offscreen_canvas_enabled: true,
        layout_css_aspect_ratio_enabled: true,
        layout_css_backdrop_filter_enabled: true,
        layout_css_columns_enabled: true,
        layout_css_container_queries_enabled: true,
        layout_css_ellipse_corners_enabled: true,
        layout_css_font_variations_enabled: true,
        layout_css_writing_mode_enabled: true,
        // Kept off, at Servo's default:
        // - dom_webgl2_enabled: WebGL is compiled out (ADR 0001, README) to
        //   save memory (pillar 1) and limit fingerprinting (pillar 2).
        // - dom_async_clipboard_enabled: `clipboard.readText()` skips the
        //   permission check in 0.9.0, so any page could read the clipboard.
        // - dom_webgpu_enabled: large GPU and memory cost (pillar 1).
        // - dom_notification_enabled, dom_permissions_enabled and
        //   dom_navigator_protocol_handlers_enabled: without a permission
        //   prompt Servo denies every request, so pages would see APIs that
        //   always fail instead of falling back.
        ..Preferences::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compatibility_features_are_on() {
        let p = servo_preferences();
        for (name, on) in [
            ("intersection observer", p.dom_intersection_observer_enabled),
            ("indexeddb", p.dom_indexeddb_enabled),
            ("container queries", p.layout_css_container_queries_enabled),
            ("offscreen canvas", p.dom_offscreen_canvas_enabled),
        ] {
            assert!(on, "{name}");
        }
    }

    #[test]
    fn features_that_leak_or_need_prompts_stay_off() {
        let p = servo_preferences();
        assert!(!p.dom_webgl2_enabled);
        assert!(!p.dom_async_clipboard_enabled);
        assert!(!p.dom_webgpu_enabled);
        assert!(!p.dom_notification_enabled);
        assert!(!p.dom_permissions_enabled);
        assert!(!p.dom_navigator_protocol_handlers_enabled);
    }

    #[test]
    fn they_were_off_by_default() {
        // If Servo turns one on by default, this list no longer needs it.
        let d = Preferences::default();
        assert!(!d.dom_intersection_observer_enabled);
        assert!(!d.dom_indexeddb_enabled);
        assert!(!d.layout_css_container_queries_enabled);
    }
}
