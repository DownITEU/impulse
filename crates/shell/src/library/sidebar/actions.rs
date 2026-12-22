//! A game row's right-click menu: what the page offers for the game a right press was on, and the trainer filter for one
//! without a trainer. A press off the rows opens the `⋮` menu there.

use std::rc::Rc;

use client::library::GameId;
use gpui_kit::{App, Context, Div, MouseDownEvent, Stateful, Window};
use tweak_ui::widgets::{ContextMenu, Item};

use super::Sidebar;
use crate::ui::{key, text::t};

type Menu = Box<dyn Fn(&GameId, &App) -> Vec<Item>>;
pub type Favorite = Rc<dyn Fn(&GameId, &mut App)>;

pub struct Actions {
    pub menu: Menu,
    pub favorite: Favorite,
}

/// What a right press was on.
enum Pressed {
    /// A game, and whether to offer the trainer filter.
    Game(GameId, bool),
    /// Off the rows: the list itself, as its `⋮`.
    List,
}

pub(super) struct RowMenu {
    actions: Actions,
    pressed: Option<Pressed>,
    open: bool,
}

impl RowMenu {
    pub(super) fn new(actions: Actions) -> Self {
        Self { actions, pressed: None, open: false }
    }

    pub(super) fn targets(&self, game: &GameId) -> bool {
        self.open && matches!(&self.pressed, Some(Pressed::Game(id, _)) if id == game)
    }

    pub(super) fn favorite(&self) -> Favorite {
        self.actions.favorite.clone()
    }

    pub(super) fn close(&mut self) {
        (self.pressed, self.open) = (None, false);
    }
}

impl Sidebar {
    /// A row's right press, before the menu's own: the game it opens for.
    pub(super) fn on_right(
        game: &GameId,
        untrained: bool,
        cx: &Context<Self>,
    ) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
        let game = game.clone();
        cx.listener(move |sidebar, _, _, _| sidebar.row_menu.pressed = Some(Pressed::Game(game.clone(), untrained)))
    }

    /// A right press after a row's had its turn: off the rows.
    pub(super) fn on_right_off(cx: &Context<Self>) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
        cx.listener(|sidebar, _, _, _| _ = sidebar.row_menu.pressed.get_or_insert(Pressed::List))
    }

    fn pressed_items(&self, cx: &App) -> Vec<Item> {
        let menu = &self.row_menu;
        match &menu.pressed {
            Some(Pressed::Game(game, untrained)) => {
                let mut items = (menu.actions.menu)(game, cx);
                items.extend(untrained.then(|| self.trainer_filter(cx).rule()));
                items
            }
            Some(Pressed::List) => self.list_items(cx),
            None => Vec::new(),
        }
    }

    /// `area` with the menu of what a right press was on.
    pub(super) fn with_actions(&self, area: Stateful<Div>, cx: &Context<Self>) -> ContextMenu {
        let menu = &self.row_menu;
        let offered = cx.entity();
        let view = cx.weak_entity();
        ContextMenu::new(t(cx, key::LIBRARY_ACTIONS), area, move |cx: &App| offered.read(cx).pressed_items(cx)).open(
            menu.open,
            move |open, _, cx| {
                _ = view.update(cx, |sidebar, cx| {
                    let menu = &mut sidebar.row_menu;
                    match open && menu.pressed.is_some() {
                        true => menu.open = true,
                        false => menu.close(),
                    }
                    cx.notify();
                });
            },
        )
    }
}
