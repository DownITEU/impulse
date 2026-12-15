//! What every slice draws with: the texts, the inputs, the dialog, the icons and the art cache. Colors, type and the
//! widgets are the kit's.

use std::rc::Rc;

use gpui_kit::{App, Div, ElementId, Global, ParentElement, SharedString, Stateful, Styled, Window, px};
use tweak_ui::{
    Role, Text, tokens,
    widgets::{Size, Variant, badge, eyebrow, panel, pressable, text},
};

pub mod anchor;
pub mod art;
pub mod assets;
pub mod choices;
pub mod dialog;
pub mod flash;
pub mod fonts;
pub mod input;
pub mod key;
pub mod menu;
pub mod select;
pub mod text;

/// Set by `Settings` on each change of the look or the language: what a cache of drawn text observes.
pub struct Look;

impl Global for Look {}

/// What a menu's or a search's row does when chosen.
pub type Run = Rc<dyn Fn(&mut Window, &mut App)>;

/// A status bar button: a ghost one, as low as the bar's text.
pub fn status_button(id: impl Into<ElementId>, name: impl Into<SharedString>, cx: &App) -> Stateful<Div> {
    pressable(id, name, Variant::Ghost, Role::Neutral, Size::Sm, cx).h(px(22.)).px(tokens(cx).u(1.5))
}

/// A collection's title and count, with its action at the far end.
pub fn section_head(name: i18n::Key, count: usize, cx: &App) -> Div {
    let tk = tokens(cx);
    gpui_kit::component::h_flex()
        .pt(tk.u(4.5))
        .pb(tk.u(1.))
        .gap(tk.u(2.))
        .child(eyebrow(text::t(cx, name), cx))
        .child(badge(count.to_string(), Role::Neutral).small())
        .child(gpui_kit::div().flex_1())
}

/// A pane's centred notice: a tag, a title and a line under it.
pub fn notice_card(tag: SharedString, title: SharedString, body: SharedString, cx: &App) -> Div {
    let tk = tokens(cx);
    panel(cx)
        .flex()
        .flex_col()
        .items_center()
        .gap(tk.u(3.5))
        .px(tk.u(6.))
        .py(tk.u(14.))
        .child(text(Text::Eyebrow, tag, cx).text_color(tk.color.text_3))
        .child(text(Text::Title, title, cx).text_center().text_color(tk.color.text_1))
        .child(text(Text::Body, body, cx).max_w(px(420.)).text_center().text_color(tk.color.text_3))
}
