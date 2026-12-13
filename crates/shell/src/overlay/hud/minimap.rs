//! The minimap dock: what it says with no live map, and its settings: whether it turns with the player, whether it
//! marks the Nearby pin, and its keys.

use gpui_kit::{App, Context, Div, Entity, div, prelude::*, px};
use tweak_ui::{
    Text, tokens,
    widgets::{panel, text},
};

use client::bindings::Global;

use crate::{
    hotkeys::{GlobalCap, Hotkeys},
    map::LiveMap,
    overlay::docks::{Tweaks, key_row, switch_row},
    ui::{key, text::t},
};

pub(super) fn no_live_map(cx: &App) -> Div {
    let tk = tokens(cx);
    let card = panel(cx).flex().flex_col().items_center().gap(tk.u(3.)).px(tk.u(5.)).py(tk.u(8.));
    div().p(tk.u(4.)).child(
        card.child(text(Text::Eyebrow, t(cx, key::OVERLAY_MINIMAP_TAG), cx).text_color(tk.color.text_3))
            .child(text(Text::Title, t(cx, key::OVERLAY_NO_LIVE_MAP), cx).text_center().text_color(tk.color.text_1))
            .child(text(Text::Body, t(cx, key::OVERLAY_NO_LIVE_MAP_HINT), cx).max_w(px(420.)).text_center().text_color(tk.color.text_2)),
    )
}

pub(super) fn tweaks(hotkeys: &Entity<Hotkeys>, live: Entity<LiveMap>, cx: &mut App) -> Tweaks {
    let caps = [Global::Minimap, Global::ZoomIn, Global::ZoomOut].map(|global| GlobalCap::make(global, true, hotkeys, cx));
    Tweaks::new(move |cx| {
        let (turns, accents) = (live.read(cx).heading_up(), live.read(cx).accents_nearby());
        let mut rows = vec![
            switch_row("minimap-heading-up", key::OVERLAY_HEADING_UP, turns, set(&live, LiveMap::set_heading_up), cx),
            switch_row("minimap-nearby", key::OVERLAY_MINIMAP_NEARBY, accents, set(&live, LiveMap::set_accents_nearby), cx),
        ];
        rows.extend(caps.iter().map(|cap| key_row(cap, cx)));
        rows
    })
}

/// A switch of the live map's.
fn set(live: &Entity<LiveMap>, set: fn(&mut LiveMap, bool, &mut Context<LiveMap>)) -> impl Fn(bool, &mut App) + 'static {
    let live = live.clone();
    move |on, cx| live.update(cx, |live, cx| set(live, on, cx))
}
