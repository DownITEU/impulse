//! The Settings `HOTKEYS` tab: whether and where hotkeys fire, and the app's own keys by what they serve, with their reset
//! and unset.

use client::bindings::{Global, Scope};
use gpui_kit::{
    Context, Entity, IntoElement, Render, Window,
    component::{h_flex, v_flex},
    prelude::*,
};
use i18n::Key as Message;
use tweak_ui::{
    Role, Text, tokens,
    widgets::{Press, Size, Variant, button, segmented, switch, text},
};

use super::{GlobalCap, Hotkeys, setting as global_setting};
use crate::{
    settings::{Setting, setting},
    ui::{dialog::ask, key, text::t},
};

const GROUPS: [(Message, &[Global]); 5] = [
    (key::SETTINGS_OVERLAY, &[Global::Overlay]),
    (key::OVERLAY_DOCK_MINIMAP, &[Global::Minimap, Global::ZoomIn, Global::ZoomOut]),
    (key::OVERLAY_DOCK_NEARBY, &[Global::MarkNearby, Global::ShowNearby, Global::TeleportNearby, Global::TeleportBack]),
    (key::OVERLAY_DOCK_TRACKING, &[Global::TrackNext]),
    (key::HOTKEYS_GROUP_PINS, &[Global::PinHere, Global::PinShot]),
];

const ENABLED: Setting = Setting::new(key::HOTKEYS_ENABLED, key::HOTKEYS_ENABLED_HINT);
const WORKS_IN: Setting = Setting::new(key::HOTKEYS_WORKS_IN, key::HOTKEYS_WORKS_IN_HINT);
const APP: Setting = Setting::new(key::HOTKEYS_APP, key::HOTKEYS_APP_HINT);

/// A global's row under its group's head.
fn grouped(head: Message, global: Global) -> Setting {
    global_setting(global).under(head)
}

pub struct HotkeySettings {
    hotkeys: Entity<Hotkeys>,
    /// In `GROUPS`' order.
    caps: Vec<Entity<GlobalCap>>,
}

impl HotkeySettings {
    pub fn new(hotkeys: Entity<Hotkeys>, cx: &mut Context<Self>) -> Self {
        cx.observe(&hotkeys, |_, _, cx| cx.notify()).detach();
        let globals = GROUPS.iter().flat_map(|(_, globals)| globals.iter());
        let caps = globals.map(|&global| GlobalCap::make(global, false, &hotkeys, cx)).collect();
        Self { hotkeys, caps }
    }

    /// Its settings for the search, in the order drawn.
    pub fn listed() -> Vec<Setting> {
        let globals = GROUPS.iter().flat_map(|&(head, globals)| globals.iter().map(move |&global| grouped(head, global)));
        [ENABLED, WORKS_IN, APP].into_iter().chain(globals).collect()
    }

    /// Asks, then turns every app key back to its default, or off (`unset`).
    fn ask_renew(&self, unset: bool, window: &mut Window, cx: &mut Context<Self>) {
        let hotkeys = self.hotkeys.clone();
        let words = match unset {
            false => (key::HOTKEYS_RESET_APP, key::HOTKEYS_RESET_APP_ASK, key::CHEATS_RESET),
            true => (key::HOTKEYS_UNSET_APP, key::HOTKEYS_UNSET_APP_ASK, key::HOTKEYS_UNSET),
        };
        ask(words, "", move |_, cx| hotkeys.update(cx, |hotkeys, cx| hotkeys.renew(&Scope::Global, unset, cx)), window, cx);
    }
}

impl Render for HotkeySettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let (enabled, game_only) = {
            let hotkeys = self.hotkeys.read(cx);
            (hotkeys.enabled(), hotkeys.game_only())
        };
        let hotkeys = self.hotkeys.clone();
        let mut caps = self.caps.iter();
        let groups = GROUPS.iter().map(|(name, globals)| {
            let head = text(Text::Eyebrow, t(cx, *name), cx).text_color(tk.color.text_3).pt(tk.u(5.)).pb(tk.u(1.));
            let rows = globals.iter().zip(caps.by_ref()).map(|(&global, cap)| setting(&grouped(*name, global), cx).child(cap.clone()));
            v_flex().child(head).children(rows)
        });
        let renew = |id: &'static str, label: Message, unset: bool| {
            button(id, t(cx, label), Variant::Ghost, Role::Danger, Size::Sm, cx)
                .on_press(cx.listener(move |view, _, window, cx| view.ask_renew(unset, window, cx)))
        };
        let renews = h_flex().gap(tk.u(1.5)).child(renew("hotkeys-reset-app", key::CHEATS_RESET, false)).child(renew(
            "hotkeys-unset-app",
            key::HOTKEYS_UNSET,
            true,
        ));
        v_flex()
            .flex_1()
            .child(
                setting(&ENABLED, cx).child(
                    switch("hotkeys-enabled", t(cx, key::HOTKEYS_ENABLED), enabled, cx).on_press(
                        cx.listener(move |view, _, _, cx| view.hotkeys.update(cx, |hotkeys, cx| hotkeys.set_enabled(!enabled, cx))),
                    ),
                ),
            )
            .child(
                setting(&WORKS_IN, cx).child(
                    segmented(
                        "hotkeys-scope-setting",
                        t(cx, key::HOTKEYS_WORKS_IN),
                        [t(cx, key::HOTKEYS_GLOBAL), t(cx, key::HOTKEYS_IN_GAME)],
                        usize::from(game_only),
                        move |at, _, cx| hotkeys.update(cx, |hotkeys, cx| hotkeys.set_game_only(at == 1, cx)),
                    )
                    .size(Size::Md),
                ),
            )
            .child(setting(&APP, cx).child(renews))
            .children(groups)
    }
}
