//! COMPARE ON MAP's bar, top middle of the big map: ORIGINAL or WITH PACKS, and its ×. A view of its own beside the
//! stage, as the view reminder is.

use gpui_kit::{App, Context, Entity, FocusHandle, IntoElement, Render, Window, component::h_flex, div, prelude::*};
use tweak_ui::{
    Radius, tokens,
    widgets::{Press, icon, icon_button, segmented},
};

use crate::{
    map::board::{Board, Compare},
    ui::{assets::Icon, key, redraw_on, text::t},
};

pub struct CompareBar {
    board: Entity<Board>,
    // The map view's: a press here leaves it the map's keys.
    map: FocusHandle,
}

impl CompareBar {
    pub fn new(board: Entity<Board>, map: FocusHandle, cx: &mut Context<Self>) -> Self {
        redraw_on(&[&board], cx);
        Self { board, map }
    }
}

impl Render for CompareBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(compare) = self.board.read(cx).compare() else { return div() };
        let tk = tokens(cx);
        let (board, map) = (self.board.clone(), self.map.clone());
        let ways = [t(cx, key::MAP_COMPARE_ORIGINAL), t(cx, key::MAP_COMPARE_WITH_PACKS)];
        let pick = move |at: usize, window: &mut Window, cx: &mut App| {
            window.focus(&map, cx);
            let way = if at == 0 { Compare::Original } else { Compare::WithPacks };
            board.update(cx, |board, cx| board.set_compare(Some(way), cx));
        };
        let ways = segmented("map-compare", t(cx, key::MAP_PACK_COMPARE), ways, usize::from(compare == Compare::WithPacks), pick);
        let close = icon_button("map-compare-close", t(cx, key::CLOSE), icon(Icon::Close.path(), 12., tk.color.text_3), 28., cx).on_press(
            cx.listener(|bar, _, window, cx| {
                window.focus(&bar.map, cx);
                bar.board.update(cx, |board, cx| board.set_compare(None, cx));
            }),
        );
        div().flex().justify_center().child(
            h_flex()
                .occlude()
                .gap(tk.u(1.5))
                .p(tk.u(1.))
                .rounded(tk.radius(Radius::Base))
                .border_1()
                .border_color(tk.color.stroke_1)
                .bg(tk.color.scrim)
                .child(ways)
                .child(close),
        )
    }
}
