//! OpenGL surfaces: the window's context and the page's offscreen framebuffer.
//!
//! The UI draws into the window context; Servo draws the page into an offscreen
//! framebuffer that is then copied into the rectangle the UI leaves for it.

use std::rc::Rc;
use std::sync::Arc;

use euclid::default::{Point2D, Rect, Size2D};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use servo::{OffscreenRenderingContext, RenderingContext, WindowRenderingContext};

use crate::{EngineError, SurfaceSize};

/// The window's GL context plus the offscreen framebuffer Servo paints the page into.
pub(crate) struct Surfaces {
    window: Rc<WindowRenderingContext>,
    page: Rc<OffscreenRenderingContext>,
}

impl Surfaces {
    pub(crate) fn new<W>(window: &W, size: SurfaceSize) -> Result<Self, EngineError>
    where
        W: HasDisplayHandle + HasWindowHandle,
    {
        let display_handle = window.display_handle().map_err(EngineError::WindowHandle)?;
        let window_handle = window.window_handle().map_err(EngineError::WindowHandle)?;
        let window = Rc::new(
            WindowRenderingContext::new(display_handle, window_handle, size.at_least_one().into())
                .map_err(rendering_error)?,
        );
        let page = Rc::new(window.offscreen_context(size.at_least_one().into()));
        let surfaces = Self { window, page };
        surfaces.make_current()?;
        Ok(surfaces)
    }

    /// The context Servo renders the page into.
    pub(crate) fn page(&self) -> Rc<dyn RenderingContext> {
        self.page.clone()
    }

    /// The GL function table shared by Servo and the UI.
    pub(crate) fn gl(&self) -> Arc<glow::Context> {
        self.page.glow_gl_api()
    }

    pub(crate) fn make_current(&self) -> Result<(), EngineError> {
        self.page.make_current().map_err(rendering_error)
    }

    /// Follows the window's inner size. Zero sizes (minimized windows) are ignored.
    pub(crate) fn resize_window(&self, size: SurfaceSize) {
        if !size.is_empty() {
            self.window.resize(size.into());
        }
    }

    /// Makes the window the draw target, runs `draw_ui` and shows the result.
    pub(crate) fn present(&self, draw_ui: impl FnOnce()) -> Result<(), EngineError> {
        self.make_current()?;
        self.window.prepare_for_rendering();
        draw_ui();
        self.window.present();
        Ok(())
    }

    /// A copier for the page's current frame; `None` before the first frame exists.
    pub(crate) fn compositor(&self) -> Option<PageCompositor> {
        self.page.render_to_parent_callback().map(PageCompositor)
    }
}

fn rendering_error(error: impl std::fmt::Debug) -> EngineError {
    EngineError::RenderingContext(format!("{error:?}"))
}

/// A rectangle in the window's framebuffer, in physical pixels with the origin at
/// the bottom-left corner, as OpenGL expects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageRect {
    /// Distance from the window's left edge.
    pub left: i32,
    /// Distance from the window's bottom edge.
    pub bottom: i32,
    /// Width of the rectangle.
    pub width: i32,
    /// Height of the rectangle.
    pub height: i32,
}

/// Copies the page's latest frame into the window. Create one per UI frame with
/// [`crate::Engine::page_compositor`], since it captures the page's current size.
pub struct PageCompositor(BlitToWindow);

/// Servo's callback that blits the page framebuffer into a window rectangle.
type BlitToWindow = Box<dyn Fn(&glow::Context, Rect<i32>) + Send + Sync>;

impl PageCompositor {
    /// Draws the page into `target`; `gl` must be the context from [`crate::Engine::gl`].
    pub fn draw(&self, gl: &glow::Context, target: PageRect) {
        let rect = Rect::new(
            Point2D::new(target.left, target.bottom),
            Size2D::new(target.width, target.height),
        );
        (self.0)(gl, rect);
    }
}
