//! The games a run holds: their trainer is not changed under it.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::GameId;

/// Written by a run (`hold`), read by whoever changes a game's trainer.
#[derive(Clone, Default)]
pub struct Holds(Arc<Mutex<Vec<GameId>>>);

/// The game stays held while it lives.
pub struct Hold(Holds, GameId);

impl Holds {
    pub fn hold(&self, game: GameId) -> Hold {
        self.list().push(game.clone());
        Hold(self.clone(), game)
    }

    pub fn holds(&self, game: &GameId) -> bool {
        self.list().contains(game)
    }

    fn list(&self) -> MutexGuard<'_, Vec<GameId>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        let mut list = self.0.list();
        if let Some(at) = list.iter().position(|game| *game == self.1) {
            list.swap_remove(at);
        }
    }
}
