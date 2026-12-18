//! A single action binds inline. Multiple actions share a popover with the row's value keys.

use client::{
    bindings::Target,
    library::GameId,
    trainer::{settle_key, takes_value_keys},
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Entity, IntoElement, SharedString, Subscription, Window,
    base::Align,
    component::{
        h_flex,
        input::{InputEvent, InputState},
        v_flex,
    },
    div,
    prelude::*,
    px,
};
use model::{Cheat, Kind};
use tweak_ui::{
    Role, Text, tokens,
    widgets::{
        Dropdown, MenuEvent, Press, Size, Variant, WithTip, button_with_icon, checkbox, clipped, dot, icon, icon_button, popover, rule,
        text, text_field, tip,
    },
};

use super::{
    CheatList, Menu,
    printed::{Bindings, Row, number_input},
    row::Draw,
};
use crate::{
    hotkeys::{Hotkeys, slot, value_cap},
    ui::{assets::Icon, key, select::select_face, text::t},
};

impl CheatList {
    /// A trigger aggregates clashes and flags, but each slot in its popover still owns its binding.
    pub(super) fn keys_button(&self, draw: &Draw, index: usize, cx: &Context<Self>) -> AnyElement {
        let tk = tokens(cx);
        let (sheet, printed) = (draw.sheet, draw.printed);
        let row = &printed.rows[index];
        if row.bindings == Bindings::Inline {
            return slot(&self.hotkeys, sheet, (index, 0), &row.keys[0], cx).into_any_element();
        }
        let (clash, flagged) = self.hotkeys.read(cx).marks(&sheet.trainer, &sheet.cheats()[index].id);
        let label = t(
            cx,
            match (clash, flagged) {
                (true, true) => key::HOTKEYS_CONFLICT_SPECIAL,
                (true, false) => key::HOTKEYS_CONFLICT,
                (false, true) => key::HOTKEYS_SPECIAL,
                (false, false) => key::HOTKEYS_BUTTON,
            },
        );
        let face = icon_button(("keys", index), label.clone(), icon(Icon::Keyboard.path(), 14., tk.color.text_3), 24., cx)
            .relative()
            .when(clash, |face| face.child(dot(tk.color.warning.ink, 4., cx).absolute().top(px(2.)).right_0()))
            .when(flagged, |face| face.child(dot(tk.color.info.ink, 4., cx).absolute().bottom(px(2.)).right_0()));
        let open = matches!(self.menu, Some(Menu::Keys(at, _)) if at == index);
        let (list, opened, edition) = (cx.entity(), cx.weak_entity(), self.edition);
        let keys = popover(row.name.clone(), face, move |_, _, cx| list.read(cx).keys(index, cx))
            .align(Align::End)
            .width(px(320.))
            .open(open)
            .on_open_change(move |open, window, cx| {
                _ = opened.update(cx, |list, cx| {
                    if list.edition == edition {
                        list.open_keys(index, open, window, cx);
                    }
                });
            });
        keys.tip(tip(label)).into_any_element()
    }

    fn open_keys(&mut self, index: usize, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !open {
            if matches!(self.menu, Some(Menu::Keys(at, _)) if at == index) {
                self.close_menu(cx);
            }
            return;
        }
        let Some(game) = self.selected(cx) else { return };
        let Some((cheat, now)) = self.current(&game, index, cx) else { return };
        let option = (cheat.kind == Kind::Selection).then(|| Fields::Options {
            trainers: self.trainers.clone(),
            picked: [cheat.args.option_index(now), None],
            open: None,
        });
        let adding =
            takes_value_keys(cheat.kind).then(|| cx.new(|cx| Adding::new(self.hotkeys.clone(), game, index, option, now, window, cx)));
        self.menu = Some(Menu::Keys(index, adding));
        self.hotkeys.update(cx, |hotkeys, cx| hotkeys.cancel(cx));
        cx.notify();
    }

    fn keys(&self, index: usize, cx: &App) -> AnyElement {
        let Some(Menu::Keys(at, adding)) = &self.menu else { return div().into_any_element() };
        let Some(printed) = self.printed.as_ref().filter(|_| index == *at) else { return div().into_any_element() };
        let Some(sheet) = self.trainers.read(cx).sheet(&printed.game) else { return div().into_any_element() };
        if printed.rows.len() != sheet.cheats().len() || index >= printed.rows.len() {
            return div().into_any_element();
        }
        let tk = tokens(cx);
        let (row, cheat) = (&printed.rows[index], &sheet.cheats()[index]);
        let line = |said: AnyElement, cap: Div| h_flex().gap(tk.u(2.)).child(div().flex_1().min_w_0().child(said)).child(cap);
        let slots = |at: usize, said: &dyn Fn(usize) -> SharedString| -> Vec<Div> {
            let (chords, keys) = (&sheet.hotkeys[at], &printed.rows[at].keys);
            (0..chords.len().min(keys.len()))
                .map(|n| line(text(Text::Name, said(n), cx).into_any_element(), slot(&self.hotkeys, sheet, (at, n), &keys[n], cx)))
                .collect()
        };
        let own = |n: usize| match (cheat.kind, n) {
            (Kind::Toggle, _) => t(cx, key::CHEATS_TOGGLE),
            (Kind::Button, _) => t(cx, key::CHEATS_EXECUTE),
            (Kind::Selection, 0) => t(cx, key::PREVIOUS),
            (Kind::Selection, _) => t(cx, key::NEXT),
            (_, 0) => t(cx, key::DECREASE),
            _ => t(cx, key::INCREASE),
        };
        let mut lines = slots(index, &own);
        for action in sheet.actions(index) {
            lines.extend(slots(action, &|_| printed.rows[action].action_label()));
        }
        let values = adding.as_ref().map(|draft| {
            let keys = sheet.value_keys[index].iter().zip(&row.values);
            let rows = keys.map(|(value, (said, label))| {
                let target = Target::Value { trainer: sheet.trainer.clone(), cheat: cheat.id.clone(), id: value.id };
                let (hotkeys, removed) = (self.hotkeys.clone(), target.clone());
                let remove =
                    icon_button(("remove", value.id), t(cx, key::HOTKEYS_REMOVE), icon(Icon::Trash.path(), 12., tk.color.text_3), 22., cx)
                        .on_press(move |_, _, cx| hotkeys.update(cx, |hotkeys, cx| hotkeys.remove_value_key(&removed, cx)));
                let name = clipped(("value-key", value.id), Text::Name, said.clone()).min_w_0();
                line(name.into_any_element(), value_cap(&self.hotkeys, target, value, label, cx)).child(remove)
            });
            v_flex()
                .gap(tk.u(2.))
                .child(rule(cx))
                .children(rows)
                .when(!row.values.is_empty(), |body| body.child(rule(cx)))
                .child(Adding::editor(draft, cheat, row, cx))
        });
        v_flex().gap(tk.u(2.)).children(lines).children(values).into_any_element()
    }
}

pub(super) struct Adding {
    hotkeys: Entity<Hotkeys>,
    game: GameId,
    index: usize,
    toggle: bool,
    fields: Fields,
}

enum Fields {
    Numbers([(Entity<InputState>, Subscription); 2]),
    Options { trainers: Entity<crate::trainer::Trainers>, picked: [Option<usize>; 2], open: Option<usize> },
}

impl Adding {
    fn new(
        hotkeys: Entity<Hotkeys>,
        game: GameId,
        index: usize,
        option: Option<Fields>,
        now: f64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let fields = option.unwrap_or_else(|| {
            Fields::Numbers(std::array::from_fn(|at| {
                let input = cx.new(|cx| {
                    let input = number_input(window, cx);
                    if at == 0 { input.default_value(now.to_string()) } else { input.placeholder(t(cx, key::HOTKEYS_SECOND_VALUE)) }
                });
                let typed = cx.subscribe_in(&input, window, move |draft, _, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => cx.notify(),
                    InputEvent::PressEnter { .. } if at == 0 || draft.toggle => draft.submit(window, cx),
                    _ => {}
                });
                (input, typed)
            }))
        });
        Self { hotkeys, game, index, toggle: false, fields }
    }

    fn values(&self, cx: &App) -> Option<(f64, Option<f64>)> {
        let value = |at: usize| match &self.fields {
            Fields::Numbers(fields) => fields[at].0.read(cx).value().trim().parse().ok(),
            Fields::Options { trainers, picked, .. } => {
                let cheat = trainers.read(cx).sheet(&self.game)?.cheats().get(self.index)?;
                cheat.args.option_value(picked[at]?)
            }
        };
        Some((value(0)?, if self.toggle { Some(value(1)?) } else { None }))
    }

    fn submit(&self, window: &Window, cx: &mut App) {
        let Some((first, second)) = self.values(cx) else { return };
        self.hotkeys.update(cx, |keys, cx| keys.add_value_key(&self.game, self.index, first, second, window, cx));
    }

    fn editor(draft: &Entity<Self>, cheat: &Cheat, row: &Row, cx: &App) -> Div {
        let (state, toggle, add) = (draft.read(cx), draft.downgrade(), draft.downgrade());
        let gap = tokens(cx).u(2.);
        let valid = state.values(cx).and_then(|(a, b)| settle_key(cheat, a, b)).is_some();
        let check = checkbox("toggle-values", t(cx, key::CHEATS_TOGGLE), state.toggle, cx).labelled().on_press(move |_, _, cx| {
            _ = toggle.update(cx, |state, cx| {
                state.toggle = !state.toggle;
                cx.notify();
            });
        });
        let check = h_flex().h(px(tokens(cx).character.controls[Size::Md as usize].height)).child(check);
        let add =
            button_with_icon("add-value", t(cx, key::HOTKEYS_ADD_VALUE), Icon::Plus.path(), Variant::Outline, Role::Neutral, Size::Sm, cx)
                .on_press_unless(!valid, move |_, window, cx| _ = add.update(cx, |state, cx| state.submit(window, cx)));
        let fields = v_flex()
            .flex_1()
            .min_w_0()
            .gap(gap)
            .child(Self::field(draft, 0, row, cx))
            .when(state.toggle, |fields| fields.child(Self::field(draft, 1, row, cx)));
        v_flex().gap(gap).child(h_flex().items_start().gap(gap).child(fields).child(check)).child(add)
    }

    fn field(draft: &Entity<Self>, at: usize, row: &Row, cx: &App) -> AnyElement {
        let name = t(cx, if at == 0 { key::CHEATS_VALUE } else { key::HOTKEYS_SECOND_VALUE });
        let (picked, open) = match &draft.read(cx).fields {
            Fields::Numbers(fields) => return text_field(&fields[at].0, name).w_full().into_any_element(),
            Fields::Options { picked, open, .. } => (picked[at], *open == Some(at)),
        };
        let edit = draft.downgrade();
        let on_event = move |event, _: &mut Window, cx: &mut App| {
            _ = edit.update(cx, |state, cx| {
                let Fields::Options { picked, open, .. } = &mut state.fields else { return };
                match event {
                    MenuEvent::Open(true) if at == 0 || state.toggle => *open = Some(at),
                    MenuEvent::Open(false) if *open == Some(at) => *open = None,
                    MenuEvent::Pick(option) if *open == Some(at) => {
                        picked[at] = Some(option);
                        *open = None;
                    }
                    _ => return,
                }
                cx.notify();
            });
        };
        let face = |label| select_face(("key-option", at), if picked.is_some() { label } else { name.clone() }, cx).w_full();
        Dropdown::windowed(face, name.clone(), row.options.clone(), picked.unwrap_or(usize::MAX), px(288.), on_event)
            .open(open)
            .into_any_element()
    }
}
