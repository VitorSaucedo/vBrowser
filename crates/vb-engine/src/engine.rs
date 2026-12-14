//! Owns the Servo instance, the rendering surfaces and the web view.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use euclid::Scale;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use servo::{Servo, ServoBuilder, WebView, WebViewBuilder, WebViewDelegate};

use crate::rendering::Surfaces;
use crate::{
    EngineError, EngineInput, EngineWaker, PageCompositor, PageState, ScaleFactor, SurfaceSize,
    WebAddress,
};

/// The browser engine attached to one native window.
///
/// Must be created and used on the UI thread after the window exists. Each frame:
/// [`Engine::paint_page`], draw the UI with [`Engine::page_compositor`] inside it,
/// then [`Engine::present`].
pub struct Engine {
    servo: Servo,
    surfaces: Surfaces,
    delegate: Rc<ViewDelegate>,
    webview: Option<WebView>,
    page_size: Cell<Option<SurfaceSize>>,
}

impl Engine {
    /// Starts Servo and binds it to `window`.
    ///
    /// `request_redraw` runs on the UI thread whenever the page has a new frame or
    /// its state (URL, title, loading, history) changed.
    pub fn new<W>(
        window: &W,
        size: SurfaceSize,
        waker: EngineWaker,
        request_redraw: impl Fn() + 'static,
    ) -> Result<Self, EngineError>
    where
        W: HasDisplayHandle + HasWindowHandle,
    {
        install_crypto_provider();
        let surfaces = Surfaces::new(window, size)?;

        let servo = ServoBuilder::default()
            .event_loop_waker(Box::new(waker))
            .build();
        servo.setup_logging();

        Ok(Self {
            servo,
            surfaces,
            delegate: Rc::new(ViewDelegate {
                request_redraw: Box::new(request_redraw),
            }),
            webview: None,
            page_size: Cell::new(None),
        })
    }

    /// Opens `address` in a new web view, replacing any page shown before.
    pub fn open(&mut self, address: WebAddress, scale: ScaleFactor) {
        let delegate: Rc<dyn WebViewDelegate> = self.delegate.clone();
        let webview = WebViewBuilder::new(&self.servo, self.surfaces.page())
            .url(address.into_url())
            .hidpi_scale_factor(Scale::new(scale.get()))
            .delegate(delegate)
            .build();
        self.webview = Some(webview);
    }

    /// Navigates the current web view to `address`.
    pub fn load(&self, address: WebAddress) {
        if let Some(webview) = &self.webview {
            webview.load(address.into_url());
        }
    }

    /// Goes one step back in history, if possible.
    pub fn go_back(&self) {
        if let Some(webview) = self
            .webview
            .as_ref()
            .filter(|webview| webview.can_go_back())
        {
            webview.go_back(1);
        }
    }

    /// Goes one step forward in history, if possible.
    pub fn go_forward(&self) {
        if let Some(webview) = self
            .webview
            .as_ref()
            .filter(|webview| webview.can_go_forward())
        {
            webview.go_forward(1);
        }
    }

    /// Reloads the current page.
    pub fn reload(&self) {
        if let Some(webview) = &self.webview {
            webview.reload();
        }
    }

    /// What the UI should show about the current page.
    pub fn page_state(&self) -> Option<PageState> {
        self.webview.as_ref().map(PageState::of)
    }

    /// Lets Servo process pending work. Call after every wake-up and window event.
    pub fn spin(&self) {
        self.servo.spin_event_loop();
    }

    /// The GL function table the UI must use to draw into the same window.
    pub fn gl(&self) -> Arc<glow::Context> {
        self.surfaces.gl()
    }

    /// Makes the window's GL context current, for UI setup and teardown.
    pub fn make_gl_current(&self) -> Result<(), EngineError> {
        self.surfaces.make_current()
    }

    /// Renders the page's latest frame into its offscreen framebuffer.
    pub fn paint_page(&self) -> Result<(), EngineError> {
        self.surfaces.make_current()?;
        if let Some(webview) = &self.webview {
            webview.paint();
        }
        Ok(())
    }

    /// A copier that draws the page into the window; see [`PageCompositor`].
    ///
    /// Call it after [`Engine::resize_page`] in the same frame: a resize replaces
    /// the page framebuffer, and a compositor taken before it would copy from a
    /// deleted one.
    pub fn page_compositor(&self) -> Option<PageCompositor> {
        self.surfaces.compositor()
    }

    /// Draws the window: binds its framebuffer, runs `draw_ui`, and presents.
    pub fn present(&self, draw_ui: impl FnOnce()) -> Result<(), EngineError> {
        self.surfaces.present(draw_ui)
    }

    /// Follows a change in the window's inner size.
    pub fn resize_window(&self, size: SurfaceSize) {
        self.surfaces.resize_window(size);
    }

    /// Sets the size of the area the page occupies (the window minus the toolbar).
    pub fn resize_page(&self, size: SurfaceSize) {
        if size.is_empty() || self.page_size.get() == Some(size) {
            return;
        }
        if let Some(webview) = &self.webview {
            webview.resize(size.into());
            self.page_size.set(Some(size));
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
    request_redraw: Box<dyn Fn()>,
}

impl WebViewDelegate for ViewDelegate {
    fn notify_new_frame_ready(&self, _webview: WebView) {
        (self.request_redraw)();
    }

    fn notify_url_changed(&self, _webview: WebView, _url: url::Url) {
        (self.request_redraw)();
    }

    fn notify_page_title_changed(&self, _webview: WebView, _title: Option<String>) {
        (self.request_redraw)();
    }

    fn notify_load_status_changed(&self, _webview: WebView, _status: servo::LoadStatus) {
        (self.request_redraw)();
    }

    fn notify_history_changed(&self, _webview: WebView, _entries: Vec<url::Url>, _current: usize) {
        (self.request_redraw)();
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
