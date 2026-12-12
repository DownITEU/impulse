//! The list's head: how many games it lists, the `⋮` menu of how it lists them, the filter.

use gpui_kit::{
    App, Context, Div, IntoElement, Window,
    base::Align,
    component::{h_flex, v_flex},
    prelude::*,
    px,
};
use tweak_ui::{
    Text, tokens,
    widgets::{Dropdown, MenuEvent, WithTip, icon, icon_button, text, text_field, tip},
};

use super::Sidebar;
use crate::{
    settings::{Badges, Sort},
    ui::{assets::Icon, input::slash, key, text::t},
};

/// The menu's least width.
const MENU: f32 = 220.;

impl Sidebar {
    pub(super) fn head(&self, count: usize, cx: &mut Context<Self>) -> Div {
        let menu = self.menu(cx);
        let tk = tokens(cx);
        let title = h_flex()
            .gap(tk.u(1.75))
            .child(text(Text::Meta, t(cx, key::LIBRARY_GAMES), cx).text_color(tk.color.text_3))
            .child(text(Text::Meta, "/", cx).text_color(tk.color.text_4))
            .child(text(Text::Meta, count.to_string(), cx).text_color(tk.color.text_2));
        let bar = h_flex().h(px(44.)).pl(tk.u(4.)).pr(tk.u(2.5)).justify_between().border_b_1().border_color(tk.color.stroke_1);
        v_flex()
            .flex_none()
            .child(bar.child(title).child(menu))
            .child(text_field(&self.filter, t(cx, key::LIBRARY_FILTER)).mx(tk.u(3.)).mt(tk.u(2.5)).mb(tk.u(1.5)).leading(slash(cx)))
    }

    /// `Badges ▸` while two or more engines are on, `Sort ▸`, and the trainer filter.
    fn menu(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let listing = self.listing;
        let badges = self.library.read(cx).engines(cx).enabled().nth(1).is_some().then_some(0);
        let sort = usize::from(badges.is_some());
        let mut options = Vec::from_iter(badges.map(|_| t(cx, key::BADGES)));
        options.extend([t(cx, key::LIBRARY_SORT), t(cx, key::LIBRARY_TRAINER_ONLY)]);
        let (settings, view) = (self.settings.clone(), cx.weak_entity());
        let on_event = move |event, _: &mut Window, cx: &mut App| {
            view.update(cx, |view, cx| {
                view.menu = matches!(event, MenuEvent::Open(true));
                cx.notify();
            })
            .ok();
            if let MenuEvent::Open(_) = event {
                return;
            }
            settings.update(cx, |settings, cx| {
                settings.edit(
                    |prefs| match event {
                        MenuEvent::PickIn(row, at) if Some(row) == badges => prefs.badges = Badges::CHOICES[at].1,
                        MenuEvent::PickIn(_, at) => prefs.sort = Sort::CHOICES[at].1,
                        _ => prefs.with_trainer_only = !prefs.with_trainer_only,
                    },
                    cx,
                )
            });
        };
        let tk = tokens(cx);
        let label = t(cx, key::LIBRARY_MENU);
        let trigger = icon_button("library-menu", label.clone(), icon(Icon::MoreVertical.path(), 15., tk.color.text_3), 28., cx);
        let menu = Dropdown::new(move |_| trigger, label.clone(), options, usize::MAX, on_event)
            .commands()
            .align(Align::End)
            .width(px(MENU))
            .open(self.menu)
            .checked(sort + 1, listing.trainer_only);
        let menu = branch(menu, sort, &Sort::CHOICES, listing.sort, cx);
        let menu = match badges {
            Some(at) => branch(menu, at, &Badges::CHOICES, listing.badges, cx),
            None => menu,
        };
        menu.tip(tip(label))
    }
}

/// Option `at` opens `choices`, `current` marked and named at the option's end.
fn branch<T: PartialEq>(menu: Dropdown, at: usize, choices: &[(i18n::Key, T)], current: T, cx: &App) -> Dropdown {
    let here = choices.iter().position(|(_, choice)| *choice == current);
    let menu = menu.branch(at, choices.iter().map(|&(label, _)| t(cx, label)), here);
    match here {
        Some(here) => menu.meta(at, t(cx, choices[here].0)),
        None => menu,
    }
}
