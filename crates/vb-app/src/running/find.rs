//! Find in page: the find bar's commands carried out on the active page.

use vb_engine::PageId;

use super::Running;
use crate::find::{FindCall, StopCall};

impl Running {
    /// Opens the find bar on the active page, or focuses it if it is open.
    pub(super) fn open_find(&mut self) {
        let Some(page) = self.engine.active_page() else {
            return;
        };
        self.ui.focus_find();
        let call = self.finder.open(page);
        self.run_find(call);
    }

    /// Goes to the next match, or the previous one.
    pub(super) fn find_step(&mut self, forward: bool) {
        let call = self.finder.step(forward);
        self.run_find(call);
    }

    /// Asks the engine for `call`, if there is one.
    pub(super) fn run_find(&mut self, call: Option<FindCall<PageId>>) {
        if let Some(call) = call {
            self.engine
                .find(call.page, &call.query, call.target, call.request);
            self.window.request_redraw();
        }
    }

    /// Clears the selection a search left, if there is one to clear.
    pub(super) fn stop_find(&mut self, stop: Option<StopCall<PageId>>) {
        if let Some(stop) = stop {
            self.engine.stop_finding(stop.page, &stop.query);
            self.window.request_redraw();
        }
    }

    /// Closes the find bar when another tab becomes active.
    pub(super) fn keep_find_on_active_page(&mut self) {
        let stop = self.finder.follow_active(self.engine.active_page());
        self.stop_find(stop);
    }
}
