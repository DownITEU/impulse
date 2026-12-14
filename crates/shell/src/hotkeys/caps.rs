//! The hotkey caps of a cheat row: one per slot; a click binds it, a right click opens its menu.

use client::{
    bindings::{Target, cap},
    trainer::Sheet,
};
use gpui_kit::{AnyElement, App, Div, Entity, IntoElement, SharedString, component::h_flex, prelude::*};
use tweak_ui::{
    tokens,
    widgets::{Clipped, Press, WithTip, keycap_button, tip},
};

use super::{Hotkeys, menu::keys_menu};
use crate::ui::{key, text::t};

/// `keys`: the slots' labels as printed.
pub fn caps(hotkeys: &Entity<Hotkeys>, sheet: &Sheet, index: usize, keys: &[SharedString], cx: &App) -> impl IntoElement {
    let tk = tokens(cx);
    let caps = keys.iter().enumerate().map(|(at, label)| slot(hotkeys, sheet, (index, at), label, |cap| cap.into_any_element(), cx));
    h_flex().flex_initial().min_w_0().justify_end().gap(tk.u(1.)).children(caps)
}

/// The cap of `index`'s hotkey `slot`, labelled `label`, in what `hold` makes of it: a cap clips what it holds. A click
/// binds it; lit while it waits for keys, the keys that end it over it; in the warning tone, its tip saying with what,
/// when another hotkey fires on its press; else in the info tone when its press is hidden from the game or it holds its toggle.
pub fn slot(
    hotkeys: &Entity<Hotkeys>,
    sheet: &Sheet,
    (index, slot): (usize, usize),
    label: &SharedString,
    hold: impl FnOnce(Clipped) -> AnyElement,
    cx: &App,
) -> Div {
    let tk = tokens(cx);
    let cheat = &sheet.cheats()[index];
    let target = Target::Cheat { trainer: sheet.trainer.clone(), cheat: cheat.id.clone(), slot };
    let bound = hotkeys.read(cx);
    let held = bound.held(&target);
    let clash = bound.clash(&target).filter(|_| held.is_none()).map(|clash| clash.tip.clone());
    let quiet = clash.is_none() && held.is_none();
    let flags = bound.flags(&target);
    let said = match (quiet && flags.block, quiet && flags.hold) {
        (true, true) => Some(key::HOTKEYS_BLOCKED_HELD_TIP),
        (true, false) => Some(key::HOTKEYS_BLOCKED_TIP),
        (false, true) => Some(key::HOTKEYS_HELD_TIP),
        (false, false) => None,
    };
    let text: SharedString = match held {
        Some(held) => {
            cap(cheat.kind, slot, &held.map_or_else(|| t(cx, key::HOTKEYS_PRESS_KEYS).to_string(), |chord| chord.to_string())).into()
        }
        None => label.clone(),
    };
    let unbound = held.is_none() && sheet.hotkeys[index][slot].is_none();
    let (cancel, bind) = (hotkeys.clone(), hotkeys.clone());
    let pressed = target.clone();
    let cap = keycap_button(("cap", index * 2 + slot), text.clone(), text, cx)
        // A lone dash needs room around it to read as a cap.
        .when(unbound, |cap| cap.text_color(tk.color.text_4).px(tk.u(2.5)))
        .when(clash.is_some(), |cap| cap.border_color(tk.color.warning.edge).no_hover())
        .when(said.is_some(), |cap| cap.border_color(tk.color.info.edge).no_hover())
        .when(held.is_some(), |cap| {
            cap.border_color(tk.color.accent.edge)
                .text_color(tk.color.accent.ink)
                .on_mouse_down_out(move |_, _, cx| cancel.update(cx, |hotkeys, cx| hotkeys.cancel(cx)))
        })
        .pinned(held.is_some().then(|| tip(t(cx, key::HOTKEYS_BIND_HINT))))
        .on_press(move |_, window, cx| bind.update(cx, |hotkeys, cx| hotkeys.capture(pressed.clone(), window, cx)));
    let area = h_flex().id(("slot", index * 2 + slot)).min_w_0().child(hold(cap));
    let menu = keys_menu(hotkeys, &target, area, cx);
    let said = clash.or_else(|| said.map(|said| t(cx, said)));
    match said {
        Some(said) => h_flex().min_w_0().child(menu.tip(tip(said))),
        None => h_flex().min_w_0().child(menu),
    }
}
