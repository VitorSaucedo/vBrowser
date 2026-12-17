//! One frame: page events applied, the page painted, the bar laid out
//! around it and the window presented.

use super::Running;
use crate::ui::{Chrome, SuggestionList};

impl Running {
    /// Applies page events, paints the active page, lays out the toolbar around
    /// it and presents the window.
    pub(crate) fn draw_frame(&mut self) -> anyhow::Result<()> {
        self.apply_engine_events();
        if self.exit_requested {
            return Ok(());
        }
        self.apply_control_changes();
        self.keep_full_screen_on_active_page();
        self.keep_find_on_active_page();
        self.engine.paint_page()?;

        let mut tabs = self.tabs.infos(&self.engine);
        self.favicons.keep_only(|tab| self.tabs.contains(tab));
        for info in &mut tabs {
            info.favicon = self.favicons.get(info.tab);
        }
        if let Some(active) = self.tabs.active()
            && let Some(info) = tabs.iter_mut().find(|info| info.tab == active)
        {
            info.site = self.site_blocking(info.state.as_ref());
            info.zoom = self.active_zoom();
            info.popups = self.popup_notice();
            info.bookmarked = info
                .state
                .as_ref()
                .and_then(|state| state.url.as_deref())
                .and_then(|url| self.bookmarks.is_bookmarked(url));
        }
        let chrome = Chrome {
            tabs: &tabs,
            active: self.tabs.active(),
            page: self.engine.active_page(),
            cursor: self.engine.cursor(),
            status: self.engine.status_text(),
            suggestions: SuggestionList {
                text: self.suggestions.text(),
                found: self.suggestions.found(),
                search: self.search,
            },
            find: self.finder.is_open().then(|| self.finder.status()),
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

        let (tabs, engine) = (&self.tabs, &self.engine);
        self.session.save_if_changed(|| tabs.snapshot(engine));

        let (ui, window) = (&mut self.ui, &self.window);
        self.engine.present(|| ui.paint(window))?;
        if self.ui.needs_repaint() {
            self.window.request_redraw();
        }
        Ok(())
    }
}
