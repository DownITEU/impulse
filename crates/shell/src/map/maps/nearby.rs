//! The nearby toast's pin on the big board, the one board that writes the user's state: MARK FOUND and SHOW ON MAP; and
//! on the live one, which follows the run while the map is closed: TELEPORT.

use gpui_kit::{App, Context, SharedString};
use model::Ref;

use super::{
    super::board::{Place, Spot, Then},
    Maps,
};

impl Maps {
    /// The toast's pin, kept for when the map opens.
    pub fn nearby_spot(&self, cx: &App) -> Option<Spot> {
        self.live_map.read(cx).nearby().read(cx).toast().map(|toast| toast.spot.clone())
    }

    pub fn teleports_nearby(&self, cx: &App) -> bool {
        self.teleport_target(cx).is_some()
    }

    /// The live game's TELEPORT HEIGHT, given to the live board first.
    pub fn teleport_nearby(&mut self, cx: &mut Context<Self>) {
        let Some((place, name)) = self.teleport_target(cx) else { return };
        self.teleporting = Some(name);
        let game = self.runs.read(cx).live_run().map(|(game, _)| game.clone());
        let lift = game.and_then(|game| self.trainers.read(cx).game_profile(&game).teleport_lift).unwrap_or(0.);
        let board = self.live_map.read(cx).board.clone();
        board.update(cx, |board, cx| {
            board.set_lift(lift, cx);
            board.teleport_to(&place, cx);
        });
    }

    /// The toast's pin and name while TELEPORT reaches it: the live trainer teleports on its map, to where the pin is.
    fn teleport_target(&self, cx: &App) -> Option<(Place, SharedString)> {
        let live = self.live_map.read(cx);
        let (board, toast) = (live.board.read(cx), live.nearby().read(cx).toast()?);
        let Spot { map, pin } = &toast.spot;
        if board.id() != Some(map) {
            return None;
        }
        let place = pin.place(board.map.ready()?)?;
        board.can_teleport_to(&place).then(|| (place, toast.face.name.clone()))
    }

    pub fn mark_nearby(&mut self, cx: &mut Context<Self>) {
        let Some(Spot { map, pin }) = self.nearby_spot(cx) else { return };
        if !self.hold(&map, false, cx) {
            return log::warn!("MARK FOUND: the map is not the open game's");
        }
        self.board.update(cx, |board, cx| board.then(&map, Then::Found(pin), cx));
        let nearby = self.live_map.read(cx).nearby().clone();
        nearby.update(cx, |nearby, cx| nearby.dismiss(cx));
    }

    /// Whether MARK FOUND reaches the toast's map: not while another game's page is open, or another map.
    pub fn marks_nearby(&self, cx: &App) -> bool {
        self.nearby_spot(cx).is_some_and(|spot| self.find(&spot.map, false, cx).is_some())
    }

    /// The spot's card on the open big board, its map chosen first when the board holds another; false while its map is
    /// not one of the listed game's (the live game's may be on its way).
    pub fn reveal(&mut self, Spot { map, pin }: &Spot, cx: &mut Context<Self>) -> bool {
        let held = self.hold(map, true, cx);
        if held {
            self.board.update(cx, |board, cx| board.then(map, Then::Open(pin.clone()), cx));
        }
        held
    }

    /// `map`, one of the listed game's: held by the board (`Some(None)`), or the offer to choose, in place of an open map
    /// only when `replace`.
    fn find(&self, map: &Ref, replace: bool, cx: &App) -> Option<Option<usize>> {
        let index = self.offers.iter().position(|offer| offer.id == *map)?;
        match self.board.read(cx).id() == Some(map) {
            true => Some(None),
            false => (replace || !self.is_open(cx)).then_some(Some(index)),
        }
    }

    /// Whether the big board holds `map` now, loaded or on its way.
    fn hold(&mut self, map: &Ref, replace: bool, cx: &mut Context<Self>) -> bool {
        match self.find(map, replace, cx) {
            None => false,
            Some(None) => true,
            Some(Some(index)) => {
                if replace {
                    self.owed = None;
                }
                self.choose(index, cx);
                true
            }
        }
    }
}
