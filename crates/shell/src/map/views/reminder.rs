//! Top left of the big map while one of the user's views is on: its name and SHOW EVERYTHING, which only shows
//! everything. A view of its own beside the stage: drawn again when the board notifies, never with the map's frames.

use client::map::state::Builtin;
use gpui_kit::{Context, Entity, FocusHandle, IntoElement, Render, Window, component::h_flex, div, prelude::*, px};
use tweak_ui::{
    Radius, Role, Text, tokens,
    widgets::{Press, Size, Variant, button, clipped, text},
};

use crate::{
    Load,
    map::board::Board,
    ui::{key, redraw_on, text::t},
};

pub struct Reminder {
    board: Entity<Board>,
    // The map view's, which takes the focus from the button that goes with the reminder.
    map: FocusHandle,
}

impl Reminder {
    pub fn new(board: Entity<Board>, map: FocusHandle, cx: &mut Context<Self>) -> Self {
        redraw_on(&[&board], cx);
        Self { board, map }
    }
}

impl Render for Reminder {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let board = self.board.read(cx);
        let Some(view) = board.saved.active_view().filter(|_| matches!(board.map, Load::Ready(_))) else { return div() };
        let tk = tokens(cx);
        let name = view.name.clone();
        let everything = button("map-view-show-all", t(cx, key::MAP_VIEW_SHOW_ALL), Variant::Ghost, Role::Accent, Size::Sm, cx).on_press(
            cx.listener(|reminder, _, window, cx| {
                window.focus(&reminder.map, cx);
                reminder.board.update(cx, |board, cx| board.views(|saved, layers| saved.view_mut().apply(Builtin::Everything, layers), cx));
            }),
        );
        h_flex()
            .occlude()
            .max_w(px(320.))
            .gap(tk.u(2.))
            .pl(tk.u(2.5))
            .pr(tk.u(1.))
            .py(tk.u(1.))
            .rounded(tk.radius(Radius::Base))
            .border_1()
            .border_color(tk.color.stroke_1)
            .bg(tk.color.scrim)
            .child(text(Text::Meta, t(cx, key::MAP_VIEW), cx).text_color(tk.color.text_3))
            .child(clipped("map-view-shown", Text::Tag, name).min_w_0().text_color(tk.color.text_1))
            .child(everything)
    }
}
