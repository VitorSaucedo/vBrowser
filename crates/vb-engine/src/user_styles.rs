//! Styles the browser adds to every page, below the page's own (the CSS
//! "user" origin).

use std::rc::Rc;

use servo::user_contents::UserStyleSheet;
use servo::{Servo, UserContentManager};
use url::Url;

/// Pages that do not declare `color-scheme` are light, whatever the
/// browser's theme. Servo 0.9.0 otherwise resolves the default text color
/// (`CanvasText`) to the dark theme's while the page stays white, leaving
/// pages without colors of their own light gray on white. A page that
/// declares `color-scheme` overrides this.
const CSS: &str = ":root { color-scheme: light; }";

/// Where the stylesheet says it comes from, for Servo's diagnostics.
const ORIGIN: &str = "vbrowser://engine/user-styles.css";

/// A content manager holding the browser's user styles, to give every page.
pub(crate) fn manager(servo: &Servo) -> Rc<UserContentManager> {
    let manager = UserContentManager::new(servo);
    match Url::parse(ORIGIN) {
        Ok(url) => manager.add_stylesheet(Rc::new(UserStyleSheet::new(CSS.to_owned(), url))),
        Err(error) => tracing::error!(%error, "invalid user stylesheet address"),
    }
    Rc::new(manager)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origin_is_a_valid_address() {
        assert!(Url::parse(ORIGIN).is_ok());
    }
}
