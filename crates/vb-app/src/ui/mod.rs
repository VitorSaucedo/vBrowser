//! Native UI: the single top bar drawn with egui, with the page composited below it.

mod address;
mod badge;
mod brand;
mod find_bar;
mod icons;
pub(crate) mod omnibox;
mod page_controls;
mod popup_badge;
mod style;
mod suggestion_menu;
mod tab_strip;
mod toolbar;
mod zoom_badge;

use std::sync::Arc;

use egui::{
    Align2, Area, Frame, Id, Label, LayerId, Margin, Order, PaintCallback, Panel, Rect, RichText,
    Stroke,
};
use egui_glow::{CallbackFn, EguiGlow, EventResponse};
use vb_engine::{
    ControlAnswer, ControlChange, ControlId, PageCompositor, PageCursor, PageId, PageRect,
    PageState, SearchEngine, SurfaceSize,
};
use vb_storage::{Blocking, Language, Site, ZoomPercent};
use vb_tabs::TabId;
use vb_theme::METRICS;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

use self::find_bar::FindField;
use self::page_controls::{PageControls, PageView};
use self::toolbar::Toolbar;
use crate::find::FindStatus;
use crate::i18n::Strings;
use crate::suggestions::Suggestion;

/// Most of the page's width the status text may take.
const STATUS_MAX_SHARE: f32 = 0.6;

/// Space between the window edges and the first and last controls.
const TOOLBAR_SIDE_MARGIN: i8 = 8;

/// Something the user asked the browser to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Action {
    /// Navigate the active tab to address field text: an address, or text
    /// to search for with the configured search engine.
    Go(String),
    /// The address field text changed while editing: find suggestions.
    AddressTyped(String),
    /// Bookmark the active page, or remove its bookmark.
    ToggleBookmark,
    /// The find bar's text changed.
    FindTyped(String),
    /// Go to the next match (`true`) or the previous one.
    FindStep(bool),
    /// Close the find bar.
    CloseFind,
    /// Open or focus the find bar.
    OpenFind,
    /// Toggle window full screen.
    ToggleFullScreen,
    /// Open the bookmarks page in a new tab.
    OpenBookmarks,
    /// Open the history page in a new tab.
    OpenHistory,
    /// Open the settings page in a new tab.
    OpenSettings,
    Back,
    Forward,
    Reload,
    /// Stop loading the active page.
    Stop,
    /// Put the active page back at 100% zoom.
    ResetZoom,
    /// Allow pop-ups on the active page's site until the browser closes,
    /// or block them again.
    SetPopupsAllowed(bool),
    NewTab,
    /// Open a separate temporary-profile window.
    NewPrivateWindow,
    CloseTab(TabId),
    ActivateTab(TabId),
    /// Put a tab at `index` in the row (0 is the leftmost), after a drag.
    MoveTab {
        tab: TabId,
        index: usize,
    },
    /// The tab menu's choices.
    ReloadTab(TabId),
    DuplicateTab(TabId),
    TogglePinTab(TabId),
    SuspendTab(TabId),
    SuspendOtherTabs(TabId),
    CloseOtherTabs(TabId),
    CloseTabsToRight(TabId),
    ReopenClosedTab,
    /// Turn ad and tracker blocking on or off on a site, then reload.
    SetSiteBlocking {
        site: Site,
        blocking: Blocking,
    },
}

/// One tab as the UI shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TabInfo {
    pub(crate) tab: TabId,
    /// `None` while the page has nothing to report yet.
    pub(crate) state: Option<PageState>,
    /// Blocking on the page's site; only known for the active tab, and only
    /// for web pages.
    pub(crate) site: Option<SiteBlocking>,
    /// The page's zoom; only known for the active tab.
    pub(crate) zoom: Option<ZoomPercent>,
    /// Pop-ups blocked on the page; only known for the active tab.
    pub(crate) popups: Option<PopupNotice>,
    /// The site's icon, once the app has made it a texture.
    pub(crate) favicon: Option<egui::TextureId>,
    /// Whether the page plays sound or video.
    pub(crate) playing: bool,
    /// Whether the tab's page was closed to save memory and reloads on click.
    pub(crate) suspended: bool,
    /// Whether the tab is pinned to the left of the strip.
    pub(crate) pinned: bool,
    /// Whether the page is a bookmark; only known for the active tab, and
    /// `None` for pages that cannot be bookmarked.
    pub(crate) bookmarked: Option<bool>,
}

/// Pop-ups on the active page: how many were blocked since it loaded, and
/// whether its site may open them anyway.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PopupNotice {
    pub(crate) blocked: u32,
    pub(crate) allowed: bool,
}

/// Whether ads and trackers are blocked on the site of the active page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SiteBlocking {
    pub(crate) site: Site,
    pub(crate) state: SiteBlockingState,
}

/// See [`SiteBlocking`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SiteBlockingState {
    /// Blocked, as everywhere.
    On,
    /// The user turned blocking off on this site.
    OffHere,
    /// Blocking is off everywhere, in the settings.
    OffEverywhere,
}

/// What the browser chrome shows in one frame: the tabs in order and the active one.
#[derive(Debug)]
pub(crate) struct Chrome<'a> {
    pub(crate) tabs: &'a [TabInfo],
    pub(crate) active: Option<TabId>,
    /// The active tab's page, if it has one, whose controls are shown.
    pub(crate) page: Option<PageId>,
    /// The pointer shape the page asks for.
    pub(crate) cursor: PageCursor,
    /// The page's status text (the link under the pointer). Untrusted.
    pub(crate) status: Option<String>,
    /// What the address field suggests for the text being typed.
    pub(crate) suggestions: SuggestionList<'a>,
    /// The find bar's status, while it is open.
    pub(crate) find: Option<FindStatus>,
}

/// Suggestions for the address field, and the text they were found for:
/// they are shown only while the field still holds that text.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SuggestionList<'a> {
    pub(crate) text: &'a str,
    pub(crate) found: &'a [Suggestion],
    /// Search for text that is not an address, named in the first row.
    pub(crate) search: SearchEngine,
}

impl Chrome<'_> {
    fn active_tab(&self) -> Option<&TabInfo> {
        let active = self.active?;
        self.tabs.iter().find(|tab| tab.tab == active)
    }
}

/// Where the page sits in the window after a UI frame, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PageArea {
    /// Distance from the window's top edge to the page.
    pub(crate) top: f32,
    /// Size of the page area.
    pub(crate) size: SurfaceSize,
}

/// The result of one UI frame.
#[derive(Debug)]
pub(crate) struct UiFrame {
    pub(crate) actions: Vec<Action>,
    pub(crate) page_area: PageArea,
    /// The user's answers to page controls.
    pub(crate) answers: Vec<(ControlId, ControlAnswer)>,
}

/// The browser chrome around the page.
pub(crate) struct Ui {
    egui: EguiGlow,
    toolbar: Toolbar,
    find: FindField,
    strings: Strings,
    controls: PageControls,
    /// A control is open over the active page: the page gets no input.
    page_blocked: bool,
    /// The page is full screen: the bar is not drawn.
    bar_hidden: bool,
}

impl Ui {
    /// Sets egui up on the GL context the engine draws with (it must be current).
    pub(crate) fn new(
        event_loop: &ActiveEventLoop,
        gl: Arc<egui_glow::glow::Context>,
        strings: Strings,
    ) -> Self {
        let egui = EguiGlow::new(event_loop, gl, None, None, false);
        style::apply(&egui.egui_ctx);
        Self {
            egui,
            toolbar: Toolbar::default(),
            find: FindField::default(),
            strings,
            controls: PageControls::default(),
            bar_hidden: false,
            page_blocked: false,
        }
    }

    /// Feeds a window event to egui.
    pub(crate) fn on_window_event(
        &mut self,
        window: &Window,
        event: &WindowEvent,
    ) -> EventResponse {
        self.egui.on_window_event(window, event)
    }

    /// Focuses the address field on the next frame (Ctrl+L, new tab).
    pub(crate) fn focus_address(&mut self) {
        self.toolbar.focus_address();
    }

    /// Focuses the find bar's field and selects its text on the next frame.
    pub(crate) fn focus_find(&mut self) {
        self.find.request_focus();
    }

    /// Whether a UI widget (the address field, a page dialog) has keyboard
    /// focus.
    pub(crate) fn wants_keyboard(&self) -> bool {
        self.page_blocked || self.egui.egui_ctx.egui_wants_keyboard_input()
    }

    /// Whether a control is open over the active page, which must then get
    /// no input at all.
    pub(crate) fn page_blocked(&self) -> bool {
        self.page_blocked
    }

    /// Hides the bar while a page is full screen, or shows it again.
    pub(crate) fn set_bar_hidden(&mut self, hidden: bool) {
        self.bar_hidden = hidden;
    }

    /// egui's context, for making textures.
    pub(crate) fn context(&self) -> &egui::Context {
        &self.egui.egui_ctx
    }

    /// Draws the UI with the light or dark palette.
    pub(crate) fn set_scheme(&self, scheme: vb_theme::Scheme) {
        style::set_scheme(&self.egui.egui_ctx, scheme);
    }

    /// Follows a page control shown or withdrawn by the engine.
    pub(crate) fn apply_control(&mut self, change: ControlChange) {
        self.controls.apply(change);
    }

    /// Shows the interface texts of `strings` from the next frame on.
    pub(crate) fn set_strings(&mut self, strings: Strings) {
        self.strings = strings;
    }

    /// The language of the interface.
    pub(crate) fn language(&self) -> Language {
        self.strings.language()
    }

    /// Text in the interface language.
    pub(crate) fn text(&self, text: crate::i18n::Text) -> &str {
        self.strings.get(text)
    }

    /// Whether the pointer is over the browser's own UI (the bar or a popup
    /// over the page), so clicks there must not reach the page.
    pub(crate) fn pointer_over_chrome(&self) -> bool {
        self.egui.egui_ctx.is_pointer_over_egui()
    }

    /// Whether egui needs another frame, for example to animate the spinner.
    pub(crate) fn needs_repaint(&self) -> bool {
        self.egui.egui_ctx.has_requested_repaint()
    }

    /// Lays out the UI and queues the page to be composited below the bar.
    ///
    /// `place_page` receives the page area once the bar is laid out; it must
    /// resize the page and only then return a compositor. Taking the compositor
    /// earlier would capture a framebuffer that the resize deletes.
    pub(crate) fn run(
        &mut self,
        window: &Window,
        chrome: &Chrome<'_>,
        mut place_page: impl FnMut(PageArea) -> Option<PageCompositor>,
    ) -> UiFrame {
        let Self {
            egui,
            toolbar,
            find,
            strings,
            controls,
            page_blocked,
            bar_hidden,
        } = self;
        let mut actions = Vec::new();
        let mut answers = Vec::new();
        let mut page_area = PageArea {
            top: 0.0,
            size: SurfaceSize {
                width: 0,
                height: 0,
            },
        };

        egui.run(window, |ui| {
            let frame = Frame::NONE
                .fill(ui.visuals().panel_fill)
                .inner_margin(Margin::symmetric(TOOLBAR_SIDE_MARGIN, 0));
            if !*bar_hidden {
                let bar = Panel::top("toolbar")
                    .exact_size(METRICS.toolbar_height)
                    .frame(frame)
                    .show_inside(ui, |ui| toolbar.show(ui, chrome, strings, &mut actions));
                // Hairline between the bar and the page.
                let bar_rect = bar.response.rect;
                let border = Stroke::new(
                    style::LINE_WIDTH,
                    style::color(style::palette(ui.ctx()).border),
                );
                ui.painter()
                    .hline(bar_rect.x_range(), bar_rect.bottom() - 0.5, border);
            }

            let page_rect = ui.available_rect_before_wrap();
            let scale = ui.ctx().pixels_per_point();
            page_area = PageArea {
                top: page_rect.min.y * scale,
                size: SurfaceSize {
                    width: (page_rect.width() * scale).round() as u32,
                    height: (page_rect.height() * scale).round() as u32,
                },
            };

            let view = PageView {
                rect: page_rect,
                pixels_per_point: scale,
                page: chrome.page,
            };
            if let Some(status) = chrome.find
                && !*bar_hidden
            {
                find.show(ui.ctx(), page_rect, status, strings, &mut actions);
            }
            answers = controls.show(ui.ctx(), view, strings);
            *page_blocked = controls.blocks(chrome.page);
            if !*page_blocked {
                page_feedback(ui.ctx(), page_rect, chrome);
            }

            if let Some(compositor) = place_page(page_area) {
                let callback = CallbackFn::new(move |info, painter| {
                    let viewport = info.viewport_in_pixels();
                    let target = PageRect {
                        left: viewport.left_px,
                        bottom: viewport.from_bottom_px,
                        width: viewport.width_px,
                        height: viewport.height_px,
                    };
                    compositor.draw(painter.gl(), target);
                });
                ui.ctx()
                    .layer_painter(LayerId::background())
                    .add(PaintCallback {
                        rect: page_rect,
                        callback: Arc::new(callback),
                    });
            }
        });

        UiFrame {
            actions,
            page_area,
            answers,
        }
    }

    /// Paints the frame laid out by [`Ui::run`] into the current framebuffer.
    pub(crate) fn paint(&mut self, window: &Window) {
        self.egui.paint(window);
    }

    /// Frees GL resources; the engine's GL context must be current.
    pub(crate) fn destroy(&mut self) {
        self.egui.destroy();
    }
}

/// What the page shows about the pointer: its cursor shape, and the address
/// of the link under it in the bottom corner.
fn page_feedback(ctx: &egui::Context, page_rect: Rect, chrome: &Chrome<'_>) {
    let over_page = ctx
        .pointer_hover_pos()
        .is_some_and(|at| page_rect.contains(at))
        && !ctx.is_pointer_over_egui();
    if over_page {
        ctx.set_cursor_icon(page_controls::cursor_icon(chrome.cursor));
    }
    let Some(status) = &chrome.status else {
        return;
    };
    Area::new(Id::new("page_status"))
        .fixed_pos(page_rect.left_bottom())
        .pivot(Align2::LEFT_BOTTOM)
        .order(Order::Foreground)
        .interactable(false)
        .show(ctx, |ui| {
            Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_max_width(page_rect.width() * STATUS_MAX_SHARE);
                ui.add(Label::new(RichText::new(status).small()).truncate());
            });
        });
}
