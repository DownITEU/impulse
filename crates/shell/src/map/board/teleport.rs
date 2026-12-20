//! What the trainer can do on the map, and moving the player through the live one: to a pin, a plane point or a spot
//! the player stood on.

use client::map::{Destination, Place, state::UserPin};
use gpui_kit::{Context, Task};
use model::{Map, Point};

use super::{Board, BoardEvent, Pinned};
use crate::Load;

/// What the open game's trainer can do, known before it runs.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Abilities {
    /// It tells where the player is.
    pub location: bool,
    pub teleport: bool,
}

impl Board {
    /// TELEPORTABLE ONLY filters by it: a change filters again.
    pub fn set_abilities(&mut self, abilities: Abilities, cx: &mut Context<Self>) {
        if self.abilities != abilities {
            let before = self.abilities();
            self.abilities = abilities;
            self.abilities_changed(before, cx);
            cx.emit(BoardEvent::Filtered);
            cx.notify();
        }
    }

    /// Other screens filter by them too.
    pub(super) fn abilities_changed(&self, before: Abilities, cx: &mut Context<Self>) {
        if self.abilities() != before {
            cx.emit(super::MapChange::Abilities);
        }
    }

    /// Whether the trainer places the player on `map`, running or not: what needs it shows, off until a run.
    pub fn tracks(&self, map: &Map) -> bool {
        self.abilities().location && map.frame.is_some()
    }

    /// Whether the trainer teleports on `map`, running or not.
    pub fn teleports(&self, map: &Map) -> bool {
        self.abilities().teleport && map.teleport
    }

    /// Whether TELEPORT HEIGHT raises a teleport on `map`: only a frame names the up axis.
    pub fn lifts(&self, map: &Map) -> bool {
        self.teleports(map) && map.frame.is_some()
    }

    /// A run's own, the minimap's board knowing no other.
    pub(super) fn abilities(&self) -> Abilities {
        self.run.as_ref().map_or(self.abilities, |run| Abilities { location: run.tracker.is_some(), teleport: run.teleport })
    }

    /// Whether the open game runs: what tracking or a teleport needs works only then.
    pub fn running(&self) -> bool {
        self.run.is_some()
    }

    pub fn lift(&self) -> f64 {
        self.lift
    }

    pub fn set_lift(&mut self, lift: f64, cx: &mut Context<Self>) {
        if self.lift != lift {
            self.lift = lift;
            cx.notify();
        }
    }

    pub fn can_teleport(&self, map: &Map) -> bool {
        self.running() && self.teleports(map)
    }

    /// Where a map pin's TELEPORT goes, while it can.
    pub fn pin_teleport(&self, map: &Map, pin: usize) -> Option<[f64; 3]> {
        map.pins[pin].position.filter(|_| self.can_teleport(map))
    }

    /// Whether the player can be moved to a plane point: the height comes from where the player is.
    pub fn can_teleport_to_plane(&self, map: &Map) -> bool {
        self.player.is_some() && self.can_teleport(map)
    }

    /// Moves the player to `at` on the plane, at the height the player is at now.
    pub fn teleport_to_plane(&mut self, at: Point, cx: &mut Context<Self>) {
        self.move_player(Destination::Plane(at), self.player, || true, cx).detach();
    }

    /// Whether the user's pin can be reached; one of the player's position needs no fix of the player.
    pub fn can_teleport_to_mark(&self, map: &Map, mark: &UserPin) -> bool {
        if mark.position.is_some() { self.can_teleport(map) } else { self.can_teleport_to_plane(map) }
    }

    /// A pin of the player's position goes back there exactly, another to its point at the player's height.
    pub fn teleport_to_mark(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(map) = self.map.ready() else { return };
        let Some(to) = Place::Mine(id.into()).destination(map, &self.saved) else { return };
        self.move_player(to, self.player, || true, cx).detach();
    }

    /// Whether the pin named by `pin` can be teleported to now.
    pub fn can_teleport_to_pin(&self, pin: &Pinned) -> bool {
        let Load::Ready(map) = &self.map else { return false };
        match pin {
            Pinned::Map(_) => self.map_pin_teleport(map, pin).is_some(),
            Pinned::Mine(id) => self.saved.pin(id).is_some_and(|mark| self.can_teleport_to_mark(map, mark)),
        }
    }

    /// To the pin named by `pin`, as its card's TELEPORT would.
    pub fn teleport_to_pin(&mut self, pin: &Pinned, cx: &mut Context<Self>) {
        let Load::Ready(map) = &self.map else { return };
        match pin {
            Pinned::Map(_) => {
                if let Some(to) = self.map_pin_teleport(map, pin) {
                    self.teleport(to, cx);
                }
            }
            Pinned::Mine(id) => {
                if self.can_teleport_to_pin(pin) {
                    self.teleport_to_mark(id, cx);
                }
            }
        }
    }

    fn map_pin_teleport(&self, map: &Map, pin: &Pinned) -> Option<[f64; 3]> {
        self.pin_teleport(map, pin.index(map)?)
    }

    /// T: to the open card's pin or mark, as its TELEPORT would.
    pub fn teleport_to_selected(&mut self, cx: &mut Context<Self>) {
        let Load::Ready(map) = &self.map else { return };
        if let Some(id) = self.mark.clone() {
            if self.saved.pin(&id).is_some_and(|mark| self.can_teleport_to_mark(map, mark)) {
                self.teleport_to_mark(&id, cx);
            }
        } else if let Some(to) = self.selected.and_then(|pin| self.pin_teleport(map, pin)) {
            self.teleport(to, cx);
        }
    }

    /// Moves the player to a height the map gives, raised by the lift where the map knows which way is up.
    pub fn teleport(&mut self, to: [f64; 3], cx: &mut Context<Self>) {
        self.move_player(Destination::Raised(to), None, || true, cx).detach();
    }

    /// The exact occurrence, never borrowing height from a dormant or lost fix.
    pub(in crate::map) fn teleport_place(
        &mut self,
        place: &Place,
        valid: impl Fn() -> bool + Sync + 'static,
        cx: &mut Context<Self>,
    ) -> Option<Task<bool>> {
        let to = place.destination(self.map.ready()?, &self.saved)?;
        Some(self.move_player(to, self.fix().filter(|_| self.here), valid, cx))
    }

    fn move_player(
        &mut self,
        destination: Destination,
        player: Option<[f64; 3]>,
        valid: impl Fn() -> bool + Sync + 'static,
        cx: &mut Context<Self>,
    ) -> Task<bool> {
        let (Some(run), Load::Ready(map)) = (&self.run, &self.map) else { return Task::ready(false) };
        if !self.can_teleport(map) {
            return Task::ready(false);
        }
        let to = match destination {
            Destination::Exact(to) => to,
            Destination::Raised(to) => map.frame.as_ref().map_or(to, |frame| frame.raised(to, self.lift)),
            Destination::Plane(at) => {
                let (Some(frame), Some(player)) = (&map.frame, player) else { return Task::ready(false) };
                frame.raised(frame.to_game(at, frame.height(player)), self.lift)
            }
        };
        let generation = std::sync::Arc::downgrade(&self.run_id);
        let valid = move || generation.upgrade().is_some() && valid();
        if !to.into_iter().all(f64::is_finite) {
            return Task::ready(false);
        }
        let session = run.session.clone();
        // The tracker's, fresher than this board's while another board asks for fixes.
        let from = run.tracker.as_ref().and_then(|tracker| tracker.read(cx).last()).filter(|fix| fix.height).map(|fix| fix.position);
        self.note = None;
        cx.notify();
        cx.spawn(async move |board, cx| {
            let moved = session.teleport(to, &valid).await;
            if moved.is_err() && !valid() {
                return false;
            }
            if let Err(e) = &moved {
                log::warn!("teleport: {e:#}");
            }
            board
                .update(cx, |board, cx| {
                    if !board.run.as_ref().is_some_and(|run| std::sync::Arc::ptr_eq(&run.session, &session)) {
                        return false;
                    }
                    let ok = moved.is_ok();
                    if ok {
                        cx.emit(BoardEvent::Teleported { to, from });
                    }
                    board.note = moved.err();
                    cx.notify();
                    ok
                })
                .unwrap_or(false)
        })
    }
}
