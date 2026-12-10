//! The Settings `OVERLAY` tab: the mode, the overlay's and the minimap's hotkeys, the exclusive question.

use gpui_kit::{Context, Entity, IntoElement, Render, Window, div, prelude::*};
use i18n::Key as Message;
use tweak_ui::widgets::{Size, segmented, switch};

use super::{
    Layer, Slot,
    caps::{KeyCap, spec},
};
use crate::{
    hotkeys::Hotkeys,
    settings::{Settings, row},
    trainer::Trainers,
    ui::{key, text::t},
};

/// The tab's hotkey rows: the overlay's own (`None`), then the minimap's and Nearby's; each with its hint. PIN HERE's are
/// the map's. The HUD's docks have theirs in their own settings.
const ROWS: [(Option<Slot>, Message); 9] = [
    (None, key::OVERLAY_HOTKEY_HINT),
    (Some(Slot::Minimap), key::OVERLAY_MINIMAP_HOTKEY_HINT),
    (Some(Slot::ZoomIn), key::OVERLAY_ZOOM_IN_HOTKEY_HINT),
    (Some(Slot::ZoomOut), key::OVERLAY_ZOOM_OUT_HOTKEY_HINT),
    (Some(Slot::MarkNearby), key::OVERLAY_MARK_NEARBY_HOTKEY_HINT),
    (Some(Slot::ShowNearby), key::OVERLAY_SHOW_NEARBY_HOTKEY_HINT),
    (Some(Slot::TeleportNearby), key::OVERLAY_TELEPORT_NEARBY_HOTKEY_HINT),
    (Some(Slot::TeleportBack), key::OVERLAY_TELEPORT_BACK_HOTKEY_HINT),
    (Some(Slot::TrackNext), key::OVERLAY_TRACK_NEXT_HOTKEY_HINT),
];

pub struct OverlaySettings {
    settings: Entity<Settings>,
    caps: [Entity<KeyCap>; ROWS.len()],
}

impl OverlaySettings {
    pub fn new(
        layer: Entity<Layer>,
        hotkeys: Entity<Hotkeys>,
        trainers: Entity<Trainers>,
        settings: Entity<Settings>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&settings, |_, _, cx| cx.notify()).detach();
        let caps = ROWS.map(|(slot, ..)| KeyCap::make(slot, false, &layer, &hotkeys, &trainers, cx));
        Self { settings, caps }
    }
}

impl Render for OverlaySettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let prefs = self.settings.read(cx).prefs();
        // On until DON'T SHOW AGAIN was pressed in the question itself.
        let (asked, in_game) = (!prefs.skip_exclusive_warning, prefs.overlay_in_game());
        let keys = ROWS.into_iter().zip(&self.caps).map(|((slot, hint), cap)| row(t(cx, spec(slot).2), t(cx, hint), cx).child(cap.clone()));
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
