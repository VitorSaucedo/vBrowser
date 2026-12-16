use egui::{pos2, vec2};
use vb_engine::{SelectList, ViewportRect};

use super::*;

fn option(id: usize, disabled: bool) -> SelectEntry {
    SelectEntry::Option {
        id,
        label: format!("opção {id}"),
        disabled,
        grouped: false,
    }
}

/// A heading, two options, a disabled one, then one more.
fn entries() -> Vec<SelectEntry> {
    vec![
        SelectEntry::Group("Grupo".to_owned()),
        option(10, false),
        option(11, false),
        option(12, true),
        option(13, false),
    ]
}

#[test]
fn arrows_skip_headings_and_disabled_options() {
    let entries = entries();
    assert_eq!(step(&entries, None, Step::Next), Some(1));
    assert_eq!(step(&entries, Some(1), Step::Next), Some(2));
    assert_eq!(step(&entries, Some(2), Step::Next), Some(4));
    assert_eq!(step(&entries, Some(4), Step::Previous), Some(2));
    assert_eq!(step(&entries, Some(1), Step::Previous), Some(1));
}

#[test]
fn home_and_end_go_to_the_ends_and_the_ends_stay_put() {
    let entries = entries();
    assert_eq!(step(&entries, Some(2), Step::First), Some(1));
    assert_eq!(step(&entries, Some(1), Step::Last), Some(4));
    assert_eq!(step(&entries, Some(4), Step::Next), Some(4));
}

#[test]
fn a_list_of_disabled_options_highlights_nothing() {
    let entries = [option(1, true), option(2, true)];
    assert_eq!(step(&entries, None, Step::Next), None);
}

#[test]
fn toggling_adds_then_removes() {
    let mut chosen = vec![1];
    toggle(&mut chosen, 2);
    assert_eq!(chosen, [1, 2]);
    toggle(&mut chosen, 1);
    assert_eq!(chosen, [2]);
}

#[test]
fn lists_open_on_the_selected_option() {
    let list = SelectList {
        anchor: ViewportRect {
            x: 0.0,
            y: 0.0,
            width: 10.0,
            height: 10.0,
        },
        entries: entries(),
        selected: vec![11],
        multiple: false,
    };
    let state = State::new(&ControlKind::Select(list));
    assert!(matches!(
        state,
        State::Select {
            highlighted: Some(2),
            ..
        }
    ));
}

#[test]
fn popups_open_below_or_above_and_stay_on_the_page() {
    let page = Rect::from_min_max(pos2(0.0, 50.0), pos2(400.0, 450.0));
    let size = vec2(100.0, 80.0);
    let element = |x: f32, y: f32| Rect::from_min_size(pos2(x, y), vec2(60.0, 20.0));
    // Room below: just under the element.
    assert_eq!(
        place_below(element(20.0, 100.0), size, page),
        pos2(20.0, 120.0)
    );
    // No room below: above it.
    assert_eq!(
        place_below(element(20.0, 420.0), size, page),
        pos2(20.0, 340.0)
    );
    // Too far right: pulled back inside.
    assert_eq!(
        place_below(element(380.0, 100.0), size, page),
        pos2(300.0, 120.0)
    );
}

#[test]
fn long_messages_are_cut_on_a_character_boundary() {
    let long = "é".repeat(MAX_MESSAGE_CHARS + 5);
    let shown = message_text(&long);
    assert_eq!(shown.chars().count(), MAX_MESSAGE_CHARS + 1);
    assert!(shown.ends_with('…'));
    assert_eq!(message_text("oi"), "oi");
}

#[test]
fn links_get_a_hand_and_text_an_i_beam() {
    assert_eq!(cursor_icon(PageCursor::Pointer), CursorIcon::PointingHand);
    assert_eq!(cursor_icon(PageCursor::Text), CursorIcon::Text);
    assert_eq!(cursor_icon(PageCursor::Hidden), CursorIcon::None);
    assert_eq!(
        cursor_icon(PageCursor::ResizeEastWest),
        CursorIcon::ResizeHorizontal
    );
}

#[test]
fn back_forward_and_reload_reuse_the_toolbar_names() {
    assert_eq!(menu_label(MenuAction::Back), Text::Back);
    assert_eq!(menu_label(MenuAction::Paste), Text::MenuPaste);
}
