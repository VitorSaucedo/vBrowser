//! Browser keyboard shortcuts, handled before keys reach the page.

use winit::keyboard::{Key, ModifiersState, NamedKey};

use crate::zoom::ZoomStep;

/// A browser command bound to a key combination.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Command {
    NewTab,
    /// Opens a separate window with a temporary profile (Ctrl+Shift+N).
    NewPrivateWindow,
    CloseTab,
    NextTab,
    PreviousTab,
    FocusAddress,
    /// Opens the settings page in a new tab (Ctrl+,).
    OpenSettings,
    /// Opens the history page in a new tab (Ctrl+H).
    OpenHistory,
    /// Opens the bookmarks page in a new tab (Ctrl+Shift+O).
    OpenBookmarks,
    /// Bookmarks the page, or removes its bookmark (Ctrl+D).
    ToggleBookmark,
    /// Opens the find bar, or focuses it (Ctrl+F).
    Find,
    /// Goes to the next match, opening the find bar if needed (F3).
    FindNext,
    /// Goes to the previous match (Shift+F3).
    FindPrevious,
    /// Reloads the page (F5, Ctrl+R).
    Reload,
    /// Stops loading the page (Esc, only while it loads).
    Stop,
    /// Goes back in the page's history (Alt+Left).
    Back,
    /// Goes forward in the page's history (Alt+Right).
    Forward,
    /// Opens the most recently closed tab again (Ctrl+Shift+T).
    ReopenClosedTab,
    /// Activates the tab at this position, 0 the leftmost (Ctrl+1..8).
    GoToTab(usize),
    /// Activates the rightmost tab (Ctrl+9).
    GoToLastTab,
    /// Zooms the page (Ctrl+=, Ctrl+-, Ctrl+0).
    Zoom(ZoomStep),
    /// Turns the window's full screen on or off (F11).
    ToggleFullScreen,
    /// Takes a page out of the full screen it asked for (Esc).
    ExitPageFullScreen,
}

/// What decides whether some keys are shortcuts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Context {
    /// The active page is loading and the keyboard is the page's: Esc
    /// stops the load instead of reaching the page.
    pub(crate) can_stop: bool,
    /// A page is full screen: Esc takes it out.
    pub(crate) page_full_screen: bool,
}

/// The command for a key press, if it is a browser shortcut.
///
/// Ctrl shortcuts take Ctrl alone or Ctrl+Shift. Besides those, only
/// F5, F11, Alt+Left/Right and (while a page loads) Esc are taken: plain
/// typing and the page's other shortcuts are left alone.
pub(crate) fn command(key: &Key, modifiers: ModifiersState, context: Context) -> Option<Command> {
    if modifiers.super_key() {
        return None;
    }
    let ctrl = modifiers.control_key();
    let alt = modifiers.alt_key();
    let shift = modifiers.shift_key();
    match (ctrl, alt) {
        (true, false) => ctrl_command(key, shift),
        (false, true) if !shift => alt_command(key),
        (false, false) => plain_command(key, shift, context),
        _ => None,
    }
}

fn ctrl_command(key: &Key, shift: bool) -> Option<Command> {
    match key {
        Key::Named(NamedKey::Tab) if shift => Some(Command::PreviousTab),
        Key::Named(NamedKey::Tab) | Key::Named(NamedKey::PageDown) => Some(Command::NextTab),
        Key::Named(NamedKey::PageUp) => Some(Command::PreviousTab),
        Key::Character(text) => ctrl_character(&text.to_lowercase(), shift),
        _ => None,
    }
}

fn ctrl_character(text: &str, shift: bool) -> Option<Command> {
    // Keys whose character needs Shift on some layouts (`+` is Shift+= on
    // US and pt-BR keyboards) count with or without it.
    match text {
        "=" | "+" => return Some(Command::Zoom(ZoomStep::In)),
        "-" | "_" => return Some(Command::Zoom(ZoomStep::Out)),
        _ => {}
    }
    if shift {
        return match text {
            "t" => Some(Command::ReopenClosedTab),
            "n" => Some(Command::NewPrivateWindow),
            "o" => Some(Command::OpenBookmarks),
            "g" => Some(Command::FindPrevious),
            // There is no reload that skips the cache in Servo 0.9.0.
            "r" => Some(Command::Reload),
            _ => None,
        };
    }
    match text {
        "t" => Some(Command::NewTab),
        "w" => Some(Command::CloseTab),
        "l" => Some(Command::FocusAddress),
        "," => Some(Command::OpenSettings),
        "h" => Some(Command::OpenHistory),
        "d" => Some(Command::ToggleBookmark),
        "f" => Some(Command::Find),
        "g" => Some(Command::FindNext),
        "r" => Some(Command::Reload),
        "0" => Some(Command::Zoom(ZoomStep::Reset)),
        "9" => Some(Command::GoToLastTab),
        digit => {
            let position: usize = digit.parse().ok().filter(|n| (1..=8).contains(n))?;
            Some(Command::GoToTab(position - 1))
        }
    }
}

fn alt_command(key: &Key) -> Option<Command> {
    match key {
        Key::Named(NamedKey::ArrowLeft) => Some(Command::Back),
        Key::Named(NamedKey::ArrowRight) => Some(Command::Forward),
        Key::Character(text) if text.eq_ignore_ascii_case("d") => Some(Command::FocusAddress),
        _ => None,
    }
}

/// Keys without Ctrl or Alt (Shift allowed for Shift+F5 and Shift+F3).
fn plain_command(key: &Key, shift: bool, context: Context) -> Option<Command> {
    match key {
        Key::Named(NamedKey::F3) if shift => Some(Command::FindPrevious),
        Key::Named(NamedKey::F3) => Some(Command::FindNext),
        Key::Named(NamedKey::F5) => Some(Command::Reload),
        Key::Named(NamedKey::F6) if !shift => Some(Command::FocusAddress),
        Key::Named(NamedKey::F11) => Some(Command::ToggleFullScreen),
        Key::Named(NamedKey::Escape) if context.page_full_screen => {
            Some(Command::ExitPageFullScreen)
        }
        Key::Named(NamedKey::Escape) if context.can_stop => Some(Command::Stop),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CTRL: ModifiersState = ModifiersState::CONTROL;
    const NONE: ModifiersState = ModifiersState::empty();
    const IDLE: Context = Context {
        can_stop: false,
        page_full_screen: false,
    };

    fn character(text: &str) -> Key {
        Key::Character(text.into())
    }

    fn named(key: NamedKey) -> Key {
        Key::Named(key)
    }

    fn ctrl(text: &str) -> Option<Command> {
        command(&character(text), CTRL, IDLE)
    }

    #[test]
    fn ctrl_letters_map_to_commands() {
        assert_eq!(ctrl("t"), Some(Command::NewTab));
        assert_eq!(ctrl("w"), Some(Command::CloseTab));
        assert_eq!(ctrl("l"), Some(Command::FocusAddress));
        assert_eq!(ctrl(","), Some(Command::OpenSettings));
        assert_eq!(ctrl("h"), Some(Command::OpenHistory));
        assert_eq!(ctrl("d"), Some(Command::ToggleBookmark));
        assert_eq!(ctrl("f"), Some(Command::Find));
        assert_eq!(ctrl("g"), Some(Command::FindNext));
        assert_eq!(ctrl("r"), Some(Command::Reload));
        // Caps Lock reports upper case.
        assert_eq!(ctrl("T"), Some(Command::NewTab));
    }

    #[test]
    fn ctrl_shift_letters() {
        let ctrl_shift = CTRL | ModifiersState::SHIFT;
        let reopen = command(&character("T"), ctrl_shift, IDLE);
        assert_eq!(reopen, Some(Command::ReopenClosedTab));
        let private = command(&character("N"), ctrl_shift, IDLE);
        assert_eq!(private, Some(Command::NewPrivateWindow));
        let find_prev = command(&character("G"), ctrl_shift, IDLE);
        assert_eq!(find_prev, Some(Command::FindPrevious));
        let reload = command(&character("R"), ctrl_shift, IDLE);
        assert_eq!(reload, Some(Command::Reload));
        let bookmarks = command(&character("O"), ctrl_shift, IDLE);
        assert_eq!(bookmarks, Some(Command::OpenBookmarks));
        assert_eq!(command(&character("W"), ctrl_shift, IDLE), None);
    }

    #[test]
    fn tab_cycling() {
        let tab = named(NamedKey::Tab);
        let shift = CTRL | ModifiersState::SHIFT;
        assert_eq!(command(&tab, CTRL, IDLE), Some(Command::NextTab));
        assert_eq!(command(&tab, shift, IDLE), Some(Command::PreviousTab));
        let page_down = named(NamedKey::PageDown);
        let page_up = named(NamedKey::PageUp);
        assert_eq!(command(&page_down, CTRL, IDLE), Some(Command::NextTab));
        assert_eq!(command(&page_up, CTRL, IDLE), Some(Command::PreviousTab));
    }

    #[test]
    fn ctrl_digits_pick_a_tab() {
        assert_eq!(ctrl("1"), Some(Command::GoToTab(0)));
        assert_eq!(ctrl("8"), Some(Command::GoToTab(7)));
        assert_eq!(ctrl("9"), Some(Command::GoToLastTab));
        assert_eq!(ctrl("0"), Some(Command::Zoom(ZoomStep::Reset)));
    }

    #[test]
    fn zoom_keys_work_with_or_without_shift() {
        let ctrl_shift = CTRL | ModifiersState::SHIFT;
        assert_eq!(ctrl("="), Some(Command::Zoom(ZoomStep::In)));
        assert_eq!(ctrl("+"), Some(Command::Zoom(ZoomStep::In)));
        let plus = command(&character("+"), ctrl_shift, IDLE);
        assert_eq!(plus, Some(Command::Zoom(ZoomStep::In)));
        assert_eq!(ctrl("-"), Some(Command::Zoom(ZoomStep::Out)));
    }

    #[test]
    fn function_keys() {
        let f5 = named(NamedKey::F5);
        assert_eq!(command(&f5, NONE, IDLE), Some(Command::Reload));
        assert_eq!(
            command(&f5, ModifiersState::SHIFT, IDLE),
            Some(Command::Reload)
        );
        let f3 = command(&named(NamedKey::F3), NONE, IDLE);
        assert_eq!(f3, Some(Command::FindNext));
        let shift_f3 = command(&named(NamedKey::F3), ModifiersState::SHIFT, IDLE);
        assert_eq!(shift_f3, Some(Command::FindPrevious));
        let f6 = command(&named(NamedKey::F6), NONE, IDLE);
        assert_eq!(f6, Some(Command::FocusAddress));
        let f11 = command(&named(NamedKey::F11), NONE, IDLE);
        assert_eq!(f11, Some(Command::ToggleFullScreen));
    }

    #[test]
    fn alt_arrows_move_through_history() {
        let alt = ModifiersState::ALT;
        let left = command(&named(NamedKey::ArrowLeft), alt, IDLE);
        let right = command(&named(NamedKey::ArrowRight), alt, IDLE);
        assert_eq!(left, Some(Command::Back));
        assert_eq!(right, Some(Command::Forward));
        assert_eq!(
            command(&character("d"), alt, IDLE),
            Some(Command::FocusAddress)
        );
        // Plain arrows move through the page or the text.
        assert_eq!(command(&named(NamedKey::ArrowLeft), NONE, IDLE), None);
        let alt_shift = alt | ModifiersState::SHIFT;
        assert_eq!(command(&named(NamedKey::ArrowLeft), alt_shift, IDLE), None);
    }

    #[test]
    fn escape_stops_only_a_loading_page() {
        let escape = named(NamedKey::Escape);
        let loading = Context {
            can_stop: true,
            ..IDLE
        };
        assert_eq!(command(&escape, NONE, loading), Some(Command::Stop));
        assert_eq!(command(&escape, NONE, IDLE), None);
    }

    #[test]
    fn escape_leaves_a_full_screen_page_first() {
        let escape = named(NamedKey::Escape);
        let full = Context {
            can_stop: true,
            page_full_screen: true,
        };
        let exit = command(&escape, NONE, full);
        assert_eq!(exit, Some(Command::ExitPageFullScreen));
    }

    #[test]
    fn keys_without_modifiers_go_to_the_page() {
        assert_eq!(command(&character("t"), NONE, IDLE), None);
        assert_eq!(command(&character("1"), NONE, IDLE), None);
        let tab = named(NamedKey::Tab);
        assert_eq!(command(&tab, ModifiersState::SHIFT, IDLE), None);
    }

    #[test]
    fn other_modifier_combinations_go_to_the_page() {
        let ctrl_alt = CTRL | ModifiersState::ALT;
        let ctrl_super = CTRL | ModifiersState::SUPER;
        assert_eq!(command(&character("t"), ctrl_alt, IDLE), None);
        assert_eq!(command(&character("t"), ctrl_super, IDLE), None);
        let super_f5 = command(&named(NamedKey::F5), ModifiersState::SUPER, IDLE);
        assert_eq!(super_f5, None);
        assert_eq!(command(&character("a"), ModifiersState::ALT, IDLE), None);
        assert_eq!(ctrl("c"), None);
    }
}
