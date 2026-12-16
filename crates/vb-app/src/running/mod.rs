//! Everything that exists while the browser window is open: engine, UI and tabs.

use std::rc::Rc;
use std::time::Instant;

use anyhow::Context as _;
use vb_engine::{
    ControlAnswer, Engine, EngineConfig, EngineWaker, ScaleFactor, SearchEngine, SurfaceSize,
    WebAddress,
};
use vb_storage::Blocking;
use vb_theme::Scheme;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::window::{Window, WindowId};

mod control;
mod gestures;

use crate::EngineWake;
use crate::appearance;
use crate::browser_api::BrowserApi;
use crate::file_picker::FilePicker;
use crate::filters::{Filters, MakeWake};
use crate::history::{self, History};
use crate::i18n::Strings;
use crate::input::InputTranslator;
use crate::pages::{self, BundledPages, SharedSearch};
use crate::profile::Startup;
use crate::settings::{self, LiveSettings};
use crate::settings_api::{SettingsApi, SettingsStore};
use crate::shield::ShieldBlocker;
use crate::shortcuts;
use crate::site_exceptions::SiteExceptions;
use crate::tabs::BrowserTabs;
use crate::ui::{Chrome, Ui};
use crate::zoom::{SiteZooms, WheelZoom};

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
    /// Records visits and serves the history page.
    history: History,
    /// Sites where the user turned blocking off.
    sites: SiteExceptions,
    /// Filter list updates.
    filters: Filters,
    /// Native file pickers for uploads.
    files: FilePicker,
    /// The zoom each site keeps.
    site_zooms: SiteZooms,
    /// Ctrl+wheel scrolling not yet worth a zoom step.
    wheel_zoom: WheelZoom,
    /// The system's light or dark preference, when it states one.
    system_scheme: Option<Scheme>,
    /// The scheme the browser and its pages use now.
    scheme: Scheme,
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

        let files_proxy = proxy.clone();
        let files = FilePicker::new(move || {
            // Fails only when the loop is already closing.
            let _ = files_proxy.send_event(EngineWake);
        });
        let filters_proxy = proxy.clone();
        let make_wake: MakeWake = Box::new(move || {
            let proxy = filters_proxy.clone();
            Box::new(move || {
                // Fails only when the loop is already closing.
                let _ = proxy.send_event(EngineWake);
            })
        });
        let waker = EngineWaker::new(move || {
            // Fails only when the loop is already closing, so there is nothing to wake.
            if proxy.send_event(EngineWake).is_err() {
                tracing::debug!("event loop closed before Servo could wake it");
            }
        });
        let redraw_target = Rc::clone(&window);
        let shield = ShieldBlocker::off();
        let database = startup.database.map(Rc::new);
        let store = Rc::new(SettingsStore::new(startup.settings, database.clone()));
        let filters = Filters::new(
            startup.filters_dir,
            database.clone(),
            Rc::clone(&store),
            shield.clone(),
            make_wake,
        );
        let shield_load_time = match startup.settings.blocking {
            Blocking::On => Some(filters.start_blocking()?),
            Blocking::Off => None,
        };
        let sites = SiteExceptions::new(database.clone(), shield.clone());
        let site_zooms = SiteZooms::load(database.clone());
        let history = History::new(database, Rc::clone(&store));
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
            BrowserApi {
                settings: SettingsApi(Rc::clone(&store)),
                history: history.clone(),
                sites: sites.clone(),
                filters: filters.clone(),
            },
            move || redraw_target.request_redraw(),
        )
        .context("could not start the engine")?;
        // Logged only now: Servo installs the logger while starting.
        match shield_load_time {
            Some(elapsed) => tracing::info!(
                ?elapsed,
                downloaded = filters.uses_downloaded_lists(),
                "filter engine loaded"
            ),
            None => tracing::info!("ad and tracker blocking is off"),
        }
        startup.report.log();
        sites.apply_saved();
        history.prune(history::now());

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
            live: LiveSettings::new(store, shield, filters.clone(), shared_search),
            history,
            sites,
            filters,
            files,
            site_zooms,
            wheel_zoom: WheelZoom::default(),
            system_scheme: None,
            scheme: Scheme::Light,
            shown_title: None,
            exit_requested: false,
        };
        running.system_scheme = appearance::system_scheme(&running.window);
        running.apply_scheme(running.live.current().appearance);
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
        for (id, paths) in self.files.take_results() {
            self.engine.answer_control(id, ControlAnswer::Files(paths));
        }
        if let Some(changed) = self.live.take_change() {
            self.search = settings::search_engine(changed.search);
            self.tabs.set_policy(settings::suspension_policy(&changed));
            self.apply_scheme(changed.appearance);
        }
    }

    /// Suspends idle tabs, starts a due filter list update and the engine's
    /// due work (looking again for late ads), and returns
    /// when to check again (`None`: nothing is waiting). Call whenever the
    /// event loop is about to sleep.
    pub(crate) fn run_timers(&mut self) -> Option<Instant> {
        let now = Instant::now();
        if self.tabs.suspend_idle(&mut self.engine, now) {
            self.window.request_redraw();
        }
        self.filters.run_due();
        self.engine.run_timers();
        let deadlines = [
            self.tabs.next_deadline(now),
            self.filters.next_deadline(),
            self.engine.next_deadline(),
        ];
        deadlines.into_iter().flatten().min()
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
            && let Some(command) = shortcuts::command(
                &key.logical_key,
                self.input.modifiers(),
                self.shortcut_context(),
            )
        {
            self.run_command(command);
            self.window.request_redraw();
            return;
        }
        if self.browser_gesture(event) {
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
        // A click or scroll on a popup over the page is the popup's alone.
        let on_chrome = matches!(
            event,
            WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. }
        ) && self.ui.pointer_over_chrome();
        if (!is_keyboard || !ui_has_keyboard)
            && !on_chrome
            && !self.ui.page_blocked()
            && let Some(input) = self.input.translate(event)
        {
            self.engine.handle_input(input);
        }

        match event {
            WindowEvent::Focused(focused) => {
                self.engine.set_focused(*focused);
                // The desktop may have switched light/dark meanwhile.
                if *focused {
                    self.follow_system_scheme(appearance::system_scheme(&self.window));
                }
            }
            WindowEvent::ThemeChanged(theme) => {
                self.follow_system_scheme(Some(appearance::from_winit(*theme)));
            }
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
        self.apply_control_changes();
        self.engine.paint_page()?;

        let mut tabs = self.tabs.infos(&self.engine);
        if let Some(active) = self.tabs.active()
            && let Some(info) = tabs.iter_mut().find(|info| info.tab == active)
        {
            info.site = self.site_blocking(info.state.as_ref());
            info.zoom = self.active_zoom();
        }
        let chrome = Chrome {
            tabs: &tabs,
            active: self.tabs.active(),
            page: self.engine.active_page(),
            cursor: self.engine.cursor(),
            status: self.engine.status_text(),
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
        if !frame.answers.is_empty() {
            for (id, answer) in frame.answers {
                self.engine.answer_control(id, answer);
            }
            self.window.request_redraw();
        }

        let (ui, window) = (&mut self.ui, &self.window);
        self.engine.present(|| ui.paint(window))?;
        if self.ui.needs_repaint() {
            self.window.request_redraw();
        }
        Ok(())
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
