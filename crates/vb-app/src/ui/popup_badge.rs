//! The pop-up badge in the address pill: shown when the page tried to open
//! pop-ups without a click, or when pop-ups are allowed on its site. A
//! click opens a menu to allow or block them again (ADR 0021).

use std::sync::Arc;

use egui::text::LayoutJob;
use egui::{FontId, Galley, Popup, Pos2, Sense, Stroke, vec2};
use vb_theme::{METRICS, TYPOGRAPHY};

use super::icons::{self, Icon};
use super::style::{self, color};
use super::{Action, PopupNotice};
use crate::i18n::{Strings, Text};

/// Side of the icon.
const ICON_SIZE: f32 = 14.0;
/// Gap between the icon and the count.
const GAP: f32 = 3.0;
/// Width of the menu.
const MENU_WIDTH: f32 = 280.0;

/// A laid-out badge, measured before the address field takes the rest of
/// the pill.
pub(super) struct PopupBadge {
    notice: PopupNotice,
    count: Option<Arc<Galley>>,
}

impl PopupBadge {
    /// The badge for `notice`, or `None` when there is nothing to show.
    pub(super) fn new(ui: &egui::Ui, notice: Option<PopupNotice>) -> Option<Self> {
        let notice = notice.filter(|notice| notice.blocked > 0 || notice.allowed)?;
        let count = (notice.blocked > 0).then(|| {
            let job = LayoutJob::simple_singleline(
                notice.blocked.to_string(),
                FontId::proportional(TYPOGRAPHY.small_size),
                color(style::palette(ui.ctx()).accent_strong),
            );
            ui.fonts_mut(|fonts| fonts.layout_job(job))
        });
        Some(Self { notice, count })
    }

    /// Width the badge takes in the pill.
    pub(super) fn width(&self) -> f32 {
        ICON_SIZE
            + self
                .count
                .as_ref()
                .map_or(0.0, |count| GAP + count.size().x)
    }

    /// Draws the badge at the current position; its menu's choice goes to
    /// `actions`.
    pub(super) fn show(self, ui: &mut egui::Ui, strings: &Strings, actions: &mut Vec<Action>) {
        let size = vec2(self.width(), METRICS.control_height);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let palette = style::palette(ui.ctx());
        // Blocked pop-ups use the accent, to be noticed; allowed ones do not.
        let ink = if self.notice.blocked > 0 {
            color(palette.accent_strong)
        } else {
            color(palette.text_muted)
        };
        let painter = ui.painter();
        let icon_center = Pos2::new(rect.left() + ICON_SIZE / 2.0, rect.center().y);
        let stroke = Stroke::new(METRICS.icon_stroke * 0.8, ink);
        icons::paint(painter, Icon::Popup, icon_center, ICON_SIZE, stroke);
        if let Some(count) = self.count {
            let text_top = rect.center().y - count.size().y / 2.0;
            let text_pos = Pos2::new(rect.left() + ICON_SIZE + GAP, text_top);
            painter.galley(text_pos, count, ink);
        }
        let hover = if self.notice.allowed {
            Text::PopupsAllowedHere
        } else {
            Text::PopupsBlocked
        };
        let response = response.on_hover_text(strings.get(hover));
        let notice = self.notice;
        Popup::menu(&response)
            .width(MENU_WIDTH)
            .show(|ui| menu(ui, notice, strings, actions));
    }
}

fn menu(ui: &mut egui::Ui, notice: PopupNotice, strings: &Strings, actions: &mut Vec<Action>) {
    if notice.allowed {
        ui.label(strings.get(Text::PopupsAllowedHere));
        if ui.button(strings.get(Text::PopupsBlockAgain)).clicked() {
            actions.push(Action::SetPopupsAllowed(false));
        }
    } else {
        ui.label(strings.get(Text::PopupsBlocked));
        ui.label(
            egui::RichText::new(strings.get(Text::PopupsWhy))
                .weak()
                .small(),
        );
        if ui.button(strings.get(Text::PopupsAllow)).clicked() {
            actions.push(Action::SetPopupsAllowed(true));
        }
    }
}
