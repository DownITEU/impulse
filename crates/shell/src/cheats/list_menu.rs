//! The list's ⚙ menu: which categories show, numpad keys moved for a keyboard without one, the resets.

use client::{library::GameId, trainer::Sheet};
use gpui_kit::{App, Context, IntoElement, SharedString, Window, base::Align, px};
use tweak_ui::{
    tokens,
    widgets::{Dropdown, MenuEvent, WithTip, icon, icon_button, tip},
};

use super::{CheatList, Menu, Printed};
use crate::ui::{assets::Icon, dialog::ask, key, text::t};

/// The menu's least width.
const MENU: f32 = 260.;

/// What a row of the menu does.
enum Pick {
    /// Opens the sections beside it, by id: a pick there shows or hides one.
    Categories(Vec<String>),
    Numpad,
    ResetHotkeys,
    ResetFilters,
}

impl CheatList {
    pub(super) fn list_menu(&self, game: &GameId, sheet: &Sheet, printed: &Printed, cx: &Context<Self>) -> impl IntoElement + use<> {
        let tk = tokens(cx);
        let label = t(cx, key::CHEATS_MENU);
        let trigger = icon_button("list-menu", label.clone(), icon(Icon::Settings.path(), 15., tk.color.text_3), 28., cx);
        let open = self.menu == Some(Menu::List);
        let (hidden, hotkeys) = (&self.trainers.read(cx).trainer_profile(game).hidden, self.hotkeys.read(cx));
        // Rows are made only while it is open.
        let sections: Vec<_> = if open { sheet.sections().collect() } else { Vec::new() };
        let mut rows: Vec<(Pick, SharedString)> = Vec::new();
        let mut categories = None;
        if !sections.is_empty() {
            let (ids, items): (_, Vec<_>) = sections
                .iter()
                .map(|&(id, first, count)| {
                    let item = (printed.rows[first].section.clone(), !hidden.contains(id), Some(SharedString::from(count.to_string())));
                    (id.to_owned(), item)
                })
                .unzip();
            categories = Some((rows.len(), items));
            rows.push((Pick::Categories(ids), t(cx, key::CHEATS_MENU_CATEGORIES)));
        }
        let numpad = (open && hotkeys.adaptable(game, cx)).then_some(rows.len());
        if numpad.is_some() {
            rows.push((Pick::Numpad, t(cx, key::CHEATS_MENU_NUMPAD)));
        }
        let resets = rows.len();
        if open && hotkeys.chose(game, cx) {
            rows.push((Pick::ResetHotkeys, t(cx, key::CHEATS_MENU_RESET_HOTKEYS)));
        }
        if sections.iter().any(|(id, ..)| hidden.contains(*id)) {
            rows.push((Pick::ResetFilters, t(cx, key::CHEATS_MENU_RESET_FILTERS)));
        }
        let (picks, options): (Vec<_>, Vec<_>) = rows.into_iter().unzip();
        let mut menu = Dropdown::new(move |_| trigger, label.clone(), options, usize::MAX, on_pick(game, picks, cx))
            .commands()
            .align(Align::End)
            .width(px(MENU))
            .open(open)
            .footer(resets);
        if let Some((at, items)) = categories {
            menu = menu.branch_checked(at, items);
        }
        if let Some(at) = numpad {
            menu = menu.group(at, t(cx, key::CHEATS_MENU_KEYBOARD), None);
        }
        menu.tip(tip(label))
    }

    fn ask_reset_hotkeys(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(game) = self.game(cx) else { return };
        let (hotkeys, id) = (self.hotkeys.clone(), game.id.clone());
        let words = (key::CHEATS_MENU_RESET_HOTKEYS, key::CHEATS_RESET_HOTKEYS_ASK, key::CHEATS_RESET);
        ask(words, &game.name, move |window, cx| hotkeys.update(cx, |hotkeys, cx| hotkeys.reset_game(&id, window, cx)), window, cx);
    }
}

/// The menu's answers for `game`, the list's open game: the menu closes when another opens.
fn on_pick(game: &GameId, picks: Vec<Pick>, cx: &Context<CheatList>) -> impl Fn(MenuEvent, &mut Window, &mut App) + 'static {
    let (list, game) = (cx.weak_entity(), game.clone());
    move |event, window, cx| {
        list.update(cx, |list, cx| {
            // A press drawn before another game opened, or the menu closed, lands after it: it picks nothing.
            let stale = list.menu != Some(Menu::List) || list.selected(cx).as_ref() != Some(&game);
            match event {
                MenuEvent::Open(open) => list.menu = open.then_some(Menu::List),
                MenuEvent::Pick(_) | MenuEvent::PickIn(..) if stale => {}
                MenuEvent::Pick(at) => {
                    list.menu = None;
                    match picks.get(at) {
                        Some(Pick::Numpad) => list.hotkeys.update(cx, |hotkeys, cx| hotkeys.adapt_numpad(&game, window, cx)),
                        Some(Pick::ResetHotkeys) => list.ask_reset_hotkeys(window, cx),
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
        })
        .ok();
    }
}
