//! The saved bar over the rows: the game's save switch and the reset.

use client::library::GameId;
use gpui_kit::{Context, IntoElement, component::h_flex, prelude::*};
use i18n::Arg;
use tweak_ui::{
    Role, Text, tokens,
    widgets::{Press, Size, Variant, WithTip, button, separator, switch, text, tip},
};

use crate::{
    cheats::CheatList,
    ui::{
        key,
        text::{t, tf},
    },
};

impl CheatList {
    fn reset_mods(&mut self, cx: &mut Context<Self>) {
        let Some(game) = self.selected(cx) else { return };
        self.runs.update(cx, |runs, cx| runs.reset(&game, cx));
    }

    pub(in crate::cheats) fn saved_bar(&self, game: &GameId, shown: &crate::cheats::shown::Shown, cx: &Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let profile = self.trainers.read(cx).trainer_profile(game);
        let (save, kept, running) = (profile.save_mods, shown.kept, shown.running);
        let resettable = if running { shown.can_reset } else { !profile.values.is_empty() };
        let label = if kept == 0 {
            t(cx, key::CHEATS_SAVE)
        } else {
            let padded = format!("{kept:02}");
            tf(cx, key::CHEATS_SAVED, &[("saved", Arg::Str(&padded)), ("count", Arg::Num(kept as f64))])
        };
        let save_tip = t(cx, key::CHEATS_SAVE_TIP);
        h_flex()
            .flex_none()
            .gap(tk.u(2.5))
            .child(separator(cx).h(tk.u(4.)).mx_0())
            .when(shown.can_save, |bar| {
                bar.child(
                    h_flex()
                        .gap(tk.u(2.))
                        .child(text(Text::Meta, label, cx).text_color(if save { tk.color.text_3 } else { tk.color.text_4 }))
                        .child(
                            switch("save-mods", t(cx, key::CHEATS_SAVE), save, cx)
                                .on_press(self.action(cx, move |list, _, _, cx| {
                                    let Some(game) = list.selected(cx) else { return };
                                    list.trainers.update(cx, |trainers, cx| trainers.set_save_mods(&game, !save, cx));
                                }))
                                .tip(tip(save_tip)),
                        ),
                )
            })
            .child(
                // Live, every mod, filtered or not; idle, the saved ones.
                button(
                    "reset-mods",
                    t(cx, if running { key::CHEATS_RESET_ALL } else { key::CHEATS_CLEAR_SAVED }),
                    Variant::Outline,
                    Role::Neutral,
                    Size::Sm,
                    cx,
                )
                .on_press_unless(!resettable, self.action(cx, |list, _, _, cx| list.reset_mods(cx))),
            )
    }
}
