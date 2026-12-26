//! Everything that exists while the browser window is open: engine, UI and tabs.

use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use anyhow::Context as _;
use vb_engine::{
    ControlAnswer, Engine, EngineConfig, EngineWaker, PageId, ScaleFactor, SearchEngine,
    SurfaceSize, WebAddress,
};
use vb_features::FeatureRegistry;
use vb_storage::Blocking;
use vb_theme::Scheme;
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::window::{Window, WindowAttributes, WindowId};

mod control;
mod features;
mod find;
mod frame;
mod gestures;
mod page_events;
mod tab_events;

use crate::EngineWake;
use crate::appearance;
use crate::bookmarks::Bookmarks;
use crate::browser_api::BrowserApi;
use crate::favicons::Favicons;
use crate::file_picker::FilePicker;
use crate::filters::{Filters, MakeWake};
use crate::find::Finder;
use crate::history::{self, History};
use crate::i18n::Strings;
use crate::input::InputTranslator;
use crate::instance::InstanceServer;
use crate::pages::{self, BundledPages, SharedChoices};
use crate::profile::Startup;
use crate::session::Session;
use crate::settings::{self, LiveSettings};
use crate::settings_api::{SettingsApi, SettingsStore};
use crate::shield::ShieldBlocker;
use crate::shortcuts;
use crate::site_exceptions::SiteExceptions;
use crate::suggestions::Suggestions;
use crate::tabs::BrowserTabs;
use crate::ui::Ui;
use crate::zoom::{SiteZooms, WheelZoom};

/// Product name shown in the window title.
const APP_NAME: &str = "Vbrowser";

/// Application id on Wayland and window class on X11. It matches the name of
/// the installed `vbrowser.desktop` file, so desktops show the right icon.
#[cfg(all(
    unix,
    not(any(target_os = "macos", target_os = "ios", target_os = "android"))
))]
const APP_ID: &str = "vbrowser";

/// The main window's title and, on Linux and the BSDs, its application id.
fn window_attributes() -> WindowAttributes {
    let attributes = Window::default_attributes().with_title(APP_NAME);
    // Wayland's and X11's `with_name` set the same field; one call names both.
    #[cfg(all(
        unix,
        not(any(target_os = "macos", target_os = "ios", target_os = "android"))
    ))]
    let attributes =
        winit::platform::wayland::WindowAttributesExtWayland::with_name(attributes, APP_ID, APP_ID);
    attributes
}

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
    /// Built-in toggleable features (URL tracking cleaner, forced dark mode).
    features: FeatureRegistry,
    /// Records visits and serves the history page.
    history: History,
    /// The star in the bar; also serves the bookmarks page.
    bookmarks: Bookmarks,
    /// What the address field suggests for the text being typed.
    suggestions: Suggestions,
    /// The find bar.
    finder: Finder<PageId>,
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
    /// Pop-ups each page was not allowed to open since its address changed.
    popups_blocked: HashMap<PageId, u32>,
    /// The page in full screen, if any.
    full_screen: Option<page_events::PageFullScreen>,
    /// The site icon of each tab.
    favicons: Favicons,
    /// The open tabs, saved for the next start when the settings ask.
    session: Session,
    /// The system's light or dark preference, when it states one.
    system_scheme: Option<Scheme>,
    /// The scheme the browser and its pages use now.
    scheme: Scheme,
    /// Page title currently shown in the window title, to avoid redundant updates.
    shown_title: Option<String>,
    /// The last tab was closed; the window should close.
    exit_requested: bool,
    /// Single-instance profile lock and IPC listener. Last, so the lock is
    /// released only after `engine` has shut down and flushed `<profile>/web/`.
    instance: Option<InstanceServer>,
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
        let strings = Strings::load(startup.settings.language)?;
        let search = settings::search_engine(startup.settings.search);
        let choices = SharedChoices::new(search, startup.settings.language);
        let start_page = WebAddress::parse(pages::NEW_TAB).context("invalid start page")?;
        let internal_pages = BundledPages::new(choices.clone()).context("invalid internal page")?;
        let attributes = window_attributes();
        let window = Rc::new(
            event_loop
                .create_window(attributes)
                .context("could not create the window")?,
        );

        let instance = startup.instance;
        if let Some(server) = &instance {
            let instance_proxy = proxy.clone();
            server.attach_wake(Box::new(move || {
                // Fails only when the loop is already closing.
                let _ = instance_proxy.send_event(EngineWake);
            }));
        }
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
        let session = Session::new(database.clone(), startup.settings.startup);
        let history = History::new(database.clone(), Rc::clone(&store));
        let bookmarks = Bookmarks::new(database.clone(), Rc::clone(&store));
        let suggestions = Suggestions::new(database, Rc::clone(&store));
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
                bookmarks: bookmarks.clone(),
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
        if let Some(server) = &instance {
            server.log_warnings();
        }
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
            features: settings::features(&store.current()),
            live: LiveSettings::new(store, shield, filters.clone(), choices),
            history,
            bookmarks,
            suggestions,
            finder: Finder::default(),
            sites,
            filters,
            files,
            site_zooms,
            wheel_zoom: WheelZoom::default(),
            popups_blocked: HashMap::new(),
            full_screen: None,
            favicons: Favicons::default(),
            session,
            system_scheme: None,
            scheme: Scheme::Light,
            shown_title: None,
            exit_requested: false,
            instance,
        };
        running.system_scheme = appearance::system_scheme(&running.window);
        running.apply_scheme(running.live.current().appearance);
        let saved = running.session.saved();
        let restored = running
            .tabs
            .restore(&mut running.engine, saved, Instant::now());
        if addresses.is_empty() && !restored {
            running.open_tab();
        }
        // Addresses given on the command line open after the restored tabs,
        // the last one shown.
        for address in addresses {
            running.open_tab_at(address);
        }
        if !restored && let Some(first) = running.tabs.first() {
            running.activate_tab(first);
        }
        running.open_forwarded_requests();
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
        self.open_forwarded_requests();
        for (id, paths) in self.files.take_results() {
            self.engine.answer_control(id, ControlAnswer::Files(paths));
        }
        if let Some(changed) = self.live.take_change() {
            self.search = settings::search_engine(changed.search);
            self.tabs.set_policy(settings::suspension_policy(&changed));
            self.apply_scheme(changed.appearance);
            self.apply_features(&changed);
            self.apply_language(changed.language);
            self.session.set_startup(changed.startup);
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
