//! Vbrowser desktop binary: window, event loop and native UI.

mod appearance;
mod bookmarks;
mod bookmarks_transfer;
mod browser_api;
mod cli;
mod favicons;
mod file_picker;
mod filters;
mod find;
mod fonts;
mod history;
mod i18n;
mod input;
mod instance;
mod json;
mod logging;
mod pages;
mod profile;
mod running;
mod session;
mod settings;
mod settings_api;
mod shield;
mod shortcuts;
mod site_exceptions;
mod suggestions;
mod tabs;
mod ui;
mod zoom;

use std::io::Write as _;

use anyhow::{Context as _, bail};
use vb_engine::WebAddress;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::WindowId;

use crate::cli::CliAction;
use crate::profile::{OpenOutcome, Startup};
use crate::running::Running;

fn main() -> anyhow::Result<()> {
    logging::set_default_filter();
    let args = cli::args();
    let (profile_mode, targets) = match cli::parse(&args)? {
        CliAction::Help => {
            writeln!(std::io::stdout(), "{}", cli::help_text())?;
            return Ok(());
        }
        CliAction::Version => {
            writeln!(std::io::stdout(), "{}", cli::version_text())?;
            return Ok(());
        }
        CliAction::Run { profile, targets } => (profile, targets),
    };
    // Opened before the event loop and window: a second launch forwards its
    // arguments to the running instance and exits without starting Servo.
    let startup = match profile::open(profile_mode, &targets) {
        OpenOutcome::Start(startup) => *startup,
        OpenOutcome::Forwarded => return Ok(()),
        OpenOutcome::AlreadyRunning(error) => {
            bail!("Vbrowser is already running for this profile: {error}")
        }
    };
    let event_loop = EventLoop::<EngineWake>::with_user_event()
        .build()
        .context("could not create the event loop")?;
    let search = settings::search_engine(startup.settings.search);
    let addresses = cli::startup_addresses(targets, search);
    let mut app = App::new(event_loop.create_proxy(), addresses, startup);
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
    /// Addresses from the command line, handed to the window once it opens.
    addresses: Vec<WebAddress>,
    /// The opened profile and settings, handed to the window once it opens.
    startup: Option<Startup>,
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
    fn new(
        proxy: EventLoopProxy<EngineWake>,
        addresses: Vec<WebAddress>,
        startup: Startup,
    ) -> Self {
        Self {
            proxy,
            addresses,
            startup: Some(startup),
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
        let Some(startup) = self.startup.take() else {
            return;
        };
        self.state = match Running::start(
            event_loop,
            self.proxy.clone(),
            std::mem::take(&mut self.addresses),
            startup,
        ) {
            Ok(running) => AppState::Running(Box::new(running)),
            Err(error) => {
                event_loop.exit();
                AppState::Failed(error)
            }
        };
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, _event: EngineWake) {
        if let AppState::Running(running) = &mut self.state {
            running.spin();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let AppState::Running(running) = &mut self.state else {
            return;
        };
        if !running.owns(id) {
            return;
        }
        running.spin();

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => {
                if let Err(error) = running.draw_frame() {
                    tracing::error!(%error, "could not draw the window");
                }
            }
            event => running.handle_event(&event),
        }
        if running.wants_exit() {
            event_loop.exit();
        }
    }

    /// Before sleeping, suspends idle tabs and starts due filter list
    /// updates, and wakes up again only when the next of those is due, so
    /// there is no polling timer.
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let AppState::Running(running) = &mut self.state else {
            return;
        };
        let control_flow = match running.run_timers() {
            Some(deadline) => ControlFlow::WaitUntil(deadline),
            None => ControlFlow::Wait,
        };
        event_loop.set_control_flow(control_flow);
    }
}
