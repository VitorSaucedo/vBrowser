//! Log output: Servo's logger prints to the terminal, filtered by `RUST_LOG`.
//!
//! Servo installs the process logger (`Servo::setup_logging`) and also feeds
//! warnings and errors to its constellation for crash reports, so the browser
//! keeps that logger and only chooses its default filter. Our `tracing` events
//! reach it through tracing's `log` feature.

/// Filter used when the user did not set `RUST_LOG`: errors from Servo,
/// information from the browser's own crates, and nothing from the Servo
/// modules that print the full address of every blocked script (RUST-06).
const DEFAULT_FILTER: &str = "error,\
    vbrowser=info,vb_engine=info,vb_shield=info,vb_tabs=info,\
    script::dom::html::scripting::htmlscriptelement=off,\
    script::scripting::script_module=off";

/// Sets `RUST_LOG` to [`DEFAULT_FILTER`] unless the user already set it.
///
/// Must be the first thing `main` does, while the process has a single thread.
pub(crate) fn set_default_filter() {
    if std::env::var_os("RUST_LOG").is_some() {
        return;
    }
    // Approved exception to RUST-05: `set_var` is unsafe in edition 2024
    // because other threads could read the environment at the same time.
    // SAFETY: called at the start of `main`, before the event loop, Servo or
    // any other thread exists, so nothing can read the environment concurrently.
    #[allow(unsafe_code)]
    unsafe {
        std::env::set_var("RUST_LOG", DEFAULT_FILTER);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_filter_has_well_formed_directives() {
        for directive in DEFAULT_FILTER.split(',') {
            let (target, level) = directive.split_once('=').unwrap_or(("", directive));
            assert!(
                ["error", "warn", "info", "debug", "trace", "off"].contains(&level),
                "{directive:?}"
            );
            assert!(!target.contains(char::is_whitespace), "{directive:?}");
        }
    }

    #[test]
    fn every_browser_crate_logs_information() {
        for target in ["vbrowser", "vb_engine", "vb_shield", "vb_tabs"] {
            assert!(
                DEFAULT_FILTER.contains(&format!("{target}=info")),
                "{target}"
            );
        }
    }
}
