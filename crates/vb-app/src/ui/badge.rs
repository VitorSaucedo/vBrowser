//! The blocked-requests badge in the address pill: a shield and a count.

use egui::text::LayoutJob;
use egui::{FontId, Galley, Pos2, Sense, Stroke, vec2};
use std::sync::Arc;
use vb_theme::{LIGHT, METRICS, TYPOGRAPHY};

use super::icons::{self, Icon};
use super::style::color;
use crate::i18n::{Strings, Text};

/// Side of the shield icon.
const ICON_SIZE: f32 = 14.0;
/// Gap between the icon and the count.
const GAP: f32 = 3.0;

/// A laid-out badge, measured before the address field takes the rest of the pill.
pub(super) struct Badge {
    blocked: u32,
    count: Arc<Galley>,
}

impl Badge {
    /// The badge for `blocked` requests, or `None` when nothing was blocked.
    pub(super) fn new(ui: &egui::Ui, blocked: u32) -> Option<Self> {
        if blocked == 0 {
            return None;
        }
        let job = LayoutJob::simple_singleline(
            blocked.to_string(),
            FontId::proportional(TYPOGRAPHY.small_size),
            color(LIGHT.text_muted),
        );
        let count = ui.fonts_mut(|fonts| fonts.layout_job(job));
        Some(Self { blocked, count })
    }

    /// Width the badge takes in the pill.
    pub(super) fn width(&self) -> f32 {
        ICON_SIZE + GAP + self.count.size().x
    }

    /// Draws the badge at the current position, with an explanatory tooltip.
    pub(super) fn show(self, ui: &mut egui::Ui, strings: &Strings) {
        let size = vec2(self.width(), METRICS.control_height);
        let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
        let painter = ui.painter();
        let ink = color(LIGHT.text_muted);
        let icon_center = Pos2::new(rect.left() + ICON_SIZE / 2.0, rect.center().y);
        let stroke = Stroke::new(METRICS.icon_stroke * 0.8, ink);
        icons::paint(painter, Icon::Shield, icon_center, ICON_SIZE, stroke);
        let text_top = rect.center().y - self.count.size().y / 2.0;
        let text_pos = Pos2::new(rect.left() + ICON_SIZE + GAP, text_top);
        painter.galley(text_pos, self.count, ink);
        response.on_hover_text(hint(self.blocked, strings));
    }
}

/// "12 anúncios e rastreadores bloqueados nesta página", singular for one.
fn hint(blocked: u32, strings: &Strings) -> String {
    let text = if blocked == 1 {
        Text::BlockedOne
    } else {
        Text::BlockedMany
    };
    format!("{blocked} {}", strings.get(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hint_uses_singular_only_for_one() {
        let strings = Strings::load().unwrap();
        assert_eq!(
            hint(1, &strings),
            "1 anúncio ou rastreador bloqueado nesta página"
        );
        assert_eq!(
            hint(12, &strings),
            "12 anúncios e rastreadores bloqueados nesta página"
        );
    }
}
