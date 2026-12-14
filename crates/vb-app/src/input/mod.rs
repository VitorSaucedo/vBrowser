//! Translates winit window events into the engine's input vocabulary.

mod code;
mod named;

use vb_engine::keyboard::{Key, KeyState, Location, Modifiers, NamedKey};
use vb_engine::{ButtonState, EngineInput, KeyInput, PointerButton, ScrollDelta, ViewportPoint};
use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{Key as WinitKey, KeyLocation, ModifiersState};

/// Remembers the state winit reports separately (pointer position, modifiers)
/// and turns window events into [`EngineInput`].
#[derive(Debug, Default)]
pub(crate) struct InputTranslator {
    /// Last pointer position over the page; `None` while it is elsewhere.
    pointer: Option<ViewportPoint>,
    modifiers: ModifiersState,
    /// Distance in physical pixels from the window's top edge to the page.
    page_top: f32,
}

impl InputTranslator {
    /// Modifier keys currently held.
    pub(crate) fn modifiers(&self) -> ModifiersState {
        self.modifiers
    }

    /// Tells the translator where the page starts, below the toolbar.
    pub(crate) fn set_page_top(&mut self, page_top: f32) {
        self.page_top = page_top;
    }

    /// Returns the engine input for `event`, or `None` if it is not page input.
    pub(crate) fn translate(&mut self, event: &WindowEvent) -> Option<EngineInput> {
        match event {
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = modifiers.state();
                None
            }
            WindowEvent::CursorMoved { position, .. } => {
                let point = viewport_point(*position, self.page_top);
                if point.y < 0.0 {
                    // Over the toolbar: for the page, the pointer has left.
                    return self.pointer.take().map(|_| EngineInput::PointerLeft);
                }
                self.pointer = Some(point);
                Some(EngineInput::PointerMoved(point))
            }
            WindowEvent::CursorLeft { .. } => self.pointer.take().map(|_| EngineInput::PointerLeft),
            WindowEvent::MouseInput { state, button, .. } => Some(EngineInput::PointerButton {
                button: pointer_button(*button),
                state: button_state(*state),
                point: self.pointer?,
            }),
            WindowEvent::MouseWheel { delta, .. } => Some(EngineInput::Scroll {
                delta: scroll_delta(*delta),
                point: self.pointer?,
                modifiers: modifiers(self.modifiers),
            }),
            WindowEvent::KeyboardInput { event, .. } => {
                Some(EngineInput::Key(key_input(event, self.modifiers)))
            }
            _ => None,
        }
    }
}

fn viewport_point(position: PhysicalPosition<f64>, page_top: f32) -> ViewportPoint {
    // Window coordinates fit comfortably in f32; the precision lost is sub-pixel.
    ViewportPoint {
        x: position.x as f32,
        y: position.y as f32 - page_top,
    }
}

fn pointer_button(button: MouseButton) -> PointerButton {
    match button {
        MouseButton::Left => PointerButton::Primary,
        MouseButton::Right => PointerButton::Secondary,
        MouseButton::Middle => PointerButton::Auxiliary,
        MouseButton::Back => PointerButton::Back,
        MouseButton::Forward => PointerButton::Forward,
        MouseButton::Other(number) => PointerButton::Other(number),
    }
}

fn button_state(state: ElementState) -> ButtonState {
    match state {
        ElementState::Pressed => ButtonState::Pressed,
        ElementState::Released => ButtonState::Released,
    }
}

fn scroll_delta(delta: MouseScrollDelta) -> ScrollDelta {
    match delta {
        MouseScrollDelta::LineDelta(x, y) => ScrollDelta::Lines { x, y },
        MouseScrollDelta::PixelDelta(position) => ScrollDelta::Pixels {
            x: position.x,
            y: position.y,
        },
    }
}

fn key_input(event: &KeyEvent, modifier_state: ModifiersState) -> KeyInput {
    KeyInput {
        state: key_state(event.state),
        key: logical_key(&event.logical_key),
        code: code::code(event.physical_key),
        location: location(event.location),
        modifiers: modifiers(modifier_state),
        repeat: event.repeat,
    }
}

fn key_state(state: ElementState) -> KeyState {
    match state {
        ElementState::Pressed => KeyState::Down,
        ElementState::Released => KeyState::Up,
    }
}

fn logical_key(key: &WinitKey) -> Key {
    match key {
        WinitKey::Named(named_key) => named::named_key(*named_key),
        WinitKey::Character(text) => Key::Character(text.to_string()),
        // winit already composes dead keys (´ + a = á) into the next `Character`.
        WinitKey::Unidentified(_) | WinitKey::Dead(_) => Key::Named(NamedKey::Unidentified),
    }
}

fn location(location: KeyLocation) -> Location {
    match location {
        KeyLocation::Standard => Location::Standard,
        KeyLocation::Left => Location::Left,
        KeyLocation::Right => Location::Right,
        KeyLocation::Numpad => Location::Numpad,
    }
}

fn modifiers(state: ModifiersState) -> Modifiers {
    let mut modifiers = Modifiers::empty();
    modifiers.set(Modifiers::CONTROL, state.control_key());
    modifiers.set(Modifiers::SHIFT, state.shift_key());
    modifiers.set(Modifiers::ALT, state.alt_key());
    modifiers.set(Modifiers::META, state.super_key());
    modifiers
}

#[cfg(test)]
mod tests {
    use vb_engine::keyboard::Code;
    use winit::event::DeviceId;
    use winit::keyboard::{KeyCode, NamedKey as WinitNamedKey, PhysicalKey};

    use super::*;

    fn moved(x: f64, y: f64) -> WindowEvent {
        WindowEvent::CursorMoved {
            device_id: DeviceId::dummy(),
            position: PhysicalPosition::new(x, y),
        }
    }

    fn left_click(state: ElementState) -> WindowEvent {
        WindowEvent::MouseInput {
            device_id: DeviceId::dummy(),
            state,
            button: MouseButton::Left,
        }
    }

    fn wheel(delta: MouseScrollDelta) -> WindowEvent {
        WindowEvent::MouseWheel {
            device_id: DeviceId::dummy(),
            delta,
            phase: winit::event::TouchPhase::Moved,
        }
    }

    #[test]
    fn click_uses_last_pointer_position() {
        let mut translator = InputTranslator::default();
        translator.translate(&moved(12.0, 34.0));
        assert_eq!(
            translator.translate(&left_click(ElementState::Pressed)),
            Some(EngineInput::PointerButton {
                button: PointerButton::Primary,
                state: ButtonState::Pressed,
                point: ViewportPoint { x: 12.0, y: 34.0 },
            })
        );
    }

    #[test]
    fn page_top_offsets_the_pointer() {
        let mut translator = InputTranslator::default();
        translator.set_page_top(40.0);
        assert_eq!(
            translator.translate(&moved(5.0, 50.0)),
            Some(EngineInput::PointerMoved(ViewportPoint { x: 5.0, y: 10.0 }))
        );
    }

    #[test]
    fn pointer_over_toolbar_is_outside_the_page() {
        let mut translator = InputTranslator::default();
        translator.set_page_top(40.0);
        assert_eq!(translator.translate(&moved(5.0, 10.0)), None);
        assert_eq!(
            translator.translate(&left_click(ElementState::Pressed)),
            None
        );

        translator.translate(&moved(5.0, 60.0));
        assert_eq!(
            translator.translate(&moved(5.0, 39.0)),
            Some(EngineInput::PointerLeft)
        );
        assert_eq!(translator.translate(&moved(5.0, 20.0)), None);
        let delta = MouseScrollDelta::LineDelta(0.0, 1.0);
        assert_eq!(translator.translate(&wheel(delta)), None);
    }

    #[test]
    fn click_and_scroll_without_pointer_are_dropped() {
        let mut translator = InputTranslator::default();
        assert_eq!(
            translator.translate(&left_click(ElementState::Pressed)),
            None
        );
        let delta = MouseScrollDelta::LineDelta(0.0, 1.0);
        assert_eq!(translator.translate(&wheel(delta)), None);
    }

    #[test]
    fn leaving_clears_pointer_once() {
        let mut translator = InputTranslator::default();
        let left = WindowEvent::CursorLeft {
            device_id: DeviceId::dummy(),
        };
        translator.translate(&moved(1.0, 1.0));
        assert_eq!(translator.translate(&left), Some(EngineInput::PointerLeft));
        assert_eq!(translator.translate(&left), None);
        assert_eq!(
            translator.translate(&left_click(ElementState::Released)),
            None
        );
    }

    #[test]
    fn wheel_kinds_are_kept_apart() {
        assert_eq!(
            scroll_delta(MouseScrollDelta::LineDelta(0.0, -1.5)),
            ScrollDelta::Lines { x: 0.0, y: -1.5 }
        );
        assert_eq!(
            scroll_delta(MouseScrollDelta::PixelDelta(PhysicalPosition::new(
                2.0, 3.0
            ))),
            ScrollDelta::Pixels { x: 2.0, y: 3.0 }
        );
    }

    #[test]
    fn every_mouse_button_maps() {
        assert_eq!(pointer_button(MouseButton::Left), PointerButton::Primary);
        assert_eq!(pointer_button(MouseButton::Right), PointerButton::Secondary);
        assert_eq!(
            pointer_button(MouseButton::Middle),
            PointerButton::Auxiliary
        );
        assert_eq!(pointer_button(MouseButton::Back), PointerButton::Back);
        assert_eq!(pointer_button(MouseButton::Forward), PointerButton::Forward);
        assert_eq!(
            pointer_button(MouseButton::Other(8)),
            PointerButton::Other(8)
        );
    }

    #[test]
    fn characters_keep_their_text() {
        let key = WinitKey::Character("á".into());
        assert_eq!(logical_key(&key), Key::Character("á".to_owned()));
    }

    #[test]
    fn dead_and_unknown_keys_are_unidentified() {
        let unidentified = Key::Named(NamedKey::Unidentified);
        assert_eq!(logical_key(&WinitKey::Dead(Some('´'))), unidentified);
        assert_eq!(logical_key(&WinitKey::Dead(None)), unidentified);
    }

    #[test]
    fn named_keys_map() {
        let enter = WinitKey::Named(WinitNamedKey::Enter);
        let super_key = WinitKey::Named(WinitNamedKey::Super);
        assert_eq!(logical_key(&enter), Key::Named(NamedKey::Enter));
        assert_eq!(logical_key(&super_key), Key::Named(NamedKey::Meta));
    }

    #[test]
    fn physical_codes_map() {
        assert_eq!(code::code(PhysicalKey::Code(KeyCode::KeyA)), Code::KeyA);
        assert_eq!(
            code::code(PhysicalKey::Code(KeyCode::SuperLeft)),
            Code::MetaLeft
        );
        // ABNT2 has an extra key next to left Shift, reported as IntlBackslash.
        let intl = PhysicalKey::Code(KeyCode::IntlBackslash);
        assert_eq!(code::code(intl), Code::IntlBackslash);
    }

    #[test]
    fn modifiers_map() {
        let state = ModifiersState::CONTROL | ModifiersState::SHIFT;
        assert_eq!(modifiers(state), Modifiers::CONTROL | Modifiers::SHIFT);
        assert_eq!(modifiers(ModifiersState::SUPER), Modifiers::META);
        assert_eq!(modifiers(ModifiersState::empty()), Modifiers::empty());
    }

    #[test]
    fn locations_and_states_map() {
        assert_eq!(location(KeyLocation::Numpad), Location::Numpad);
        assert_eq!(location(KeyLocation::Right), Location::Right);
        assert_eq!(key_state(ElementState::Released), KeyState::Up);
    }
}
