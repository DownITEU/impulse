//! `picked.json`: the executable the user picked per game, and whether it is used over the launcher's install.

use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
};

use launchers::Found;
use model::{Origin, Ref};
use serde::{Deserialize, Serialize};

use super::GameId;
use crate::storage::{BEFORE_MOVES, Paths, Stored};

#[derive(Clone, Serialize, Deserialize)]
struct Exe {
    path: PathBuf,
    used: bool,
    /// The source's game it was picked as; a key an older build wrote is that record itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    record: Option<String>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Games {
    games: BTreeMap<GameId, Exe>,
}

pub struct Picked {
    by_game: Stored<Games>,
    /// Grows with each change: a scan of an older one is stale.
    version: u64,
}

/// Read-only `Picked` for background scans.
#[derive(Clone)]
pub struct PickedSnapshot {
    games: BTreeMap<GameId, Exe>,
}

/// A pick's install, under the id it is kept by.
pub(super) struct Pick {
    pub key: GameId,
    /// The record a key an older build wrote is.
    pub older: Option<Ref>,
    /// `None` once its file is gone: it still holds its key.
    pub found: Option<Found>,
    pub used: bool,
}

impl Picked {
    pub fn load(paths: &Paths) -> Self {
        Self { by_game: Stored::load(paths.picked()), version: 0 }
    }

    pub fn snapshot(&self) -> PickedSnapshot {
        PickedSnapshot { games: self.by_game.games.clone() }
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    /// `path` as `game`'s, the source's game `record` (none: the one it was kept with, if any), used at once.
    pub fn set(&mut self, game: &GameId, path: PathBuf, record: Option<&Ref>) {
        self.version += 1;
        self.by_game.edit(|by_game| {
            let kept = by_game.games.remove(game).and_then(|exe| exe.record);
            let exe = Exe { path, used: true, record: record.map(Ref::to_string).or(kept) };
            by_game.games.insert(game.clone(), exe);
        });
    }

    /// A picked executable's install as `game`'s, the record it was read as, used at once.
    pub fn keep(&mut self, game: &GameId, found: &Found) {
        if let Origin::Picked(path) = &found.install.origin {
            self.set(game, path.clone(), found.matches.first().map(|matched| &matched.record));
        }
    }

    pub fn forget(&mut self, game: &GameId) {
        if self.by_game.games.contains_key(game) {
            self.version += 1;
            self.by_game.edit(|by_game| by_game.games.remove(game));
        }
    }

    pub fn set_used(&mut self, game: &GameId, used: bool) {
        if self.by_game.games.contains_key(game) {
            self.version += 1;
            self.by_game.edit(|by_game| {
                if let Some(exe) = by_game.games.get_mut(game) {
                    exe.used = used;
                }
            });
        }
    }

    /// Takes each pick of a list's `Library::picks_moved` from its old key to its row's; a key changed since stays. A
    /// new version: a scan of the old keys may place them elsewhere (the last scan's list, then a new one).
    pub fn moved(&mut self, moves: &[(GameId, GameId)]) {
        let games = &self.by_game.games;
        if !moves.iter().any(|(from, to)| games.contains_key(from) && !games.contains_key(to)) {
            return;
        }
        self.version += 1;
        self.by_game.keep_copy(BEFORE_MOVES);
        self.by_game.edit(|by_game| {
            for (from, to) in moves {
                if !by_game.games.contains_key(to)
                    && let Some(mut exe) = by_game.games.remove(from)
                {
                    exe.record = exe.record.take().or_else(|| from.as_record().map(|record| record.to_string()));
                    by_game.games.insert(to.clone(), exe);
                }
            }
        });
    }
}

impl PickedSnapshot {
    #[cfg(test)]
    pub(super) fn used(&self, game: &GameId) -> Option<bool> {
        self.games.get(game).map(|exe| exe.used)
    }

    /// Each pick, as an install where its file is there, read as its record while the catalog has it (blocking: file
    /// reads per pick).
    pub(super) fn installs(&self, all: &[model::Game]) -> Vec<Pick> {
        let by_id: HashMap<&Ref, &model::Game> = all.iter().map(|game| (&game.id, game)).collect();
        let pick = |(key, exe): (&GameId, &Exe)| {
            let older = key.as_record();
            let record = exe.record.as_deref().map_or_else(|| older.clone(), Ref::parse);
            let found = launchers::install(record.and_then(|record| by_id.get(&record).copied()), &exe.path);
            Pick { key: key.clone(), older, found, used: exe.used }
        };
        self.games.iter().map(pick).collect()
    }
}
