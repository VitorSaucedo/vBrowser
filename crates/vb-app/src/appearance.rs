//! Light or dark: the user's choice, or the system's preference (ADR 0019).
//!
//! On Windows winit reports the system theme. On Linux it does not, so the
//! preference is read from the xdg-desktop-portal setting
//! `org.freedesktop.appearance color-scheme`, through `busctl` (systemd's
//! D-Bus tool, present on every target distribution) rather than a D-Bus
//! library. It is read at start and whenever the window gets focus back.

use std::process::{Command, Stdio};

use vb_storage::Appearance;
use vb_theme::Scheme;
use winit::window::{Theme, Window};

/// The scheme to use: the user's choice, or the system's preference (light
/// when it is unknown).
pub(crate) fn scheme(choice: Appearance, system: Option<Scheme>) -> Scheme {
    match choice {
        Appearance::Light => Scheme::Light,
        Appearance::Dark => Scheme::Dark,
        Appearance::System => system.unwrap_or_default(),
    }
}

/// The system's light or dark preference, if it states one.
pub(crate) fn system_scheme(window: &Window) -> Option<Scheme> {
    if cfg!(target_os = "linux") {
        portal_scheme()
    } else {
        window.theme().map(from_winit)
    }
}

/// A theme winit reported (Windows sends `ThemeChanged`).
pub(crate) fn from_winit(theme: Theme) -> Scheme {
    match theme {
        Theme::Light => Scheme::Light,
        Theme::Dark => Scheme::Dark,
    }
}

/// Asks the desktop portal; `None` when it cannot be asked or has no
/// preference.
fn portal_scheme() -> Option<Scheme> {
    // `ReadOne` is the current call; `Read` is all that older portals offer.
    ["ReadOne", "Read"].into_iter().find_map(|method| {
        let output = Command::new("busctl")
            .args([
                "--user",
                "--timeout=1",
                "call",
                "org.freedesktop.portal.Desktop",
                "/org/freedesktop/portal/desktop",
                "org.freedesktop.portal.Settings",
                method,
                "ss",
                "org.freedesktop.appearance",
                "color-scheme",
            ])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output();
        match output {
            Ok(output) if output.status.success() => {
                parse_portal(&String::from_utf8_lossy(&output.stdout))
            }
            Ok(_) => None,
            Err(error) => {
                tracing::debug!(%error, "could not ask the desktop for its color scheme");
                None
            }
        }
    })
}

/// Reads `busctl`'s answer: the value is a `u` (0 no preference, 1 dark,
/// 2 light) inside one variant (`v u 1`) or two (`v v u 1`, from `Read`).
fn parse_portal(output: &str) -> Option<Scheme> {
    let tokens: Vec<&str> = output.split_whitespace().collect();
    let (value, signature) = tokens.split_last()?;
    let wrappers = signature.split_last()?.1;
    let well_formed = signature.last() == Some(&"u") && wrappers.iter().all(|token| *token == "v");
    match (well_formed, *value) {
        (true, "1") => Some(Scheme::Dark),
        (true, "2") => Some(Scheme::Light),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fixed_choice_ignores_the_system() {
        assert_eq!(scheme(Appearance::Dark, Some(Scheme::Light)), Scheme::Dark);
        assert_eq!(scheme(Appearance::Light, Some(Scheme::Dark)), Scheme::Light);
    }

    #[test]
    fn system_choice_follows_it_and_is_light_when_unknown() {
        assert_eq!(scheme(Appearance::System, Some(Scheme::Dark)), Scheme::Dark);
        assert_eq!(scheme(Appearance::System, None), Scheme::Light);
    }

    #[test]
    fn portal_answers_are_read() {
        assert_eq!(parse_portal("v u 1\n"), Some(Scheme::Dark));
        assert_eq!(parse_portal("v u 2"), Some(Scheme::Light));
        assert_eq!(parse_portal("v v u 1\n"), Some(Scheme::Dark));
    }

    #[test]
    fn no_preference_and_odd_answers_are_unknown() {
        assert_eq!(parse_portal("v u 0"), None);
        assert_eq!(parse_portal(""), None);
        assert_eq!(parse_portal("1"), None);
        assert_eq!(parse_portal("v s 1"), None);
        assert_eq!(parse_portal("x u 1"), None);
    }
}
