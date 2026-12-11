//! The list: pinned first, then the trainer's sections with their groups, each foldable; a filter over them.

use client::{
    Load,
    library::{Choice, Game, Support},
    trainer::{Line, PINNED, Sheet},
};
use gpui_kit::{
    Context, Div, IntoElement, SharedString,
    component::{h_flex, v_flex},
    prelude::*,
    px,
};

use i18n::Arg;
use model::SourceId;
use tweak_ui::{
    Role, Text, tokens,
    widgets::{Press, Row, Rows, Size, Variant, button, callout, keycap, rows, text},
};

use super::{CheatList, Printed, heads::Counts, row::Draw};
use crate::{
    library::{catalog_failed, import},
    run::{busy, run_note},
    ui::{
        assets::Icon,
        input::filter,
        key, notice_card,
        text::{failed, t, text as said, tf},
    },
};

impl CheatList {
    pub(super) fn cheats(&self, game: Option<&Game>, cx: &Context<Self>) -> Div {
        let tk = tokens(cx);
        let (gap, docked) = (tk.u(3.), self.docked.is_some());
        let column = v_flex().flex_1().min_w_0().when(!docked, |column| column.gap(gap));
        // A dock frames the list, which goes edge to edge there: what shows above it keeps off the dock's edges.
        let head = v_flex().gap(gap).when(docked, |head| head.p(gap));
        let Some(game) = game else { return column };
        if game.support == Support::NoTrainer {
            return column.child(head.child(self.no_trainer(game, cx)));
        }
        let running = self.is_running(cx);
        let trainers = self.trainers.read(cx);
        let sheet = match trainers.get(&game.id) {
            Some(Load::Ready(sheet)) => sheet,
            Some(Load::Failed(failure)) => {
                let body = failed(cx, key::CHEATS_FAILED_BODY, failure);
                return column.child(head.child(notice_card(t(cx, key::CHEATS_FAILED_TAG), t(cx, key::CHEATS_FAILED), body, cx)));
            }
            // The disk answers within a frame or two: a card would only flash.
            None if trainers.is_loading(&game.id) => return column,
            _ => {
                let card = notice_card(t(cx, key::CHEATS_LOADING_TAG), t(cx, key::CHEATS_LOADING), t(cx, key::CHEATS_KEPT), cx);
                return column.child(head.child(card));
            }
        };
        let Some(printed) = self.printed.as_ref().filter(|printed| printed.game == game.id) else { return column };
        let above = [
            (game.support == Support::UpdatePending).then(|| update_callout(cx).into_any_element()),
            (!running)
                .then(|| match game.installed() {
                    true => run_note(self.runs.read(cx), &game.id, cx).map(IntoElement::into_any_element),
                    false => Some(text(Text::Meta, t(cx, key::CHEATS_NOT_INSTALLED), cx).text_color(tk.color.text_3).into_any_element()),
                })
                .flatten(),
            printed.notes.as_ref().map(|notes| self.notes(notes, sheet, cx).into_any_element()),
        ];
        let mut above = above.into_iter().flatten().peekable();
        column
            .when(above.peek().is_some(), |column| column.child(head.children(above)))
            .child(self.cheat_list(game, sheet, printed, running, cx))
    }

    /// Offers the trainers of the title's other releases and the picker for any other, to an installed game.
    fn no_trainer(&self, game: &Game, cx: &Context<Self>) -> Div {
        let library = self.library.read(cx);
        if library.no_catalog()
            && let Some((source, kind)) = library.import_kinds().into_iter().next()
        {
            return self.no_import(game, source, &kind.name, cx);
        }
        // Not "none yet": the catalog that would say is missing, and with it every trainer to choose.
        if let Some(failure) = library.catalog_failure() {
            return catalog_failed(failure, cx);
        }
        let tk = tokens(cx);
        let heading = tf(cx, key::CHEATS_NO_TRAINER, &[("game", Arg::Str(&game.name))]);
        let body = match game.others.first() {
            Some(other) => tf(cx, key::CHEATS_OTHER_STORE, &[("store", Arg::Str(&other.store))]),
            None => t(cx, key::CHEATS_NO_TRAINER_BODY),
        };
        let uses =
            game.others.iter().enumerate().map(|(at, other)| {
                let (id, from) = (game.id.clone(), other.record.clone());
                button(
                    ("use-trainer", at),
                    tf(cx, key::CHEATS_USE_TRAINER, &[("store", Arg::Str(&other.store))]),
                    Variant::Outline,
                    Role::Neutral,
                    Size::Sm,
                    cx,
                )
                .on_press(cx.listener(move |list, _, _, cx| {
                    list.library.update(cx, |library, cx| library.set_trainer(&id, Choice::record(&from), cx))
                }))
            });
        let id = game.id.clone();
        let other = button("other-trainer", t(cx, key::CHEATS_OTHER_TRAINER), Variant::Outline, Role::Neutral, Size::Sm, cx)
            .on_press(cx.listener(move |list, _, window, cx| list.picker.update(cx, |picker, cx| picker.trainer(&id, window, cx))));
        notice_card(t(cx, key::CHEATS_NO_TRAINER_TAG), heading, body, cx)
            .when(game.installed(), |card| card.child(h_flex().flex_wrap().justify_center().gap(tk.u(2.)).children(uses).child(other)))
    }

    /// No source has a catalog: an imported file is the game's trainer.
    fn no_import(&self, game: &Game, source: SourceId, kind: &model::Text, cx: &Context<Self>) -> Div {
        let kind = said(cx, kind);
        let heading = tf(cx, key::CHEATS_NO_IMPORT, &[("kind", Arg::Str(&kind)), ("game", Arg::Str(&game.name))]);
        let (library, id) = (self.library.clone(), game.id.clone());
        let label = tf(cx, key::LIBRARY_SOURCE_IMPORT, &[("name", Arg::Str(&kind))]);
        let import = button("import", label, Variant::Outline, Role::Neutral, Size::Sm, cx)
            .on_press(move |_, window, cx| import(&library, id.clone(), source.clone(), None, window, cx));
        notice_card(t(cx, key::CHEATS_NO_TRAINER_TAG), heading, t(cx, key::CHEATS_NO_IMPORT_BODY), cx).child(import)
    }

    fn cheat_list(&self, game: &Game, sheet: &Sheet, printed: &Printed, running: bool, cx: &Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let query = self.filter.read(cx).value().trim().to_lowercase();
        let matches = |index: usize| printed.rows[index].search.contains(&query);
        // While filtering, what matches stays open and no fold has anything to press (as the remote panel).
        let filtering = !query.is_empty();
        let lines = sheet.lines(filtering.then_some(&matches as &dyn Fn(usize) -> bool), &self.opened);
        let busy = busy(self.runs.read(cx), &game.id, cx);
        let profile = self.trainers.read(cx).trainer_profile(&game.id);
        let kept = profile.save_mods.then_some(&profile.values);
        // The dock may hide the caps; the page shows them.
        let caps = busy.is_none() && self.docked.is_none_or(|docked| docked.hotkeys);
        let draw = Draw { sheet, printed, live: running, caps, kept };
        let mut why = busy;
        let mut shown = 0;
        // The tours point at the first caps drawn.
        let mut capped = false;
        let items: Vec<Row> = lines
            .into_iter()
            .map(|line| match line {
                Line::Section { id, first, rows, live, folded } => {
                    shown += rows;
                    let title = if id == PINNED { t(cx, key::CHEATS_PINNED) } else { printed.rows[first].section.clone() };
                    let counts = Counts { rows, live: if running { live } else { 0 } };
                    // The first section says why nothing can be pressed.
                    self.section((id, title), counts, (!filtering).then_some(folded), why.take(), cx).into()
                }
                Line::Group { id, name, level, rows, live, folded } => {
                    let counts = Counts { rows, live: if running { live } else { 0 } };
                    let name = printed.groups.get(id).cloned().unwrap_or_else(|| name.to_owned().into());
                    self.group((id, name), level, counts, (!filtering).then_some(folded), cx).into()
                }
                Line::Unsupported { id, level, rows, open } => {
                    // Filtered, a line may hold fewer kinds than it was printed with: it gives its count alone.
                    let kinds = if filtering { "" } else { printed.kinds.get(&id).map_or("", |kinds| kinds.as_ref()) };
                    self.unsupported((id, level), (rows.len(), kinds), (!filtering).then_some(open), cx).into()
                }
                Line::Row { index, level, depth, number } => {
                    let cap = !capped && !printed.rows[index].keys.is_empty();
                    capped |= cap;
                    self.cheat_row(&draw, (index, level, depth, number), cap, cx).into()
                }
            })
            .collect();
        // The kit's rows: a hairline between two, none after the last, the outer ones round to the panel's corners.
        rows()
            .when(self.docked.is_some(), Rows::flush)
            .row(self.collections_bar(&game.id, sheet, running, cx))
            .row(
                filter(&self.filter, cx)
                    .h(px(38.))
                    .pl(tk.u(3.5))
                    .pr(tk.u(2.))
                    .gap(tk.u(2.5))
                    .child(keycap("filter-key", t(cx, key::CHEATS_FILTER_KEY), cx))
                    .child(text(Text::Meta, shown_text(shown, cx), cx).flex_none().text_color(tk.color.text_4))
                    .child(self.saved_bar(&game.id, sheet, running, cx)),
            )
            .rows(items)
            .when(shown == 0, |list| {
                list.row(text(Text::Meta, t(cx, key::CHEATS_NO_MATCH), cx).px(tk.u(3.5)).py(tk.u(4.)).text_color(tk.color.text_4))
            })
    }

    pub(super) fn toggle_fold(&mut self, section: &str, cx: &mut Context<Self>) {
        let Some(game) = self.selected(cx) else { return };
        self.trainers.update(cx, |trainers, cx| trainers.toggle_fold(&game, section, cx));
    }

    /// Opens or closes a line of what cannot be set, for the session.
    pub(super) fn toggle_unsupported(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.opened.remove(id) {
            self.opened.insert(id.to_owned());
        }
        cx.notify();
    }
}

fn shown_text(shown: usize, cx: &Context<CheatList>) -> SharedString {
    let padded = format!("{shown:02}");
    tf(cx, key::CHEATS_SHOWN, &[("shown", Arg::Str(&padded)), ("count", Arg::Num(shown as f64))])
}

fn update_callout(cx: &Context<CheatList>) -> impl IntoElement {
    callout(Role::Warning, t(cx, key::CHEATS_UPDATED)).description(t(cx, key::CHEATS_UPDATED_BODY)).glyph(Icon::Warn.path())
}
