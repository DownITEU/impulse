//! The Settings `HOTKEYS` tab.

use gpui_kit::{Context, Entity, IntoElement, Render, Window, component::v_flex, prelude::*};
use tweak_ui::widgets::{Size, segmented, switch};

use super::Hotkeys;
use crate::{
    settings::row,
    ui::{key, text::t},
};

pub struct HotkeySettings {
    hotkeys: Entity<Hotkeys>,
}

impl HotkeySettings {
    pub fn new(hotkeys: Entity<Hotkeys>, cx: &mut Context<Self>) -> Self {
        cx.observe(&hotkeys, |_, _, cx| cx.notify()).detach();
        Self { hotkeys }
    }
}

impl Render for HotkeySettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (enabled, game_only) = {
            let hotkeys = self.hotkeys.read(cx);
            (hotkeys.enabled(), hotkeys.game_only())
        };
        let hotkeys = self.hotkeys.clone();
        v_flex()
            .flex_1()
            .child(
                row(t(cx, key::HOTKEYS_ENABLED), t(cx, key::HOTKEYS_ENABLED_HINT), cx).child(
                    switch("hotkeys-enabled", t(cx, key::HOTKEYS_ENABLED), enabled, cx).on_press(
                        cx.listener(move |view, _, _, cx| view.hotkeys.update(cx, |hotkeys, cx| hotkeys.set_enabled(!enabled, cx))),
                    ),
                ),
            )
            .child(
                row(t(cx, key::HOTKEYS_WORKS_IN), t(cx, key::HOTKEYS_WORKS_IN_HINT), cx).border_b_0().child(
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
    }
}
