//! Engine-neutral input vocabulary and its translation to Servo events.
//!
//! The embedder converts its windowing events into [`EngineInput`]; only this
//! module knows how Servo represents them.

use servo::{
    DevicePoint, InputEvent, KeyboardEvent, MouseButton, MouseButtonAction, MouseButtonEvent,
    MouseLeftViewportEvent, MouseMoveEvent, WebViewPoint, WheelDelta, WheelEvent, WheelMode,
};

use self::keyboard::{Code, Key, KeyState, Location, Modifiers};

/// W3C UI Events keyboard types, from the `keyboard-types` crate that Servo uses.
pub mod keyboard {
    pub use servo::{Code, Key, KeyState, Location, Modifiers, NamedKey};
}

/// Pixels scrolled per wheel "line"; the same value servoshell uses.
const PIXELS_PER_LINE: f64 = 76.0;

/// A position in physical pixels, relative to the top-left corner of the web view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportPoint {
    /// Horizontal offset in physical pixels.
    pub x: f32,
    /// Vertical offset in physical pixels.
    pub y: f32,
}

/// A pointer (mouse) button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerButton {
    /// Usually the left button.
    Primary,
    /// Usually the right button.
    Secondary,
    /// Usually the middle button or wheel click.
    Auxiliary,
    /// The "back" side button.
    Back,
    /// The "forward" side button.
    Forward,
    /// Any other button, by platform number.
    Other(u16),
}

/// Whether a button was pressed or released.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonState {
    /// The button went down.
    Pressed,
    /// The button went up.
    Released,
}

/// How far a scroll gesture moved. Positive values reveal content above or to the left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScrollDelta {
    /// Notched mouse wheels report whole or fractional lines.
    Lines {
        /// Horizontal lines.
        x: f32,
        /// Vertical lines.
        y: f32,
    },
    /// Touchpads report exact physical pixels.
    Pixels {
        /// Horizontal pixels.
        x: f64,
        /// Vertical pixels.
        y: f64,
    },
}

/// A key press or release, already translated to W3C terms.
#[derive(Debug, Clone, PartialEq)]
pub struct KeyInput {
    /// Down or up.
    pub state: KeyState,
    /// The logical key, which depends on the keyboard layout.
    pub key: Key,
    /// The physical key position, independent of layout.
    pub code: Code,
    /// Left, right, numpad or standard.
    pub location: Location,
    /// Modifiers held while the key changed state.
    pub modifiers: Modifiers,
    /// Whether this is an automatic repeat from holding the key down.
    pub repeat: bool,
}

/// One input event for the active web view.
#[derive(Debug, Clone, PartialEq)]
pub enum EngineInput {
    /// The pointer moved inside the web view.
    PointerMoved(ViewportPoint),
    /// The pointer left the web view.
    PointerLeft,
    /// A pointer button changed state.
    PointerButton {
        /// Which button.
        button: PointerButton,
        /// Pressed or released.
        state: ButtonState,
        /// Where the pointer was.
        point: ViewportPoint,
    },
    /// A wheel or touchpad scroll.
    Scroll {
        /// How far it scrolled.
        delta: ScrollDelta,
        /// Where the pointer was.
        point: ViewportPoint,
        /// Modifiers held; Shift turns a vertical scroll horizontal.
        modifiers: Modifiers,
    },
    /// A keyboard key changed state.
    Key(KeyInput),
}

impl EngineInput {
    /// Whether the user acted on the page (clicked, scrolled or typed), as
    /// opposed to just moving the pointer over it.
    pub(crate) fn is_interaction(&self) -> bool {
        matches!(
            self,
            Self::PointerButton { .. } | Self::Scroll { .. } | Self::Key(_)
        )
    }

    /// Whether this input gives the page HTML's "user activation", which
    /// lets it open a pop-up: a pressed button or a pressed key other than
    /// Esc. Scrolling and moving the pointer do not count.
    pub(crate) fn is_activation(&self) -> bool {
        match self {
            Self::PointerButton { state, .. } => *state == ButtonState::Pressed,
            Self::Key(key) => {
                key.state == KeyState::Down && key.key != Key::Named(keyboard::NamedKey::Escape)
            }
            _ => false,
        }
    }

    /// Builds the equivalent Servo event.
    pub(crate) fn into_servo(self) -> InputEvent {
        match self {
            Self::PointerMoved(point) => InputEvent::MouseMove(MouseMoveEvent::new(point.into())),
            Self::PointerLeft => InputEvent::MouseLeftViewport(MouseLeftViewportEvent::default()),
            Self::PointerButton {
                button,
                state,
                point,
            } => InputEvent::MouseButton(MouseButtonEvent::new(
                state.into(),
                button.into(),
                point.into(),
            )),
            Self::Scroll {
                delta,
                point,
                modifiers,
            } => InputEvent::Wheel(WheelEvent::new(delta.into(), point.into(), modifiers)),
            Self::Key(key) => InputEvent::Keyboard(KeyboardEvent::new_without_event(
                key.state,
                key.key,
                key.code,
                key.location,
                key.modifiers,
                key.repeat,
                false,
            )),
        }
    }
}

impl From<ViewportPoint> for WebViewPoint {
    fn from(point: ViewportPoint) -> Self {
        DevicePoint::new(point.x, point.y).into()
    }
}

impl From<PointerButton> for MouseButton {
    fn from(button: PointerButton) -> Self {
        match button {
            PointerButton::Primary => Self::Primary,
            PointerButton::Secondary => Self::Secondary,
            PointerButton::Auxiliary => Self::Auxiliary,
            PointerButton::Back => Self::Back,
            PointerButton::Forward => Self::Forward,
            PointerButton::Other(number) => Self::Other(number),
        }
    }
}

impl From<ButtonState> for MouseButtonAction {
    fn from(state: ButtonState) -> Self {
        match state {
            ButtonState::Pressed => Self::Down,
            ButtonState::Released => Self::Up,
        }
    }
}

impl From<ScrollDelta> for WheelDelta {
    fn from(delta: ScrollDelta) -> Self {
        let (x, y) = match delta {
            ScrollDelta::Lines { x, y } => (
                f64::from(x) * PIXELS_PER_LINE,
                f64::from(y) * PIXELS_PER_LINE,
            ),
            ScrollDelta::Pixels { x, y } => (x, y),
        };
        Self {
            x,
            y,
            z: 0.0,
            mode: WheelMode::DeltaPixel,
        }
    }
}

#[cfg(test)]
mod tests {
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
}
