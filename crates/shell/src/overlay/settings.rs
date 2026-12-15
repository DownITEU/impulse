//! The Settings `OVERLAY` tab: the mode, the overlay's and the minimap's hotkeys, the exclusive question.

use client::bindings::Global;
use gpui_kit::{Context, Entity, IntoElement, Render, Window, div, prelude::*};
use tweak_ui::widgets::{Size, segmented, switch};

use crate::{
    hotkeys::{GlobalCap, Hotkeys, setting as global_setting},
    settings::{Setting, Settings, row, setting},
    ui::{key, text::t},
};

/// The tab's hotkey rows: the overlay's own, then the minimap's and Nearby's. PIN HERE's are the map's. The HUD's docks
/// have theirs in their own settings, and the HOTKEYS tab all of them.
const ROWS: [Global; 9] = [
    Global::Overlay,
    Global::Minimap,
    Global::ZoomIn,
    Global::ZoomOut,
    Global::MarkNearby,
    Global::ShowNearby,
    Global::TeleportNearby,
    Global::TeleportBack,
    Global::TrackNext,
];

pub struct OverlaySettings {
    settings: Entity<Settings>,
    caps: [Entity<GlobalCap>; ROWS.len()],
}

impl OverlaySettings {
    pub fn new(hotkeys: Entity<Hotkeys>, settings: Entity<Settings>, cx: &mut Context<Self>) -> Self {
        cx.observe(&settings, |_, _, cx| cx.notify()).detach();
        let caps = ROWS.map(|global| GlobalCap::make(global, false, &hotkeys, cx));
        Self { settings, caps }
    }

    /// Its settings for the search, in the order drawn; the mode and the exclusive question are not on Wine.
    pub fn listed() -> Vec<Setting> {
        ROWS.map(global_setting).into()
    }
}

impl Render for OverlaySettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let prefs = self.settings.read(cx).prefs();
        // On until DON'T SHOW AGAIN was pressed in the question itself.
        let (asked, in_game) = (!prefs.skip_exclusive_warning, prefs.overlay_in_game());
        let keys = ROWS.into_iter().zip(&self.caps).map(|(global, cap)| setting(&global_setting(global), cx).child(cap.clone()));
        // Under Wine the overlay is in-game only: no window over the game, so no mode to pick and no fullscreen to warn of.
        let wine = client::wine();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .when(!wine, |tab| {
                let settings = self.settings.clone();
                let mode = segmented(
                    "overlay-mode",
                    t(cx, key::OVERLAY_MODE),
                    [t(cx, key::OVERLAY_MODE_OVER), t(cx, key::OVERLAY_MODE_IN_GAME)],
                    usize::from(in_game),
                    move |at, _, cx| {
                        settings.update(cx, |settings, cx| settings.edit(|prefs| prefs.set_overlay_in_game(at == 1), cx));
                    },
                )
                .size(Size::Md);
                tab.child(row(t(cx, key::OVERLAY_MODE), t(cx, key::OVERLAY_MODE_HINT), cx).child(mode))
            })
            .children(keys)
            .when(!wine, |tab| {
                tab.child(row(t(cx, key::OVERLAY_EXCLUSIVE_TITLE), t(cx, key::OVERLAY_EXCLUSIVE_ASK_HINT), cx).border_b_0().child(
                    switch("exclusive-ask", t(cx, key::OVERLAY_EXCLUSIVE_TITLE), asked, cx).on_press(cx.listener(move |view, _, _, cx| {
                        view.settings.update(cx, |settings, cx| settings.edit(|prefs| prefs.skip_exclusive_warning = asked, cx));
                    })),
                ))
            })
    }
}
