//! The open web views and the delegate that reports what happens to them.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use euclid::Scale;
use servo::{
    ConsoleLogLevel, CreateNewWebViewRequest, Cursor, EmbedderControl, EmbedderControlId,
    LoadStatus, MediaSessionEvent, MediaSessionPlaybackState, RenderingContext, Theme,
    UserContentManager, WebResourceLoad, WebResourceResponse, WebView, WebViewDelegate, WebViewId,
};
use url::Url;
use vb_theme::Scheme;

use crate::api::{self, Access, InternalApi, Requested};
use crate::controls::{ControlAnswer, ControlChange, ControlId, Controls};
use crate::cosmetic::{Cosmetics, ElementHider};
use crate::filter::{self, FilterDecision, RequestFilter, ResourceRequest};
use crate::responses::{Blocked, respond, respond_empty_document};
use crate::{EngineEvent, PageId, ScaleFactor};

/// Every open web view, shared by the engine and Servo's delegate callbacks.
///
/// Methods hand out clones of `WebView` (a cheap handle) and never keep a
/// borrow while calling into Servo, so delegate callbacks can always borrow.
pub(crate) struct Pages {
    views: RefCell<HashMap<WebViewId, WebView>>,
    events: RefCell<Vec<EngineEvent>>,
    page_context: Rc<dyn RenderingContext>,
    scale: Cell<ScaleFactor>,
    /// Light or dark, as pages see it in `prefers-color-scheme`.
    scheme: Cell<Scheme>,
    filter: Rc<dyn RequestFilter>,
    cosmetics: Cosmetics,
    /// Controls pages asked to show and the user has not answered yet.
    controls: Controls,
    /// Requests blocked per page since its last navigation started.
    blocked: RefCell<HashMap<WebViewId, u32>>,
    /// Each page's latest document: the last address it navigated to or
    /// reported. Guards internal pages (see `api`).
    documents: RefCell<HashMap<WebViewId, Url>>,
    api: Rc<dyn InternalApi>,
    /// The browser's user styles, shared by every page.
    user_content: Rc<UserContentManager>,
    request_redraw: Box<dyn Fn()>,
}

impl Pages {
    pub(crate) fn new(
        page_context: Rc<dyn RenderingContext>,
        scale: ScaleFactor,
        filter: Rc<dyn RequestFilter>,
        hider: Rc<dyn ElementHider>,
        api: Rc<dyn InternalApi>,
        user_content: Rc<UserContentManager>,
        request_redraw: Box<dyn Fn()>,
    ) -> Self {
        Self {
            views: RefCell::default(),
            events: RefCell::default(),
            page_context,
            scale: Cell::new(scale),
            scheme: Cell::default(),
            filter,
            cosmetics: Cosmetics::new(hider),
            controls: Controls::default(),
            blocked: RefCell::default(),
            documents: RefCell::default(),
            api,
            user_content,
            request_redraw,
        }
    }

    /// Lets an internal request load, answers an API call, or refuses it.
    fn load_internal(&self, webview: &WebView, load: WebResourceLoad) {
        let request = load.request();
        let shown = webview.url();
        let reply = {
            let documents = self.documents.borrow();
            let access = api::access(Requested {
                url: request.url.as_url(),
                method: &request.method,
                main_frame: request.is_for_main_frame,
                shown: shown.as_ref(),
                document: documents.get(&webview.id()),
            });
            match access {
                Access::Web | Access::Allow => return,
                Access::Deny => None,
                Access::Api(call) => Some(self.api.call(&call)),
            }
        };
        let url = request.url.as_url().clone();
        match reply {
            Some(reply) => respond(load, url, reply),
            None => {
                tracing::debug!("refused a web page's request for internal content");
                load.intercept(WebResourceResponse::new(url)).cancel();
            }
        }
    }

    pub(crate) fn page_context(&self) -> Rc<dyn RenderingContext> {
        self.page_context.clone()
    }

    /// The user styles every page gets (see `user_styles`).
    pub(crate) fn user_content(&self) -> Rc<UserContentManager> {
        Rc::clone(&self.user_content)
    }

    pub(crate) fn scale(&self) -> ScaleFactor {
        self.scale.get()
    }

    pub(crate) fn set_scale(&self, scale: ScaleFactor) {
        self.scale.set(scale);
    }

    /// Tells every page, and the pages opened from now on, whether the
    /// browser is light or dark.
    pub(crate) fn set_scheme(&self, scheme: Scheme) {
        if self.scheme.replace(scheme) == scheme {
            return;
        }
        for webview in self.all() {
            webview.notify_theme_change(servo_theme(scheme));
        }
    }

    /// Stores a new web view, hidden until the app activates it.
    pub(crate) fn insert(&self, webview: WebView) -> PageId {
        webview.hide();
        webview.notify_theme_change(servo_theme(self.scheme.get()));
        let id = webview.id();
        self.views.borrow_mut().insert(id, webview);
        PageId(id)
    }

    pub(crate) fn get(&self, page: PageId) -> Option<WebView> {
        self.views.borrow().get(&page.0).cloned()
    }

    /// Requests blocked on `page` since its current navigation started.
    pub(crate) fn blocked(&self, page: PageId) -> u32 {
        self.blocked.borrow().get(&page.0).copied().unwrap_or(0)
    }

    /// Forgets a web view; Servo closes it once the last handle is dropped.
    pub(crate) fn remove(&self, page: PageId) -> Option<WebView> {
        self.blocked.borrow_mut().remove(&page.0);
        self.cosmetics.forget(page.0);
        self.controls.forget_page(page.0);
        self.views.borrow_mut().remove(&page.0)
    }

    /// Drops every web view. Each one holds this delegate, so they form an
    /// `Rc` cycle that only this breaks.
    pub(crate) fn clear(&self) {
        self.blocked.borrow_mut().clear();
        let views = std::mem::take(&mut *self.views.borrow_mut());
        drop(views);
    }

    pub(crate) fn all(&self) -> Vec<WebView> {
        self.views.borrow().values().cloned().collect()
    }

    /// Starts the element hiding steps queued by load status changes, and
    /// the rescans due now. Call after each Servo event loop turn and when
    /// [`Pages::next_cosmetic_deadline`] passes.
    pub(crate) fn run_cosmetics(&self) {
        self.cosmetics
            .run(|id| self.views.borrow().get(&id).cloned());
    }

    /// When the next element hiding rescan is due, if any.
    pub(crate) fn next_cosmetic_deadline(&self) -> Option<Instant> {
        self.cosmetics.next_deadline()
    }

    /// The user interacted with `webview`: it may add content to hide.
    pub(crate) fn on_interaction(&self, webview: &WebView) {
        self.cosmetics.on_interaction(webview);
    }

    /// Controls shown or hidden since the last call.
    pub(crate) fn take_control_changes(&self) -> Vec<ControlChange> {
        self.controls.take_changes()
    }

    /// See [`Controls::take_select_reopen`].
    pub(crate) fn take_select_reopen(&self) -> Option<PageId> {
        self.controls.take_select_reopen().map(PageId)
    }

    /// Sends the user's answer to a control.
    pub(crate) fn answer_control(&self, id: ControlId, answer: ControlAnswer) {
        self.controls.answer(id, answer);
    }

    pub(crate) fn take_events(&self) -> Vec<EngineEvent> {
        std::mem::take(&mut *self.events.borrow_mut())
    }

    fn report(&self, event: EngineEvent) {
        self.events.borrow_mut().push(event);
        (self.request_redraw)();
    }
}

fn servo_theme(scheme: Scheme) -> Theme {
    match scheme {
        Scheme::Light => Theme::Light,
        Scheme::Dark => Theme::Dark,
    }
}

impl WebViewDelegate for Pages {
    fn notify_new_frame_ready(&self, _webview: WebView) {
        (self.request_redraw)();
    }

    fn notify_url_changed(&self, webview: WebView, url: Url) {
        self.documents.borrow_mut().insert(webview.id(), url);
        self.report(EngineEvent::AddressChanged(PageId(webview.id())));
    }

    /// The app reads the new cursor from the active page when it redraws.
    fn notify_cursor_changed(&self, _webview: WebView, _cursor: Cursor) {
        (self.request_redraw)();
    }

    /// The link under the pointer changed; read back when redrawing.
    fn notify_status_text_changed(&self, _webview: WebView, _status: Option<String>) {
        (self.request_redraw)();
    }

    fn show_embedder_control(&self, webview: WebView, control: EmbedderControl) {
        self.controls.show(webview.id(), control);
        (self.request_redraw)();
    }

    fn hide_embedder_control(&self, _webview: WebView, control: EmbedderControlId) {
        self.controls.hide(control);
        (self.request_redraw)();
    }

    fn notify_page_title_changed(&self, webview: WebView, _title: Option<String>) {
        self.report(EngineEvent::TitleChanged(PageId(webview.id())));
    }

    fn notify_load_status_changed(&self, webview: WebView, status: LoadStatus) {
        if status == LoadStatus::Started {
            self.blocked.borrow_mut().remove(&webview.id());
        }
        self.cosmetics.on_load_status(&webview, status);
        if status == LoadStatus::Complete {
            self.report(EngineEvent::PageLoaded(PageId(webview.id())));
        } else {
            (self.request_redraw)();
        }
    }

    /// Cancels subresources the filter blocks. Returning without intercepting
    /// lets the load go ahead.
    fn load_web_resource(&self, webview: WebView, load: WebResourceLoad) {
        let request = load.request();
        let url = request.url.as_url();
        if request.is_for_main_frame {
            self.documents
                .borrow_mut()
                .insert(webview.id(), url.clone());
        }
        if url.scheme() == crate::INTERNAL_SCHEME {
            self.load_internal(&webview, load);
            return;
        }
        let Some(kind) = filter::kind_of(request.destination.as_str(), url) else {
            return;
        };
        // The page shown, for first/third-party rules; the referrer may be
        // trimmed by referrer policy, so it is only a fallback.
        let page_url = webview.url();
        let page_url = page_url
            .as_ref()
            .or_else(|| request.referrer_url.as_ref().map(|url| url.as_url()));
        let decision = self.filter.check(&ResourceRequest {
            url,
            page_url,
            kind,
        });
        if decision == FilterDecision::Block {
            // Host and kind only: enough to tell which blocked request broke a
            // site, without the tracking parameters full addresses carry.
            tracing::debug!(
                host = url.host_str().unwrap_or(""),
                ?kind,
                "blocked request"
            );
            let url = url.clone();
            match Blocked::answer(kind) {
                Blocked::EmptyDocument => {
                    self.cosmetics.on_frame_blocked(&webview, &url);
                    respond_empty_document(load, url);
                }
                Blocked::Cancel => load.intercept(WebResourceResponse::new(url)).cancel(),
            }
            *self.blocked.borrow_mut().entry(webview.id()).or_default() += 1;
            (self.request_redraw)();
        }
    }

    /// Page console output, for telling why a site misbehaves. Pages write
    /// anything there, personal data included, so it stays at debug level
    /// (RUST-06) under its own target: `RUST_LOG=vb_engine::console=debug`.
    fn show_console_message(&self, _webview: WebView, level: ConsoleLogLevel, message: String) {
        tracing::debug!(target: "vb_engine::console", ?level, "{message}");
    }

    fn notify_history_changed(&self, _webview: WebView, _entries: Vec<Url>, _current: usize) {
        (self.request_redraw)();
    }

    /// A page asked for a new one (`target=_blank`, `window.open`). The new web
    /// view must be stored now, or Servo drops it.
    fn request_create_new(&self, parent: WebView, request: CreateNewWebViewRequest) {
        let webview = request
            .builder(self.page_context())
            .user_content_manager(self.user_content())
            .hidpi_scale_factor(Scale::new(self.scale().get()))
            .delegate(parent.delegate())
            .build();
        let page = self.insert(webview);
        self.report(EngineEvent::PageOpened {
            page,
            opener: PageId(parent.id()),
        });
    }

    /// The page closed itself (`window.close()`); the app decides what to show next.
    fn notify_closed(&self, webview: WebView) {
        self.documents.borrow_mut().remove(&webview.id());
        self.report(EngineEvent::PageClosed(PageId(webview.id())));
    }

    /// Playback changes keep pages that play media from being suspended.
    fn notify_media_session_event(&self, webview: WebView, event: MediaSessionEvent) {
        if let MediaSessionEvent::PlaybackStateChange(state) = event {
            self.report(EngineEvent::MediaPlayback {
                page: PageId(webview.id()),
                playing: matches!(state, MediaSessionPlaybackState::Playing),
            });
        }
    }
}
