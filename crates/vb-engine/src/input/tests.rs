//! Tests for the input vocabulary.

use super::keyboard::NamedKey;
use super::*;

const POINT: ViewportPoint = ViewportPoint { x: 10.0, y: 20.0 };

fn device_point(point: WebViewPoint) -> (f32, f32) {
    match point {
        WebViewPoint::Device(point) => (point.x, point.y),
        WebViewPoint::Page(_) => panic!("expected a device point"),
    }
}

#[test]
fn clicks_and_scrolls_are_interactions_but_pointer_moves_are_not() {
    let click = EngineInput::PointerButton {
        button: PointerButton::Primary,
        state: ButtonState::Pressed,
        point: POINT,
    };
    let scroll = EngineInput::Scroll {
        delta: ScrollDelta::Lines { x: 0.0, y: 1.0 },
        point: POINT,
        modifiers: Modifiers::empty(),
    };
    assert!(click.is_interaction());
    assert!(scroll.is_interaction());
    assert!(!EngineInput::PointerMoved(POINT).is_interaction());
    assert!(!EngineInput::PointerLeft.is_interaction());
}

#[test]
fn lines_become_pixels() {
    let delta = WheelDelta::from(ScrollDelta::Lines { x: 0.0, y: -2.0 });
    assert_eq!(delta.x, 0.0);
    assert_eq!(delta.y, -2.0 * PIXELS_PER_LINE);
    assert_eq!(delta.mode, WheelMode::DeltaPixel);
}

#[test]
fn pixels_pass_through() {
    let delta = WheelDelta::from(ScrollDelta::Pixels { x: 3.5, y: -7.25 });
    assert_eq!((delta.x, delta.y, delta.z), (3.5, -7.25, 0.0));
}

#[test]
fn every_button_maps() {
    let cases = [
        (PointerButton::Primary, MouseButton::Primary),
        (PointerButton::Secondary, MouseButton::Secondary),
        (PointerButton::Auxiliary, MouseButton::Auxiliary),
        (PointerButton::Back, MouseButton::Back),
        (PointerButton::Forward, MouseButton::Forward),
        (PointerButton::Other(9), MouseButton::Other(9)),
    ];
    for (ours, servos) in cases {
        assert_eq!(MouseButton::from(ours), servos);
    }
}

#[test]
fn click_keeps_point_and_action() {
    let input = EngineInput::PointerButton {
        button: PointerButton::Primary,
        state: ButtonState::Released,
        point: POINT,
    };
    let InputEvent::MouseButton(event) = input.into_servo() else {
        panic!("expected a mouse button event");
    };
    assert_eq!(event.action, MouseButtonAction::Up);
    assert_eq!(event.button, MouseButton::Primary);
    assert_eq!(device_point(event.point), (10.0, 20.0));
}

#[test]
fn move_keeps_point() {
    let InputEvent::MouseMove(event) = EngineInput::PointerMoved(POINT).into_servo() else {
        panic!("expected a mouse move event");
    };
    assert_eq!(device_point(event.point), (10.0, 20.0));
}

#[test]
fn shift_scroll_turns_horizontal() {
    let input = EngineInput::Scroll {
        delta: ScrollDelta::Pixels { x: 0.0, y: 5.0 },
        point: POINT,
        modifiers: Modifiers::SHIFT,
    };
    let InputEvent::Wheel(event) = input.into_servo() else {
        panic!("expected a wheel event");
    };
    assert_eq!((event.delta.x, event.delta.y), (5.0, 0.0));
}

#[test]
fn key_fields_are_kept() {
    let input = EngineInput::Key(KeyInput {
        state: KeyState::Down,
        key: Key::Named(NamedKey::Enter),
        code: Code::Enter,
        location: Location::Standard,
        modifiers: Modifiers::CONTROL,
        repeat: true,
    });
    let InputEvent::Keyboard(event) = input.into_servo() else {
        panic!("expected a keyboard event");
    };
    assert_eq!(event.event.state, KeyState::Down);
    assert_eq!(event.event.key, Key::Named(NamedKey::Enter));
    assert_eq!(event.event.code, Code::Enter);
    assert_eq!(event.event.modifiers, Modifiers::CONTROL);
    assert!(event.event.repeat);
}

fn key(state: KeyState, key: Key) -> EngineInput {
    EngineInput::Key(KeyInput {
        state,
        key,
        code: Code::Enter,
        location: Location::Standard,
        modifiers: Modifiers::empty(),
        repeat: false,
    })
}

#[test]
fn presses_activate_the_page_but_scrolling_does_not() {
    let press = |state| EngineInput::PointerButton {
        button: PointerButton::Primary,
        state,
        point: POINT,
    };
    assert!(press(ButtonState::Pressed).is_activation());
    assert!(!press(ButtonState::Released).is_activation());
    assert!(key(KeyState::Down, Key::Named(NamedKey::Enter)).is_activation());
    assert!(!key(KeyState::Up, Key::Named(NamedKey::Enter)).is_activation());
    assert!(!key(KeyState::Down, Key::Named(NamedKey::Escape)).is_activation());
    let scroll = EngineInput::Scroll {
        delta: ScrollDelta::Lines { x: 0.0, y: 1.0 },
        point: POINT,
        modifiers: Modifiers::empty(),
    };
    assert!(!scroll.is_activation());
    assert!(!EngineInput::PointerMoved(POINT).is_activation());
}

#[test]
fn middle_and_ctrl_clicks_open_apart() {
    let press = |button| EngineInput::PointerButton {
        button,
        state: ButtonState::Pressed,
        point: POINT,
    };
    let apart = if cfg!(target_os = "macos") {
        Modifiers::META
    } else {
        Modifiers::CONTROL
    };
    let none = Modifiers::empty();
    assert!(press(PointerButton::Auxiliary).opens_in_background(none));
    assert!(press(PointerButton::Primary).opens_in_background(apart));
    assert!(!press(PointerButton::Primary).opens_in_background(none));
    assert!(!press(PointerButton::Primary).opens_in_background(Modifiers::SHIFT));
}
