//! A pin named by id on a map that may still be on its way: its card opened, or marked found, now or as it comes in.

use client::map::state::Tally;
use gpui_kit::{Context, SharedString};
use model::Ref;

use super::{Board, BoardEvent, Pinned, Place};
use crate::Load;

/// A pin `Then::Found` marked: its name, and its group with the group's count after.
#[derive(Clone)]
pub struct Found {
    pub name: SharedString,
    pub group: Option<SharedString>,
    pub tally: Option<Tally>,
}

/// A pin on its map, by id: what MARK FOUND, SHOW ON MAP and tracking act on, after the toast too.
#[derive(Clone, PartialEq, Debug)]
pub struct Spot {
    pub(in crate::map) map: Ref,
    pub(in crate::map) pin: Pinned,
}

pub enum Then {
    /// Its card, the camera on it.
    Open(Pinned),
    Found(Pinned),
}

impl Board {
    /// Does `then` on the map `map` asked for last, now or once it is in; another map asked for drops it.
    pub fn then(&mut self, map: &Ref, then: Then, cx: &mut Context<Self>) {
        if self.id.as_ref() != Some(map) {
            return;
        }
        self.waiting = Some(then);
        self.waited(cx);
    }

    pub(super) fn waited(&mut self, cx: &mut Context<Self>) {
        let Load::Ready(map) = &self.map else { return };
        let Some(then) = self.waiting.take() else { return };
        match then {
            Then::Open(Pinned::Map(id)) => self.select_id(&id, cx),
            Then::Open(Pinned::Mine(id)) => self.select_mark(id, true, cx),
            Then::Found(pin) => {
                let Some(place) = pin.place(map) else { return };
                self.set_found(std::slice::from_ref(&place), true, cx);
                if let Some(found) = self.found(&place) {
                    cx.emit(BoardEvent::Found(found));
                }
            }
        }
    }

    fn found(&self, place: &Place) -> Option<Found> {
        let Load::Ready(map) = &self.map else { return None };
        let pin = place.locate(map, &self.saved, &self.layers)?;
        let group = pin.group.map(|at| self.layers.group(at));
        Some(Found {
            name: pin.name.to_owned().into(),
            group: group.map(|group| group.name.clone().into()),
            tally: group.map(|group| group.tally),
        })
    }
}
