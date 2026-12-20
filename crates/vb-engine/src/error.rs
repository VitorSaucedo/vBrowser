//! Errors produced by the engine layer.

/// Everything that can go wrong while setting up or driving the engine.
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    /// The native window did not provide a usable display or window handle.
    #[error("the window did not provide a native handle")]
    WindowHandle(#[source] raw_window_handle::HandleError),

    /// The OpenGL surface for the window could not be created or activated.
    #[error("could not set up the rendering context: {0}")]
    RenderingContext(String),

    /// The directory for temporary page storage could not be created.
    #[error("could not create the temporary profile's directory")]
    TemporaryStorage(#[source] std::io::Error),

    /// The text is not a valid URL.
    #[error("invalid web address")]
    InvalidUrl(#[source] url::ParseError),

    /// The URL uses a scheme the browser does not open yet.
    #[error("unsupported URL scheme: {0}")]
    UnsupportedScheme(String),

    /// The HiDPI scale factor is not a finite, positive number.
    #[error("invalid scale factor: {0}")]
    InvalidScaleFactor(f64),
}
