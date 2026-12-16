//! The shield badge in the address pill: how many requests were blocked, and,
//! on web pages, a menu to turn blocking off or on for the site.

use std::sync::Arc;

use egui::text::LayoutJob;
use egui::{FontId, Galley, Popup, Pos2, RichText, Sense, Stroke, vec2};
use vb_storage::Blocking;
use vb_theme::{METRICS, TYPOGRAPHY};

use super::icons::{self, Icon};
use super::style::{self, color};
use super::{Action, SiteBlocking, SiteBlockingState};
use crate::i18n::{Strings, Text};

/// Side of the shield icon.
const ICON_SIZE: f32 = 14.0;
/// Gap between the icon and the count.
const GAP: f32 = 3.0;
/// Width of the site menu.
const MENU_WIDTH: f32 = 260.0;

/// A laid-out badge, measured before the address field takes the rest of the pill.
pub(super) struct Badge {
    blocked: u32,
    site: Option<SiteBlocking>,
    /// The count, shown only while blocking is on.
    count: Option<Arc<Galley>>,
}

impl Badge {
    /// The badge for a page with `blocked` requests blocked on `site`, or
    /// `None` when there is nothing to show (not a web page, nothing blocked).
    pub(super) fn new(ui: &egui::Ui, blocked: u32, site: Option<&SiteBlocking>) -> Option<Self> {
        if site.is_none() && blocked == 0 {
            return None;
        }
        let palette = style::palette(ui.ctx());
        let on = site.is_none_or(|site| site.state == SiteBlockingState::On);
        let count = (on && blocked > 0).then(|| {
            let job = LayoutJob::simple_singleline(
                blocked.to_string(),
                FontId::proportional(TYPOGRAPHY.small_size),
                color(palette.text_muted),
            );
            ui.fonts_mut(|fonts| fonts.layout_job(job))
        });
        Some(Self {
            blocked,
            site: site.cloned(),
            count,
        })
    }

    /// Width the badge takes in the pill.
    pub(super) fn width(&self) -> f32 {
        ICON_SIZE
            + self
                .count
                .as_ref()
                .map_or(0.0, |count| GAP + count.size().x)
    }

    /// Draws the badge at the current position. On web pages a click opens
    /// the site menu, whose choice goes to `actions`.
    pub(super) fn show(self, ui: &mut egui::Ui, strings: &Strings, actions: &mut Vec<Action>) {
        let size = vec2(self.width(), METRICS.control_height);
        let sense = if self.site.is_some() {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(size, sense);
        let palette = style::palette(ui.ctx());
        let painter = ui.painter();
        let ink = color(palette.text_muted);
        let icon_center = Pos2::new(rect.left() + ICON_SIZE / 2.0, rect.center().y);
        let stroke = Stroke::new(METRICS.icon_stroke * 0.8, ink);
        icons::paint(painter, Icon::Shield, icon_center, ICON_SIZE, stroke);
        let off = self
            .site
            .as_ref()
            .is_some_and(|site| site.state != SiteBlockingState::On);
        if off {
            // A slash across the shield.
            let half = ICON_SIZE / 2.0;
            let slash = [
                icon_center + vec2(half, -half),
                icon_center + vec2(-half, half),
            ];
            painter.line_segment(slash, stroke);
        }
        if let Some(count) = self.count {
            let text_top = rect.center().y - count.size().y / 2.0;
            let text_pos = Pos2::new(rect.left() + ICON_SIZE + GAP, text_top);
            painter.galley(text_pos, count, ink);
        }
        let hover = match (&self.site, self.blocked) {
            (Some(site), 0) => strings.get(status(site.state)).to_owned(),
            (Some(site), _) if site.state != SiteBlockingState::On => {
                strings.get(status(site.state)).to_owned()
            }
            (_, blocked) => hint(blocked, strings),
        };
        let response = response.on_hover_text(hover);
        if let Some(site) = self.site {
            Popup::menu(&response)
                .width(MENU_WIDTH)
                .show(|ui| site_menu(ui, &site, strings, actions));
        }
    }
}

/// The site's name, whether blocking is on there and the button to change it.
fn site_menu(ui: &mut egui::Ui, site: &SiteBlocking, strings: &Strings, actions: &mut Vec<Action>) {
    ui.label(RichText::new(site.site.as_str()).strong());
    ui.label(strings.get(status(site.state)));
    let (label, blocking) = match site.state {
        SiteBlockingState::On => (Text::SiteBlockingTurnOff, Blocking::Off),
        SiteBlockingState::OffHere => (Text::SiteBlockingTurnOn, Blocking::On),
        // Only the settings can turn it back on everywhere.
        SiteBlockingState::OffEverywhere => return,
    };
    if ui.button(strings.get(label)).clicked() {
        actions.push(Action::SetSiteBlocking {
            site: site.site.clone(),
            blocking,
        });
    }
}

fn status(state: SiteBlockingState) -> Text {
    match state {
        SiteBlockingState::On => Text::SiteBlockingOn,
        SiteBlockingState::OffHere => Text::SiteBlockingOffHere,
        SiteBlockingState::OffEverywhere => Text::SiteBlockingOffEverywhere,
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
