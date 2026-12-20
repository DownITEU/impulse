//! The pin the player tracks, as this board's copy of its map has it: where it lies, the way from the player, and the
//! unfound pins to take next. `Maps` owns what is tracked; each board holds it to draw.

use client::map::{
    Located,
    route::{self, Course},
    state::Link,
};
use gpui_kit::Context;
use model::{Point, Ref};

use super::{Board, BoardEvent, Pinned, Place, Spot};
use crate::Load;

/// The tracked pin on a board: its place in the map's list, found once per copy.
pub(super) struct Route {
    spot: Spot,
    index: Option<usize>,
}

impl Board {
    /// What `Maps` tracks, drawn here while this board shows its map.
    pub(in crate::map) fn set_route(&mut self, spot: Option<Spot>, occurrence: Option<usize>, cx: &mut Context<Self>) {
        let index = occurrence.or_else(|| spot.as_ref()?.pin.index(self.map.ready()?));
        if self.route.as_ref().map(|route| &route.spot) != spot.as_ref() || self.route.as_ref().and_then(|r| r.index) != index {
            self.route = spot.map(|spot| Route { spot, index });
            self.route_id += 1;
            cx.emit(super::MapChange::Player);
            cx.notify();
        }
    }

    /// After a new copy of the map: the tracked pin's place in it.
    pub(super) fn index_route(&mut self) {
        let (Load::Ready(map), Some(route)) = (&self.map, &mut self.route) else { return };
        route.index = route.spot.pin.index(map);
    }

    /// Whether `map` is in, ready.
    pub fn ready_for(&self, map: &Ref) -> bool {
        self.id.as_ref() == Some(map) && matches!(self.map, Load::Ready(_))
    }

    /// Where the player is, while the tracker places them now.
    pub fn fix(&self) -> Option<[f64; 3]> {
        self.player.filter(|_| self.fixed)
    }

    /// The tracked pin, while this board shows its map.
    pub fn route(&self) -> Option<&Pinned> {
        self.routed_by().map(|route| &route.spot.pin)
    }

    pub fn routed(&self) -> Option<Located<'_>> {
        if self.saved.original()
            && let Pinned::Mine(id) = self.route()?
        {
            self.saved.pin(id)?;
        }
        self.routed_enabled()
    }

    /// The tracked pin as screens that follow the enabled packs have it, whatever the desktop compares.
    pub(in crate::map) fn routed_enabled(&self) -> Option<Located<'_>> {
        let route = self.routed_by()?;
        self.locate_at(&route.spot.pin, route.index)
    }

    fn routed_by(&self) -> Option<&Route> {
        self.route.as_ref().filter(|route| self.id.as_ref() == Some(&route.spot.map))
    }

    /// What `Maps` tracks outlives the desktop's comparison, so it is read as the enabled packs have it.
    pub(in crate::map) fn locate_at(&self, pin: &Pinned, index: Option<usize>) -> Option<Located<'_>> {
        let map = self.map.ready()?;
        let cached = index.map(Place::Map).filter(|place| pin.is(map, place));
        cached.or_else(|| pin.place(map))?.locate(map, &self.saved, &self.layers)
    }

    /// The way from the player to `to`, while the trainer places the player now.
    pub fn course(&self, to: &Located) -> Option<Course> {
        self.course_by(to.at, to.position)
    }

    fn course_by(&self, at: Point, position: Option<[f64; 3]>) -> Option<Course> {
        let (Load::Ready(map), Some(player)) = (&self.map, self.fix()) else { return None };
        Some(route::course(map.frame.as_ref()?, player, self.here, at, position))
    }

    /// The way from the player to a listed place.
    pub fn course_to_place(&self, place: &Place) -> Option<Course> {
        let Load::Ready(map) = &self.map else { return None };
        let (at, position) = place.geometry(map, &self.saved)?;
        self.course_by(at, position)
    }

    /// The pin to track after `current`, by distance from `player` around the unfound ones: those in `group` that no
    /// filter hides, or all on show when none (or it is gone).
    pub fn next_unfound(&self, player: [f64; 3], group: Option<&Link>, current: Option<&Place>) -> Option<Place> {
        self.listing(self.map.ready()?).next_unfound(player, group, current)
    }

    /// Whether a pin can be tracked here: the trainer places the player on this map, and the game runs.
    pub fn can_track(&self) -> bool {
        matches!(&self.map, Load::Ready(map) if self.tracks(map)) && self.running()
    }

    /// TRACK THIS PIN: `Maps` takes it up.
    pub fn track(&mut self, pin: Pinned, cx: &mut Context<Self>) {
        cx.emit(BoardEvent::Track(Some(pin)));
    }

    pub fn untrack(&mut self, cx: &mut Context<Self>) {
        cx.emit(BoardEvent::Track(None));
    }

    pub fn track_next(&mut self, cx: &mut Context<Self>) {
        cx.emit(BoardEvent::TrackNext);
    }

    /// TRACK NEAREST UNFOUND among the places a list shows.
    pub fn track_nearest(&mut self, among: &[Place], cx: &mut Context<Self>) {
        let Load::Ready(map) = &self.map else { return };
        if !self.can_track() {
            return;
        }
        let pins = among.iter().filter_map(|place| place.locate(map, &self.saved, &self.layers));
        let near = pins.filter(|pin| !pin.found).filter_map(|pin| Some((self.course(&pin)?.distance, pin.place)));
        let Some((_, place)) = near.min_by(|a, b| a.0.total_cmp(&b.0)) else { return };
        self.track(place.pinned(map), cx);
    }

    /// R: the open card's pin or mark; again, stops.
    pub fn track_selected(&mut self, cx: &mut Context<Self>) {
        let (Load::Ready(map), true) = (&self.map, self.can_track()) else { return };
        let pin = match (&self.mark, self.selected) {
            (Some(id), _) => Pinned::Mine(id.clone()),
            (None, Some(index)) => Place::Map(index).pinned(map),
            (None, None) => return,
        };
        match self.route() == Some(&pin) {
            true => self.untrack(cx),
            false => self.track(pin, cx),
        }
    }
}
