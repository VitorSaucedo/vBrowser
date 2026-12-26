//! Owns the Servo instance, the rendering surfaces and the open pages.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use euclid::Scale;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use servo::{Servo, ServoBuilder, WebView, WebViewBuilder, WebViewDelegate};
use url::Url;

mod find;
mod navigation;
mod page_settings;

use crate::api::InternalApi;
use crate::input::keyboard::Modifiers;
use crate::internal;
use crate::pages::Pages;
use crate::popups::Activation;
use crate::rendering::Surfaces;
use crate::temporary::TemporaryDir;
use crate::{
    ButtonState, ControlAnswer, ControlChange, ControlId, ElementHider, EngineConfig, EngineError,
    EngineEvent, EngineInput, EngineWaker, InternalPages, PageCompositor, PageCursor, PageId,
    PageState, PointerButton, RequestFilter, ScaleFactor, SurfaceSize, SuspendedPage,
    ViewportPoint, WebAddress,
};

/// The browser engine attached to one native window, with any number of pages
/// (one per tab) of which at most one is active: shown, painted and receiving input.
///
/// Must be created and used on the UI thread after the window exists. Each frame:
/// [`Engine::paint_page`], draw the UI with [`Engine::page_compositor`] inside it,
/// then [`Engine::present`].
pub struct Engine {
    servo: Servo,
    surfaces: Surfaces,
    pages: Rc<Pages>,
    active: Option<PageId>,
    window_focused: bool,
    /// The last primary button press on a page, to repeat it once when
    /// Servo closes a `<select>` list it just opened.
    last_press: Cell<Option<Press>>,
    /// Modifier keys held, as the last key event reported them.
    keyboard: Cell<Modifiers>,
    /// Pages' data, if temporary. Last, so it is deleted only after Servo has
    /// shut down, which writes to it.
    _temporary: Option<TemporaryDir>,
}

/// A primary button press on a page.
#[derive(Debug, Clone, Copy)]
struct Press {
    page: PageId,
    point: ViewportPoint,
    at: Instant,
}

/// How old a press may be and still be repeated.
const REPEAT_PRESS_WITHIN: Duration = Duration::from_secs(1);

impl Engine {
    /// Starts Servo and binds it to `window`, with the size, scale and page
    /// storage in `config`.
    ///
    /// `request_redraw` runs on the UI thread whenever a page has a new frame,
    /// its state (URL, title, loading, history) changed, or an [`EngineEvent`]
    /// is waiting in [`Engine::take_events`]. `internal_pages` serves every
    /// `vbrowser://` address; `blocker` decides which subresources load and
    /// which page elements are hidden; `api` answers internal pages' calls
    /// (see [`InternalApi`]).
    pub fn new<W>(
        window: &W,
        config: EngineConfig,
        waker: EngineWaker,
        internal_pages: impl InternalPages,
        blocker: impl RequestFilter + ElementHider,
        api: impl InternalApi + 'static,
        request_redraw: impl Fn() + 'static,
    ) -> Result<Self, EngineError>
    where
        W: HasDisplayHandle + HasWindowHandle,
    {
        install_crypto_provider();
        let surfaces = Surfaces::new(window, config.size)?;

        let (opts, temporary) = config.storage.open()?;
        let servo = ServoBuilder::default()
            .opts(opts)
            .preferences(crate::preferences::servo_preferences())
            .event_loop_waker(Box::new(waker))
            .protocol_registry(internal::registry(internal_pages))
            .build();
        servo.setup_logging();

        let blocker = Rc::new(blocker);
        let pages = Rc::new(Pages::new(
            surfaces.page(),
            config.scale,
            Rc::clone(&blocker) as Rc<dyn RequestFilter>,
            blocker,
            Rc::new(api),
            crate::user_styles::manager(&servo),
            Box::new(request_redraw),
        ));
        Ok(Self {
            servo,
            surfaces,
            pages,
            active: None,
            window_focused: true,
            last_press: Cell::new(None),
            keyboard: Cell::new(Modifiers::empty()),
            _temporary: temporary,
        })
    }

    /// Opens `address` in a new, hidden page. Call [`Engine::activate_page`] to show it.
    pub fn open_page(&mut self, address: WebAddress) -> PageId {
        self.open_url(address.into_url())
    }

    /// Closes an inactive `page` to free its memory, keeping what is needed to
    /// reopen it with [`Engine::restore_page`]. Returns `None`, leaving the page
    /// open, for the active page or a page that has no address yet.
    pub fn suspend_page(&mut self, page: PageId) -> Option<SuspendedPage> {
        if self.active == Some(page) {
            return None;
        }
        let webview = self.pages.get(page)?;
        let suspended = SuspendedPage {
            url: crate::page::without_credentials(webview.url()?),
            title: webview.page_title(),
        };
        self.close_page(page);
        Some(suspended)
    }

    /// Reopens a suspended page as a new, hidden page at its last address.
    pub fn restore_page(&mut self, suspended: &SuspendedPage) -> PageId {
        self.open_url(suspended.url.clone())
    }

    fn open_url(&mut self, url: Url) -> PageId {
        let delegate: Rc<dyn WebViewDelegate> = self.pages.clone();
        let webview = WebViewBuilder::new(&self.servo, self.pages.page_context())
            .url(url)
            .user_content_manager(self.pages.user_content())
            .hidpi_scale_factor(Scale::new(self.pages.scale().get()))
            .delegate(delegate)
            .build();
        self.pages.insert(webview)
    }

    /// Shows `page` and gives it input; every other page is hidden, which also
    /// lets Servo throttle it. Returns `false` for unknown pages.
    pub fn activate_page(&mut self, page: PageId) -> bool {
        if self.pages.get(page).is_none() {
            return false;
        }
        for webview in self.pages.all() {
            if webview.id() == page.0 {
                webview.show();
                webview.set_focused(self.window_focused);
            } else {
                webview.hide();
                webview.set_focused(false);
            }
        }
        self.active = Some(page);
        true
    }

    /// Closes `page`. If it was active, no page is active until the next
    /// [`Engine::activate_page`].
    pub fn close_page(&mut self, page: PageId) {
        drop(self.pages.remove(page));
        if self.active == Some(page) {
            self.active = None;
        }
    }

    /// The page that is shown and receives input.
    pub fn active_page(&self) -> Option<PageId> {
        self.active
    }

    /// What the UI should show about `page`.
    pub fn page_state(&self, page: PageId) -> Option<PageState> {
        let blocked = self.pages.blocked(page);
        self.pages
            .get(page)
            .map(|webview| PageState::of(&webview, blocked))
    }

    /// Page events (opened or closed by content) since the last call.
    pub fn take_events(&self) -> Vec<EngineEvent> {
        self.pages.take_events()
    }

    /// Lets Servo process pending work. Call after every wake-up and window event.
    pub fn spin(&self) {
        self.servo.spin_event_loop();
        self.pages.run_cosmetics();
        if let Some(page) = self.pages.take_select_reopen() {
            self.repeat_press(page);
        }
    }

    /// Repeats the user's last click on `page` once, so a `<select>` list
    /// that Servo closed as it took focus opens again
    /// (see `Controls::take_select_reopen`).
    fn repeat_press(&self, page: PageId) {
        let Some(press) = self.last_press.take() else {
            return;
        };
        let fresh = press.at.elapsed() < REPEAT_PRESS_WITHIN;
        let Some(webview) = self.pages.get(page).filter(|_| press.page == page && fresh) else {
            return;
        };
        tracing::debug!("reopening a <select> list closed as it took focus");
        for state in [ButtonState::Pressed, ButtonState::Released] {
            let input = EngineInput::PointerButton {
                button: PointerButton::Primary,
                state,
                point: press.point,
            };
            webview.notify_input_event(input.into_servo());
        }
    }

    /// When the engine has timed work to do (looking again for ads a page
    /// added late), if any: call [`Engine::run_timers`] then.
    pub fn next_deadline(&self) -> Option<Instant> {
        self.pages.next_cosmetic_deadline()
    }

    /// Starts the timed work that is due. Call when [`Engine::next_deadline`]
    /// passes; calling it earlier does nothing.
    pub fn run_timers(&self) {
        self.pages.run_cosmetics();
    }

    /// The GL function table the UI must use to draw into the same window.
    pub fn gl(&self) -> Arc<glow::Context> {
        self.surfaces.gl()
    }

    /// Makes the window's GL context current, for UI setup and teardown.
    pub fn make_gl_current(&self) -> Result<(), EngineError> {
        self.surfaces.make_current()
    }

    /// Renders the active page's latest frame into its offscreen framebuffer.
    pub fn paint_page(&self) -> Result<(), EngineError> {
        self.surfaces.make_current()?;
        if let Some(webview) = self.active_webview() {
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

    /// Sets the size of the area pages occupy (the window minus the toolbar).
    /// All pages share one framebuffer, so resizing the active one resizes all.
    pub fn resize_page(&self, size: SurfaceSize) {
        let Some(webview) = self.active_webview() else {
            return;
        };
        let current = webview.size();
        let changed = current.width != size.width as f32 || current.height != size.height as f32;
        if changed && !size.is_empty() {
            webview.resize(size.into());
        }
    }

    /// Delivers one input event to the active page.
    pub fn handle_input(&self, input: EngineInput) {
        if let Some(webview) = self.active_webview() {
            if input.is_interaction() {
                self.pages.on_interaction(&webview);
            }
            if let EngineInput::Key(key) = &input {
                self.keyboard.set(key.modifiers);
            }
            if input.is_activation() {
                let activation = Activation {
                    at: Instant::now(),
                    background: input.opens_in_background(self.keyboard.get()),
                };
                self.pages.popups().activated(webview.id(), activation);
            }
            if let (
                Some(page),
                EngineInput::PointerButton {
                    button: PointerButton::Primary,
                    state: ButtonState::Pressed,
                    point,
                },
            ) = (self.active, &input)
            {
                self.last_press.set(Some(Press {
                    page,
                    point: *point,
                    at: Instant::now(),
                }));
            }
            webview.notify_input_event(input.into_servo());
        }
    }

    /// Tells Servo whether the window has keyboard focus, so pages see focus and blur.
    pub fn set_focused(&mut self, focused: bool) {
        self.window_focused = focused;
        if let Some(webview) = self.active_webview() {
            webview.set_focused(focused);
        }
    }

    /// Tells pages whether the browser is light or dark, so those that offer
    /// both (`prefers-color-scheme`) follow it. Applies to open pages and to
    /// pages opened later.
    pub fn set_scheme(&self, scheme: vb_theme::Scheme) {
        self.pages.set_scheme(scheme);
    }

    /// Sets or clears a forced dark stylesheet injected into light-only web
    /// pages (`http`/`https`) that do not declare a dark color scheme.
    /// Applies immediately to open pages and to pages loaded afterwards.
    pub fn set_force_dark(&self, css: Option<&str>) {
        self.pages.set_force_dark(css);
    }

    /// Follows a change in the window's HiDPI scale factor, for every page.
    pub fn set_scale_factor(&self, scale: ScaleFactor) {
        self.pages.set_scale(scale);
        for webview in self.pages.all() {
            webview.set_hidpi_scale_factor(Scale::new(scale.get()));
        }
    }

    /// Controls pages asked to show, or withdrew, since the last call. Pages
    /// wait for an answer to each one shown: see [`Engine::answer_control`].
    pub fn take_control_changes(&self) -> Vec<ControlChange> {
        self.pages.take_control_changes()
    }

    /// Answers a control a page asked to show. Ids no longer waiting are
    /// ignored.
    pub fn answer_control(&self, id: ControlId, answer: ControlAnswer) {
        self.pages.answer_control(id, answer);
    }

    /// The pointer shape the active page asks for where the pointer is.
    pub fn cursor(&self) -> PageCursor {
        self.active_webview()
            .map(|webview| webview.cursor().into())
            .unwrap_or_default()
    }

    /// What the active page wants shown in the status area: usually the
    /// address of the link under the pointer. Untrusted page content.
    pub fn status_text(&self) -> Option<String> {
        self.active_webview()?
            .status_text()
            .filter(|text| !text.is_empty())
    }

    fn active_webview(&self) -> Option<WebView> {
        self.pages.get(self.active?)
    }
}

impl Drop for Engine {
    /// Closes every page before Servo itself shuts down.
    fn drop(&mut self) {
        self.pages.clear();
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
