//! What the window does in response to the engine, shortcuts and the
//! browser chrome: tab operations, navigation and the window title.

use std::time::Instant;

use vb_engine::{EngineEvent, PageState, WebAddress};
use vb_tabs::TabId;

use super::{APP_NAME, Running};
use crate::history;
use crate::pages;
use crate::shortcuts::Command;
use crate::ui::{Action, omnibox};

impl Running {
    /// Reflects pages opened or closed by content in the tab strip.
    pub(super) fn apply_engine_events(&mut self) {
        for event in self.engine.take_events() {
            match event {
                EngineEvent::PageOpened { page, opener } => {
                    self.tabs
                        .adopt(&mut self.engine, page, opener, Instant::now());
                }
                EngineEvent::PageLoaded(page) => {
                    if let Some(state) = self.engine.page_state(page) {
                        self.history.page_loaded(&state, history::now());
                    }
                }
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
            }
        }
    }

    pub(super) fn run_command(&mut self, command: Command) {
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
            Command::OpenSettings => self.open_internal(pages::SETTINGS),
            Command::OpenHistory => self.open_internal(pages::HISTORY),
        }
    }

    pub(super) fn perform(&mut self, action: Action) {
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
        self.tabs.open(&mut self.engine, address, Instant::now());
    }

    /// A tab opened by the user, ready for typing an address.
    fn new_tab(&mut self) {
        self.open_tab();
        self.ui.focus_address();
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
}
