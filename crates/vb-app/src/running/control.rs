//! What the window does in response to the engine, shortcuts and the
//! browser chrome: tab operations, navigation and the window title.

use std::time::Instant;

use vb_engine::{
    ControlAnswer, ControlChange, ControlKind, EngineEvent, LoadState, PageControl, PageState,
    WebAddress,
};
use vb_storage::{Appearance, Blocking, Language};
use vb_tabs::TabId;
use vb_theme::Scheme;

use super::{APP_NAME, Running};
use crate::appearance;
use crate::file_picker;
use crate::history;
use crate::i18n::{Strings, Text};
use crate::pages;
use crate::shortcuts::{self, Command};
use crate::site_exceptions;
use crate::ui::{Action, SiteBlocking, SiteBlockingState, omnibox};
use crate::zoom::ZoomStep;

impl Running {
    /// Reflects pages opened or closed by content in the tab strip.
    pub(super) fn apply_engine_events(&mut self) {
        for event in self.engine.take_events() {
            if matches!(
                event,
                EngineEvent::PageOpened { .. }
                    | EngineEvent::AddressChanged(_)
                    | EngineEvent::TitleChanged(_)
                    | EngineEvent::PageClosed(_)
            ) {
                self.session.mark_changed();
            }
            match event {
                EngineEvent::PageOpened {
                    page,
                    opener,
                    opening,
                } => self.page_opened(page, opener, opening),
                EngineEvent::FaviconChanged(page) => self.favicon_changed(page),
                EngineEvent::PageLoaded(page) => {
                    if let Some(state) = self.engine.page_state(page) {
                        self.history.page_loaded(&state, history::now());
                    }
                    let call = self.finder.page_loaded(page);
                    self.run_find(call);
                }
                EngineEvent::AddressChanged(page) => {
                    self.finder.address_changed(page);
                    self.apply_site_zoom(page);
                    self.popups_blocked.remove(&page);
                }
                EngineEvent::PopupBlocked(page) => self.popup_blocked(page),
                EngineEvent::FullScreen { page, on } => self.page_full_screen(page, on),
                EngineEvent::TitleChanged(page) => {
                    if let Some(state) = self.engine.page_state(page) {
                        self.history.title_changed(&state);
                    }
                }
                EngineEvent::PageClosed(page) => {
                    if let Some(tab) = self.tabs.tab_of(page) {
                        self.close_tab(tab);
                    }
                }
                EngineEvent::MediaPlayback { page, playing } => {
                    self.tabs.set_playing(page, playing);
                }
                EngineEvent::FindResult {
                    page,
                    request,
                    matches,
                } => {
                    tracing::debug!(?request, ?matches, "find answer");
                    self.finder.answer(page, request, matches);
                }
            }
        }
    }

    /// Takes the controls pages asked for or withdrew: file pickers open as
    /// native dialogs, the rest are drawn over the page.
    pub(super) fn apply_control_changes(&mut self) {
        for change in self.engine.take_control_changes() {
            if let ControlChange::Shown(PageControl {
                id,
                kind: ControlKind::Files(request),
                ..
            }) = &change
            {
                let labels = file_picker::Labels {
                    title: self.ui.text(Text::FilePickerTitle).to_owned(),
                    filter: self.ui.text(Text::FilePickerFilter).to_owned(),
                };
                if !self.files.open(*id, request, labels) {
                    self.engine.answer_control(*id, ControlAnswer::Dismiss);
                }
                continue;
            }
            self.ui.apply_control(change);
        }
    }

    pub(super) fn run_command(&mut self, command: Command) {
        tracing::debug!(?command, "shortcut");
        self.session.on_command(command);
        match command {
            Command::NewTab => self.new_tab(),
            Command::NewPrivateWindow => self.open_private_window(),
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
            Command::OpenSettings => self.open_internal(pages::SETTINGS),
            Command::OpenHistory => self.open_internal(pages::HISTORY),
            Command::OpenBookmarks => self.open_internal(pages::BOOKMARKS),
            Command::ToggleBookmark => self.toggle_bookmark(),
            Command::Find => self.open_find(),
            Command::FindNext | Command::FindPrevious if !self.finder.is_open() => {
                self.open_find();
            }
            Command::FindNext => self.find_step(true),
            Command::FindPrevious => self.find_step(false),
            Command::Reload => self.engine.reload(),
            Command::Stop => self.engine.stop(),
            Command::Back => self.engine.go_back(),
            Command::Forward => self.engine.go_forward(),
            Command::ReopenClosedTab => {
                self.tabs.reopen_closed(&mut self.engine, Instant::now());
            }
            Command::GoToTab(index) => {
                if let Some(tab) = self.tabs.nth(index) {
                    self.activate_tab(tab);
                }
            }
            Command::GoToLastTab => {
                if let Some(tab) = self.tabs.last() {
                    self.activate_tab(tab);
                }
            }
            Command::Zoom(step) => self.zoom_active(step),
            Command::ToggleFullScreen => self.toggle_full_screen(),
            Command::ExitPageFullScreen => {
                self.leave_page_full_screen();
            }
        }
    }

    /// What decides whether Esc stops a load: the active page is loading
    /// and the keyboard is the page's, not the address field's or a dialog's.
    pub(super) fn shortcut_context(&self) -> shortcuts::Context {
        let loading = self
            .engine
            .active_page()
            .and_then(|page| self.engine.page_state(page))
            .is_some_and(|state| state.load == LoadState::Loading);
        shortcuts::Context {
            can_stop: loading && !self.ui.wants_keyboard(),
            page_full_screen: self.full_screen.is_some(),
        }
    }

    pub(super) fn perform(&mut self, action: Action) {
        self.session.on_action(&action);
        if self.tab_menu(&action) {
            return;
        }
        match action {
            Action::Go(text) => {
                if let Some(address) = omnibox::resolve(&text, self.search) {
                    let address = self.clean_address(address);
                    self.engine.load(address);
                }
            }
            Action::AddressTyped(text) => {
                self.suggestions.update(&text, history::now());
                self.window.request_redraw();
            }
            Action::ToggleBookmark => self.toggle_bookmark(),
            Action::FindTyped(query) => {
                let call = self.finder.typed(&query);
                self.run_find(call);
            }
            Action::FindStep(forward) => self.find_step(forward),
            Action::CloseFind => {
                let stop = self.finder.close();
                self.stop_find(stop);
            }
            Action::OpenFind => self.open_find(),
            Action::ToggleFullScreen => self.toggle_full_screen(),
            Action::OpenBookmarks => self.open_internal(pages::BOOKMARKS),
            Action::OpenHistory => self.open_internal(pages::HISTORY),
            Action::OpenSettings => self.open_internal(pages::SETTINGS),
            Action::Back => self.engine.go_back(),
            Action::Forward => self.engine.go_forward(),
            Action::Reload => self.engine.reload(),
            Action::Stop => self.engine.stop(),
            Action::ResetZoom => self.zoom_active(ZoomStep::Reset),
            Action::SetPopupsAllowed(allowed) => self.set_popups_allowed(allowed),
            Action::NewTab => self.new_tab(),
            Action::NewPrivateWindow => self.open_private_window(),
            Action::CloseTab(tab) => self.close_tab(tab),
            Action::ActivateTab(tab) => self.activate_tab(tab),
            Action::SetSiteBlocking { site, blocking } => {
                let excepted = blocking == Blocking::Off;
                match self.sites.set(&site, excepted, history::now()) {
                    Ok(()) => self.engine.reload(),
                    Err(error) => tracing::error!(%error, "could not change blocking on a site"),
                }
            }
            // Handled by `tab_menu`.
            Action::MoveTab { .. }
            | Action::ReloadTab(_)
            | Action::DuplicateTab(_)
            | Action::TogglePinTab(_)
            | Action::SuspendTab(_)
            | Action::SuspendOtherTabs(_)
            | Action::CloseOtherTabs(_)
            | Action::CloseTabsToRight(_)
            | Action::ReopenClosedTab => {}
        }
    }

    /// Bookmarks the active page, or removes its bookmark.
    fn toggle_bookmark(&mut self) {
        let Some(state) = self
            .engine
            .active_page()
            .and_then(|page| self.engine.page_state(page))
        else {
            return;
        };
        if let Some(url) = state.url.as_deref() {
            self.bookmarks
                .toggle(url, state.title.as_deref(), history::now());
            self.window.request_redraw();
        }
    }

    /// Opens the start page in a new tab at the end and makes it active.
    pub(super) fn open_tab(&mut self) {
        self.open_tab_at(self.start_page.clone());
    }

    /// Opens the internal page at `address` in a new tab.
    fn open_internal(&mut self, address: &str) {
        match WebAddress::parse(address) {
            Ok(address) => self.open_tab_at(address),
            Err(error) => tracing::error!(%error, "invalid internal page address"),
        }
    }

    /// Opens `address` in a new tab at the end and makes it active.
    pub(super) fn open_tab_at(&mut self, address: WebAddress) {
        let address = self.clean_address(address);
        self.tabs.open(&mut self.engine, address, Instant::now());
    }

    /// A tab opened by the user, ready for typing an address.
    fn new_tab(&mut self) {
        self.open_tab();
        self.ui.focus_address();
    }

    /// Launches a separate temporary-profile window (ADR 0027) so it stays
    /// fully isolated from this profile's cookies and storage.
    fn open_private_window(&self) {
        let executable = std::env::var_os("APPIMAGE")
            .map(std::path::PathBuf::from)
            .map_or_else(std::env::current_exe, Ok);
        match executable.and_then(|exe| {
            std::process::Command::new(exe)
                .arg("--temporary-profile")
                .spawn()
        }) {
            Ok(_) => tracing::info!("opened a temporary-profile window"),
            Err(error) => tracing::error!(%error, "could not open a private window"),
        }
    }

    pub(super) fn activate_tab(&mut self, tab: TabId) {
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

    pub(super) fn update_title(&mut self, page: Option<&PageState>) {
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

    /// Blocking on the site of the page `state` shows, if it is a web page.
    pub(super) fn site_blocking(&self, state: Option<&PageState>) -> Option<SiteBlocking> {
        let site = site_exceptions::site_of(state?.url.as_deref()?)?;
        let state = if self.live.current().blocking == Blocking::Off {
            SiteBlockingState::OffEverywhere
        } else if self.sites.is_excepted(&site) {
            SiteBlockingState::OffHere
        } else {
            SiteBlockingState::On
        };
        Some(SiteBlocking { site, state })
    }

    /// Uses the light or dark scheme `choice` calls for, in the UI and pages.
    pub(super) fn apply_scheme(&mut self, choice: Appearance) {
        let scheme = appearance::scheme(choice, self.system_scheme);
        self.ui.set_scheme(scheme);
        self.engine.set_scheme(scheme);
        if scheme != self.scheme {
            tracing::debug!(?choice, system = ?self.system_scheme, ?scheme, "color scheme changed");
            self.scheme = scheme;
            self.window.request_redraw();
        }
        self.apply_force_dark();
    }

    /// Shows the interface in `language`. The internal pages follow the
    /// setting by themselves, as they load.
    pub(super) fn apply_language(&mut self, language: Language) {
        if language == self.ui.language() {
            return;
        }
        match Strings::load(language) {
            Ok(strings) => {
                self.ui.set_strings(strings);
                self.window.request_redraw();
            }
            Err(error) => tracing::error!(%error, "could not change the language"),
        }
    }

    /// Opens any command line arguments forwarded by another launch and
    /// brings the window to the front.
    pub(super) fn open_forwarded_requests(&mut self) {
        let Some(instance) = &self.instance else {
            return;
        };
        let requests = instance.take_requests();
        if requests.is_empty() {
            return;
        }
        for args in requests {
            for address in crate::cli::startup_addresses(args, self.search) {
                self.open_tab_at(address);
                self.session.mark_changed();
            }
        }
        self.window.focus_window();
        self.window.request_redraw();
    }

    /// Takes in the system's preference, which matters if the user chose to
    /// follow it.
    pub(super) fn follow_system_scheme(&mut self, system: Option<Scheme>) {
        if system != self.system_scheme {
            self.system_scheme = system;
            self.apply_scheme(self.live.current().appearance);
        }
    }
}
