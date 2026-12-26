//! The single top bar: brand, navigation, the tab row (active tab = address
//! field, other tabs = chips) and the new tab button.

use egui::scroll_area::ScrollBarVisibility;
use egui::{Align, CursorIcon, Layout, Rangef, ScrollArea, Stroke, vec2};
use vb_engine::LoadState;
use vb_tabs::TabId;
use vb_theme::METRICS;

use super::address::AddressField;
use super::icons::{self, ButtonSize, Icon};
use super::{Action, Chrome, brand, tab_strip};
use crate::i18n::{Strings, Text};

/// Width of the line that shows where a dragged tab would land.
const DROP_LINE_WIDTH: f32 = 2.0;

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
            brand::show(ui, active, strings, actions);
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
        let inactive_pinned = chrome
            .tabs
            .iter()
            .filter(|tab| Some(tab.tab) != chrome.active && tab.pinned)
            .count();
        let inactive_unpinned = chrome
            .tabs
            .iter()
            .filter(|tab| Some(tab.tab) != chrome.active && !tab.pinned)
            .count();
        let widths = tab_strip::widths(width, inactive_pinned, inactive_unpinned, spacing);
        ScrollArea::horizontal()
            .id_salt("tab_row")
            .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    // Each tab's span, and the chip being dragged.
                    let mut spans: Vec<(TabId, Rangef)> = Vec::with_capacity(chrome.tabs.len());
                    let mut dragged = None;
                    for tab in chrome.tabs {
                        let left = ui.cursor().left();
                        if Some(tab.tab) == chrome.active {
                            self.address.show(
                                ui,
                                widths.active,
                                tab,
                                &chrome.suggestions,
                                strings,
                                actions,
                            );
                        } else {
                            let chip_width = if tab.pinned {
                                tab_strip::PINNED_WIDTH
                            } else {
                                widths.chip
                            };
                            let chip = tab_strip::chip(ui, chip_width, tab, strings, actions);
                            if chip.dragged() || chip.drag_stopped() {
                                dragged = Some((tab.tab, chip.drag_stopped()));
                            }
                        }
                        let right = ui.cursor().left() - spacing;
                        spans.push((tab.tab, Rangef::new(left, right)));
                    }
                    if let Some((tab, dropped)) = dragged {
                        drag(ui, tab, dropped, &spans, actions);
                    }
                });
            });
    }

    fn navigate(&mut self, actions: &mut Vec<Action>, action: Action) {
        self.address.stop_editing();
        actions.push(action);
    }
}

/// Follows a chip being dragged along the row: a line marks where it would
/// land, and dropping it there moves the tab.
fn drag(
    ui: &egui::Ui,
    tab: TabId,
    dropped: bool,
    spans: &[(TabId, Rangef)],
    actions: &mut Vec<Action>,
) {
    let Some(pointer) = ui.ctx().pointer_interact_pos() else {
        return;
    };
    let others: Vec<Rangef> = spans
        .iter()
        .filter(|(other, _)| *other != tab)
        .map(|(_, span)| *span)
        .collect();
    let middles: Vec<f32> = others.iter().map(|span| span.center()).collect();
    let index = tab_strip::drop_index(&middles, pointer.x);
    if dropped {
        actions.push(Action::MoveTab { tab, index });
        return;
    }
    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    let gap = ui.spacing().item_spacing.x / 2.0;
    let x = match others.get(index) {
        Some(span) => span.min - gap,
        None => others.last().map_or(pointer.x, |span| span.max + gap),
    };
    let palette = super::style::palette(ui.ctx());
    let line = Stroke::new(DROP_LINE_WIDTH, super::style::color(palette.accent));
    let height = ui.min_rect().y_range();
    ui.painter().vline(x, height, line);
}
