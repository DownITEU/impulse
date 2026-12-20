use client::map::{listing::Listing, state::Group};
use gpui_kit::Context;
use model::Map;

use super::{Board, BoardEvent, Marks};

impl Board {
    pub fn listing<'a>(&'a self, map: &'a Map) -> Listing<'a> {
        self.search.listing(map, &self.saved, &self.layers, self.teleports(map))
    }

    pub fn marks(&self, map: &Map) -> Marks {
        self.listing(map).marks()
    }

    pub fn scope(&self) -> Option<(usize, usize)> {
        self.search.scope()
    }

    pub fn packs_only(&self) -> bool {
        self.search.packs_only(&self.saved)
    }

    pub fn searching(&self) -> bool {
        self.search.searching()
    }

    pub fn named(&self, place: &super::Place) -> bool {
        self.map.ready().is_some_and(|map| self.search.named(place, map, &self.saved))
    }

    pub(in crate::map) fn search(&mut self, query: &str) {
        self.search.set_query(query, &self.saved, &self.layers);
    }

    pub fn set_query(&mut self, query: &str, cx: &mut Context<Self>) {
        self.search(query);
        cx.emit(BoardEvent::Filtered);
        cx.notify();
    }

    pub fn scoped_group(&self) -> Option<&Group> {
        self.search.scope().map(|at| self.layers.group(at))
    }

    pub fn set_scope(&mut self, at: Option<(usize, usize)>, cx: &mut Context<Self>) {
        self.search.set_scope(at, &self.layers);
        cx.emit(BoardEvent::Filtered);
        cx.notify();
    }

    pub fn set_packs_only(&mut self, on: bool, cx: &mut Context<Self>) {
        self.search.set_packs_only(on);
        cx.emit(BoardEvent::Filtered);
        cx.notify();
    }
}
