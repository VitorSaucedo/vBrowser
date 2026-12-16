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

    /// Whether a link this input follows opens in a background tab: a
    /// middle click, or a click with the platform's "open apart" key held
    /// (Ctrl, or Cmd on macOS), the same key Servo checks.
    pub(crate) fn opens_in_background(&self, keyboard: Modifiers) -> bool {
        let apart = if cfg!(target_os = "macos") {
            Modifiers::META
        } else {
            Modifiers::CONTROL
        };
        match self {
            Self::PointerButton {
                button: PointerButton::Auxiliary,
                state: ButtonState::Pressed,
                ..
            } => true,
            Self::PointerButton {
                button: PointerButton::Primary,
                state: ButtonState::Pressed,
                ..
            } => keyboard.contains(apart),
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
mod tests;
