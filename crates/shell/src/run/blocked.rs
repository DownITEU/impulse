//! Why a game cannot start now: one answer for the window's LAUNCH and the panel's Start.

use client::library::Game;
use gpui_kit::App;

use super::Runs;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Blocked {
    /// One run at a time: a run is under way or handing over.
    Busy,
    NotInstalled,
    /// Under Wine only the hosted game: another would start in its Proton prefix.
    NotHosted,
    /// Its cheat list is not there yet.
    NoTrainer,
    /// Its trainer attaches only to a game the user started, and the game does not run.
    NotRunning,
}

impl Runs {
    pub fn blocked(&self, game: &Game, cx: &App) -> Option<Blocked> {
        self.barred(game).or_else(|| {
            if self.trainers.read(cx).sheet(&game.id).is_none() {
                Some(Blocked::NoTrainer)
            } else if self.seen(&game.id) == Some(None) {
                Some(Blocked::NotRunning)
            } else {
                None
            }
        })
    }

    /// What keeps `game` from starting whatever its trainer and its process: the game list's launch, which waits for them.
    pub fn barred(&self, game: &Game) -> Option<Blocked> {
        if self.is_active() {
            Some(Blocked::Busy)
        } else if !game.installed() {
            Some(Blocked::NotInstalled)
        } else if client::wine() && self.hosted.as_ref() != Some(&game.id) {
            Some(Blocked::NotHosted)
        } else {
            None
        }
    }
}
