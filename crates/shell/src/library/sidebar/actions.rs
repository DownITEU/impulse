//! A game row's right-click menu: what the page offers for the game a right press was on. A press off the rows opens
//! none.

use client::library::GameId;
use gpui_kit::{App, Context, Div, MouseDownEvent, Stateful, Window};
use tweak_ui::widgets::{ContextMenu, Item, context_menu};

use super::Sidebar;
use crate::{
    library::Run,
    ui::{key, text::t},
};

/// A row's menu as it opens, from its game: each row and what it does.
pub type Actions = Box<dyn Fn(&GameId, &App) -> Vec<(Item, Run)>>;

pub(super) struct RowMenu {
    actions: Actions,
    /// The game a right press was on.
    pressed: Option<GameId>,
    open: bool,
}

impl RowMenu {
    pub(super) fn new(actions: Actions) -> Self {
        Self { actions, pressed: None, open: false }
    }

    pub(super) fn close(&mut self) {
        (self.pressed, self.open) = (None, false);
    }
}

impl Sidebar {
    /// A row's right press, before the menu's own: the game it opens for.
    pub(super) fn on_right(game: &GameId, cx: &Context<Self>) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
        let game = game.clone();
        cx.listener(move |sidebar, _, _, _| sidebar.row_menu.pressed = Some(game.clone()))
    }

    /// `area` with the menu of the row a right press was on.
    pub(super) fn with_actions(&self, area: Stateful<Div>, cx: &Context<Self>) -> ContextMenu {
        let menu = &self.row_menu;
        let offer = match &menu.pressed {
            Some(game) if menu.open => (menu.actions)(game, cx),
            _ => Vec::new(),
        };
        let (items, runs): (Vec<Item>, Vec<Run>) = offer.into_iter().unzip();
        let pick = move |at: usize, window: &mut Window, cx: &mut App| runs[at](window, cx);
        let view = cx.weak_entity();
        context_menu(t(cx, key::LIBRARY_ACTIONS), area, items, pick).open(menu.open, move |open, _, cx| {
            _ = view.update(cx, |sidebar, cx| {
                let menu = &mut sidebar.row_menu;
                match open && menu.pressed.is_some() {
                    true => menu.open = true,
                    false => menu.close(),
                }
                cx.notify();
            });
        })
    }
}
