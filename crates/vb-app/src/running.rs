//! Everything that exists while the browser window is open: engine, UI and tabs.

use std::rc::Rc;
use std::time::Instant;

use anyhow::Context as _;
use vb_engine::{
    Engine, EngineConfig, EngineEvent, EngineWaker, PageState, ScaleFactor, SearchEngine,
    SurfaceSize, WebAddress,
};
use vb_storage::Blocking;
use vb_tabs::TabId;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::window::{Window, WindowId};

use crate::EngineWake;
use crate::i18n::Strings;
use crate::input::InputTranslator;
use crate::pages::{self, BundledPages, SharedSearch};
use crate::profile::Startup;
use crate::settings::{self, LiveSettings};
use crate::settings_api::{SettingsApi, SettingsStore};
use crate::shield::{self as blocker, ShieldBlocker};
use crate::shortcuts::{self, Command};
use crate::tabs::BrowserTabs;
use crate::ui::{Action, Chrome, Ui, omnibox};

/// Product name shown in the window title.
const APP_NAME: &str = "Vbrowser";

/// The open browser window.
///
/// Field order matters: the UI frees its GL resources first (see `Drop`), then
/// the engine, then the window they draw into.
pub(crate) struct Running {
    ui: Ui,
    engine: Engine,
    window: Rc<Window>,
    input: InputTranslator,
    tabs: BrowserTabs,
    start_page: WebAddress,
    /// Search for address field text that is not an address.
    search: SearchEngine,
    /// Settings changed by the settings page, applied as they arrive.
    live: LiveSettings,
    /// Page title currently shown in the window title, to avoid redundant updates.
    shown_title: Option<String>,
    /// The last tab was closed; the window should close.
    exit_requested: bool,
}

impl Running {
    /// Opens the window and starts the engine, with one tab per address in
    /// `addresses`, or a new tab page when there is none. The first tab is
    /// active. Page storage and settings come from the opened profile.
    pub(crate) fn start(
        event_loop: &ActiveEventLoop,
        proxy: EventLoopProxy<EngineWake>,
        addresses: Vec<WebAddress>,
        startup: Startup,
    ) -> anyhow::Result<Self> {
        let strings = Strings::load()?;
        let search = settings::search_engine(startup.settings.search);
        let shared_search = SharedSearch::new(search);
        let start_page = WebAddress::parse(pages::NEW_TAB).context("invalid start page")?;
        let internal_pages =
            BundledPages::new(&strings, shared_search.clone()).context("invalid internal page")?;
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
        let (shield, shield_load_time) = match startup.settings.blocking {
            Blocking::On => {
                let (shield, elapsed) = blocker::load_bundled()?;
                (ShieldBlocker::new(shield), Some(elapsed))
            }
            Blocking::Off => (ShieldBlocker::off(), None),
        };
        let store = Rc::new(SettingsStore::new(startup.settings, startup.database));
        let config = EngineConfig {
            size: surface_size(window.inner_size()),
            scale: ScaleFactor::new(window.scale_factor())?,
            storage: startup.storage,
        };
        let engine = Engine::new(
            window.as_ref(),
            config,
            waker,
            internal_pages,
            shield.clone(),
            SettingsApi(Rc::clone(&store)),
            move || redraw_target.request_redraw(),
        )
        .context("could not start the engine")?;
        // Logged only now: Servo installs the logger while starting.
        match shield_load_time {
            Some(elapsed) => tracing::info!(?elapsed, "filter engine loaded"),
            None => tracing::info!("ad and tracker blocking is off"),
        }
        startup.report.log();

        // `Engine::new` leaves its GL context current, which egui needs here.
        let ui = Ui::new(event_loop, engine.gl(), strings);

        let mut running = Self {
            ui,
            engine,
            window,
            input: InputTranslator::default(),
            tabs: BrowserTabs::new(settings::suspension_policy(&store.current())),
            start_page,
            search,
            live: LiveSettings::new(store, shield, shared_search),
            shown_title: None,
            exit_requested: false,
        };
        if addresses.is_empty() {
            running.open_tab();
        }
        for address in addresses {
            running.open_tab_at(address);
        }
        let first = running.tabs.first();
        if let Some(first) = first {
            running.activate_tab(first);
        }
        Ok(running)
    }

    /// Whether `id` is this browser's window.
    pub(crate) fn owns(&self, id: WindowId) -> bool {
        self.window.id() == id
    }

    /// Lets Servo process pending work, then applies the settings the
    /// settings page changed meanwhile.
    pub(crate) fn spin(&mut self) {
        self.engine.spin();
        if let Some(changed) = self.live.take_change() {
            self.search = settings::search_engine(changed.search);
            self.tabs.set_policy(settings::suspension_policy(&changed));
        }
    }

    /// Suspends idle tabs and returns when to check again (`None`: no tab
    /// could become idle). Call whenever the event loop is about to sleep.
    pub(crate) fn suspend_idle_tabs(&mut self) -> Option<Instant> {
        let now = Instant::now();
        if self.tabs.suspend_idle(&mut self.engine, now) {
            self.window.request_redraw();
        }
        self.tabs.next_deadline(now)
    }

    /// Whether the window should close (its last tab was closed).
    pub(crate) fn wants_exit(&self) -> bool {
        self.exit_requested
    }

    /// Routes a window event to shortcuts, the UI and/or the page.
    ///
    /// Browser shortcuts win over everything. Pointer events go to both the UI
    /// and the page: egui needs them to drop focus from the address field when
    /// the page is clicked. Keys go to whichever side has focus.
    pub(crate) fn handle_event(&mut self, event: &WindowEvent) {
        if let WindowEvent::KeyboardInput { event: key, .. } = event
            && key.state.is_pressed()
            && let Some(command) = shortcuts::command(&key.logical_key, self.input.modifiers())
        {
            self.run_command(command);
            self.window.request_redraw();
            return;
        }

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

    /// Applies page events, paints the active page, lays out the toolbar around
    /// it and presents the window.
    pub(crate) fn draw_frame(&mut self) -> anyhow::Result<()> {
        self.apply_engine_events();
        if self.exit_requested {
            return Ok(());
        }
        self.engine.paint_page()?;

        let tabs = self.tabs.infos(&self.engine);
        let chrome = Chrome {
            tabs: &tabs,
            active: self.tabs.active(),
        };
        let engine = &self.engine;
        let frame = self.ui.run(&self.window, &chrome, |area| {
            engine.resize_page(area.size);
            engine.page_compositor()
        });

        self.input.set_page_top(frame.page_area.top);
        let active_state = chrome
            .active
            .and_then(|active| tabs.iter().find(|tab| tab.tab == active))
            .and_then(|tab| tab.state.as_ref());
        self.update_title(active_state);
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

    /// Reflects pages opened or closed by content in the tab strip.
    fn apply_engine_events(&mut self) {
        for event in self.engine.take_events() {
            match event {
                EngineEvent::PageOpened { page, opener } => {
                    self.tabs
                        .adopt(&mut self.engine, page, opener, Instant::now());
                }
                EngineEvent::PageClosed(page) => {
                    if let Some(tab) = self.tabs.tab_of(page) {
                        self.close_tab(tab);
                    }
                }
                EngineEvent::MediaPlayback { page, playing } => {
                    self.tabs.set_playing(page, playing);
                }
            }
        }
    }

    fn run_command(&mut self, command: Command) {
        match command {
            Command::NewTab => self.new_tab(),
            Command::CloseTab => {
                if let Some(active) = self.tabs.active() {
                    self.close_tab(active);
                }
            }
            Command::NextTab => {
                if let Some(next) = self.tabs.next() {
                    self.activate_tab(next);
                }
            }
            Command::PreviousTab => {
                if let Some(previous) = self.tabs.previous() {
                    self.activate_tab(previous);
                }
            }
            Command::FocusAddress => self.ui.focus_address(),
            Command::OpenSettings => match WebAddress::parse(pages::SETTINGS) {
                Ok(address) => self.open_tab_at(address),
                Err(error) => tracing::error!(%error, "invalid settings page address"),
            },
        }
    }

    fn perform(&mut self, action: Action) {
        match action {
            Action::Go(text) => {
                if let Some(address) = omnibox::resolve(&text, self.search) {
                    self.engine.load(address);
                }
            }
            Action::Back => self.engine.go_back(),
            Action::Forward => self.engine.go_forward(),
            Action::Reload => self.engine.reload(),
            Action::NewTab => self.new_tab(),
            Action::CloseTab(tab) => self.close_tab(tab),
            Action::ActivateTab(tab) => self.activate_tab(tab),
        }
    }

    /// Opens the start page in a new tab at the end and makes it active.
    fn open_tab(&mut self) {
        self.open_tab_at(self.start_page.clone());
    }

    /// Opens `address` in a new tab at the end and makes it active.
    fn open_tab_at(&mut self, address: WebAddress) {
        self.tabs.open(&mut self.engine, address, Instant::now());
    }

    /// A tab opened by the user, ready for typing an address.
    fn new_tab(&mut self) {
        self.open_tab();
        self.ui.focus_address();
    }

    fn activate_tab(&mut self, tab: TabId) {
        self.tabs.activate(&mut self.engine, tab, Instant::now());
    }

    /// Closes `tab`; closing the last tab closes the window.
    fn close_tab(&mut self, tab: TabId) {
        self.tabs.close(&mut self.engine, tab, Instant::now());
        if self.tabs.is_empty() {
            self.exit_requested = true;
        }
        self.window.request_redraw();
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
