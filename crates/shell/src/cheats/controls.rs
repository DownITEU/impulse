//! The control at the right of a cheat row, one per cheat kind, and the saved bar over the rows.

use std::sync::Arc;

use client::{
    library::GameId,
    trainer::{Sheet, Span, settle},
};
use gpui_kit::{
    AnyElement, App, Context, Entity, Focusable, Hsla, IntoElement, SharedString, Stateful, TextAlign, Window,
    component::{
        h_flex,
        input::{InputEvent, InputState},
    },
    div,
    prelude::*,
    px,
};
use i18n::Key;
use model::{Cheat, Kind};
use tweak_ui::{
    Role, Tokens, tokens,
    widgets::{
        Press, Size, Slider, SliderLook, TextField, Variant, WithTip, badge, button, icon, pressable, readout, switch, switch_pair,
        text_field, tip,
    },
};

mod saved;
mod selection;

use super::{
    CheatList, Printed,
    printed::{Field, number_input, text_input},
    row::Draw,
};
use crate::ui::{
    assets::Icon,
    key,
    text::{number, t, tf},
};

// Ticks have an intrinsic width, even in a compact row.
const TICKS: f32 = 90.;

struct Widths {
    field: f32,
    value: f32,
    select: f32,
    apply: f32,
}

impl Widths {
    fn of(list: bool) -> Self {
        match list {
            true => Self { field: 72., value: 60., select: 112., apply: 54. },
            false => Self { field: 56., value: 48., select: 88., apply: 48. },
        }
    }
}

fn height(tk: &Tokens, size: Size) -> f32 {
    tk.character.controls[size as usize].height - if size == Size::Sm { 4. } else { 0. }
}

fn gap(tk: &Tokens, size: Size) -> gpui_kit::Pixels {
    tk.u(if size == Size::Sm { 1. } else { 2. })
}

fn sized_button(face: Stateful<gpui_kit::Div>, size: Size, tk: &Tokens) -> Stateful<gpui_kit::Div> {
    face.when(size == Size::Sm, |face| face.h(px(height(tk, size))).px(tk.u(2.)))
}

/// All rows reserve the widest control, so their keycaps line up.
pub(super) fn column(printed: &Printed, tk: &Tokens, size: Size) -> f32 {
    let list = size == Size::Md;
    let widths = Widths::of(list);
    let gap = f32::from(gap(tk, size));
    let width = |&(kind, typed): &(Kind, bool)| match kind {
        Kind::Toggle if list => 70.,
        Kind::Toggle => 56.,
        Kind::Slider => TICKS + f32::from(tk.u(1.25)) + widths.value,
        Kind::Number if typed => widths.field + gap + if list { 60. } else { 52. },
        Kind::Number => 2. * height(tk, size) + widths.field + 2. * gap,
        Kind::Button | Kind::Unknown => {
            if list {
                100.
            } else {
                84.
            }
        }
        Kind::Selection if typed => widths.select + gap + widths.apply,
        Kind::Text => widths.select + gap + widths.apply,
        Kind::Selection | Kind::Readout => widths.select,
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
        let cheat = sheet.cheats().get(index)?;
        let value = if matches!(cheat.kind, Kind::Slider | Kind::Toggle | Kind::Selection) {
            sheet.current(index, self.runs.read(cx).latest(game, index, cx))
        } else {
            sheet.values[index]
        };
        Some((cheat, value))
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
        if sheet.unsupported(index) || !matches!(cheat.kind, Kind::Number | Kind::Slider | Kind::Text) {
            return;
        }
        let (text, args) =
            (cheat.kind == Kind::Text, model::Args { size: cheat.args.size, bytes: cheat.args.bytes, ..model::Args::default() });
        let value = if cheat.kind == Kind::Slider {
            let report = self.runs.read(cx).readout(&printed.game).and_then(|r| r.read(cx).value(index));
            sheet.current(index, report)
        } else {
            sheet.values[index]
        };
        if let Some(field) = printed.fields.get_mut(&index) {
            field.mounted = true;
            if cheat.kind == Kind::Slider && field.shown != value && !field.input.focus_handle(cx).is_focused(window) {
                field.put(value, window, cx);
            }
            return;
        }
        let once = cheat.args.once;
        let draft = printed.drafts.remove(&index);
        let staged = once && draft.as_ref().is_some_and(|draft| !draft.text.trim().is_empty());
        let input = cx.new(|cx| {
            let input = if text { text_input(&args, window, cx) } else { number_input(window, cx) };
            let hint = match (text, args.bytes) {
                (true, true) => key::CHEATS_BYTES,
                (true, false) => key::CHEATS_TEXT,
                _ => key::CHEATS_VALUE,
            };
            let input = if once { input.placeholder(t(cx, hint)) } else { input };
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
        printed.fields.insert(index, Field { input, shown: value, once, mounted: true, staged, _typed: typed });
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
        if self.current(game, index, cx).is_some_and(|(cheat, _)| cheat.kind == Kind::Text) {
            if let Some(text) = self.typed_text(game, index, cx) {
                self.runs.update(cx, |runs, cx| runs.write_text(index, text, cx));
            }
        } else if let Some(value) = self.draft(game, index, cx) {
            self.set_value(index, value, cx);
        }
    }

    /// A text cheat's text as typed: its field's, or the draft kept while its row is away.
    fn typed_text(&self, game: &GameId, index: usize, cx: &App) -> Option<Arc<str>> {
        let printed = self.printed.as_ref().filter(|printed| printed.game == *game)?;
        let text = match printed.input(index) {
            Some(input) => input.read(cx).value(),
            None => printed.drafts.get(&index)?.text.clone(),
        };
        (!text.is_empty()).then(|| text.as_ref().into())
    }

    /// The live run took a text: its field empties, unless the user typed another since.
    pub(super) fn written(&mut self, index: usize, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(game) = self.runs.read(cx).live().cloned() else { return };
        if self.typed_text(&game, index, cx).as_deref() == Some(text) {
            self.clear_draft(index, window, cx);
        }
    }

    /// The acknowledgement may arrive offscreen or after the user typed another value.
    pub(super) fn sent(&mut self, game: &GameId, index: usize, value: f64, window: &mut Window, cx: &mut Context<Self>) {
        if self.draft(game, index, cx) == Some(value) {
            self.clear_draft(index, window, cx);
        }
    }

    fn clear_draft(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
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
        let Some(field) = self.printed.as_ref().and_then(|p| p.fields.get(&index)) else { return };
        // A report during focus must not turn an untouched blur into a write.
        if running
            && let Some(value) = field_value(input, cheat, field.shown, cx)
            && number(value) != number(field.shown)
            && number(value) != number(now)
        {
            self.set_value(index, value, cx);
        } else if let Some(printed) = &mut self.printed {
            printed.put(index, now, window, cx);
        }
    }

    /// `running`: it can be set now.
    pub(super) fn control(&self, draw: &Draw, index: usize, running: bool, cx: &Context<Self>) -> AnyElement {
        let tk = tokens(cx);
        let (sheet, printed) = (draw.sheet, draw.printed);
        let (size, list) = (draw.size(), draw.list());
        let widths = Widths::of(list);
        let cheat = &sheet.cheats()[index];
        let name = printed.rows[index].name.clone();
        let live = draw.live && sheet.is_live(index);
        let value_color = if live { tk.color.accent.ink } else { tk.color.text_3 };
        match cheat.kind {
            Kind::Toggle => match list {
                true => switch_pair(("toggle", index), name, draw.on(index), cx),
                false => switch(("toggle", index), name, draw.on(index), cx).dense().max_h(px(height(tk, size))),
            }
            .size(size)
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
                .child(div().w(px(TICKS)).flex().justify_end().child(self.ticks(&printed.game, sheet, index, running, live, cx)))
                .when_some(printed.input(index), |control, input| {
                    control.child(sized_field(input, name, widths.value, size, running, Some(value_color), cx))
                })
                .into_any_element(),
            Kind::Number if cheat.args.once => self.write(draw, index, running, cx),
            Kind::Text => self.write(draw, index, running, cx),
            Kind::Number if cheat.args.button.is_some() => {
                let label = if cheat.args.button == Some(model::Apply::Add) { key::CHEATS_ADD } else { key::CHEATS_SET };
                h_flex()
                    .gap(gap(tk, size))
                    .when_some(printed.input(index), |control, input| {
                        control.child(sized_field(input, name, widths.field, size, running, None, cx))
                    })
                    .child(self.press(draw, index, label, key::CHEATS_SET_DONE, running, cx))
                    .into_any_element()
            }
            Kind::Number => h_flex()
                .gap(gap(tk, size))
                .child(self.nudge(draw, index, ("decrease", key::DECREASE, Icon::Minus), 0, running, cx))
                .when_some(printed.input(index), |control, input| {
                    control.child(sized_field(input, name, widths.field, size, running, Some(value_color), cx))
                })
                .child(self.nudge(draw, index, ("increase", key::INCREASE, Icon::Plus), 1, running, cx))
                .into_any_element(),
            Kind::Button => self
                .press(draw, index, key::CHEATS_EXECUTE, key::CHEATS_EXECUTE_DONE, running, cx)
                .when(list, |button| button.px(tk.u(3.5)))
                .into_any_element(),
            Kind::Selection => self.selection(draw, index, running, cx),
            Kind::Readout => {
                let game = draw.game.and_then(|game| {
                    if cheat.args.options.is_empty() {
                        return game.text(index);
                    }
                    let at = cheat.args.option_index(game.value(index)?)?;
                    printed.rows[index].options.get(at).cloned()
                });
                let label = game.unwrap_or_else(|| SharedString::from("-"));
                tweak_ui::widgets::clipped(("game-value", index), tweak_ui::Text::Name, label)
                    .max_w(px(widths.select))
                    .text_color(tk.color.accent.ink)
                    .into_any_element()
            }
            // Its row says so in a badge.
            Kind::Unknown => div().into_any_element(),
        }
    }

    /// A report must not widen the control column or move its hotkeys; a table's is a badge, its word in a tip.
    pub(super) fn report(&self, draw: &Draw, index: usize, cx: &App) -> Option<AnyElement> {
        let cheat = &draw.sheet.cheats()[index];
        if cheat.kind != Kind::Number || draw.sheet.unsupported(index) {
            return None;
        }
        let (word, said, value, role) = match draw.game.and_then(|game| game.text(index)) {
            Some(game) => (key::CHEATS_GAME, key::CHEATS_GAME_TIP, game, Role::Accent),
            None => (key::CHEATS_SENT, key::CHEATS_SENT_TIP, draw.sheet.sent(index)?.to_string().into(), Role::Neutral),
        };
        if draw.list() {
            return Some(readout(t(cx, word), value, role, cx).into_any_element());
        }
        let said = tf(cx, said, &[("value", i18n::Arg::Str(&value))]);
        Some(div().id(("report", index)).flex_none().child(badge(value, role).small()).tip(tip(said)).into_any_element())
    }

    /// A one-time write takes an explicit Send; a text has the room of a list.
    fn write(&self, draw: &Draw, index: usize, running: bool, cx: &Context<Self>) -> AnyElement {
        let tk = tokens(cx);
        let (printed, size) = (draw.printed, draw.size());
        let widths = Widths::of(draw.list());
        let width = if draw.sheet.cheats()[index].kind == Kind::Text { widths.select } else { widths.field };
        let staged = running && printed.fields.get(&index).is_some_and(|field| field.staged);
        let (variant, role) = if staged { (Variant::Solid, Role::Accent) } else { (Variant::Outline, Role::Neutral) };
        let game = printed.game.clone();
        h_flex()
            .gap(gap(tk, size))
            .when_some(printed.input(index), |control, input| {
                let field = sized_field(input, printed.rows[index].name.clone(), width, size, running, None, cx);
                control.child(field.when(staged, |field| field.border_color(tk.color.accent.edge)))
            })
            .child(
                button(("send", index), t(cx, key::CHEATS_SEND), variant, role, size, cx)
                    .map(|face| sized_button(face, size, tk))
                    .on_press_unless(!staged, cx.listener(move |list, _, _, cx| list.send(&game, index, cx))),
            )
            .into_any_element()
    }

    /// A number's − or +: the value a stride down or up, within its bounds.
    fn nudge(
        &self,
        draw: &Draw,
        index: usize,
        (id, label, glyph): (&'static str, Key, Icon),
        slot: usize,
        running: bool,
        cx: &Context<Self>,
    ) -> Stateful<gpui_kit::Div> {
        let tk = tokens(cx);
        let (game, size) = (draw.printed.game.clone(), draw.size());
        pressable((id, index), t(cx, label), Variant::Outline, Role::Neutral, size, cx)
            .size(px(height(tk, size)))
            .px_0()
            .child(icon(glyph.path(), 12., tk.color.text_2))
            .on_press_unless(
                !running,
                cx.listener(move |list, _, _, cx| {
                    if list.runs.read(cx).is_live(&game) && list.current(&game, index, cx).is_some() {
                        list.runs.update(cx, |runs, cx| runs.step(index, slot, cx));
                    }
                }),
            )
    }

    /// A button with no state of its own: it confirms the press for a moment.
    fn press(&self, draw: &Draw, index: usize, label: Key, done: Key, running: bool, cx: &Context<Self>) -> Stateful<gpui_kit::Div> {
        let (game, size) = (draw.printed.game.clone(), draw.size());
        let flashed = self.is_flashed(index);
        let (caption, variant, role) =
            if flashed { (t(cx, done), Variant::Outline, Role::Accent) } else { (t(cx, label), Variant::Outline, Role::Neutral) };
        let tk = tokens(cx);
        button(("press", index), caption, variant, role, size, cx).map(|face| sized_button(face, size, tk)).on_press_unless(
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

    fn ticks(&self, game: &GameId, sheet: &Sheet, index: usize, running: bool, live: bool, cx: &Context<Self>) -> impl IntoElement {
        let report = self.runs.read(cx).readout(game).and_then(|r| r.read(cx).value(index));
        let (cheat, value) = (&sheet.cheats()[index], sheet.current(index, report));
        let span = Span::of(&cheat.args);
        let (list, game) = (cx.weak_entity(), game.clone());
        let set = move |at: f32, _: &mut Window, cx: &mut App| {
            list.update(cx, |list, cx| list.change_value(&game, index, |_, _| span.value(at), cx)).ok();
        };
        let last = f32::from(span.stops() - 1);
        Slider::new(("cheat-slider", index), cheat.name.clone(), span.position(value), (0., last), set)
            .steps(span.stops())
            .look(SliderLook::Ticks)
            .muted(!live)
            .disabled(!running)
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
fn typed_value(input: &Entity<InputState>, cheat: &Cheat, cx: &App) -> Option<f64> {
    parsed(&input.read(cx).value(), cheat)
}

fn parsed(text: &str, cheat: &Cheat) -> Option<f64> {
    text.trim().parse().ok().and_then(|value| settle(cheat, value))
}

/// A smaller field has tighter sides too.
fn sized_field(
    input: &Entity<InputState>,
    name: SharedString,
    width: f32,
    size: Size,
    running: bool,
    color: Option<Hsla>,
    cx: &App,
) -> TextField {
    let h = height(tokens(cx), size);
    text_field(input, name)
        .w(px(width))
        .h(px(h))
        .when(size != Size::Md, TextField::dense)
        .disabled(!running)
        .when_some(color, |field, color| field.text_color(color))
        .editor(|editor| editor.text_align(TextAlign::Center))
}
