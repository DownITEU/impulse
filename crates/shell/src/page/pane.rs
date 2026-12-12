//! The open game's pane under the hero's bar: its banner, the cheat list, the map panel and the session, as `Panels`
//! lays them out.

use client::library::Game;
use gpui_kit::{
    AnyElement, App, Context, Div, Window,
    component::{h_flex, scroll::ScrollableElement, v_flex},
    div,
    prelude::*,
    px,
};

use super::{
    Page,
    hero::{banner, pinned},
};
use crate::{
    hotkeys::hotkeys_scope,
    library::vacant,
    map::{map_panel, paneled},
    run::session_panel,
    settings::Panels,
};

// Below this pane width the side panels drop under the cheat list.
const WIDE_PANE: f32 = 900.;
const SIDE_WIDTH: f32 = 280.;
const SESSION_WIDTH: f32 = 300.;

impl Page {
    pub(super) fn pane(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let tk = tweak_ui::tokens(cx);
        let Some(game) = self.game(cx) else {
            return div().flex_1().p(tk.u(6.)).child(vacant(self.library.read(cx), cx)).into_any_element();
        };
        let cheats = self.cheat_list.clone().into_any_element();
        let mapped = paneled(&self.map, cx);
        // A game not installed has no session.
        let installed = game.installed();
        let body = div().flex().gap(tk.u(5.)).px(tk.u(6.)).pt(tk.u(5.)).pb(tk.u(7.));
        let body = match self.settings.read(cx).prefs().panels {
            // Without a map the session takes the row alone, as a strip.
            Panels::Top if !mapped => body.flex_col().when(installed, |body| body.child(self.session(&game, true, cx))).child(cheats),
            Panels::Top => {
                let map = map_panel(&self.map, &game, cx).flex_1().min_w_0();
                let row = h_flex().items_stretch().gap(tk.u(4.)).child(map);
                let row = row.when(installed, |row| row.child(self.session(&game, false, cx).w(px(SESSION_WIDTH)).flex_none()));
                body.flex_col().child(row).child(cheats)
            }
            Panels::Side => {
                let wide = window.viewport_size().width >= px(self.sidebar.read(cx).width(cx) + WIDE_PANE);
                let side = match wide {
                    true => v_flex().flex_none(),
                    false => h_flex().items_start(),
                };
                let side = side.gap(tk.u(4.)).child(map_panel(&self.map, &game, cx).w(px(SIDE_WIDTH)).flex_none());
                let side = side.when(installed, |side| side.child(self.session(&game, false, cx).when(!wide, |panel| panel.flex_1())));
                body.when(!wide, |body| body.flex_col()).when(wide, |body| body.items_start()).child(cheats).child(side)
            }
        };
        // An importing engine in use names its tables under the game's name.
        let tables = game.engine.as_ref().and_then(|engine| self.library.read(cx).import_kind(engine)).is_some();
        let meta = tables.then(|| self.table_select.clone().into_any_element());
        let banner = banner(&game, self.trainers.read(cx), !self.settings.read(cx).prefs().no_banner, meta, cx);
        let pane = v_flex().id("pane").size_full().overflow_y_scroll().track_scroll(&self.scroll).child(banner).child(body.flex_none());
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(pane)
            .child(pinned(&self.hero, &self.scroll, cx))
            .vertical_scrollbar(&self.scroll)
            .into_any_element()
    }

    fn session(&self, game: &Game, strip: bool, cx: &App) -> Div {
        session_panel(self.runs.read(cx), self.trainers.read(cx), game, strip, hotkeys_scope(&self.hotkeys, &game.id, cx), cx)
    }
}
