//! The exclusive fullscreen warning: a dialog as the overlay goes over such a game, until the user turns it off, and the
//! chip that stays in the overlay's top bar.

use gpui_kit::{App, Context, Entity, EventEmitter, IntoElement, Render, Window, prelude::*, relative};
use tweak_ui::{
    Role, Text, tokens,
    widgets::{DialogHandle, Press, Size, Variant, button, frame, icon, text},
};

use crate::{
    settings::Settings,
    ui::{
        assets::Icon,
        dialog::{Kept, message, show, titled},
        key,
        text::t,
    },
};

/// The dialog closed: the overlay takes the focus back.
pub(super) struct Closed;

pub(super) struct Warning {
    settings: Entity<Settings>,
    dialog: Option<DialogHandle>,
}

impl EventEmitter<Closed> for Warning {}

impl Warning {
    pub fn new(settings: Entity<Settings>) -> Self {
        Self { settings, dialog: None }
    }

    /// The overlay went over a game in exclusive fullscreen: asked on each entry unless the user turned it off.
    pub fn entered(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings.read(cx).prefs().skip_exclusive_warning {
            return;
        }
        let closed = cx.weak_entity();
        let question = titled(key::OVERLAY_EXCLUSIVE_TITLE, None, cx.entity(), cx).on_close(move |_, cx| {
            closed.update(cx, |_, cx| cx.emit(Closed)).ok();
        });
        self.dialog = show(question, window, cx);
    }

    /// Closes the question; whether it was open.
    pub fn hide(&self, window: &mut Window, cx: &mut App) -> bool {
        let was = self.dialog.is_open(cx);
        self.dialog.close(window, cx);
        was
    }
}

impl Render for Warning {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let buttons = [
            button("exclusive-skip", t(cx, key::OVERLAY_EXCLUSIVE_SKIP), Variant::Outline, Role::Neutral, Size::Md, cx).on_press(
                cx.listener(|view, _, window, cx| {
                    view.settings.update(cx, |settings, cx| settings.edit(|prefs| prefs.skip_exclusive_warning = true, cx));
                    view.hide(window, cx);
                }),
            ),
            button("exclusive-ok", t(cx, key::OVERLAY_EXCLUSIVE_OK), Variant::Solid, Role::Accent, Size::Md, cx).on_press(cx.listener(
                |view, _, window, cx| {
                    view.hide(window, cx);
                },
            )),
        ];
        message(t(cx, key::OVERLAY_EXCLUSIVE_BODY), buttons, cx)
    }
}

/// Under the game's title while the layer may not show over the game. Low, so title and chip end above the docks.
pub(super) fn chip(cx: &App) -> impl IntoElement {
    let tk = tokens(cx);
    frame(cx)
        .flex()
        .items_center()
        .min_w_0()
        .max_w_full()
        .gap(tk.u(2.))
        .px(tk.u(2.5))
        .py(tk.u(1.))
        .border_color(tk.color.warning.edge)
        .bg(tk.color.scrim)
        .child(icon(Icon::Warn.path(), 12., tk.color.warning.ink).flex_none())
        .child(
            text(Text::Meta, t(cx, key::OVERLAY_EXCLUSIVE_CHIP), cx).line_height(relative(1.)).truncate().text_color(tk.color.warning.ink),
        )
}
