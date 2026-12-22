//! Tracking a pin: the one pin the player goes to, drawn on both boards as a line and read in a strip. It follows the
//! live run: a pin found moves it to the next unfound one of its group, and the run's end stops it.

use std::rc::{Rc, Weak};

use client::map::{Place, state::Link};
use gpui_kit::{Context, Entity};
use model::{Map, Ref};

use super::{
    super::board::{Board, Spot},
    Maps,
};

/// What is tracked, and its group by id, which outlives the pin: a pin found or deleted still says where to go next.
pub(super) struct Tracked {
    spot: Spot,
    group: Option<Link>,
    occurrence: Option<(Weak<Map>, usize)>,
}

impl Tracked {
    pub(super) fn at(board: &Board, place: &Place) -> Option<Self> {
        let map = board.map.ready()?;
        let spot = Spot { map: board.id()?.clone(), pin: place.pinned(map) };
        let occurrence = match place {
            Place::Map(index) => Some((Rc::downgrade(map), *index)),
            Place::Mine(_) => None,
        };
        Some(Self { spot, group: None, occurrence })
    }

    fn index(&self, board: &Board) -> Option<usize> {
        let (copy, index) = self.occurrence.as_ref()?;
        Rc::ptr_eq(&copy.upgrade()?, board.map.ready()?).then_some(*index)
    }
}

impl Maps {
    pub fn tracking(&self) -> Option<&Spot> {
        self.tracked.as_ref().map(|tracked| &tracked.spot)
    }

    /// Tracks `spot` while the game runs.
    pub fn track(&mut self, spot: Spot, cx: &mut Context<Self>) {
        self.track_at(Tracked { spot, group: None, occurrence: None }, cx);
    }

    pub(super) fn track_at(&mut self, tracked: Tracked, cx: &mut Context<Self>) {
        if self.runs.read(cx).live_run().is_none() {
            return;
        }
        self.tracked = Some(tracked);
        self.reconcile(cx);
    }

    pub fn stop_tracking(&mut self, cx: &mut Context<Self>) {
        if self.tracked.take().is_some() {
            self.project(cx);
            cx.notify();
        }
    }

    /// NEXT UNFOUND: the one after the tracked pin among its group's by distance; with none tracked, the nearest on show
    /// on the live map.
    pub fn track_next(&mut self, cx: &mut Context<Self>) {
        let Some(player) = self.player(cx) else { return };
        let board = match &self.tracked {
            Some(tracked) => self.holder(&tracked.spot.map, cx),
            None => Some(self.live_map.read(cx).board.clone()),
        };
        let Some(board) = board else { return };
        let board = board.read(cx);
        let group = self.tracked.as_ref().and_then(|tracked| tracked.group.as_ref());
        let current = board.routed_enabled().map(|pin| pin.place);
        if let Some(next) = board.next_unfound(player, group, current.as_ref())
            && let Some(tracked) = Tracked::at(board, &next)
        {
            self.track_at(tracked, cx);
        }
    }

    /// The tracked pin may have been found, moved or deleted, or its map may have come in: read it again, and take the
    /// next one when it is found, or stop when it is gone or the run ended.
    pub(super) fn reconcile(&mut self, cx: &mut Context<Self>) {
        let Some(tracked) = &self.tracked else { return };
        let spot = &tracked.spot;
        if self.runs.read(cx).live_run().is_none() {
            return self.stop_tracking(cx);
        }
        let player = self.player(cx);
        // No board holding the map yet is no word on the pin.
        let Some(board) = self.holder(&spot.map, cx) else { return self.project(cx) };
        let board = board.read(cx);
        let Some(here) = board.locate_at(&spot.pin, tracked.index(board)) else { return self.stop_tracking(cx) };
        let link = here.group_id(&board.saved, &board.layers);
        // With no fix there is no order to take the next by.
        if let Some(player) = player.filter(|_| here.found) {
            let next = board.next_unfound(player, link.as_ref(), Some(&here.place));
            let Some(next) = next.and_then(|place| Tracked::at(board, &place)) else { return self.stop_tracking(cx) };
            self.tracked = Some(next);
        }
        if let Some(tracked) = &mut self.tracked {
            tracked.group = link;
        }
        self.project(cx);
        cx.notify();
    }

    /// The boards draw what is tracked.
    fn project(&self, cx: &mut Context<Self>) {
        let spot = self.tracking().cloned();
        let map = spot.as_ref().map(|spot| spot.map.clone());
        self.live_map.update(cx, |live, cx| {
            live.prefer(map, cx);
            cx.notify();
        });
        for board in [self.board.clone(), self.live_map.read(cx).board.clone()] {
            board.update(cx, |board, cx| {
                let index = self.tracked.as_ref().and_then(|tracked| tracked.index(board));
                board.set_route(spot.clone(), index, cx);
            });
        }
    }

    /// The board that has `map` ready: the big one first, whose state of it is written, then the live one.
    fn holder(&self, map: &Ref, cx: &gpui_kit::App) -> Option<Entity<Board>> {
        [&self.board, &self.live_map.read(cx).board].into_iter().find(|board| board.read(cx).ready_for(map)).cloned()
    }

    /// Where the player is now: the fix of the board that follows the run (the big map while it is open and the live map
    /// is not), else the other's last.
    fn player(&self, cx: &gpui_kit::App) -> Option<[f64; 3]> {
        let (big, live) = (self.board.read(cx), self.live_map.read(cx).board.read(cx));
        let boards = if big.is_open() && !live.is_open() { [big, live] } else { [live, big] };
        boards.into_iter().find_map(Board::fix).map(|fix| fix.position)
    }
}
