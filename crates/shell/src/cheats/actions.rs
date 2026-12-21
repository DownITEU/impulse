//! A value's actions stay on its line: a single one as its own button, more in one menu, as its hotkeys do.

use gpui_kit::{AnyElement, App, Context, IntoElement, SharedString, Window, base::Align, prelude::*, px};
use tweak_ui::{
    Role, Text, tokens,
    widgets::{Dropdown, MenuEvent, Press, Size, Variant, WithTip, clipped, icon, icon_button, pressable, tip},
};

use super::{CheatList, Menu, row::Draw};
use crate::ui::{assets::Icon, key, text::t};

/// A label wider than this is cut; its tip says it whole.
const LABEL: f32 = 96.;

impl CheatList {
    pub(super) fn actions_button(&self, draw: &Draw, index: usize, cx: &Context<Self>) -> Option<AnyElement> {
        let (sheet, printed) = (draw.sheet, draw.printed);
        let freeze = printed.rows[index].freeze;
        let actions: Vec<usize> = sheet.actions(index).filter(|&at| Some(at) != freeze).collect();
        let tk = tokens(cx);
        if let [at] = actions[..] {
            let label = printed.rows[at].action_label();
            let role = if self.is_flashed(at) { Role::Accent } else { Role::Neutral };
            let face = pressable(("action", at), label.clone(), Variant::Outline, role, Size::Sm, cx)
                .flex_none()
                .max_w(px(LABEL))
                .px(tk.u(1.5))
                .child(clipped(("action-label", at), Text::Label, label.clone()).min_w_0())
                .on_press_unless(!draw.live || sheet.waits(at), self.action(cx, move |list, _, _, cx| list.run_action(at, cx)));
            return Some(face.tip(tip(label)).into_any_element());
        }
        if actions.is_empty() {
            return None;
        }
        let label = t(cx, key::CHEATS_ACTIONS);
        let open = self.menu == Some(Menu::Actions(index));
        let lit = open || actions.iter().any(|&at| self.is_flashed(at));
        let ink = if lit { tk.color.accent.ink } else { tk.color.text_3 };
        let actions: Vec<usize> = actions.into_iter().filter(|&at| !sheet.waits(at)).collect();
        let face = icon_button(("actions", index), label.clone(), icon(Icon::Zap.path(), 14., ink), 24., cx);
        let idle = actions.is_empty();
        let captions: Vec<SharedString> = actions.iter().map(|&at| printed.rows[at].action_label()).collect();
        let owner = self.owner(cx);
        let on_event = move |event, _: &mut Window, cx: &mut App| {
            owner.update(cx, |list, cx| {
                match event {
                    MenuEvent::Open(open) => list.menu = open.then_some(Menu::Actions(index)),
                    MenuEvent::Pick(at) if list.menu == Some(Menu::Actions(index)) => {
                        list.menu = None;
                        if let Some(&at) = actions.get(at) {
                            list.run_action(at, cx);
                        }
                    }
                    _ => return,
                }
                cx.notify();
            });
        };
        let menu = Dropdown::new(move |_| face, label.clone(), captions, usize::MAX, on_event)
            .commands()
            .align(Align::End)
            .width(px(200.))
            .open(open)
            .disabled(!draw.live || idle);
        Some(menu.tip(tip(label)).into_any_element())
    }

    fn run_action(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(id) = self.attempt(cx) else { return };
        self.runs.update(cx, |runs, cx| runs.press(id, at, cx));
    }
}
