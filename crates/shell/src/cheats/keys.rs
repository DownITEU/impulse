//! A Number, Slider or Selection row's hotkeys, behind a button: the step pair, the value keys and a way to add one.

use client::{bindings::Target, library::GameId};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Entity, IntoElement, SharedString, Subscription, WeakEntity, Window,
    base::Align,
    component::{
        h_flex,
        input::{InputEvent, InputState},
        v_flex,
    },
    div,
    prelude::*,
};
use model::Kind;
use tweak_ui::{
    Role, Text, tokens,
    widgets::{Dropdown, MenuEvent, Press, Size, Variant, button, icon, icon_button, popover, pressable, rule, text},
};

use super::{
    CheatList, Menu,
    controls::{FIELD, field, typed_value},
    printed::number_input,
    row::Draw,
};
use crate::{
    hotkeys::{slot, value_cap},
    ui::{
        assets::Icon,
        key,
        text::{number, t},
    },
};

impl CheatList {
    /// The button that opens `index`'s hotkeys, edged as a cap is when a key in it fires with another or acts otherwise.
    pub(super) fn keys_button(&self, draw: &Draw, index: usize, cx: &Context<Self>) -> AnyElement {
        let tk = tokens(cx);
        let (clash, flagged) = self.hotkeys.read(cx).marks(&draw.sheet.trainer, &draw.sheet.cheats()[index].id);
        let label = t(cx, key::HOTKEYS_BUTTON);
        let face = pressable(("keys", index), label.clone(), Variant::Outline, Role::Neutral, Size::Sm, cx)
            .gap(tk.u(1.5))
            .child(label)
            .child(icon(Icon::ChevronDown.path(), 11., tk.color.text_3))
            .when(clash, |face| face.border_color(tk.color.warning.edge))
            .when(flagged && !clash, |face| face.border_color(tk.color.info.edge));
        let open = matches!(self.menu, Some(Menu::Keys(at) | Menu::KeysList(at)) if at == index);
        let (list, opened, game) = (cx.entity(), cx.weak_entity(), draw.printed.game.clone());
        let keys =
            popover(draw.printed.rows[index].name.clone(), face, move |_, _, cx| list.read(cx).keys(list.downgrade(), &game, index, cx))
                .align(Align::End)
                .open(open)
                .on_open_change(move |open, window, cx| _ = opened.update(cx, |list, cx| list.open_keys(index, open, window, cx)));
        h_flex().flex_initial().justify_end().child(keys).into_any_element()
    }

    /// Opens or closes `index`'s hotkeys: a capture and a cap's menu in them end either way.
    fn open_keys(&mut self, index: usize, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.hotkeys.update(cx, |hotkeys, cx| hotkeys.cancel(cx));
        self.menu = open.then_some(Menu::Keys(index));
        self.adding = None;
        let Some(game) = self.selected(cx).filter(|_| open) else { return cx.notify() };
        let Some((kind, now)) = self.current(&game, index, cx).map(|(cheat, now)| (cheat.kind, now)) else { return cx.notify() };
        // A selection adds by its options, a number by the value typed, the current one to start with.
        if kind != Kind::Selection {
            let input = cx.new(|cx| number_input(window, cx).default_value(number(now)));
            let typed = cx.subscribe_in(&input, window, move |list, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    list.add_value_key(&game, index, None, window, cx);
                }
            });
            self.adding = Some((input, typed));
        }
        cx.notify();
    }

    /// Adds a value key to `index`, setting `picked` or the value typed, and starts binding it.
    fn add_value_key(&mut self, game: &GameId, index: usize, picked: Option<f64>, window: &mut Window, cx: &mut Context<Self>) {
        let Some((cheat, _)) = self.current(game, index, cx) else { return };
        let typed = || self.adding.as_ref().and_then(|(input, _)| typed_value(input, cheat, cx));
        let Some(value) = picked.or_else(typed) else { return };
        self.hotkeys.update(cx, |hotkeys, cx| hotkeys.add_value_key(game, index, value, None, window, cx));
    }

    /// The open popover's rows, for the game it was drawn for.
    fn keys(&self, list: WeakEntity<Self>, game: &GameId, index: usize, cx: &App) -> AnyElement {
        let printed = self.printed.as_ref().filter(|printed| printed.game == *game);
        let Some((printed, sheet)) = printed.zip(self.trainers.read(cx).sheet(game)) else { return div().into_any_element() };
        let tk = tokens(cx);
        let (row, cheat) = (&printed.rows[index], &sheet.cheats()[index]);
        let line = |said: SharedString, cap: Div| {
            h_flex().gap(tk.u(2.)).child(div().flex_1().min_w_0().child(text(Text::Name, said, cx))).child(cap)
        };
        let (down, up) = match cheat.kind {
            Kind::Selection => (key::PREVIOUS, key::NEXT),
            _ => (key::DECREASE, key::INCREASE),
        };
        let pair = [down, up]
            .into_iter()
            .enumerate()
            .map(|(at, said)| line(t(cx, said), slot(&self.hotkeys, sheet, (index, at), &row.keys[at], |cap| cap.into_any_element(), cx)));
        let values = sheet.value_keys[index].iter().zip(&row.values).map(|(value, (said, label))| {
            let target = Target::Value { trainer: sheet.trainer.clone(), cheat: cheat.id.clone(), id: value.id };
            let (hotkeys, removed) = (self.hotkeys.clone(), target.clone());
            let remove =
                icon_button(("remove", value.id), t(cx, key::HOTKEYS_REMOVE), icon(Icon::Trash.path(), 12., tk.color.text_3), 22., cx)
                    .on_press(move |_, _, cx| hotkeys.update(cx, |hotkeys, cx| hotkeys.remove_value_key(&removed, cx)));
            line(said.clone(), value_cap(&self.hotkeys, target, value, label, cx)).child(remove)
        });
        v_flex()
            .gap(tk.u(2.))
            .children(pair)
            .child(rule(cx))
            .children(values)
            .child(self.adding_line(list, (game, index), row.options.clone(), sheet.values[index], cx))
            .into_any_element()
    }

    /// A selection's options to add a key for, opened at `now`, or a number's field and its Add.
    fn adding_line(
        &self,
        list: WeakEntity<Self>,
        (game, index): (&GameId, usize),
        options: std::rc::Rc<[SharedString]>,
        now: f64,
        cx: &App,
    ) -> AnyElement {
        let tk = tokens(cx);
        let said = t(cx, key::HOTKEYS_ADD_VALUE);
        let game = game.clone();
        let Some((input, _)) = &self.adding else {
            let on_event = move |event, window: &mut Window, cx: &mut App| {
                _ = list.update(cx, |list, cx| match event {
                    MenuEvent::Pick(option) => {
                        list.menu = Some(Menu::Keys(index));
                        list.add_value_key(&game, index, Some(option as f64), window, cx);
                    }
                    MenuEvent::Open(open) => {
                        list.menu = Some(if open { Menu::KeysList(index) } else { Menu::Keys(index) });
                        cx.notify();
                    }
                    MenuEvent::PickIn(..) => {}
                });
            };
            let face = |_| button(("add-value", index), said.clone(), Variant::Outline, Role::Neutral, Size::Sm, cx);
            return Dropdown::windowed(face, said.clone(), options, now as usize, gpui_kit::px(260.), on_event)
                .open(self.menu == Some(Menu::KeysList(index)))
                .into_any_element();
        };
        let add = button(("add-value", index), said.clone(), Variant::Outline, Role::Neutral, Size::Sm, cx)
            .on_press(move |_, window, cx| _ = list.update(cx, |list, cx| list.add_value_key(&game, index, None, window, cx)));
        h_flex().gap(tk.u(2.)).child(field(input, said, FIELD, true, None, cx)).child(add).into_any_element()
    }
}

/// What a number's Add takes: the value typed in a field of its own, kept while its popover is open.
pub(super) type Adding = (Entity<InputState>, Subscription);
