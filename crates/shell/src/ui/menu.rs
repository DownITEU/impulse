//! The lists' options buttons and the corner menus of the map and HUD.

use gpui_kit::{App, Div, ElementId, IntoElement, SharedString, Stateful, prelude::*};
use i18n::Key;
use tweak_ui::{
    Role, tokens,
    widgets::{Item, Size, Variant, caption, dot, icon, icon_button, menu_head, pressable},
};

use super::{assets::Icon, text::t};

pub fn list_options(id: impl Into<ElementId>, label: &SharedString, glyph: Icon, filtered: bool, open: bool, cx: &App) -> Stateful<Div> {
    let tk = tokens(cx);
    let ink = if open || filtered { tk.color.accent.ink } else { tk.color.text_3 };
    icon_button(id, label.clone(), icon(glyph.path(), 15., ink), 28., cx)
        .when(open, |face| face.bg(tk.color.hover))
        .when(filtered, |face| face.relative().child(dot(tk.color.accent.base, 5., cx).absolute().top_0().right_0()))
}

/// `item` with `choices` beside it, `now` marked; `picks` gives a choice's item what it does.
pub fn choices<T: PartialEq>(
    item: Item,
    choices: impl IntoIterator<Item = (Key, T)>,
    now: T,
    picks: impl Fn(Item, T) -> Item,
    cx: &App,
) -> Item {
    item.branch(choices.into_iter().map(|(label, choice)| picks(Item::new(t(cx, label)).current(choice == now), choice)))
}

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
