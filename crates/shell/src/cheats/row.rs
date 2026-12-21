//! A primary mod and its hosted actions share one row and one hotkeys trigger.

use client::{
    profile::{ModLayout, Values},
    trainer::Sheet,
};
use gpui_kit::{
    Context, Div, Hsla, IntoElement, SharedString, Stateful, Toggled,
    component::{h_flex, v_flex},
    div,
    prelude::*,
    px,
};
use i18n::Arg;
use tweak_ui::{
    Role, Text, tokens,
    widgets::{Press, Rows, Size, Variant, WithTip, anchor, badge, button, clipped, icon, icon_button, indent, pressable, text, tip},
};

use super::{CheatList, Printed, controls::column, printed::Bindings, view::View};
use crate::{
    run::Readout,
    ui::{
        anchor,
        assets::Icon,
        key,
        text::{t, tf, why},
    },
};

pub(super) struct Draw<'a> {
    pub sheet: &'a Sheet,
    pub printed: &'a Printed,
    pub live: bool,
    pub caps: bool,
    pub first_cap: bool,
    pub kept: Option<&'a Values>,
    pub game: Option<&'a Readout>,
    pub view: View,
    pub trail: Option<SharedString>,
}

impl Draw<'_> {
    pub fn list(&self) -> bool {
        self.view.layout == ModLayout::List
    }
    pub fn size(&self) -> Size {
        self.view.size()
    }

    pub fn on(&self, index: usize) -> bool {
        if self.live {
            return self.sheet.current(index, self.game.and_then(|game| game.value(index))) != 0.;
        }
        let kept = self.kept.and_then(|kept| kept.get(&self.sheet.cheats()[index].id));
        self.sheet.restores(index) && kept.is_some_and(|&value| value != 0.)
    }
}

const GROUP: &str = "mod-row";

impl CheatList {
    pub(super) fn cheat_row(
        &self,
        draw: &Draw,
        index: usize,
        level: usize,
        number: Option<SharedString>,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let tk = tokens(cx);
        let (sheet, printed, view) = (draw.sheet, draw.printed, draw.view);
        let row = &printed.rows[index];
        let live = draw.live && sheet.lit(index);
        let unsupported = sheet.unsupported(index);
        let blocked = unsupported || sheet.waits(index);
        let settable = draw.live && !blocked;
        let ink = if live || sheet.branch(index).is_some() && !blocked {
            tk.color.text_1
        } else if blocked {
            tk.color.text_3
        } else {
            tk.color.text_2
        };
        let selected = self.selected_row() == Some(index);
        let runs = self.runs.read(cx);
        let refused =
            draw.live.then(|| std::iter::once(index).chain(sheet.actions(index)).find_map(|i| runs.refusal(&printed.game, i))).flatten();
        let mut name = v_flex().flex_1().min_w_0().child(self.name_line(draw, index, ink, refused.map(|failure| why(cx, failure)), cx));
        if let Some(trail) = &draw.trail
            && view.narrow_depth.is_some()
        {
            name = name.child(clipped(("trail", index), Text::Hint, trail.clone()).min_w_0().text_color(tk.color.text_3));
        }
        let buttons = sheet.actions(index).filter(|&at| Some(at) != row.freeze).map(|at| {
            let label = printed.rows[at].action_label();
            let role = if self.is_flashed(at) { Role::Accent } else { Role::Neutral };
            button(("action", at), label, Variant::Outline, role, Size::Sm, cx).on_press_unless(
                !draw.live || sheet.waits(at),
                cx.listener(move |list, _, _, cx| {
                    list.runs.update(cx, |runs, cx| runs.press(at, cx));
                }),
            )
        });
        if !unsupported && sheet.actions(index).any(|at| Some(at) != row.freeze) {
            name = name.child(h_flex().flex_wrap().gap(tk.u(1.)).children(buttons));
        }
        let report = self.report(draw, index, cx);
        let depth = if draw.trail.is_some() { 0 } else { view.indent(level + usize::from(!draw.list())) };
        let face = h_flex()
            .id(("cheat", index))
            .group(GROUP)
            .relative()
            .flex_none()
            .min_h(px(view.pitch(cx)))
            .px(px(view.inset()))
            .map(|face| {
                if selected {
                    face.track_focus(&self.tree_focus).bg(tk.color.selected).when(!draw.list(), |face| {
                        face.child(div().absolute().left_0().top_0().bottom_0().w(px(2.)).bg(tk.color.accent.ink))
                    })
                } else if live {
                    face.bg(tk.color.accent.soft)
                } else {
                    face.when(draw.list(), |face| face.hover(move |s| s.bg(tk.color.hover)))
                }
            })
            .when(draw.list(), |face| {
                let square = div()
                    .size(px(7.))
                    .flex_none()
                    .border_1()
                    .border_color(tk.color.stroke_2)
                    .when(live, |mark| mark.bg(tk.color.accent.base).border_color(tk.color.accent.base));
                face.pl(px(view.inset()) + indent(depth, cx)).child(square.mr(tk.u(2.)))
            })
            .when_some(number, |face, number| {
                let ink = if live { tk.color.accent.ink } else { tk.color.text_3 };
                face.child(text(Text::Meta, number, cx).w(view.gutter(cx)).flex_none().text_color(ink))
            })
            .when(!draw.list(), |face| face.children(Rows::guides(depth, cx)));
        let mut body = h_flex().flex_1().min_w_0().gap(px(view.gap())).map(|body| {
            // A table keeps one line: its badge clips the name instead.
            if view.narrow_depth.is_some() && draw.list() { body.child(name.children(report)) } else { body.child(name).children(report) }
        });
        if draw.caps && row.bindings != Bindings::None {
            let trigger = self.keys_button(draw, index, cx);
            let trigger = if draw.first_cap { anchor(anchor::CAP, trigger).into_any_element() } else { trigger };
            body = body.child(h_flex().min_w_0().max_w(px(view.key_width())).justify_end().child(trigger));
        }
        let value = h_flex().min_w(px(column(printed, tk, draw.size()))).flex_none().justify_end();
        face.child(body.child(if unsupported {
            value.child(badge(t(cx, key::CHEATS_UNSUPPORTED), Role::Neutral).small().outline(None))
        } else {
            value.child(self.control(draw, index, settable, cx))
        }))
    }

    fn toggle_pin(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(game) = self.selected(cx) else { return };
        self.trainers.update(cx, |trainers, cx| trainers.toggle_pin(&game, index, cx));
    }

    /// `refused`: why its last write was not applied, said in its badge's tip.
    fn name_line(&self, draw: &Draw, index: usize, color: Hsla, refused: Option<SharedString>, cx: &Context<Self>) -> Div {
        let tk = tokens(cx);
        let (row, sheet) = (&draw.printed.rows[index], draw.sheet);
        let mut line = h_flex().relative().min_w_0().gap(tk.u(1.));
        let step = indent(1, cx);
        let mut after = None;
        if draw.trail.is_some() {
            let label = t(cx, key::CHEATS_REVEAL);
            line = line.child(
                icon_button(("reveal", index), label.clone(), icon(Icon::ChevronRight.path(), 14., tk.color.text_3), 20., cx)
                    .on_press(cx.listener(move |list, _, window, cx| list.show_row(index, window, cx)))
                    .tip(tip(label)),
            );
        } else if let Some(id) = sheet.branch(index) {
            let glyph = if sheet.folded.contains(id) { Icon::ChevronRight } else { Icon::ChevronDown };
            let branch = icon_button(("branch", index), row.name.clone(), icon(glyph.path(), 14., tk.color.text_2), step.into(), cx)
                .aria_expanded(!sheet.folded.contains(id))
                .on_press(cx.listener(move |list, _, window, cx| list.pick_row(index, window, cx)));
            if draw.list() {
                after = Some(branch);
            } else {
                line = line.child(branch);
            }
        } else if draw.printed.nested && !draw.list() {
            line = line.child(div().w(step).flex_none());
        }
        let title = clipped(("name", index), Text::Name, row.name.clone()).min_w_0().text_color(color);
        let name = pressable(("pick", index), row.name.clone(), Variant::Ghost, Role::Neutral, Size::Sm, cx)
            .px_0()
            .min_w_0()
            .flex_initial()
            .justify_start()
            .no_hover()
            .child(title)
            .on_press(cx.listener(move |list, _, window, cx| list.pick_row(index, window, cx)));
        line = line.child(name).children(after);
        // Beside the name and never shrunk, so the name is cut before it.
        let note = if refused.is_some() { tk.color.warning.ink } else { tk.color.text_3 };
        if let Some(why) = refused {
            let badge = badge(t(cx, key::CHEATS_NOT_APPLIED), Role::Warning).small();
            line = line.child(div().id(("refused", index)).flex_none().child(badge).tip(tip(why)));
        }
        if !sheet.unsupported(index)
            && sheet.waits(index)
            && let Some(parent) = sheet.parent(index)
        {
            let said = tf(cx, key::CHEATS_WAITS, &[("name", Arg::Str(&draw.printed.rows[parent].name))]);
            line = line.child(
                icon_button(("lock", index), said.clone(), icon(Icon::Lock.path(), 13., tk.color.text_3), 18., cx)
                    .on_press(cx.listener(move |list, _, window, cx| list.show_row(parent, window, cx)))
                    .tip(tip(said)),
            );
        }
        for (id, said, ink) in [("note", &row.tip, note), ("reason", &row.unsupported, tk.color.warning.ink)] {
            if let Some(said) = said {
                line = line.child(div().id((id, index)).flex_none().child(icon(Icon::Info.path(), 13., ink)).tip(tip(said.clone())));
            }
        }
        if let Some(trail) = &draw.trail
            && draw.view.narrow_depth.is_none()
        {
            line = line.child(clipped(("trail", index), Text::Hint, trail.clone()).min_w_0().text_color(tk.color.text_3));
        }
        line = line.child(div().flex_1());
        if sheet.pinnable(index) {
            line = line.child(self.pin(sheet, index, cx));
        }
        if let Some(at) = row.freeze {
            line = h_flex().min_w_0().gap(tk.u(1.)).child(line.flex_1()).child(self.freeze(draw, at, cx));
        }
        line
    }

    /// Pins the row, or takes the pin back; shown on hover or focus until pinned.
    fn pin(&self, sheet: &Sheet, index: usize, cx: &Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let pinned = sheet.pinned.contains(&index);
        let label = t(cx, if pinned { key::CHEATS_UNPIN } else { key::CHEATS_PIN });
        let ink = if pinned { tk.color.accent.ink } else { tk.color.text_3 };
        icon_button(("pin", index), label.clone(), icon(Icon::Pin.path(), 13., ink), 22., cx)
            .when(!pinned, |pin| {
                pin.absolute().right_0().opacity(0.).group_hover(GROUP, |s| s.relative().opacity(1.)).focus(|s| s.relative().opacity(1.))
            })
            .on_press(cx.listener(move |list, _, _, cx| list.toggle_pin(index, cx)))
            .tip(tip(label))
    }

    /// The freeze of a value, cheat `at`: a toggle drawn as a snowflake at the end of the value's line.
    fn freeze(&self, draw: &Draw, at: usize, cx: &Context<Self>) -> impl IntoElement {
        let tk = tokens(cx);
        let active = draw.on(at);
        let label = draw.printed.rows[at].action_label();
        let game = draw.printed.game.clone();
        let (variant, ink) = if active { (Variant::Soft, tk.color.info.ink) } else { (Variant::Ghost, tk.color.text_2) };
        pressable(("freeze", at), label.clone(), variant, Role::Info, Size::Sm, cx)
            .px_0()
            .w(px(tk.character.controls[Size::Sm as usize].height))
            .aria_toggled(if active { Toggled::True } else { Toggled::False })
            .child(icon(Icon::Snowflake.path(), 15., ink))
            .on_press_unless(!draw.live || draw.sheet.waits(at), cx.listener(move |list, _, _, cx| list.flip(&game, at, cx)))
            .tip(tip(label))
    }
}
