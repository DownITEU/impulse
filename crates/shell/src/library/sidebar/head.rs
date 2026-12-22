//! The list's head: how many games it lists, the `⋮` menu of how it lists them (a right press off the rows opens it
//! too), the filter.

use std::rc::Rc;

use gpui_kit::{
    App, Context, Div, IntoElement, MouseButton, Window,
    base::Align,
    component::{h_flex, v_flex},
    prelude::*,
    px,
};
use i18n::Arg;
use tweak_ui::{
    Role, Text, tokens,
    widgets::{Dropdown, Item, MenuEvent, Press, Size, Variant, WithTip, button, clipped, icon, icon_button, text, text_field, tip},
};

use super::{HIDDEN, Sidebar};
use crate::{
    settings::{Badges, Sort},
    ui::{
        Run,
        assets::Icon,
        input::{clear_filter, slash},
        key,
        menu::list_options,
        text::{t, tf},
    },
};

/// The menu's least width.
const MENU: f32 = 220.;

impl Sidebar {
    pub(super) fn head(&self, shown: usize, total: usize, cx: &mut Context<Self>) -> Div {
        let tk = tokens(cx);
        let count = if shown < total {
            tf(cx, key::LIBRARY_FILTERED, &[("shown", Arg::Num(shown as f64)), ("total", Arg::Num(total as f64))])
        } else {
            total.to_string().into()
        };
        let title = h_flex()
            .min_w_0()
            .gap(tk.u(1.75))
            .child(text(Text::Meta, t(cx, key::LIBRARY_GAMES), cx).text_color(tk.color.text_3))
            .child(text(Text::Meta, "/", cx).text_color(tk.color.text_4))
            .child(clipped("library-count", Text::Meta, count).min_w_0().text_color(tk.color.text_2));
        let bar = h_flex().h(px(44.)).pl(tk.u(4.)).pr(tk.u(2.5)).justify_between().border_b_1().border_color(tk.color.stroke_1);
        let bar = bar.on_mouse_down(MouseButton::Right, Self::on_right_off(cx));
        let filter = text_field(&self.filter, t(cx, key::LIBRARY_FILTER)).mx(tk.u(3.)).mt(tk.u(2.5)).mb(tk.u(1.5)).leading(slash(cx));
        let filter = filter.when(!self.query.is_empty(), |field| field.trailing(clear_filter("clear-games", &self.filter, cx)));
        v_flex().flex_none().child(bar.child(title).child(self.menu(cx))).child(filter)
    }

    pub(super) fn no_matches(&self, rail: bool, filtered: bool, cx: &Context<Self>) -> Div {
        let tk = tokens(cx);
        let message = if filtered { key::LIBRARY_NO_TRAINERS } else { key::LIBRARY_NO_MATCH };
        let panel = v_flex().items_start().gap(tk.u(2.)).py(tk.u(2.5));
        let name = t(cx, key::LIBRARY_SHOW_ALL);
        let show = cx.listener(|sidebar, _, _, cx| {
            sidebar.settings.update(cx, |settings, cx| settings.edit(|prefs| prefs.with_trainer_only = false, cx))
        });
        if rail {
            return panel.child(
                icon_button("all-games", name.clone(), icon(Icon::Filter.path(), 15., tk.color.accent.ink), 28., cx)
                    .on_press(show)
                    .tip(tip(name)),
            );
        }
        panel
            .px(tk.u(4.))
            .child(text(Text::Meta, t(cx, message), cx).text_color(tk.color.text_3))
            .when(filtered, |panel| panel.child(button("all-games", name, Variant::Outline, Role::Neutral, Size::Sm, cx).on_press(show)))
    }

    /// `Badges ▸` while two or more engines are on, `Sort ▸`, the trainer filter, and the hidden games' switch while
    /// there are any.
    fn menu(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let listing = self.listing;
        let badges = self.library.read(cx).engines(cx).enabled().nth(1).is_some().then_some(0);
        let sort = usize::from(badges.is_some());
        let mut options = Vec::from_iter(badges.map(|_| t(cx, key::BADGES)));
        options.extend([t(cx, key::LIBRARY_SORT), t(cx, key::LIBRARY_TRAINER_ONLY)]);
        let hidden = Some(self.sections[HIDDEN].len()).filter(|&count| count > 0);
        options.extend(hidden.map(|_| t(cx, key::LIBRARY_SHOW_HIDDEN)));
        let (settings, view) = (self.settings.clone(), cx.weak_entity());
        let on_event = move |event, _: &mut Window, cx: &mut App| {
            view.update(cx, |view, cx| {
                (view.menu, view.menu_at) = (matches!(event, MenuEvent::Open(true)), None);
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
                        MenuEvent::Pick(at) if at == sort + 2 => prefs.show_hidden = !prefs.show_hidden,
                        _ => prefs.with_trainer_only = !prefs.with_trainer_only,
                    },
                    cx,
                )
            });
        };
        let label = t(cx, key::LIBRARY_MENU);
        let trigger = list_options("library-menu", &label, Icon::MoreVertical, listing.trainer_only, self.menu, cx);
        let menu = Dropdown::new(move |_| trigger, label.clone(), options, usize::MAX, on_event)
            .commands()
            .align(Align::End)
            .width(px(MENU))
            .open(self.menu)
            .at(self.menu_at)
            .icon(sort, "icons/sort-ascending.svg")
            .icon(sort + 1, Icon::Filter.path())
            .checked(sort + 1, listing.trainer_only)
            .when_some(hidden, |menu, count| {
                menu.icon(sort + 2, Icon::EyeOff.path()).checked(sort + 2, listing.show_hidden).meta(sort + 2, count.to_string())
            });
        let menu = branch(menu, sort, &Sort::CHOICES, listing.sort, cx);
        let menu = match badges {
            Some(at) => branch(menu.icon(at, "icons/gallery-vertical-end.svg"), at, &Badges::CHOICES, listing.badges, cx),
            None => menu,
        };
        menu.tip(tip(if listing.trainer_only { t(cx, key::LIBRARY_TRAINER_ONLY) } else { label }))
    }

    /// The trainer filter as a row's command, for a game without a trainer.
    pub(super) fn trainer_filter(&self, cx: &App) -> (Item, Run) {
        let item = Item::new(t(cx, key::LIBRARY_TRAINER_ONLY)).icon(Icon::Filter.path()).checked(self.listing.trainer_only);
        let settings = self.settings.clone();
        let flip: Run = Rc::new(move |_, cx| {
            settings.update(cx, |settings, cx| settings.edit(|prefs| prefs.with_trainer_only = !prefs.with_trainer_only, cx))
        });
        (item.rule(), flip)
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
