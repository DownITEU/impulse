//! List settings: categories, display, keyboard and resets.

use client::{library::GameId, profile::ModLayout, trainer::Sheet};
use gpui_kit::{App, Context, IntoElement, SharedString, Window, base::Align, prelude::*, px};
use i18n::Arg;
use tweak_ui::{
    Role,
    widgets::{Dropdown, MenuEvent, WithTip, badge, tip},
};

use super::{CheatList, Menu, Printed};
use crate::ui::{
    assets::Icon,
    dialog::ask,
    key,
    menu::list_options,
    text::{t, tf},
};

/// The menu's least width.
const MENU: f32 = 260.;

/// What a row of the menu does.
enum Pick {
    /// Opens the sections beside it, by id: a pick there shows or hides one.
    Categories(Vec<String>),
    Layout(ModLayout),
    Numpad,
    ResetHotkeys,
    UnsetHotkeys,
    ResetFilters,
}

impl CheatList {
    pub(super) fn list_menu(
        &self,
        game: &GameId,
        sheet: &Sheet,
        printed: &Printed,
        listing: &client::trainer::Listing,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let profile = self.trainers.read(cx).trainer_profile(game);
        let (hidden_count, hotkeys) = (listing.hidden, self.hotkeys.read(cx));
        let clashes = hotkeys.clash_count(&sheet.trainer);
        let label = match (clashes, hidden_count) {
            (0, 0) => t(cx, key::CHEATS_MENU),
            (0, n) => tf(cx, key::CHEATS_HIDDEN, &[("count", Arg::Num(n as f64))]),
            (n, _) => tf(cx, key::CHEATS_CLASHES, &[("count", Arg::Num(n as f64))]),
        };
        let open = self.menu == Some(Menu::List);
        // The clashes' count takes the corner the filter's dot would.
        let trigger =
            list_options("list-menu", &label, Icon::Settings, hidden_count > 0 && clashes == 0, open, cx).when(clashes > 0, |trigger| {
                let count = badge(clashes.to_string(), Role::Warning).small().absolute().top(px(-4.)).right(px(-4.));
                trigger.relative().child(count)
            });
        // Rows are made only while it is open.
        let mut rows = Vec::new();
        let mut items = Vec::new();
        if open {
            let mut ids = Vec::new();
            for (id, first, count) in sheet.sections() {
                ids.push(id.to_owned());
                items.push((
                    printed.rows[first].section.clone(),
                    !profile.hidden.contains(id),
                    Some(SharedString::from(count.to_string())),
                ));
            }
            if !ids.is_empty() {
                rows.push((Pick::Categories(ids), (key::CHEATS_MENU_CATEGORIES, Icon::Mods.path())));
            }
        }
        let display = rows.len();
        let layouts = [
            (ModLayout::Auto, key::CHEATS_AUTO, Icon::Auto),
            (ModLayout::List, key::CHEATS_LIST, Icon::Mods),
            (ModLayout::Table, key::CHEATS_GRID, Icon::Table),
        ];
        if open {
            rows.extend(layouts.map(|(layout, label, icon)| (Pick::Layout(layout), (label, icon.path()))));
        }
        let numpad = (open && hotkeys.adaptable(game, cx)).then_some(rows.len());
        if numpad.is_some() {
            rows.push((Pick::Numpad, (key::CHEATS_MENU_NUMPAD, Icon::Keyboard.path())));
        }
        let resets = rows.len();
        if open && hotkeys.chose(game, cx) {
            rows.push((Pick::ResetHotkeys, (key::CHEATS_MENU_RESET_HOTKEYS, "icons/undo-2.svg")));
        }
        if open && sheet.hotkeys.iter().flatten().any(Option::is_some) {
            rows.push((Pick::UnsetHotkeys, (key::CHEATS_MENU_UNSET_HOTKEYS, Icon::Close.path())));
        }
        if open && hidden_count > 0 {
            rows.push((Pick::ResetFilters, (key::CHEATS_MENU_RESET_FILTERS, Icon::Eye.path())));
        }
        let (picks, options): (Vec<_>, Vec<_>) = rows.into_iter().unzip();
        let captions = options.iter().map(|&(key, _)| t(cx, key));
        let mut menu = Dropdown::new(move |_| trigger, label.clone(), captions, usize::MAX, on_pick(game, self.owner(cx), picks))
            .commands()
            .align(Align::End)
            .width(px(MENU))
            .list_style(|list| list.max_h(px(400.)))
            .open(open)
            .footer(resets);
        for (at, (_, icon)) in options.into_iter().enumerate() {
            menu = menu.icon(at, icon);
        }
        if !items.is_empty() {
            let total = items.len();
            menu = menu.meta(0, format!("{} / {total}", total - hidden_count)).branch_checked(0, items);
        }
        if open {
            let auto = ModLayout::Auto.resolve(listing.total);
            menu = menu.group(display, t(cx, key::CHEATS_LAYOUT), None);
            for (at, (layout, label, _)) in layouts.into_iter().enumerate() {
                menu = menu.checked(display + at, profile.layout == layout);
                if layout == auto {
                    menu = menu.meta(display, t(cx, label));
                }
            }
        }
        if let Some(at) = numpad {
            menu = menu.group(at, t(cx, key::CHEATS_MENU_KEYBOARD), None);
        }
        menu.tip(tip(label))
    }

    /// Asks, then turns every key of the open game's trainer back to the trainer's own, or off (`unset`).
    fn ask_hotkeys(&self, unset: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(game) = self.game(cx) else { return };
        let (hotkeys, id) = (self.hotkeys.clone(), game.id.clone());
        let words = match unset {
            false => (key::CHEATS_MENU_RESET_HOTKEYS, key::CHEATS_RESET_HOTKEYS_ASK, key::CHEATS_RESET),
            true => (key::CHEATS_MENU_UNSET_HOTKEYS, key::CHEATS_UNSET_HOTKEYS_ASK, key::HOTKEYS_UNSET),
        };
        let owner = self.owner(cx);
        ask(
            words,
            &game.name,
            move |_, cx| {
                if owner.current(cx).is_some() {
                    hotkeys.update(cx, |hotkeys, cx| hotkeys.renew_game(&id, unset, cx));
                }
            },
            window,
            cx,
        );
    }
}

/// The menu's answers for `game`, the list's open game: the menu closes when another opens.
fn on_pick(game: &GameId, owner: super::owner::Owner, picks: Vec<Pick>) -> impl Fn(MenuEvent, &mut Window, &mut App) + 'static {
    let game = game.clone();
    move |event, window, cx| {
        owner.update(cx, |list, cx| {
            let stale = list.menu != Some(Menu::List);
            match event {
                MenuEvent::Open(open) => list.menu = open.then_some(Menu::List),
                MenuEvent::Pick(_) | MenuEvent::PickIn(..) if stale => {}
                MenuEvent::Pick(at) => {
                    list.menu = None;
                    match picks.get(at) {
                        Some(Pick::Layout(layout)) => list.trainers.update(cx, |trainers, cx| trainers.set_layout(&game, *layout, cx)),
                        Some(Pick::Numpad) => list.hotkeys.update(cx, |hotkeys, cx| hotkeys.adapt_numpad(&game, window, cx)),
                        Some(Pick::ResetHotkeys) => list.ask_hotkeys(false, window, cx),
                        Some(Pick::UnsetHotkeys) => list.ask_hotkeys(true, window, cx),
                        Some(Pick::ResetFilters) => list.trainers.update(cx, |trainers, cx| trainers.toggle_hidden(&game, None, cx)),
                        Some(Pick::Categories(_)) | None => {}
                    }
                }
                // A category's pick keeps the menu open: the user may hide several.
                MenuEvent::PickIn(row, item) => {
                    if let Some(Pick::Categories(ids)) = picks.get(row)
                        && let Some(section) = ids.get(item)
                    {
                        list.trainers.update(cx, |trainers, cx| trainers.toggle_hidden(&game, Some(section), cx));
                    }
                }
            }
            cx.notify();
        });
    }
}
