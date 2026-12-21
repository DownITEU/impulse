//! The same admission check backs the controls and the synchronous reservation.

use client::{library::Game, run::Denied, trainer::Sheet};
use gpui_kit::App;

use super::Runs;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Blocked {
    Busy,
    NotInstalled,
    NotHosted,
    NoTrainer,
    NotRunning,
    Incompatible,
    MustStartFirst,
}

impl Runs {
    pub fn blocked(&self, game: &Game, cx: &App) -> Option<Blocked> {
        self.admitted(game, cx).err()
    }

    pub(super) fn admitted<'a>(&self, game: &Game, cx: &'a App) -> Result<&'a Sheet, Blocked> {
        self.available(game)?;
        if self.is_active() {
            let live = self.playing.as_ref().ok_or(Blocked::Busy)?;
            if live.id != game.id || !game.install_in_use().is_some_and(|install| live.session.same_install(install)) {
                return Err(Blocked::Busy);
            }
        }
        let offer = game.offer().ok_or(Blocked::NoTrainer)?;
        let sheet = self.trainers.read(cx).current(game).ok_or(Blocked::NoTrainer)?;
        let occupied = self.slots.iter().map(|slot| &slot.engine);
        self.engines.admit(&offer.engine, sheet.plan.launch, occupied).map_err(|reason| match reason {
            Denied::Occupied => Blocked::Busy,
            Denied::Incompatible => Blocked::Incompatible,
            Denied::MustStartFirst => Blocked::MustStartFirst,
        })?;
        if self.seen(&game.id) == Some(None) {
            return Err(Blocked::NotRunning);
        }
        Ok(sheet)
    }

    /// The game list can queue a first start before its sheet loads, never a join.
    pub fn barred(&self, game: &Game) -> Option<Blocked> {
        if self.is_active() { Some(Blocked::Busy) } else { self.available(game).err() }
    }

    fn available(&self, game: &Game) -> Result<(), Blocked> {
        if !game.installed() {
            Err(Blocked::NotInstalled)
        } else if client::wine() && !self.hosted.contains(&game.id) {
            Err(Blocked::NotHosted)
        } else {
            Ok(())
        }
    }
}
