//! Page zoom, full screen and the mouse gestures that drive the browser
//! rather than the page (side buttons, Ctrl+wheel).

use vb_engine::PageId;
use vb_storage::{Site, ZoomPercent};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::window::Fullscreen;

use super::Running;
use crate::site_exceptions;
use crate::zoom::{self, ZoomStep};

impl Running {
    /// Zooms the active page by `step`. On a web page the new zoom becomes
    /// the site's, so its other tabs follow and it is kept for next time.
    pub(super) fn zoom_active(&mut self, step: ZoomStep) {
        let Some(page) = self.engine.active_page() else {
            return;
        };
        let current = self
            .engine
            .zoom(page)
            .map_or(ZoomPercent::DEFAULT, zoom::from_factor);
        let next = zoom::step(current, step);
        tracing::debug!(?step, ?current, ?next, "zoom");
        match self.page_site(page) {
            Some(site) => {
                self.site_zooms.set(&site, next);
                for other in self.tabs.live_pages() {
                    if self.page_site(other).as_ref() == Some(&site) {
                        self.engine.set_zoom(other, zoom::factor(next));
                    }
                }
            }
            None => self.engine.set_zoom(page, zoom::factor(next)),
        }
        self.window.request_redraw();
    }

    /// Gives `page`, which just moved to another address, the zoom of its
    /// site. Other pages (internal ones) go back to 100%.
    pub(super) fn apply_site_zoom(&self, page: PageId) {
        let zoom = self
            .page_site(page)
            .map_or(ZoomPercent::DEFAULT, |site| self.site_zooms.get(&site));
        let current = self.engine.zoom(page).map(zoom::from_factor);
        if current != Some(zoom) {
            self.engine.set_zoom(page, zoom::factor(zoom));
        }
    }

    /// The zoom of the active page, for the indicator in the address pill.
    pub(super) fn active_zoom(&self) -> Option<ZoomPercent> {
        let page = self.engine.active_page()?;
        self.engine.zoom(page).map(zoom::from_factor)
    }

    /// Turns the window's full screen on or off. The browser bar stays.
    /// While a page is full screen, F11 takes it out instead.
    pub(super) fn toggle_full_screen(&mut self) {
        if self.leave_page_full_screen() {
            return;
        }
        let full = self.window.fullscreen().is_some();
        self.window
            .set_fullscreen((!full).then_some(Fullscreen::Borderless(None)));
    }

    /// Handles `event` if it is a browser gesture: the mouse's side buttons
    /// move through history, Ctrl+wheel over the page zooms it. Returns
    /// whether it was one (and must not reach the page).
    pub(super) fn browser_gesture(&mut self, event: &WindowEvent) -> bool {
        if self.ui.page_blocked() {
            return false;
        }
        match event {
            WindowEvent::MouseInput { state, button, .. } => {
                let pressed = *state == ElementState::Pressed;
                match button {
                    MouseButton::Back if pressed => self.engine.go_back(),
                    MouseButton::Forward if pressed => self.engine.go_forward(),
                    MouseButton::Back | MouseButton::Forward => {}
                    _ => return false,
                }
                true
            }
            WindowEvent::MouseWheel { delta, .. }
                if self.input.modifiers().control_key() && !self.ui.pointer_over_chrome() =>
            {
                let (delta_y, lines) = match *delta {
                    MouseScrollDelta::LineDelta(_, y) => (f64::from(y), true),
                    MouseScrollDelta::PixelDelta(position) => (position.y, false),
                };
                if let Some(step) = self.wheel_zoom.scroll(delta_y, lines) {
                    self.zoom_active(step);
                }
                true
            }
            _ => false,
        }
    }

    fn page_site(&self, page: PageId) -> Option<Site> {
        let url = self.engine.page_state(page)?.url?;
        site_exceptions::site_of(&url)
    }
}
