//! The control at the right of a cheat row, one per cheat kind, and the saved bar over the rows.

use client::{
    library::GameId,
    trainer::{Sheet, Span, settle},
};
use gpui_kit::{
    AnyElement, App, Context, Entity, Hsla, IntoElement, SharedString, Stateful, TextAlign, Window,
    base::Align,
    component::{
        h_flex,
        input::{InputEvent, InputState},
    },
    div,
    prelude::*,
    px,
};
use i18n::{Arg, Key};
use model::{Cheat, Kind};
use tweak_ui::{
    Role, Text, Tokens, tokens,
    widgets::{
        Dropdown, MenuEvent, Press, Size, Slider, TextField, Variant, WithTip, button, icon, pressable, readout, separator, switch,
        switch_pair, text, text_field, tip,
    },
};

use super::{
    CheatList, Menu, Printed,
    printed::{Field, number_input},
    row::Draw,
};
use crate::ui::{
    assets::Icon,
    key,
    select::select_face,
    text::{number, t, tf},
};

/// A row's controls and actions: the medium, as a pair and a select are.
pub(super) const SIZE: Size = Size::Md;
const TICKS: f32 = 90.;
/// A slider's value field beside its ticks.
const SLIDER_FIELD: f32 = 60.;
pub(super) const FIELD: f32 = 72.;
const SELECT: f32 = 112.;

/// The control column's width: the widest control the sheet has, in the theme's sizes, so the caps stand level in every
/// row. A button's width follows its text, a guess here: a longer text widens its own row instead.
pub(super) fn column(printed: &Printed, tk: &Tokens) -> f32 {
    let side = tk.character.controls[SIZE as usize].height;
    let gap = f32::from(tk.u(2.));
    let width = |&(kind, typed): &(Kind, bool)| match kind {
        Kind::Toggle => 70.,
        Kind::Slider => TICKS + f32::from(tk.u(1.25)) + SLIDER_FIELD,
        Kind::Number if typed => FIELD + gap + 60.,
        Kind::Number => 2. * side + FIELD + 2. * gap,
        Kind::Button => 100.,
        Kind::Selection => SELECT,
        Kind::Readout | Kind::Unknown => 100.,
    };
    printed.shapes.iter().map(width).fold(0., f32::max)
}

impl CheatList {
    fn set_value(&mut self, index: usize, value: f64, cx: &mut Context<Self>) {
        self.runs.update(cx, |runs, cx| runs.set(index, value, cx));
    }

    /// The cheat and its value in the live sheet, for the game a handler was drawn for: a render may be behind the
    /// pointer, so none once another game is open or its sheet has no such cheat.
    pub(super) fn current<'a>(&self, game: &GameId, index: usize, cx: &'a App) -> Option<(&'a Cheat, f64)> {
        if self.library.read(cx).open_id() != Some(game) {
            return None;
        }
        let sheet = self.trainers.read(cx).sheet(game)?;
        Some((sheet.cheats().get(index)?, *sheet.values.get(index)?))
    }

    /// `set_value` to what `to` makes of the live value, but not for what the cheat already has: a drag inside one tick
    /// or a click at a limit sends nothing and makes no sound. A write (`Args::once`) is sent again.
    fn change_value(&mut self, game: &GameId, index: usize, to: impl FnOnce(&Cheat, f64) -> f64, cx: &mut Context<Self>) {
        let Some((cheat, now)) = self.current(game, index, cx) else { return };
        let value = to(cheat, now);
        if value != now || cheat.args.once {
            self.set_value(index, value, cx);
        }
    }

    /// Inverts a toggle's live value: two presses before a repaint must not send the same one twice.
    pub(super) fn flip(&mut self, game: &GameId, index: usize, cx: &mut Context<Self>) {
        self.change_value(game, index, |_, now| if now == 0. { 1. } else { 0. }, cx);
    }

    pub(super) fn mount_field(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(printed) = &mut self.printed else { return };
        let Some(sheet) = self.trainers.read(cx).sheet(&printed.game) else { return };
        let cheat = &sheet.cheats()[index];
        if !matches!(cheat.kind, Kind::Number | Kind::Slider) {
            return;
        }
        if let Some(field) = printed.fields.get_mut(&index) {
            field.mounted = true;
            return;
        }
        let (once, value) = (cheat.args.once, sheet.values[index]);
        let draft = printed.drafts.remove(&index);
        let staged = once && draft.as_ref().is_some_and(|draft| !draft.text.trim().is_empty());
        let input = cx.new(|cx| {
            let input = number_input(window, cx);
            let input = if once { input.placeholder(t(cx, key::CHEATS_VALUE)) } else { input };
            match draft {
                Some(draft) => input.default_value(draft.text),
                None if !once => input.default_value(number(value)),
                None => input,
            }
        });
        let game = printed.game.clone();
        let typed = cx.subscribe_in(&input, window, move |list, input, event: &InputEvent, window, cx| {
            let Some(printed) = list.printed.as_mut() else { return };
            let Some(field) = printed.fields.get_mut(&index).filter(|field| field.input == *input) else { return };
            if once && matches!(event, InputEvent::Change) {
                let holds = !input.read(cx).value().trim().is_empty();
                if field.staged != holds {
                    field.staged = holds;
                    cx.notify();
                }
            } else if !once
                && matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur)
                && list.shown.as_ref().is_some_and(|shown| shown.contains(index))
            {
                // Ctrl+F blurs after prepaint, when the previous focus may already be offscreen.
                list.typed(&game, index, input, window, cx);
            }
        });
        printed.fields.insert(index, Field { input, once, mounted: true, staged, _typed: typed });
    }

    fn draft(&self, game: &GameId, index: usize, cx: &App) -> Option<f64> {
        let (cheat, _) = self.current(game, index, cx)?;
        let printed = self.printed.as_ref().filter(|printed| printed.game == *game && cheat.args.once)?;
        match printed.input(index) {
            Some(input) => typed_value(input, cheat, cx),
            None => parsed(&printed.drafts.get(&index)?.text, cheat),
        }
    }

    fn send(&mut self, game: &GameId, index: usize, cx: &mut Context<Self>) {
        if let Some(value) = self.draft(game, index, cx) {
            self.set_value(index, value, cx);
        }
    }

    /// The acknowledgement may arrive offscreen or after the user typed another value.
    pub(super) fn sent(&mut self, game: &GameId, index: usize, value: f64, window: &mut Window, cx: &mut Context<Self>) {
        if self.draft(game, index, cx) != Some(value) {
            return;
        }
        let Some(printed) = &mut self.printed else { return };
        printed.drafts.remove(&index);
        if let Some(field) = printed.fields.get_mut(&index) {
            field.input.update(cx, |input, cx| input.set_value("", window, cx));
            if std::mem::take(&mut field.staged) {
                cx.notify();
            }
        }
    }

    /// The typed value as the control sets it; `Set` then shows it, else the field shows the value again.
    fn typed(&mut self, game: &GameId, index: usize, input: &Entity<InputState>, window: &mut Window, cx: &mut Context<Self>) {
        let running = self.is_running(cx);
        let Some((cheat, now)) = self.current(game, index, cx) else { return };
        if cheat.args.button.is_some() {
            return;
        }
        match field_value(input, cheat, now, cx) {
            // Compared as printed: a text that prints as the value sends nothing.
            Some(value) if running && number(value) != number(now) => self.set_value(index, value, cx),
            _ => input.update(cx, |input, cx| input.set_value(number(now), window, cx)),
        }
    }

    /// `running`: it can be set now.
    pub(super) fn control(&self, draw: &Draw, index: usize, running: bool, cx: &Context<Self>) -> AnyElement {
        let tk = tokens(cx);
        let (sheet, printed) = (draw.sheet, draw.printed);
        let cheat = &sheet.cheats()[index];
        let value = sheet.values[index];
        let name = printed.rows[index].name.clone();
        let live = draw.live && sheet.is_live(index);
        let value_color = if live { tk.color.accent.ink } else { tk.color.text_3 };
        // What the game has beside what the field asks: a trainer may set a number by itself.
        let game = || draw.game.and_then(|game| game.text(index)).map(|game| readout(t(cx, key::CHEATS_GAME), game, Role::Accent, cx));
        match cheat.kind {
            // A mod names its state in every theme, as on the remote panel; at rest a kept one shows on, unlit.
            Kind::Toggle => switch_pair(("toggle", index), name, draw.on(index), cx)
                .disabled(!running)
                .on_press({
                    let game = printed.game.clone();
                    cx.listener(move |list, _, _, cx| {
                        if running {
                            list.flip(&game, index, cx);
                        }
                    })
                })
                .into_any_element(),
            Kind::Slider => h_flex()
                .gap(tk.u(1.25))
                .child(self.ticks(&printed.game, sheet, index, running, live, cx))
                .when_some(printed.input(index), |control, input| {
                    control.child(field(input, name, SLIDER_FIELD, running, Some(value_color), cx))
                })
                .into_any_element(),
            Kind::Number if cheat.args.once => self.write(draw, index, running, cx),
            Kind::Number if cheat.args.button.is_some() => h_flex()
                .gap(tk.u(2.))
                .children(game())
                .when_some(printed.input(index), |control, input| control.child(field(input, name, FIELD, running, None, cx)))
                .child(self.press(&printed.game, index, key::CHEATS_SET, key::CHEATS_SET_DONE, running, cx))
                .into_any_element(),
            Kind::Number => {
                let step = cheat.args.stride();
                h_flex()
                    .gap(tk.u(2.))
                    .children(game())
                    .child(self.nudge(&printed.game, index, ("decrease", key::DECREASE, Icon::Minus), -step, running, cx))
                    .when_some(printed.input(index), |control, input| {
                        control.child(field(input, name, FIELD, running, Some(value_color), cx))
                    })
                    .child(self.nudge(&printed.game, index, ("increase", key::INCREASE, Icon::Plus), step, running, cx))
                    .into_any_element()
            }
            Kind::Button => self
                .press(&printed.game, index, key::CHEATS_EXECUTE, key::CHEATS_EXECUTE_DONE, running, cx)
                .px(tk.u(3.5))
                .into_any_element(),
            Kind::Selection => {
                // The option the game has, when the trainer said and it is one of the list's.
                let game = draw.game.and_then(|game| game.value(index)).and_then(|at| settle(cheat, at));
                self.selection(index, game.unwrap_or(value) as usize, printed, running, cx)
            }
            // Its row says so in a badge.
            Kind::Readout | Kind::Unknown => div().into_any_element(),
        }
    }

    /// A one-time write: what the session took last, the field and Send, lit while the field holds text.
    fn write(&self, draw: &Draw, index: usize, running: bool, cx: &Context<Self>) -> AnyElement {
        let tk = tokens(cx);
        let printed = draw.printed;
        let staged = running && printed.fields.get(&index).is_some_and(|field| field.staged);
        let (variant, role) = if staged { (Variant::Solid, Role::Accent) } else { (Variant::Outline, Role::Neutral) };
        let game = printed.game.clone();
        h_flex()
            .gap(tk.u(2.))
            .map(|control| match (draw.sheet.sent(index), draw.game.and_then(|game| game.text(index))) {
                // Whole: a small float rounds to zero in a field's print.
                (Some(sent), _) => control.child(readout(t(cx, key::CHEATS_SENT), sent.to_string(), Role::Neutral, cx)),
                (None, Some(game)) => control.child(readout(t(cx, key::CHEATS_GAME), game, Role::Accent, cx)),
                (None, None) => control,
            })
            .when_some(printed.input(index), |control, input| {
                let field = field(input, printed.rows[index].name.clone(), FIELD, running, None, cx);
                control.child(field.when(staged, |field| field.border_color(tk.color.accent.edge)))
            })
            .child(
                button(("send", index), t(cx, key::CHEATS_SEND), variant, role, SIZE, cx)
                    .on_press_unless(!staged, cx.listener(move |list, _, _, cx| list.send(&game, index, cx))),
            )
            .into_any_element()
    }

    /// A number's − or +: the value a stride down or up, within its bounds.
    fn nudge(
        &self,
        game: &GameId,
        index: usize,
        (id, label, glyph): (&'static str, Key, Icon),
        by: f64,
        running: bool,
        cx: &Context<Self>,
    ) -> Stateful<gpui_kit::Div> {
        let tk = tokens(cx);
        let game = game.clone();
        pressable((id, index), t(cx, label), Variant::Outline, Role::Neutral, SIZE, cx)
            .w(px(tk.character.controls[SIZE as usize].height))
            .px_0()
            .child(icon(glyph.path(), 12., tk.color.text_2))
            .on_press_unless(
                !running,
                cx.listener(move |list, _, _, cx| {
                    list.change_value(&game, index, |cheat, now| cheat.args.clamp(now + by), cx);
                }),
            )
    }

    /// A selection's dropdown of its options, `current` the one shown.
    fn selection(&self, index: usize, current: usize, printed: &Printed, running: bool, cx: &Context<Self>) -> AnyElement {
        let (name, options) = (printed.rows[index].name.clone(), printed.rows[index].options.clone());
        let (game, list) = (printed.game.clone(), cx.weak_entity());
        let on_event = move |event, _: &mut Window, cx: &mut App| {
            list.update(cx, |list, cx| {
                match event {
                    MenuEvent::Pick(option) => {
                        list.menu = None;
                        // The menu is dropped when another game opens, so the open game is the one it was drawn for.
                        if list.selected(cx).as_ref() == Some(&game) && list.is_running(cx) {
                            // It may show the game's option, not the sheet's: another pick is sent even if the sheet has it.
                            if option == current {
                                list.change_value(&game, index, |_, _| option as f64, cx);
                            } else {
                                list.set_value(index, option as f64, cx);
                            }
                        }
                    }
                    MenuEvent::Open(open) => {
                        list.menu = open.then_some(Menu::Cheat(index));
                    }
                    MenuEvent::PickIn(..) => {}
                }
                cx.notify();
            })
            .ok();
        };
        Dropdown::windowed(move |label| select_face(("select", index), label, cx).w(px(SELECT)), name, options, current, px(260.), on_event)
            .align(Align::End)
            .open(self.menu == Some(Menu::Cheat(index)))
            .disabled(!running)
            .into_any_element()
    }

    /// A button with no state of its own: it confirms the press for a moment.
    fn press(&self, game: &GameId, index: usize, label: Key, done: Key, running: bool, cx: &Context<Self>) -> Stateful<gpui_kit::Div> {
        let game = game.clone();
        let flashed = self.is_flashed(index);
        let (caption, variant, role) =
            if flashed { (t(cx, done), Variant::Outline, Role::Accent) } else { (t(cx, label), Variant::Outline, Role::Neutral) };
        button(("press", index), caption, variant, role, SIZE, cx).on_press_unless(
            !running,
            cx.listener(move |list, _, _, cx| {
                // A cheat with a text field takes its value from it; a button cheat sends its own and
                // keeps no state. A control drawn for another game does nothing.
                let Some((cheat, now)) = list.current(&game, index, cx) else { return };
                let input = list.printed.as_ref().filter(|printed| printed.game == game).and_then(|printed| printed.input(index));
                let typed = input.and_then(|input| field_value(input, cheat, now, cx));
                let button = cheat.kind == Kind::Button;
                if let Some(value) = typed {
                    list.set_value(index, value, cx);
                }
                // A press flashes on `RunEvent::Pressed`, as a hotkey's does.
                if button {
                    list.runs.update(cx, |runs, cx| runs.press(index, cx));
                } else {
                    list.flash(index, cx);
                }
            }),
        )
    }

    /// The kit's slider in its stops; muted while the value is not in effect.
    fn ticks(&self, game: &GameId, sheet: &Sheet, index: usize, running: bool, live: bool, cx: &Context<Self>) -> impl IntoElement {
        let (cheat, value) = (&sheet.cheats()[index], sheet.values[index]);
        let span = Span::of(&cheat.args);
        let (list, game) = (cx.weak_entity(), game.clone());
        let set = move |at: f32, _: &mut Window, cx: &mut App| {
            list.update(cx, |list, cx| list.change_value(&game, index, |_, _| span.value(at), cx)).ok();
        };
        let last = f32::from(span.stops() - 1);
        let slider = Slider::new(("cheat-slider", index), cheat.name.clone(), span.position(value), (0., last), set)
            .steps(span.stops())
            .muted(!live)
            .disabled(!running);
        // Ticks size themselves; a track takes the width.
        div().w(px(TICKS)).flex().child(slider)
    }

    fn reset_mods(&mut self, cx: &mut Context<Self>) {
        let Some(game) = self.selected(cx) else { return };
        self.runs.update(cx, |runs, cx| runs.reset(&game, cx));
    }

    /// The right of the filter row: the game's save switch and the reset.
    pub(super) fn saved_bar(&self, game: &GameId, shown: &super::shown::Shown, cx: &Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let profile = self.trainers.read(cx).trainer_profile(game);
        let (save, kept, running) = (profile.save_mods, shown.kept, shown.running);
        let resettable = if running { shown.active } else { !profile.values.is_empty() };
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
            .child(
                h_flex()
                    .gap(tk.u(2.))
                    .child(text(Text::Meta, label, cx).text_color(if save { tk.color.text_3 } else { tk.color.text_4 }))
                    .child(
                        switch("save-mods", t(cx, key::CHEATS_SAVE), save, cx)
                            .on_press(cx.listener(move |list, _, _, cx| {
                                let Some(game) = list.selected(cx) else { return };
                                list.trainers.update(cx, |trainers, cx| trainers.set_save_mods(&game, !save, cx));
                            }))
                            .tip(tip(save_tip)),
                    ),
            )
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
                .on_press_unless(!resettable, cx.listener(|list, _, _, cx| list.reset_mods(cx))),
            )
    }
}

/// The value the field's text means: an untouched one is the value itself, even off the step.
fn field_value(input: &Entity<InputState>, cheat: &Cheat, now: f64, cx: &App) -> Option<f64> {
    let text = input.read(cx).value();
    let text = text.trim();
    if text == number(now) {
        return Some(now);
    }
    typed_value(input, cheat, cx)
}

/// The value the field's text means, as typed.
pub(super) fn typed_value(input: &Entity<InputState>, cheat: &Cheat, cx: &App) -> Option<f64> {
    parsed(&input.read(cx).value(), cheat)
}

fn parsed(text: &str, cheat: &Cheat) -> Option<f64> {
    text.trim().parse().ok().and_then(|value| settle(cheat, value))
}

pub(super) fn field(input: &Entity<InputState>, name: SharedString, width: f32, running: bool, color: Option<Hsla>, cx: &App) -> TextField {
    let tk = tokens(cx);
    let h = tk.character.controls[SIZE as usize].height;
    text_field(input, name)
        .w(px(width))
        .h(px(h))
        .disabled(!running)
        .when_some(color, |field, color| field.text_color(color))
        .editor(|editor| editor.text_align(TextAlign::Center))
}
