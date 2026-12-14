//! Vbrowser desktop binary: window, event loop and native UI.

mod i18n;
mod input;
mod ui;

use std::rc::Rc;

use anyhow::Context as _;
use vb_engine::{Engine, EngineWaker, PageState, ScaleFactor, SurfaceSize, WebAddress};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::window::{Window, WindowId};

use crate::i18n::Strings;
use crate::input::InputTranslator;
use crate::ui::{Action, Ui};

/// Page opened at startup until there is a new tab page.
const START_PAGE: &str = "https://google.com";

/// Product name shown in the window title.
const APP_NAME: &str = "Vbrowser";

fn main() -> anyhow::Result<()> {
    let event_loop = EventLoop::<EngineWake>::with_user_event()
        .build()
        .context("could not create the event loop")?;
    let mut app = App::new(event_loop.create_proxy());
    event_loop
        .run_app(&mut app)
        .context("the event loop stopped with an error")?;
    app.into_result()
}

/// User event sent by Servo (from any thread) to wake the UI loop.
#[derive(Debug, Clone, Copy)]
struct EngineWake;

struct App {
    proxy: EventLoopProxy<EngineWake>,
    state: AppState,
}

enum AppState {
    /// Waiting for the platform to allow window creation.
    Starting,
    Running(Box<Running>),
    /// Startup failed; the error is returned from `main`.
    Failed(anyhow::Error),
}

impl App {
    fn new(proxy: EventLoopProxy<EngineWake>) -> Self {
        Self {
            proxy,
            state: AppState::Starting,
        }
    }

    fn into_result(self) -> anyhow::Result<()> {
        match self.state {
            AppState::Failed(error) => Err(error),
            AppState::Starting | AppState::Running(_) => Ok(()),
        }
    }
}

impl ApplicationHandler<EngineWake> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if !matches!(self.state, AppState::Starting) {
            return;
        }
        self.state = match Running::start(event_loop, self.proxy.clone()) {
            Ok(running) => AppState::Running(Box::new(running)),
            Err(error) => {
                event_loop.exit();
                AppState::Failed(error)
            }
        };
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, _event: EngineWake) {
        if let AppState::Running(running) = &self.state {
            running.engine.spin();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let AppState::Running(running) = &mut self.state else {
            return;
        };
        if id != running.window.id() {
            return;
        }
        running.engine.spin();

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => {
                if let Err(error) = running.draw_frame() {
                    tracing::error!(%error, "could not draw the window");
                }
            }
            event => running.handle_event(&event),
        }
    }
}

/// Everything that exists while the window is open.
///
/// Field order matters: the UI frees its GL resources first (see `Drop`), then
/// the engine, then the window they draw into.
struct Running {
    ui: Ui,
    engine: Engine,
    window: Rc<Window>,
    input: InputTranslator,
    /// Page title currently shown in the window title, to avoid redundant updates.
    shown_title: Option<String>,
}

impl Running {
    fn start(
        event_loop: &ActiveEventLoop,
        proxy: EventLoopProxy<EngineWake>,
    ) -> anyhow::Result<Self> {
        let strings = Strings::load()?;
        let attributes = Window::default_attributes().with_title(APP_NAME);
        let window = Rc::new(
            event_loop
                .create_window(attributes)
                .context("could not create the window")?,
        );

        let waker = EngineWaker::new(move || {
            // Fails only when the loop is already closing, so there is nothing to wake.
            if proxy.send_event(EngineWake).is_err() {
                tracing::debug!("event loop closed before Servo could wake it");
            }
        });
        let redraw_target = Rc::clone(&window);
        let mut engine = Engine::new(
            window.as_ref(),
            surface_size(window.inner_size()),
            waker,
            move || redraw_target.request_redraw(),
        )
        .context("could not start the engine")?;

        // `Engine::new` leaves its GL context current, which egui needs here.
        let ui = Ui::new(event_loop, engine.gl(), strings);

        let address = WebAddress::parse(START_PAGE).context("invalid start page")?;
        engine.open(address, ScaleFactor::new(window.scale_factor())?);
        Ok(Self {
            ui,
            engine,
            window,
            input: InputTranslator::default(),
            shown_title: None,
        })
    }

    /// Routes a window event to the UI and/or the page.
    ///
    /// Pointer events go to both: egui needs them to drop focus from the address
    /// field when the page is clicked. Keys go to whichever side has focus.
    fn handle_event(&mut self, event: &WindowEvent) {
        let is_keyboard = matches!(
            event,
            WindowEvent::KeyboardInput { .. } | WindowEvent::Ime(_)
        );
        let ui_has_keyboard = self.ui.wants_keyboard();

        if !is_keyboard || ui_has_keyboard {
            let response = self.ui.on_window_event(&self.window, event);
            if response.repaint {
                self.window.request_redraw();
            }
        }
        if (!is_keyboard || !ui_has_keyboard)
            && let Some(input) = self.input.translate(event)
        {
            self.engine.handle_input(input);
        }

        match event {
            WindowEvent::Focused(focused) => self.engine.set_focused(*focused),
            WindowEvent::Resized(size) => {
                self.engine.resize_window(surface_size(*size));
                self.window.request_redraw();
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                match ScaleFactor::new(*scale_factor) {
                    Ok(scale) => self.engine.set_scale_factor(scale),
                    Err(error) => tracing::warn!(%error, "ignoring scale factor change"),
                }
                self.window.request_redraw();
            }
            _ => {}
        }
    }

    /// Paints the page, lays out the toolbar around it and presents the window.
    fn draw_frame(&mut self) -> anyhow::Result<()> {
        self.engine.paint_page()?;
        let page = self.engine.page_state();
        let engine = &self.engine;
        let frame = self.ui.run(&self.window, page.as_ref(), |area| {
            engine.resize_page(area.size);
            engine.page_compositor()
        });

        self.input.set_page_top(frame.page_area.top);
        self.update_title(page.as_ref());
        for action in frame.actions {
            self.perform(action);
        }

        let (ui, window) = (&mut self.ui, &self.window);
        self.engine.present(|| ui.paint(window))?;
        if self.ui.needs_repaint() {
            self.window.request_redraw();
        }
        Ok(())
    }

    fn perform(&self, action: Action) {
        match action {
            Action::Open(address) => self.engine.load(address),
            Action::Back => self.engine.go_back(),
            Action::Forward => self.engine.go_forward(),
            Action::Reload => self.engine.reload(),
        }
    }

    fn update_title(&mut self, page: Option<&PageState>) {
        let title = page
            .and_then(|page| page.title.clone())
            .filter(|title| !title.trim().is_empty());
        if title == self.shown_title {
            return;
        }
        match &title {
            Some(title) => self.window.set_title(&format!("{title} — {APP_NAME}")),
            None => self.window.set_title(APP_NAME),
        }
        self.shown_title = title;
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        match self.engine.make_gl_current() {
            Ok(()) => self.ui.destroy(),
            Err(error) => tracing::warn!(%error, "could not free UI resources"),
        }
    }
}

fn surface_size(size: PhysicalSize<u32>) -> SurfaceSize {
    SurfaceSize {
        width: size.width,
        height: size.height,
    }
}
