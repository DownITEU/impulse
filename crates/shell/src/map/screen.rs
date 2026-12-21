//! The map screen's choices for every map, kept in `map.json`: the layers, the sidebar, the lists' order.

use client::{
    map::screen::Screen,
    storage::{Paths, Stored},
};
use gpui_kit::{App, BorrowAppContext, Global};

pub struct MapScreen(Stored<Screen>);

impl Global for MapScreen {}

impl MapScreen {
    pub fn init(paths: &Paths, cx: &mut App) {
        cx.set_global(Self(Screen::open(paths)));
    }

    pub fn get(cx: &App) -> Screen {
        cx.try_global::<Self>().map_or_else(Screen::default, |screen| *screen.0)
    }

    /// Changes it, saves it and tells whoever observes it.
    pub fn edit(change: impl FnOnce(&mut Screen), cx: &mut App) {
        cx.update_global::<Self, _>(|screen, _| screen.0.edit(change));
    }
}
