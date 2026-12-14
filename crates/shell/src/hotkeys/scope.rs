//! Where hotkeys fire, as the session panel shows it; a click switches it.

use gpui_kit::{AnyElement, App, Entity, IntoElement, component::h_flex, div, prelude::*, px};
use tweak_ui::{
    Role, Text, tokens,
    widgets::{Press, Size, Variant, pressable, text},
};

use client::library::GameId;

use super::Hotkeys;
use crate::ui::{key, text::t};

/// While `game`'s hotkeys are off, Settings or its `⋯` turns them on.
pub fn hotkeys_scope(hotkeys: &Entity<Hotkeys>, game: &GameId, cx: &App) -> AnyElement {
    let tk = tokens(cx);
    let (enabled, game_only) = (hotkeys.read(cx).enabled_for(game, cx), hotkeys.read(cx).game_only());
    let scope = match (enabled, game_only) {
        (false, _) => t(cx, key::HOTKEYS_OFF),
        (true, true) => t(cx, key::HOTKEYS_IN_GAME),
        (true, false) => t(cx, key::HOTKEYS_GLOBAL),
    };
    let hotkeys = hotkeys.clone();
    let dot = div().size(px(7.)).flex_none().bg(if enabled { tk.color.accent.base } else { tk.color.text_4 });
    match enabled {
        true => pressable("hotkeys-scope", scope.clone(), Variant::Ghost, Role::Neutral, Size::Sm, cx)
            .px(tk.u(2.))
            .gap(tk.u(2.))
            .on_press(move |_, _, cx| hotkeys.update(cx, |hotkeys, cx| hotkeys.set_game_only(!game_only, cx)))
            .child(dot)
            .child(scope)
            .into_any_element(),
        false => h_flex().gap(tk.u(2.)).child(dot).child(text(Text::Label, scope, cx).text_color(tk.color.text_4)).into_any_element(),
    }
}
