//! Browser keyboard shortcuts, handled before keys reach the page.

use winit::keyboard::{Key, ModifiersState, NamedKey};

/// A browser command bound to a key combination.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Command {
    NewTab,
    CloseTab,
    NextTab,
    PreviousTab,
    FocusAddress,
    /// Opens the settings page in a new tab (Ctrl+,).
    OpenSettings,
    /// Opens the history page in a new tab (Ctrl+H).
    OpenHistory,
}

/// The command for a key press, if it is a browser shortcut.
///
/// Every shortcut uses Ctrl (and only Ctrl, plus Shift where noted), so plain
/// typing and the page's own Alt/Super shortcuts are never taken.
pub(crate) fn command(key: &Key, modifiers: ModifiersState) -> Option<Command> {
    if !modifiers.control_key() || modifiers.alt_key() || modifiers.super_key() {
        return None;
    }
    let shift = modifiers.shift_key();
    match key {
        Key::Named(NamedKey::Tab) if shift => Some(Command::PreviousTab),
        Key::Named(NamedKey::Tab) | Key::Named(NamedKey::PageDown) => Some(Command::NextTab),
        Key::Named(NamedKey::PageUp) => Some(Command::PreviousTab),
        Key::Character(text) if !shift => match text.to_lowercase().as_str() {
            "t" => Some(Command::NewTab),
            "w" => Some(Command::CloseTab),
            "l" => Some(Command::FocusAddress),
            "," => Some(Command::OpenSettings),
            "h" => Some(Command::OpenHistory),
            _ => None,
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CTRL: ModifiersState = ModifiersState::CONTROL;

    fn character(text: &str) -> Key {
        Key::Character(text.into())
    }

    #[test]
    fn ctrl_letters_map_to_commands() {
        assert_eq!(command(&character("t"), CTRL), Some(Command::NewTab));
        assert_eq!(command(&character("w"), CTRL), Some(Command::CloseTab));
        assert_eq!(command(&character("l"), CTRL), Some(Command::FocusAddress));
        assert_eq!(command(&character(","), CTRL), Some(Command::OpenSettings));
        assert_eq!(command(&character("h"), CTRL), Some(Command::OpenHistory));
        // Caps Lock reports upper case.
        assert_eq!(command(&character("T"), CTRL), Some(Command::NewTab));
    }

    #[test]
    fn tab_cycling() {
        let tab = Key::Named(NamedKey::Tab);
        let shift = CTRL | ModifiersState::SHIFT;
        assert_eq!(command(&tab, CTRL), Some(Command::NextTab));
        assert_eq!(command(&tab, shift), Some(Command::PreviousTab));
        let page_down = Key::Named(NamedKey::PageDown);
        let page_up = Key::Named(NamedKey::PageUp);
        assert_eq!(command(&page_down, CTRL), Some(Command::NextTab));
        assert_eq!(command(&page_up, CTRL), Some(Command::PreviousTab));
    }

    #[test]
    fn keys_without_ctrl_go_to_the_page() {
        assert_eq!(command(&character("t"), ModifiersState::empty()), None);
        assert_eq!(
            command(&Key::Named(NamedKey::Tab), ModifiersState::SHIFT),
            None
        );
    }

    #[test]
    fn other_modifier_combinations_go_to_the_page() {
        let ctrl_alt = CTRL | ModifiersState::ALT;
        let ctrl_super = CTRL | ModifiersState::SUPER;
        let ctrl_shift = CTRL | ModifiersState::SHIFT;
        assert_eq!(command(&character("t"), ctrl_alt), None);
        assert_eq!(command(&character("t"), ctrl_super), None);
        // Ctrl+Shift+T (reopen closed tab) is not implemented yet.
        assert_eq!(command(&character("T"), ctrl_shift), None);
        assert_eq!(command(&character("c"), CTRL), None);
    }
}
