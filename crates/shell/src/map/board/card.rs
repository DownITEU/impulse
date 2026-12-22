//! The place whose card is open: a pin of the map's or one of the user's.

use std::rc::Rc;

use client::map::state::UserPin;
use gpui_kit::Context;

use super::{Board, BoardEvent, Pinned, Place, plane};
use crate::Load;

impl Board {
    /// The map's pin whose card is open.
    pub fn selected(&self) -> Option<usize> {
        match self.card.as_ref()? {
            Place::Map(index) => Some(*index),
            Place::Mine(_) => None,
        }
    }

    /// The user's pin whose card is open; its record: `open_mark`.
    pub fn selected_mark(&self) -> Option<&Rc<str>> {
        match self.card.as_ref()? {
            Place::Map(_) => None,
            Place::Mine(id) => Some(id),
        }
    }

    pub fn open_mark(&self) -> Option<&UserPin> {
        self.saved.pin(self.selected_mark()?)
    }

    /// Opens a pin's card; `bring` also shows the pin up close.
    pub fn select(&mut self, pin: usize, bring: bool, cx: &mut Context<Self>) {
        let Load::Ready(map) = &self.map else { return };
        if bring {
            cx.emit(BoardEvent::Bring { to: map.pins[pin].at, close: true });
        }
        self.set_card(Some(Place::Map(pin)), cx);
    }

    /// A pin a description links to.
    pub fn select_id(&mut self, id: &str, cx: &mut Context<Self>) {
        let Load::Ready(map) = &self.map else { return };
        if let Some(index) = Pinned::source_index(map, id) {
            self.select(index, true, cx);
        }
    }

    /// Opens a mark's card; `bring` also centers the view on it.
    pub fn select_mark(&mut self, id: Rc<str>, bring: bool, cx: &mut Context<Self>) {
        let Some(mark) = self.saved.pin(&id) else { return };
        if bring {
            cx.emit(BoardEvent::Bring { to: plane(mark.at), close: false });
        }
        self.set_card(Some(Place::Mine(id)), cx);
    }

    /// Closes the open card; false when none was open.
    pub fn deselect(&mut self, cx: &mut Context<Self>) -> bool {
        let open = self.card.is_some();
        if open {
            self.set_card(None, cx);
        }
        open
    }

    fn set_card(&mut self, card: Option<Place>, cx: &mut Context<Self>) {
        self.card = card;
        cx.emit(BoardEvent::Selected);
        cx.notify();
    }

    /// The open card's pin may be gone or changed elsewhere (sync, the account): it closes, or its fields are read again.
    pub(super) fn settle_mark(&mut self, shown: Option<u64>, cx: &mut Context<Self>) {
        let Some(mark) = self.selected_mark() else { return };
        match self.saved.pin(mark).map(|pin| pin.updated) {
            None => _ = self.deselect(cx),
            Some(now) if Some(now) != shown => cx.emit(BoardEvent::MarkMoved),
            Some(_) => {}
        }
    }
}
