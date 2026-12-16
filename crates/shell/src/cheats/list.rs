//! The list: pinned first, then the trainer's sections with their groups, each foldable; a filter over them.

use client::{
    Load,
    library::{Choice, Game, Support},
    trainer::Sheet,
};
use gpui_kit::{
    Context, Div, IntoElement, SharedString,
    component::{h_flex, v_flex},
    prelude::*,
    px,
};

use i18n::Arg;
use tweak_ui::{
    Role, Text, tokens,
    widgets::{Press, Rows, Size, Variant, button, callout, keycap, rows, text},
};

use super::{CheatList, Printed};
use crate::{
    library::catalog_failed,
    run::{ended_callout, run_note},
    ui::{
        assets::Icon,
        input::{clear_filter, filter},
        key, notice_card,
        text::{failed, t, tf},
    },
};

impl CheatList {
    pub(super) fn cheats(&self, game: Option<&Game>, cx: &Context<Self>) -> Div {
        let tk = tokens(cx);
        let (gap, docked) = (tk.u(3.), self.docked.is_some());
        let column = v_flex().flex_1().min_w_0().when(!docked, |column| column.gap(gap));
        let Some(game) = game else { return column };
        // Until the next run, whatever the game's trainer is now.
        let ended = ended_callout(self.runs.read(cx), &game.id, cx);
        let has_ended = ended.is_some();
        // A dock frames the list, which goes edge to edge there: what shows above it keeps off the dock's edges.
        let head = v_flex().gap(gap).when(docked, |head| head.p(gap)).children(ended);
        if game.support == Support::NoTrainer {
            let card = self.no_table(game, cx).unwrap_or_else(|| self.no_trainer(game, cx));
            return column.child(head.child(card));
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
            None if trainers.is_loading(&game.id) => return column.when(has_ended, |column| column.child(head)),
            _ => {
                let card = notice_card(t(cx, key::CHEATS_LOADING_TAG), t(cx, key::CHEATS_LOADING), t(cx, key::CHEATS_KEPT), cx);
                return column.child(head.child(card));
            }
        };
        let Some(printed) = self.printed.as_ref().filter(|printed| printed.game == game.id) else {
            return column.when(has_ended, |column| column.child(head));
        };
        let above = [
            self.table_header(game, sheet, cx).map(IntoElement::into_any_element),
            (game.support == Support::UpdatePending).then(|| update_callout(cx).into_any_element()),
            self.refusals_callout(game, cx).map(IntoElement::into_any_element),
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
            .when(has_ended || above.peek().is_some(), |column| column.child(head.children(above)))
            .child(self.cheat_list(game, sheet, printed, cx))
    }

    /// Offers the trainers of the title's other releases and the picker for any other, to an installed game.
    fn no_trainer(&self, game: &Game, cx: &Context<Self>) -> Div {
        let library = self.library.read(cx);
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
        let uses = game.others.iter().enumerate().map(|(at, other)| {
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
                list.library.update(cx, |library, cx| library.set_trainer(&id, Choice::record(&from), cx));
            }))
        });
        let id = game.id.clone();
        let other = button("other-trainer", t(cx, key::CHEATS_OTHER_TRAINER), Variant::Outline, Role::Neutral, Size::Sm, cx)
            .on_press(cx.listener(move |list, _, window, cx| list.picker.update(cx, |picker, cx| picker.trainer(&id, window, cx))));
        notice_card(t(cx, key::CHEATS_NO_TRAINER_TAG), heading, body, cx)
            .when(game.installed(), |card| card.child(h_flex().flex_wrap().justify_center().gap(tk.u(2.)).children(uses).child(other)))
    }

    fn cheat_list(&self, game: &Game, sheet: &Sheet, printed: &Printed, cx: &Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let projection = self.shown.as_ref().expect("prepared before rendering the sheet");
        let (shown, listing, filtering) = (projection.shown, &projection.listing, projection.filtering);
        rows()
            .when(self.docked.is_some(), Rows::flush)
            .row(self.collections_bar(&game.id, projection, cx))
            .row(
                filter(&self.filter, cx)
                    .h(px(38.))
                    .pl(tk.u(3.5))
                    .pr(tk.u(2.))
                    .gap(tk.u(2.5))
                    .map(|bar| {
                        if self.filter.read(cx).value().is_empty() {
                            bar.child(keycap("filter-key", t(cx, key::CHEATS_FILTER_KEY), cx))
                        } else {
                            bar.child(clear_filter("clear-mods", &self.filter, cx))
                        }
                    })
                    .child(text(Text::Meta, shown_text(shown, listing.total, cx), cx).flex_none().text_color(tk.color.text_3))
                    .child(self.saved_bar(&game.id, projection, cx))
                    .child(self.list_menu(&game.id, sheet, printed, listing.hidden, cx)),
            )
            .map(|rows| self.lines(rows, projection, cx))
            .when(shown == 0, |list| {
                let message = match (listing.hidden, filtering) {
                    (0, _) => key::CHEATS_NO_MATCH,
                    (_, false) => key::CHEATS_ALL_HIDDEN,
                    (_, true) => key::CHEATS_NO_VISIBLE_MATCH,
                };
                let row = h_flex()
                    .flex_wrap()
                    .gap(tk.u(2.))
                    .px(tk.u(3.5))
                    .py(tk.u(4.))
                    .child(text(Text::Meta, t(cx, message), cx).text_color(tk.color.text_3));
                list.row(row.when(listing.hidden > 0, |row| {
                    let id = game.id.clone();
                    row.child(
                        button("show-categories", t(cx, key::CHEATS_MENU_RESET_FILTERS), Variant::Outline, Role::Neutral, Size::Sm, cx)
                            .on_press(cx.listener(move |list, _, _, cx| {
                                list.trainers.update(cx, |trainers, cx| trainers.toggle_hidden(&id, None, cx))
                            })),
                    )
                }))
            })
    }

    /// One for the run's refusals, not a toast each: the rows are marked, and Show them keeps only those.
    fn refusals_callout(&self, game: &Game, cx: &Context<Self>) -> Option<impl IntoElement> {
        let count = self.runs.read(cx).refusals(&game.id)?.len();
        let title = tf(cx, key::CHEATS_REFUSED, &[("count", Arg::Num(count as f64))]);
        let caption = t(cx, if self.only_refused { key::CHEATS_REFUSED_ALL } else { key::CHEATS_REFUSED_SHOW });
        let show =
            button("refused-show", caption, Variant::Outline, Role::Neutral, Size::Sm, cx).on_press(cx.listener(|list, _, _, cx| {
                list.only_refused = !list.only_refused;
                list.shown = None;
                cx.notify();
            }));
        Some(callout(Role::Warning, title).description(t(cx, key::CHEATS_REFUSED_BODY)).glyph(Icon::Warn.path()).action(show))
    }

    pub(super) fn toggle_fold(&mut self, section: &str, cx: &mut Context<Self>) {
        let Some(game) = self.selected(cx) else { return };
        self.trainers.update(cx, |trainers, cx| trainers.toggle_fold(&game, section, cx));
    }

    /// Opens or closes a line of what cannot be set, for the session.
    pub(super) fn toggle_unsupported(&mut self, id: &str, cx: &mut Context<Self>) {
        self.shown = None;
        if !self.opened.remove(id) {
            self.opened.insert(id.to_owned());
        }
        cx.notify();
    }
}

fn shown_text(shown: usize, total: usize, cx: &Context<CheatList>) -> SharedString {
    if shown < total {
        return tf(cx, key::CHEATS_FILTERED, &[("shown", Arg::Num(shown as f64)), ("total", Arg::Num(total as f64))]);
    }
    let padded = format!("{shown:02}");
    tf(cx, key::CHEATS_SHOWN, &[("shown", Arg::Str(&padded)), ("count", Arg::Num(shown as f64))])
}

fn update_callout(cx: &Context<CheatList>) -> impl IntoElement {
    callout(Role::Warning, t(cx, key::CHEATS_UPDATED)).description(t(cx, key::CHEATS_UPDATED_BODY)).glyph(Icon::Warn.path())
}
