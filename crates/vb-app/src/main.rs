//! Vbrowser desktop binary: window, event loop and native UI.

mod input;

use std::rc::Rc;

use anyhow::Context as _;
use vb_engine::{Engine, EngineWaker, ScaleFactor, SurfaceSize, WebAddress};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::window::{Window, WindowId};

use crate::input::InputTranslator;

/// Page opened at startup until there is a new tab page.
const START_PAGE: &str = "https://google.com";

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
    Running(Running),
    /// Startup failed; the error is returned from `main`.
    Failed(anyhow::Error),
}

/// Field order matters: the engine is dropped before the window it draws into.
struct Running {
    engine: Engine,
    window: Rc<Window>,
    input: InputTranslator,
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

    fn start(&self, event_loop: &ActiveEventLoop) -> anyhow::Result<Running> {
        let attributes = Window::default_attributes().with_title("Vbrowser");
        let window = Rc::new(
            event_loop
                .create_window(attributes)
                .context("could not create the window")?,
        );

        let proxy = self.proxy.clone();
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

        let address = WebAddress::parse(START_PAGE).context("invalid start page")?;
        engine.open(address, ScaleFactor::new(window.scale_factor())?);
        Ok(Running {
            engine,
            window,
            input: InputTranslator::default(),
        })
    }
}

impl ApplicationHandler<EngineWake> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if !matches!(self.state, AppState::Starting) {
            return;
        }
        self.state = match self.start(event_loop) {
            Ok(running) => AppState::Running(running),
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

        if let Some(input) = running.input.translate(&event) {
            running.engine.handle_input(input);
            return;
        }

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => running.engine.paint(),
            WindowEvent::Focused(focused) => running.engine.set_focused(focused),
            WindowEvent::Resized(size) => running.engine.resize(surface_size(size)),
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                match ScaleFactor::new(scale_factor) {
                    Ok(scale) => running.engine.set_scale_factor(scale),
                    Err(error) => tracing::warn!(%error, "ignoring scale factor change"),
                }
            }
            _ => {}
        }
    }
}

fn surface_size(size: PhysicalSize<u32>) -> SurfaceSize {
    SurfaceSize {
        width: size.width,
        height: size.height,
    }
}
