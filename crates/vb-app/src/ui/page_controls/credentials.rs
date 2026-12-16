//! The dialog for a site that asks for a username and password (HTTP
//! authentication). Nothing typed here is kept or logged.

use egui::{Align, Align2, Area, Context, Frame, Id, Key, Layout, Order, RichText, TextEdit, vec2};
use vb_engine::ControlAnswer;
use vb_theme::METRICS;

use super::{PageView, State};
use crate::i18n::{Strings, Text};

/// Widest dialog, in points.
const WIDTH: f32 = 360.0;
/// Gap between the top of the page and the dialog.
const TOP: f32 = 48.0;

/// Draws the dialog for `host` and returns the user's answer once there is
/// one: the credentials, or a dismissal (the page then loads without them).
pub(super) fn dialog(
    ctx: &Context,
    view: PageView,
    host: &str,
    proxy: bool,
    state: &mut State,
    strings: &Strings,
) -> Option<ControlAnswer> {
    let State::Credentials {
        username,
        password,
        focused,
    } = state
    else {
        return Some(ControlAnswer::Dismiss);
    };
    let (enter, escape) = ctx.input(|input| {
        (
            input.key_pressed(Key::Enter),
            input.key_pressed(Key::Escape),
        )
    });
    let asks = if proxy {
        Text::CredentialsProxy
    } else {
        Text::CredentialsSite
    };
    Area::new(Id::new("page_credentials"))
        .fixed_pos(view.rect.center_top() + vec2(0.0, TOP))
        .pivot(Align2::CENTER_TOP)
        .order(Order::Foreground)
        .show(ctx, |ui| {
            Frame::window(ui.style())
                .inner_margin(METRICS.spacing * 2.0)
                .show(ui, |ui| {
                    ui.set_width(WIDTH.min(view.rect.width() - TOP));
                    ui.label(strings.get(asks));
                    ui.label(RichText::new(host).strong());
                    ui.add_space(METRICS.spacing);
                    ui.label(strings.get(Text::CredentialsUsername));
                    let name = ui.add(TextEdit::singleline(username).desired_width(f32::INFINITY));
                    if !*focused {
                        name.request_focus();
                        *focused = true;
                    }
                    ui.label(strings.get(Text::CredentialsPassword));
                    ui.add(
                        TextEdit::singleline(password)
                            .password(true)
                            .desired_width(f32::INFINITY),
                    );
                    ui.label(
                        RichText::new(strings.get(Text::CredentialsNotKept))
                            .weak()
                            .small(),
                    );
                    let mut answer = None;
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(strings.get(Text::CredentialsSignIn)).clicked() || enter {
                            answer = Some(ControlAnswer::Credentials {
                                username: std::mem::take(username),
                                password: std::mem::take(password),
                            });
                        }
                        if ui.button(strings.get(Text::DialogCancel)).clicked() || escape {
                            answer = Some(ControlAnswer::Dismiss);
                        }
                    });
                    answer
                })
                .inner
        })
        .inner
}
