//! The sidebar's hold on `client`'s members of its list, and the open pin's row among them.

use std::{cell::Cell, ops::Deref, rc::Rc};

use client::map::{ProgressTally, listing::Members, state::pack_of};
use model::Map;

use crate::map::board::{Board, Place};

type Ids = Rc<[Rc<str>]>;

pub(super) struct Results {
    members: Members,
    pub current: Cell<Option<Option<usize>>>,
}

impl Deref for Results {
    type Target = Members;

    fn deref(&self) -> &Members {
        &self.members
    }
}

impl Results {
    pub fn new(map: &Map, board: &Board) -> Self {
        Self { members: board.listing(map).members(), current: Cell::default() }
    }

    pub fn selected(&self, board: &Board, pins: &Ids) -> Option<usize> {
        let open = board.mark.as_ref()?;
        let at = match self.current.get() {
            Some(at) => at,
            None => {
                let list = match pack_of(open) {
                    Some(pack) => &self.packs.get(pack)?.loose,
                    None => &self.mine,
                };
                let at = list.iter().position(|id| id == open);
                self.current.set(Some(at));
                at
            }
        }?;
        (pins.get(at) == Some(open)).then_some(at)
    }

    /// Copies and their original share a found mark. Deduplicate after filtering, not before.
    pub fn changes(&self, map: &Map, board: &Board, within: Option<(usize, Option<usize>)>, on: bool) -> Vec<Place> {
        let mut seen = ProgressTally::default();
        self.places
            .iter()
            .filter(|place| {
                if matches!(place, Place::Map(i) if board.layers.hides(*i)) {
                    return false;
                }
                let Some(pin) = place.locate(map, &board.saved, &board.layers) else { return false };
                within.is_none_or(|(category, slot)| pin.group.is_some_and(|(c, g)| category == c && slot.is_none_or(|s| s == g)))
                    && pin.found != on
                    && seen.first(pin.original)
            })
            .cloned()
            .collect()
    }
}
