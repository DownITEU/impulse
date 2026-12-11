//! The engines on the SOURCES tab: a row per engine available here, its OFF/ON pair locked with a caption why.

use client::engines::Refused;
use gpui_kit::{Context, Div, div, prelude::*};
use tweak_ui::{
    Text, tokens,
    widgets::{hint, switch_pair, text as drawn},
};

use super::{
    SettingsView,
    appearance::{item, section},
};
use crate::ui::{
    key,
    text::{t, text},
};

impl SettingsView {
    pub(super) fn engine_rows(&self, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let engines = self.engines.read(cx);
        let on = engines.list().iter().filter(|(_, on)| *on).count();
        let rows: Vec<Div> = engines
            .list()
            .iter()
            .enumerate()
            .map(|(at, (engine, is_on))| {
                let (id, is_on, last) = (engine.id.clone(), *is_on, *is_on && on == 1);
                let why = match engines.refused(&engine.id) {
                    Some(Refused::Held) => Some(key::SOURCES_HELD),
                    _ => last.then_some(key::SOURCES_LAST_ON),
                };
                let name = text(cx, &engine.name);
                let pair = switch_pair(("engine", at), name.clone(), is_on, cx).disabled(last || engines.switching()).on_press(
                    cx.listener(move |view, _, _, cx| view.engines.update(cx, |engines, cx| engines.set(id.clone(), !is_on, cx))),
                );
                let why = why.map(|why| drawn(Text::Hint, t(cx, why), cx).text_color(tk.color.warning.ink).pb(tk.u(2.)));
                div().child(item(name, text(cx, &engine.hint), cx).child(pair)).children(why)
            })
            .collect();
        let kept = hint(t(cx, key::SOURCES_OFF_KEPT), cx).pt(tk.u(1.)).pb(tk.u(4.));
        section(key::SOURCES_ENGINES, cx).children(rows).child(kept)
    }
}
