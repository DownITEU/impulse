//! The cap of one of the app's own hotkeys, in Settings, a HUD dock and the map's `⋯`: its key, PRESS KEYS while it is
//! being bound; a press binds it, a right press opens its menu.

use client::bindings::{Global, Target};
use gpui_kit::{App, AppContext as _, Context, Entity, IntoElement, Render, SharedString, Window, component::h_flex, prelude::*, px};
use i18n::Key as Message;
use model::{Chord, Key};
use tweak_ui::{
    tokens,
    widgets::{Press, WithTip, keycap_button, tip},
};

use super::{Hotkeys, menu::keys_menu};
use crate::{
    settings::Setting,
    ui::{key, text::t},
};

pub struct GlobalCap {
    hotkeys: Entity<Hotkeys>,
    global: Global,
    small: bool,
}

impl GlobalCap {
    /// `small`: the kit's own size, as a menu's keycaps; else a Settings row's.
    pub fn make(global: Global, small: bool, hotkeys: &Entity<Hotkeys>, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| {
            cx.observe(hotkeys, |_, _, cx| cx.notify()).detach();
            Self { hotkeys: hotkeys.clone(), global, small }
        })
    }

    pub fn global(&self) -> Global {
        self.global
    }
}

impl Render for GlobalCap {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let target = Target::Global(self.global);
        let hotkeys = self.hotkeys.read(cx);
        let held = hotkeys.held(&target);
        let clash = hotkeys.clash(&target).filter(|_| held.is_none()).map(|clash| clash.tip.clone());
        let text: SharedString = match held {
            Some(held) => held.map_or_else(|| t(cx, key::HOTKEYS_PRESS_KEYS), |chord| chord.to_string().into()),
            None => key_text(hotkeys.global(self.global)),
        };
        let tk = tokens(cx);
        let id = self.global.name();
        let cap = keycap_button(id, text, t(cx, caption(self.global)), cx)
            // A long preview while binding truncates instead of covering the label.
            .max_w(px(220.))
            .when(!self.small, |cap| cap.px(tk.u(2.5)).py(tk.u(1.25)))
            .when(clash.is_some(), |cap| cap.border_color(tk.color.warning.edge).no_hover())
            .when(held.is_some(), |cap| {
                cap.border_color(tk.color.accent.base)
                    .text_color(tk.color.accent.ink)
                    .on_mouse_down_out(cx.listener(|cap, _, _, cx| cap.hotkeys.update(cx, |hotkeys, cx| hotkeys.cancel(cx))))
            })
            .pinned(
                held.is_some()
                    .then(|| tip(t(cx, if self.global.required() { key::HOTKEYS_BIND_HINT_REQUIRED } else { key::HOTKEYS_BIND_HINT }))),
            )
            .on_press(cx.listener(move |cap, _, window, cx| {
                let target = Target::Global(cap.global);
                cap.hotkeys.update(cx, |hotkeys, cx| hotkeys.capture(target, window, cx));
            }));
        let menu = keys_menu(&self.hotkeys, &target, h_flex().id(("face", self.global as usize)).child(cap), cx);
        match clash {
            Some(said) => menu.tip(tip(said)).into_any_element(),
            None => menu.into_any_element(),
        }
    }
}

/// What `global` does, as its cap is named.
pub fn caption(global: Global) -> Message {
    match global {
        Global::Overlay => key::OVERLAY_HOTKEY,
        Global::Minimap => key::OVERLAY_MINIMAP_HOTKEY,
        Global::ZoomIn => key::OVERLAY_ZOOM_IN_HOTKEY,
        Global::ZoomOut => key::OVERLAY_ZOOM_OUT_HOTKEY,
        Global::PinHere => key::MAP_PIN_HERE,
        Global::PinShot => key::MAP_PIN_SHOT,
        Global::MarkNearby => key::OVERLAY_MARK_NEARBY_HOTKEY,
        Global::ShowNearby => key::OVERLAY_SHOW_NEARBY_HOTKEY,
        Global::TeleportNearby => key::OVERLAY_TELEPORT_NEARBY_HOTKEY,
        Global::TeleportBack => key::OVERLAY_TELEPORT_BACK_HOTKEY,
        Global::TrackNext => key::OVERLAY_TRACK_NEXT_HOTKEY,
    }
}

/// What `global`'s key does, as its Settings row says.
pub fn hint(global: Global) -> Message {
    match global {
        Global::Overlay => key::OVERLAY_HOTKEY_HINT,
        Global::Minimap => key::OVERLAY_MINIMAP_HOTKEY_HINT,
        Global::ZoomIn => key::OVERLAY_ZOOM_IN_HOTKEY_HINT,
        Global::ZoomOut => key::OVERLAY_ZOOM_OUT_HOTKEY_HINT,
        Global::PinHere => key::HOTKEYS_PIN_HERE_HINT,
        Global::PinShot => key::HOTKEYS_PIN_SHOT_HINT,
        Global::MarkNearby => key::OVERLAY_MARK_NEARBY_HOTKEY_HINT,
        Global::ShowNearby => key::OVERLAY_SHOW_NEARBY_HOTKEY_HINT,
        Global::TeleportNearby => key::OVERLAY_TELEPORT_NEARBY_HOTKEY_HINT,
        Global::TeleportBack => key::OVERLAY_TELEPORT_BACK_HOTKEY_HINT,
        Global::TrackNext => key::OVERLAY_TRACK_NEXT_HOTKEY_HINT,
    }
}

/// `global`'s row as Settings' search knows it.
pub fn setting(global: Global) -> Setting {
    Setting::new(caption(global), hint(global))
}

/// A key as a cap prints it; a dash for none.
pub fn key_text(key: Option<Key>) -> SharedString {
    let vks: Vec<u16> = key.map(|key| key.vks().map(u16::from).collect()).unwrap_or_default();
    Chord::from_vks(&vks).map_or_else(|| "-".into(), |chord| chord.to_string().into())
}
