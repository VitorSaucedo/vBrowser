//! The single top bar: brand, navigation, the tab row (active tab = address
//! field, other tabs = chips) and the new tab button.

use egui::scroll_area::ScrollBarVisibility;
use egui::{Align, Layout, ScrollArea, vec2};
use vb_engine::LoadState;
use vb_theme::METRICS;

use super::address::AddressField;
use super::icons::{self, ButtonSize, Icon};
use super::{Action, Chrome, brand, tab_strip};
use crate::i18n::{Strings, Text};

/// State the bar keeps between frames.
#[derive(Debug, Default)]
pub(super) struct Toolbar {
    address: AddressField,
}

impl Toolbar {
    /// Focuses the address field on the next frame.
    pub(super) fn focus_address(&mut self) {
        self.address.request_focus();
    }

    /// Draws the bar and appends what the user asked for to `actions`.
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        chrome: &Chrome<'_>,
        strings: &Strings,
        actions: &mut Vec<Action>,
    ) {
        let active = chrome.active_tab();
        let state = active.and_then(|tab| tab.state.as_ref());
        let can_go_back = state.is_some_and(|state| state.can_go_back);
        let can_go_forward = state.is_some_and(|state| state.can_go_forward);

        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            brand::show(ui);
            ui.add_space(METRICS.spacing);
            let regular = ButtonSize::REGULAR;
            if icons::button(
                ui,
                Icon::Back,
                can_go_back,
                strings.get(Text::Back),
                regular,
            )
            .clicked()
            {
                self.navigate(actions, Action::Back);
            }
            let forward = strings.get(Text::Forward);
            if icons::button(ui, Icon::Forward, can_go_forward, forward, regular).clicked() {
                self.navigate(actions, Action::Forward);
            }
            let loading = state.is_some_and(|state| state.load == LoadState::Loading);
            let (icon, label, action) = if loading {
                (Icon::Close, Text::Stop, Action::Stop)
            } else {
                (Icon::Reload, Text::Reload, Action::Reload)
            };
            if icons::button(ui, icon, active.is_some(), strings.get(label), regular).clicked() {
                self.navigate(actions, action);
            }
            ui.add_space(METRICS.spacing);

            let spacing = ui.spacing().item_spacing.x;
            let row_width = (ui.available_width() - regular.side - spacing).max(0.0);
            ui.allocate_ui_with_layout(
                vec2(row_width, METRICS.control_height),
                Layout::left_to_right(Align::Center),
                |ui| self.tab_row(ui, row_width, chrome, strings, actions),
            );

            let new_tab = strings.get(Text::NewTab);
            if icons::button(ui, Icon::NewTab, true, new_tab, regular).clicked() {
                actions.push(Action::NewTab);
            }
        });
    }

    /// Tabs in order; scrolls sideways when even minimum widths do not fit.
    fn tab_row(
        &mut self,
        ui: &mut egui::Ui,
        width: f32,
        chrome: &Chrome<'_>,
        strings: &Strings,
        actions: &mut Vec<Action>,
    ) {
        let spacing = ui.spacing().item_spacing.x;
        let inactive = chrome
            .tabs
            .len()
            .saturating_sub(usize::from(chrome.active.is_some()));
        let widths = tab_strip::widths(width, inactive, spacing);
        ScrollArea::horizontal()
            .id_salt("tab_row")
            .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for tab in chrome.tabs {
                        if Some(tab.tab) == chrome.active {
                            self.address.show(ui, widths.active, tab, strings, actions);
                        } else {
                            tab_strip::chip(ui, widths.chip, tab, strings, actions);
                        }
                    }
                });
            });
    }

    fn navigate(&mut self, actions: &mut Vec<Action>, action: Action) {
        self.address.stop_editing();
        actions.push(action);
    }
}
