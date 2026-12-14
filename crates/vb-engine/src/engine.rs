//! Owns the Servo instance, the window's rendering context and the web views.

use std::rc::Rc;

use euclid::Scale;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use servo::{
    RenderingContext, Servo, ServoBuilder, WebView, WebViewBuilder, WebViewDelegate,
    WindowRenderingContext,
};

use crate::{EngineError, EngineInput, EngineWaker, ScaleFactor, SurfaceSize, WebAddress};

/// The browser engine attached to one native window.
///
/// Must be created and used on the UI thread after the window exists.
pub struct Engine {
    servo: Servo,
    rendering_context: Rc<WindowRenderingContext>,
    delegate: Rc<ViewDelegate>,
    webview: Option<WebView>,
}

impl Engine {
    /// Starts Servo and binds it to `window`.
    ///
    /// `on_new_frame` runs on the UI thread whenever a new frame is ready; it
    /// should ask the window to redraw, which then calls [`Engine::paint`].
    pub fn new<W>(
        window: &W,
        size: SurfaceSize,
        waker: EngineWaker,
        on_new_frame: impl Fn() + 'static,
    ) -> Result<Self, EngineError>
    where
        W: HasDisplayHandle + HasWindowHandle,
    {
        install_crypto_provider();

        let display_handle = window.display_handle().map_err(EngineError::WindowHandle)?;
        let window_handle = window.window_handle().map_err(EngineError::WindowHandle)?;
        let rendering_context = Rc::new(
            WindowRenderingContext::new(display_handle, window_handle, size.into())
                .map_err(|error| EngineError::RenderingContext(format!("{error:?}")))?,
        );
        rendering_context
            .make_current()
            .map_err(|error| EngineError::RenderingContext(format!("{error:?}")))?;

        let servo = ServoBuilder::default()
            .event_loop_waker(Box::new(waker))
            .build();
        servo.setup_logging();

        Ok(Self {
            servo,
            rendering_context,
            delegate: Rc::new(ViewDelegate {
                on_new_frame: Box::new(on_new_frame),
            }),
            webview: None,
        })
    }

    /// Opens `address` in the engine's web view, replacing any page shown before.
    pub fn open(&mut self, address: WebAddress, scale: ScaleFactor) {
        let rendering_context: Rc<dyn RenderingContext> = self.rendering_context.clone();
        let delegate: Rc<dyn WebViewDelegate> = self.delegate.clone();
        let webview = WebViewBuilder::new(&self.servo, rendering_context)
            .url(address.into_url())
            .hidpi_scale_factor(Scale::new(scale.get()))
            .delegate(delegate)
            .build();
        self.webview = Some(webview);
    }

    /// Lets Servo process pending work. Call after every wake-up and window event.
    pub fn spin(&self) {
        self.servo.spin_event_loop();
    }

    /// Draws the current frame and presents it on the window.
    pub fn paint(&self) {
        if let Some(webview) = &self.webview {
            webview.paint();
            self.rendering_context.present();
        }
    }

    /// Follows a change in the window's inner size.
    pub fn resize(&self, size: SurfaceSize) {
        if let Some(webview) = &self.webview {
            webview.resize(size.into());
        }
    }

    /// Delivers one input event to the web view; ignored while no page is open.
    pub fn handle_input(&self, input: EngineInput) {
        if let Some(webview) = &self.webview {
            webview.notify_input_event(input.into_servo());
        }
    }

    /// Tells Servo whether the window has keyboard focus, so pages see focus and blur.
    pub fn set_focused(&self, focused: bool) {
        if let Some(webview) = &self.webview {
            webview.set_focused(focused);
        }
    }

    /// Follows a change in the window's HiDPI scale factor.
    pub fn set_scale_factor(&self, scale: ScaleFactor) {
        if let Some(webview) = &self.webview {
            webview.set_hidpi_scale_factor(Scale::new(scale.get()));
        }
    }
}

/// Receives Servo's per-view notifications on the UI thread.
struct ViewDelegate {
    on_new_frame: Box<dyn Fn()>,
}

impl WebViewDelegate for ViewDelegate {
    fn notify_new_frame_ready(&self, _webview: WebView) {
        (self.on_new_frame)();
    }
}

/// Servo's TLS stack needs a process-wide rustls provider; servoshell installs the same one.
fn install_crypto_provider() {
    if rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .is_err()
    {
        tracing::debug!("rustls crypto provider was already installed");
    }
}
