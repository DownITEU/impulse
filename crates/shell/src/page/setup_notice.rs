//! The components dialog: what the sources need on this PC (`Setup`'s parts), each with its download or update. It
//! opens unasked once a part is found missing, behind the disclaimer; the user's close keeps it shut until `open`.

use gpui_kit::{
    App, Context, Div, Entity, IntoElement, Render, SharedString, Window,
    component::{h_flex, v_flex},
    prelude::*,
};
use tweak_ui::{
    Role, Text, tokens,
    widgets::{DialogHandle, Press, Size, Variant, button, dialog, text},
};

use crate::{
    agreements::Agreements,
    setup::{Check, Setup, rows},
    ui::{
        dialog::{Kept, headed, show},
        key,
        text::{failed, t},
    },
};

const WIDTH: f32 = 520.;

pub struct SetupNotice {
    setup: Entity<Setup>,
    agreements: Entity<Agreements>,
    /// The notice is due: its dialog is up, or is about to be.
    shown: bool,
    /// The user closed it: it stays closed until `open`.
    dismissed: bool,
    /// A first start: it opens only when asked, the first run having shown the parts.
    quiet: bool,
    /// How many dialogs were opened: a close tells which one it ends.
    opened: u32,
    dialog: Option<DialogHandle>,
}

impl SetupNotice {
    pub fn new(setup: Entity<Setup>, agreements: Entity<Agreements>, quiet: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_in(&setup, window, |notice, _, window, cx| notice.sync(window, cx)).detach();
        // The agreements come first, and the first run: this one shows when they are done.
        cx.observe_in(&agreements, window, |notice, _, window, cx| notice.sync(window, cx)).detach();
        // Back from installing a part by hand: it shows found without a restart.
        cx.observe_window_activation(window, |notice, window, cx| {
            if notice.shown && window.is_window_active() {
                notice.setup.update(cx, |setup, cx| setup.read(cx));
            }
        })
        .detach();
        let mut notice = Self { setup, agreements, shown: false, dismissed: false, quiet, opened: 0, dialog: None };
        notice.sync(window, cx);
        notice
    }

    /// Something at or before this notice is up, or may yet come: the notices after it wait.
    pub fn ahead(&self, cx: &App) -> bool {
        self.shown || self.agreements.read(cx).ahead(cx) || self.setup.read(cx).probing()
    }

    /// Up again after the user closed it.
    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        (self.shown, self.dismissed) = (true, false);
        // A folder the user picked since may have brought a part.
        self.setup.update(cx, |setup, cx| setup.read(cx));
        self.sync(window, cx);
    }

    /// Opens unasked once the parts are read and one is missing; the dialog follows `shown`.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.shown && !self.dismissed && !self.quiet && !self.agreements.read(cx).ahead(cx) {
            let setup = self.setup.read(cx);
            self.shown = !setup.probing() && setup.missing();
        }
        let has = self.dialog.is_open(cx);
        match (self.shown, has) {
            (true, false) => {
                self.opened += 1;
                let (view, closed, number) = (cx.entity(), cx.weak_entity(), self.opened);
                let notice = dialog(self.title(cx), move |handle, _, cx| {
                    let title = view.read(cx).title(cx);
                    headed(title, WIDTH, Some(handle), view.clone(), cx)
                })
                .ignore_scrim()
                .on_close(move |window, cx| {
                    closed.update(cx, |view, cx| view.ended(number, window, cx)).ok();
                });
                self.dialog = show(notice, window, cx);
            }
            (false, true) => self.shut(window, cx),
            _ => {}
        }
        cx.notify();
    }

    fn shut(&self, window: &mut Window, cx: &mut App) {
        self.dialog.close(window, cx);
    }

    /// Dialog `number` closed. By Escape or the ×, while it was due, that is the user's close.
    fn ended(&mut self, number: u32, window: &mut Window, cx: &mut Context<Self>) {
        if number == self.opened && self.shown {
            (self.shown, self.dismissed) = (false, true);
            self.sync(window, cx);
        }
    }

    fn title(&self, cx: &App) -> SharedString {
        t(cx, if self.setup.read(cx).missing() { key::SETUP_TITLE_MISSING } else { key::SETUP_TITLE })
    }

    /// CHECK FOR UPDATES and its answer, none while a part is missing: only what is there updates. The × closes.
    fn footer(&self, cx: &Context<Self>) -> Option<Div> {
        let tk = tokens(cx);
        let setup = self.setup.read(cx);
        if setup.missing() {
            return None;
        }
        let check = setup.checked();
        let running = matches!(check, Check::Running);
        let note = match check {
            Check::Failed(failure) => Some((failed(cx, key::SETUP_WHY, failure), tk.color.warning.ink)),
            Check::Done if !setup.newer() => Some((t(cx, key::SETUP_CURRENT), tk.color.text_3)),
            _ => None,
        };
        let label = if running { key::SETUP_CHECKING } else { key::SETUP_CHECK };
        let check = button("setup-check", t(cx, label), Variant::Outline, Role::Neutral, Size::Md, cx)
            .on_press_unless(running, cx.listener(|view, _, _, cx| view.setup.update(cx, |setup, cx| setup.check(cx))));
        let note = note.map(|(line, color)| text(Text::Meta, line, cx).text_color(color).flex_1().min_w_0());
        Some(h_flex().items_center().gap(tk.u(3.)).pt(tk.u(2.)).child(check).children(note))
    }
}

impl Render for SetupNotice {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        v_flex()
            .gap(tk.u(2.))
            .p(tk.u(5.))
            .child(text(Text::Body, t(cx, key::SETUP_BODY), cx).text_color(tk.color.text_3))
            .children(rows(&self.setup, |_| true, cx))
            .children(self.footer(cx))
    }
}
