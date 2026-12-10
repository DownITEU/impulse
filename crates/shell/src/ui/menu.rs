//! A corner menu's parts, the map's and the HUD's: a section's title and a way to make something.

use gpui_kit::{App, Div, ElementId, IntoElement, SharedString, Stateful, prelude::*};
use i18n::Key;
use tweak_ui::{
    Role, tokens,
    widgets::{Size, Variant, caption, icon, menu_head, pressable},
};

use super::{assets::Icon, text::t};

pub fn menu_title(label: Key, cx: &App) -> impl IntoElement + use<> {
    menu_head(t(cx, label), None, cx)
}

/// A way to make something, under a list: a row of the list's inset under a plus, its words cut where they do not fit.
pub fn menu_add(id: &'static str, name: SharedString, cx: &App) -> Stateful<Div> {
    let tk = tokens(cx);
    pressable(id, name.clone(), Variant::Ghost, Role::Neutral, Size::Sm, cx)
        .w_full()
        .justify_start()
        .px(tk.u(2.5))
        .gap(tk.u(2.5))
        .child(icon(Icon::Plus.path(), 12., tk.color.text_3))
        .child(caption((ElementId::from(id), "label"), name, Size::Sm, cx).min_w_0())
}
