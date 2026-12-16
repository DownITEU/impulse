//! A cheat's row: dot and number, the name line, a hint, the body line with a value's actions, the caps, the control.

use client::{
    profile::Values,
    trainer::{Sheet, takes_value_keys},
};
use gpui_kit::{AnyElement, Context, Div, Hsla, IntoElement, SharedString, Stateful, component::h_flex, div, prelude::*, px};
use i18n::Arg;
use model::Kind;
use tweak_ui::{
    Role, Text, tokens,
    widgets::{
        Press, Variant, WithTip, anchor, badge, button, capped_with, guides, icon, icon_button, indent, text, tip, toggle, toggle_look,
    },
};

use super::{
    CheatList, Printed,
    controls::{SIZE, column},
};
use crate::{
    hotkeys::{caps, slot},
    run::Readout,
    ui::{
        anchor,
        assets::Icon,
        key,
        text::{t, tf, why},
    },
};

/// What every row of one draw shares.
pub(super) struct Draw<'a> {
    pub sheet: &'a Sheet,
    pub printed: &'a Printed,
    /// The game's run is live: values can be set.
    pub live: bool,
    /// Hotkey caps are drawn: the dock shows them, and no start or stop is under way.
    pub caps: bool,
    /// What the last run left on, shown at rest when the game keeps it.
    pub kept: Option<&'a Values>,
    /// The game's own values, on the page while live.
    pub game: Option<&'a Readout>,
}

impl Draw<'_> {
    /// On now, or at rest kept on for the next run.
    pub fn on(&self, index: usize) -> bool {
        match self.live {
            true => self.sheet.is_live(index),
            false => {
                let kept = self.kept.and_then(|kept| kept.get(&self.sheet.cheats()[index].id));
                self.sheet.restores(index) && kept.is_some_and(|&value| value != 0.)
            }
        }
    }
}

pub(super) struct Access {
    waits: bool,
    unsupported: bool,
    pub control: bool,
    pub actions: bool,
}

pub(super) fn access(sheet: &Sheet, index: usize, running: bool) -> Access {
    let waits = sheet.waits(index);
    let unsupported = sheet.cheats()[index].kind == Kind::Unknown;
    let actions = running && !waits;
    Access { waits, unsupported, control: actions && !unsupported, actions }
}

/// A row's place: its index, the group level it is in, how many parents up it nests and its number.
pub(super) type At = (usize, usize, usize, usize);

impl CheatList {
    /// `cap`: its caps are the tours' `CAP`.
    pub(super) fn cheat_row(&self, draw: &Draw, (index, level, depth, number): At, cap: bool, cx: &Context<Self>) -> Stateful<Div> {
        let tk = tokens(cx);
        let (sheet, printed) = (draw.sheet, draw.printed);
        let row = &printed.rows[index];
        let live = draw.live && sheet.is_live(index);
        let Access { waits, unsupported, control: settable, actions } = access(sheet, index, draw.live);
        let name_color = match (live, settable) {
            (true, _) => tk.color.text_1,
            (false, true) => tk.color.text_2,
            (false, false) => tk.color.text_3,
        };
        // The page shows them, whatever the dock's choices.
        let numbers = self.docked.is_none_or(|docked| docked.numbers);
        let dot = div().size(px(7.)).flex_none().border_1().map(|dot| match live {
            true => dot.bg(tk.color.accent.base).border_color(tk.color.accent.base),
            false => dot.border_color(tk.color.stroke_2),
        });
        // This run's last refusal of it or of an action on its row, until a write of it is taken.
        let runs = self.runs.read(cx);
        let refusal = |index| runs.refusal(&printed.game, index);
        let refused = draw.live.then(|| refusal(index).or_else(|| sheet.actions(index).find_map(refusal))).flatten();
        // A refusal says why even once its parent is off again; what cannot be set never waits.
        let hint = match (refused, &row.unsupported, waits, &row.parent) {
            (Some(failure), ..) => Some((Icon::Warn, why(cx, failure), true)),
            (_, Some(what), ..) => Some((Icon::Info, what.clone(), false)),
            (_, _, true, Some(parent)) => Some((Icon::Lock, tf(cx, key::CHEATS_WAITS, &[("name", Arg::Str(parent))]), false)),
            _ => None,
        };
        // After the hint, not by the name: a wrapped name keeps it in place.
        let badge = match (refused, unsupported) {
            (Some(_), _) => Some(badge(t(cx, key::CHEATS_NOT_APPLIED), Role::Warning)),
            (None, true) => Some(badge(t(cx, key::CHEATS_UNSUPPORTED), Role::Neutral).outline(None)),
            (None, false) => None,
        };
        let actions = self.actions(draw, index, actions, cx);
        // GPUI repaints a hover style on its own only for an element with an id.
        h_flex()
            .id(("cheat", index))
            .min_h(px(44.))
            .flex_none()
            .py(px(6.))
            .pl(px(16.) + indent(level, cx))
            .pr(px(16.))
            .gap(tk.u(3.))
            .map(|row| match live {
                true => row.bg(tk.color.accent.soft),
                false => row.hover(move |style| style.bg(tk.color.hover)),
            })
            .when(depth > 0, |row| row.child(h_flex().self_stretch().flex_none().children(guides(depth, cx))))
            .map(|row| match numbers {
                true => row.child(h_flex().w(px(48.)).flex_none().gap(tk.u(2.)).child(dot).child(
                    text(Text::Meta, format!("{number:02}"), cx).text_color(if live { tk.color.accent.ink } else { tk.color.text_4 }),
                )),
                false => row.child(dot),
            })
            .child(
                // Shrinks with the caps, in proportion to their widths.
                div()
                    .flex_auto()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(self.name_line(draw, index, name_color, cx))
                    .when(hint.is_some() || badge.is_some(), |column| {
                        let hint = hint.map(|(glyph, said, warns)| {
                            let color = if warns { tk.color.warning.ink } else { tk.color.text_3 };
                            let glyph_color = if warns { color } else { tk.color.text_4 };
                            h_flex()
                                .gap(tk.u(1.5))
                                .child(icon(glyph.path(), 12., glyph_color))
                                .child(text(Text::Meta, said, cx).text_color(color))
                        });
                        column.child(h_flex().flex_wrap().gap(tk.u(2.5)).children(hint).children(badge))
                    })
                    .when(!actions.is_empty(), |column| column.child(h_flex().flex_wrap().gap(px(6.)).pt(px(6.)).children(actions))),
            )
            .when(draw.caps, |cheat| {
                // A stepped cheat's keys are behind a button: its value keys leave no room in the row.
                let caps = match takes_value_keys(sheet.cheats()[index].kind) {
                    true => self.keys_button(draw, index, cx),
                    false => caps(&self.hotkeys, sheet, index, &row.keys, cx).into_any_element(),
                };
                cheat.child(match cap {
                    true => anchor(anchor::CAP, caps).into_any_element(),
                    false => caps,
                })
            })
            .child(
                h_flex()
                    .min_w(px(column(printed, tk)))
                    .flex_none()
                    .justify_end()
                    .gap(tk.u(2.))
                    .when(!unsupported, |column| column.child(self.control(draw, index, settable, cx))),
            )
    }

    fn toggle_pin(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(game) = self.selected(cx) else { return };
        self.trainers.update(cx, |trainers, cx| trainers.toggle_pin(&game, index, cx));
    }

    /// The name, its notes and its pin, if it takes one (`Sheet::pinnable`).
    fn name_line(&self, draw: &Draw, index: usize, color: Hsla, cx: &Context<Self>) -> Div {
        let tk = tokens(cx);
        let row = &draw.printed.rows[index];
        let pinned = draw.sheet.pinned.contains(&index);
        let pin_label = t(cx, if pinned { key::CHEATS_UNPIN } else { key::CHEATS_PIN });
        let pin_color = if pinned { tk.color.accent.ink } else { tk.color.text_4 };
        h_flex()
            .min_w_0()
            .gap(tk.u(2.))
            .child(div().min_w_0().child(text(Text::Name, row.name.clone(), cx).text_color(color)))
            .when_some(row.tip.clone(), |name, said| {
                name.child(div().id(("info", index)).flex_none().child(icon(Icon::Info.path(), 13., tk.color.warning.ink)).tip(tip(said)))
            })
            .when(draw.sheet.pinnable(index), |name| {
                name.child(
                    icon_button(("pin", index), pin_label, icon(Icon::Pin.path(), 12., pin_color), 22., cx)
                        .flex_none()
                        .on_press(cx.listener(move |list, _, _, cx| list.toggle_pin(index, cx))),
                )
            })
    }

    /// A value's actions on its body line: a freeze is a toggle, a set or step a button, each ended by its key's cap.
    fn actions(&self, draw: &Draw, value: usize, settable: bool, cx: &Context<Self>) -> Vec<AnyElement> {
        let (sheet, printed) = (draw.sheet, draw.printed);
        sheet
            .actions(value)
            .map(|index| {
                let row = &printed.rows[index];
                let label: SharedString = row.label.clone().unwrap_or_else(|| row.name.clone());
                let game = printed.game.clone();
                let (face, (variant, role)) = match sheet.cheats()[index].kind {
                    Kind::Toggle => {
                        let on = draw.on(index);
                        let face = toggle(("action", index), label, on, SIZE, cx)
                            .on_press_unless(!settable, cx.listener(move |list, _, _, cx| list.flip(&game, index, cx)));
                        (face, toggle_look(on))
                    }
                    _ => {
                        let role = if self.is_flashed(index) { Role::Accent } else { Role::Neutral };
                        let face = button(("action", index), label, Variant::Outline, role, SIZE, cx).on_press_unless(
                            !settable,
                            cx.listener(move |list, _, _, cx| list.runs.update(cx, |runs, cx| runs.press(index, cx))),
                        );
                        (face, (Variant::Outline, role))
                    }
                };
                let Some(keys) = row.keys.first().filter(|_| draw.caps) else { return face.into_any_element() };
                let hold = |cap| capped_with(face, cap, variant, role, SIZE, cx).into_any_element();
                slot(&self.hotkeys, sheet, (index, 0), keys, hold, cx).into_any_element()
            })
            .collect()
    }
}
