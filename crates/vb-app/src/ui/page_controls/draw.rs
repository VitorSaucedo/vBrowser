//! Draws page controls with egui, over the page.

use egui::color_picker::{Alpha, color_picker_color32};
use egui::{
    Align, Align2, Area, Button, Color32, Context, Frame, Id, Key, Layout, Order, Pos2, Rect,
    RichText, ScrollArea, Sense, TextEdit, Ui, Vec2, vec2,
};
use vb_engine::{
    ControlAnswer, ControlKind, DialogKind, MenuItem, SelectEntry, SelectList, ViewportRect,
};
use vb_theme::METRICS;

use super::{Open, PageView, State, Step, menu_label, message_text, place_below, step, toggle};
use crate::i18n::{Strings, Text};
use crate::ui::style;

/// Widest dialog, in points.
const DIALOG_WIDTH: f32 = 420.0;
/// Gap between the top of the page and a dialog.
const DIALOG_TOP: f32 = 48.0;
/// Tallest `<select>` list before it scrolls.
const LIST_MAX_HEIGHT: f32 = 320.0;
/// Narrowest `<select>` list or menu.
const POPUP_MIN_WIDTH: f32 = 180.0;
/// Widest tooltip.
const TOOLTIP_WIDTH: f32 = 360.0;

/// Draws `open` and returns the user's answer once there is one.
pub(super) fn control(
    ctx: &Context,
    view: PageView,
    open: &mut Open,
    strings: &Strings,
) -> Option<ControlAnswer> {
    let Open { control, state } = open;
    match &control.kind {
        ControlKind::Dialog { kind, message } => {
            // A dialog only closes through its buttons or keys.
            scrim(ctx, view, true);
            dialog(ctx, view, kind, message, state, strings)
        }
        ControlKind::Select(list) => {
            let clicked_outside = scrim(ctx, view, false);
            select(ctx, view, list, state, clicked_outside)
        }
        ControlKind::Menu { anchor, items } => {
            let clicked_outside = scrim(ctx, view, false);
            menu(ctx, view, *anchor, items, state, clicked_outside, strings)
        }
        ControlKind::Color { anchor, .. } => {
            let clicked_outside = scrim(ctx, view, false);
            color(ctx, view, *anchor, state, clicked_outside, strings)
        }
        ControlKind::Credentials { host, proxy } => {
            scrim(ctx, view, true);
            super::credentials::dialog(ctx, view, host, *proxy, state, strings)
        }
        ControlKind::Files(_) | ControlKind::Tooltip(_) => Some(ControlAnswer::Dismiss),
    }
}

/// Covers the page so it gets no clicks while a control is open; `dim`
/// darkens it. Returns whether it was clicked (outside the control).
fn scrim(ctx: &Context, view: PageView, dim: bool) -> bool {
    Area::new(Id::new("page_control_scrim"))
        .fixed_pos(view.rect.min)
        .order(Order::Middle)
        .show(ctx, |ui| {
            let response = ui.allocate_rect(view.rect, Sense::click());
            if dim {
                let shade = style::color(style::palette(ui.ctx()).text).gamma_multiply(0.25);
                ui.painter().rect_filled(view.rect, 0.0, shade);
            }
            response.clicked() || response.secondary_clicked()
        })
        .inner
}

/// A floating control above the scrim.
fn popup<R>(ctx: &Context, id: &str, at: Pos2, add: impl FnOnce(&mut Ui) -> R) -> R {
    Area::new(Id::new(id))
        .fixed_pos(at)
        .order(Order::Foreground)
        .show(ctx, |ui| Frame::menu(ui.style()).show(ui, add).inner)
        .inner
}

/// The element's rectangle, in points.
fn element_rect(view: PageView, rect: ViewportRect) -> Rect {
    let scale = view.pixels_per_point;
    Rect::from_min_size(
        view.rect.min + vec2(rect.x, rect.y) / scale,
        vec2(rect.width, rect.height) / scale,
    )
}

fn dialog(
    ctx: &Context,
    view: PageView,
    kind: &DialogKind,
    message: &str,
    state: &mut State,
    strings: &Strings,
) -> Option<ControlAnswer> {
    let at = view.rect.center_top() + vec2(0.0, DIALOG_TOP);
    let (enter, escape) = ctx.input(|input| {
        (
            input.key_pressed(Key::Enter),
            input.key_pressed(Key::Escape),
        )
    });
    Area::new(Id::new("page_dialog"))
        .fixed_pos(at)
        .pivot(Align2::CENTER_TOP)
        .order(Order::Foreground)
        .show(ctx, |ui| {
            Frame::window(ui.style())
                .inner_margin(METRICS.spacing * 2.0)
                .show(ui, |ui| {
                    ui.set_width(DIALOG_WIDTH.min(view.rect.width() - DIALOG_TOP));
                    ui.label(RichText::new(strings.get(Text::DialogTitle)).weak().small());
                    ui.label(message_text(message));
                    if let State::Prompt { text, focused } = state {
                        let field = ui.add(TextEdit::singleline(text).desired_width(f32::INFINITY));
                        if !*focused {
                            field.request_focus();
                            *focused = true;
                        }
                    }
                    let mut answer = None;
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(strings.get(Text::DialogOk)).clicked() || enter {
                            answer = Some(confirm(state));
                        }
                        if *kind != DialogKind::Alert
                            && ui.button(strings.get(Text::DialogCancel)).clicked()
                        {
                            answer = Some(ControlAnswer::Dismiss);
                        }
                    });
                    if escape {
                        answer = Some(ControlAnswer::Dismiss);
                    }
                    answer
                })
                .inner
        })
        .inner
}

fn confirm(state: &State) -> ControlAnswer {
    match state {
        State::Prompt { text, .. } => ControlAnswer::Prompt(text.clone()),
        _ => ControlAnswer::Confirm,
    }
}

fn select(
    ctx: &Context,
    view: PageView,
    list: &SelectList,
    state: &mut State,
    clicked_outside: bool,
) -> Option<ControlAnswer> {
    let State::Select {
        highlighted,
        chosen,
    } = state
    else {
        return Some(ControlAnswer::Dismiss);
    };
    let anchor = element_rect(view, list.anchor);
    let row = METRICS.control_height;
    let size = vec2(
        anchor.width().max(POPUP_MIN_WIDTH),
        (list.entries.len() as f32 * row).min(LIST_MAX_HEIGHT),
    );
    let at = place_below(anchor, size, view.rect);

    let (moved, enter, space, escape) = ctx.input(|input| {
        let moved = [
            (Key::ArrowDown, Step::Next),
            (Key::ArrowUp, Step::Previous),
            (Key::Home, Step::First),
            (Key::End, Step::Last),
        ]
        .into_iter()
        .find(|(key, _)| input.key_pressed(*key))
        .map(|(_, step)| step);
        (
            moved,
            input.key_pressed(Key::Enter),
            input.key_pressed(Key::Space),
            input.key_pressed(Key::Escape),
        )
    });
    if let Some(moved) = moved {
        *highlighted = step(&list.entries, *highlighted, moved);
    }
    let highlighted_id = highlighted.and_then(|index| match list.entries.get(index) {
        Some(SelectEntry::Option { id, .. }) => Some(*id),
        _ => None,
    });

    let clicked = popup(ctx, "page_select", at, |ui| {
        ui.set_min_width(size.x);
        ScrollArea::vertical()
            .max_height(LIST_MAX_HEIGHT)
            .show(ui, |ui| {
                select_rows(ui, list, *highlighted, chosen, moved.is_some())
            })
            .inner
    });

    let done = |chosen: &[usize]| Some(ControlAnswer::Select(chosen.to_vec()));
    match (list.multiple, clicked) {
        (false, Some(id)) => return done(&[id]),
        (true, Some(id)) => toggle(chosen, id),
        _ => {}
    }
    if list.multiple
        && space
        && let Some(id) = highlighted_id
    {
        toggle(chosen, id);
    }
    if enter {
        return match (list.multiple, highlighted_id) {
            (true, _) => done(chosen),
            (false, Some(id)) => done(&[id]),
            (false, None) => Some(ControlAnswer::Dismiss),
        };
    }
    if escape || clicked_outside {
        // A multiple selection keeps what was toggled, as in other browsers.
        return if list.multiple {
            done(chosen)
        } else {
            Some(ControlAnswer::Dismiss)
        };
    }
    None
}

/// Draws the list's rows; returns the id of the option clicked, if any.
fn select_rows(
    ui: &mut Ui,
    list: &SelectList,
    highlighted: Option<usize>,
    chosen: &[usize],
    scroll_to_highlight: bool,
) -> Option<usize> {
    let mut clicked = None;
    for (index, entry) in list.entries.iter().enumerate() {
        match entry {
            SelectEntry::Group(label) => {
                ui.label(RichText::new(label).strong());
            }
            SelectEntry::Option {
                id,
                label,
                disabled,
                grouped,
            } => {
                let on = chosen.contains(id);
                let text = if list.multiple {
                    format!("{} {label}", if on { "☑" } else { "☐" })
                } else {
                    label.clone()
                };
                let indent = if *grouped { METRICS.spacing * 2.0 } else { 0.0 };
                let response = ui
                    .horizontal(|ui| {
                        ui.add_space(indent);
                        let selected = highlighted == Some(index) || (!list.multiple && on);
                        ui.add_enabled(!disabled, Button::selectable(selected, text))
                    })
                    .inner;
                if scroll_to_highlight && highlighted == Some(index) {
                    response.scroll_to_me(None);
                }
                if response.clicked() {
                    clicked = Some(*id);
                }
            }
        }
    }
    clicked
}

fn menu(
    ctx: &Context,
    view: PageView,
    anchor: ViewportRect,
    items: &[MenuItem],
    state: &mut State,
    clicked_outside: bool,
    strings: &Strings,
) -> Option<ControlAnswer> {
    // Open where the right-click was; the element's corner as a fallback.
    let at = match state {
        State::Menu(Some(at)) => *at,
        _ => {
            let fallback = element_rect(view, anchor).min;
            let at = ctx.pointer_latest_pos().unwrap_or(fallback);
            *state = State::Menu(Some(at));
            at
        }
    };
    let row = METRICS.control_height;
    let size = vec2(POPUP_MIN_WIDTH * 1.4, items.len() as f32 * row);
    let at = place_below(Rect::from_min_size(at, Vec2::ZERO), size, view.rect);
    let chosen = popup(ctx, "page_menu", at, |ui| {
        ui.set_min_width(size.x);
        let mut chosen = None;
        for item in items {
            match item {
                MenuItem::Separator => {
                    ui.separator();
                }
                MenuItem::Action { action, enabled } => {
                    let label = strings.get(menu_label(*action));
                    let button = Button::new(label).frame_when_inactive(false);
                    let response = ui.add_enabled(*enabled, button.min_size(vec2(size.x, 0.0)));
                    if response.clicked() {
                        chosen = Some(*action);
                    }
                }
            }
        }
        chosen
    });
    if let Some(action) = chosen {
        return Some(ControlAnswer::Menu(action));
    }
    let escape = ctx.input(|input| input.key_pressed(Key::Escape));
    (escape || clicked_outside).then_some(ControlAnswer::Dismiss)
}

fn color(
    ctx: &Context,
    view: PageView,
    anchor: ViewportRect,
    state: &mut State,
    clicked_outside: bool,
    strings: &Strings,
) -> Option<ControlAnswer> {
    let State::Color(rgb) = state else {
        return Some(ControlAnswer::Dismiss);
    };
    let anchor = element_rect(view, anchor);
    let at = place_below(anchor, vec2(POPUP_MIN_WIDTH * 1.5, 280.0), view.rect);
    let answer = popup(ctx, "page_color", at, |ui| {
        ui.label(RichText::new(strings.get(Text::ColorPickerTitle)).strong());
        let mut picked = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
        if color_picker_color32(ui, &mut picked, Alpha::Opaque) {
            *rgb = [picked.r(), picked.g(), picked.b()];
        }
        let mut answer = None;
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button(strings.get(Text::DialogOk)).clicked() {
                answer = Some(ControlAnswer::Color(*rgb));
            }
            if ui.button(strings.get(Text::DialogCancel)).clicked() {
                answer = Some(ControlAnswer::Dismiss);
            }
        });
        answer
    });
    let escape = ctx.input(|input| input.key_pressed(Key::Escape));
    answer.or((escape || clicked_outside).then_some(ControlAnswer::Dismiss))
}

/// A `title` tooltip next to the pointer, while it is over the page.
pub(super) fn tooltip(ctx: &Context, view: PageView, text: &str) {
    let Some(pointer) = ctx.pointer_hover_pos().filter(|at| view.rect.contains(*at)) else {
        return;
    };
    let at = place_below(
        Rect::from_min_size(pointer + vec2(12.0, 18.0), Vec2::ZERO),
        vec2(TOOLTIP_WIDTH, METRICS.control_height),
        view.rect,
    );
    Area::new(Id::new("page_tooltip"))
        .fixed_pos(at)
        .order(Order::Tooltip)
        .interactable(false)
        .show(ctx, |ui| {
            Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_max_width(TOOLTIP_WIDTH);
                ui.label(RichText::new(message_text(text)).small());
            });
        });
}
