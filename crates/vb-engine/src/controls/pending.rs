//! The controls waiting for the user's answer, holding Servo's objects.

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use servo::{
    AuthenticationRequest, EmbedderControl, EmbedderControlId, RgbColor, SimpleDialog, WebViewId,
};

use super::convert;
use super::{ControlAnswer, ControlChange, ControlId, ControlKind, PageControl};
use crate::PageId;

/// How soon after appearing a `<select>` list may be withdrawn for it to
/// count as closed by the focus that followed the click (see
/// [`Controls::take_select_reopen`]).
const REOPEN_WITHIN: Duration = Duration::from_millis(300);

/// A control waiting for the user, still holding Servo's object.
struct Waiting {
    id: ControlId,
    page: WebViewId,
    held: Held,
    shown_at: Instant,
}

/// Servo's object for a waiting control, answered once.
enum Held {
    /// A control Servo hands over as an embedder control.
    Control {
        servo_id: EmbedderControlId,
        control: EmbedderControl,
    },
    /// A request for HTTP credentials; dropping it loads without any.
    Credentials(AuthenticationRequest),
}

/// The controls pages asked for and the user has not answered yet.
#[derive(Default)]
pub(crate) struct Controls {
    next_id: Cell<u64>,
    waiting: RefCell<Vec<Waiting>>,
    changes: RefCell<Vec<ControlChange>>,
    /// A page whose `<select>` list closed as soon as it opened.
    reopen: Cell<Option<WebViewId>>,
}

impl Controls {
    /// Takes in a control a page asked for. Kinds the browser does not show
    /// (input method requests) are dropped, which answers them by default.
    pub(crate) fn show(&self, page: WebViewId, control: EmbedderControl) {
        let Some(kind) = convert::kind(&control) else {
            return;
        };
        let servo_id = control.id();
        self.wait(page, kind, Held::Control { servo_id, control });
    }

    /// Takes in a site's request for a username and password.
    pub(crate) fn ask_credentials(&self, page: WebViewId, request: AuthenticationRequest) {
        let kind = ControlKind::Credentials {
            host: request.url().host_str().unwrap_or_default().to_owned(),
            proxy: request.for_proxy(),
        };
        self.wait(page, kind, Held::Credentials(request));
    }

    fn wait(&self, page: WebViewId, kind: ControlKind, held: Held) {
        tracing::debug!(control = kind.name(), "page asked for a control");
        let id = ControlId(self.next_id.get());
        self.next_id.set(id.0 + 1);
        self.waiting.borrow_mut().push(Waiting {
            id,
            page,
            held,
            shown_at: Instant::now(),
        });
        let page = PageId(page);
        self.changes
            .borrow_mut()
            .push(ControlChange::Shown(PageControl { id, page, kind }));
    }

    /// The page withdrew a control (it lost focus, the page navigated...).
    pub(crate) fn hide(&self, servo_id: EmbedderControlId) {
        let position = self.waiting.borrow().iter().position(
            |waiting| matches!(waiting.held, Held::Control { servo_id: id, .. } if id == servo_id),
        );
        if let Some(position) = position {
            let waiting = self.waiting.borrow_mut().remove(position);
            let select = matches!(
                waiting.held,
                Held::Control {
                    control: EmbedderControl::SelectElement(_),
                    ..
                }
            );
            if closed_by_focus(select, waiting.shown_at.elapsed()) {
                self.reopen.set(Some(waiting.page));
            }
            self.changes
                .borrow_mut()
                .push(ControlChange::Hidden(waiting.id));
        }
    }

    /// Drops every control of a closed page.
    pub(crate) fn forget_page(&self, page: WebViewId) {
        let mut gone = Vec::new();
        self.waiting.borrow_mut().retain(|waiting| {
            let keep = waiting.page != page;
            if !keep {
                gone.push(ControlChange::Hidden(waiting.id));
            }
            keep
        });
        self.changes.borrow_mut().extend(gone);
    }

    /// Sends the user's answer to the page. Unknown ids (already withdrawn)
    /// are ignored.
    pub(crate) fn answer(&self, id: ControlId, answer: ControlAnswer) {
        let position = self
            .waiting
            .borrow()
            .iter()
            .position(|waiting| waiting.id == id);
        let Some(position) = position else {
            return;
        };
        let waiting = self.waiting.borrow_mut().remove(position);
        match waiting.held {
            Held::Control { control, .. } => respond(control, answer),
            Held::Credentials(request) => {
                if let ControlAnswer::Credentials { username, password } = answer {
                    request.authenticate(username, password);
                }
            }
        }
    }

    /// A page whose `<select>` list was withdrawn right after it opened, if
    /// any since the last call.
    ///
    /// Servo 0.9.0 opens the list on `mousedown`, then focuses the element,
    /// and its focus handler withdraws the list
    /// (`HTMLSelectElement::handle_event`): the first click on a `<select>`
    /// without focus shows nothing. Repeating the click once the element has
    /// focus opens it for good.
    pub(crate) fn take_select_reopen(&self) -> Option<WebViewId> {
        self.reopen.take()
    }

    /// Controls shown or hidden since the last call.
    pub(crate) fn take_changes(&self) -> Vec<ControlChange> {
        std::mem::take(&mut *self.changes.borrow_mut())
    }
}

/// Answers Servo's object. Answers that do not fit are dropped with it,
/// which dismisses the control.
fn respond(control: EmbedderControl, answer: ControlAnswer) {
    match (control, answer) {
        (EmbedderControl::SimpleDialog(dialog), ControlAnswer::Confirm) => dialog.confirm(),
        (
            EmbedderControl::SimpleDialog(SimpleDialog::Prompt(mut prompt)),
            ControlAnswer::Prompt(text),
        ) => {
            prompt.set_current_value(&text);
            prompt.confirm();
        }
        (EmbedderControl::SimpleDialog(dialog), _) => dialog.dismiss(),
        (EmbedderControl::SelectElement(mut select), ControlAnswer::Select(ids)) => {
            select.select(ids);
            select.submit();
        }
        (EmbedderControl::ContextMenu(menu), ControlAnswer::Menu(action)) => {
            menu.select(convert::servo_action(action));
        }
        (EmbedderControl::ContextMenu(menu), _) => menu.dismiss(),
        (EmbedderControl::FilePicker(mut picker), ControlAnswer::Files(paths))
            if !paths.is_empty() =>
        {
            picker.select(&paths);
            picker.submit();
        }
        (EmbedderControl::FilePicker(picker), _) => picker.dismiss(),
        (EmbedderControl::ColorPicker(mut picker), ControlAnswer::Color([red, green, blue])) => {
            picker.select(Some(RgbColor { red, green, blue }));
            picker.submit();
        }
        // Dropping Servo's object answers with "nothing chosen".
        _ => {}
    }
}

/// Whether a withdrawn control is a `<select>` list closed by Servo's focus
/// handling, rather than by the page.
fn closed_by_focus(select: bool, shown_for: Duration) -> bool {
    select && shown_for < REOPEN_WITHIN
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_select_lists_withdrawn_at_once_are_reopened() {
        let soon = Duration::from_millis(20);
        assert!(closed_by_focus(true, soon));
        assert!(!closed_by_focus(true, REOPEN_WITHIN));
        assert!(!closed_by_focus(false, soon));
    }
}
