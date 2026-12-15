//! Ownership of an executable handed over by a launcher.

use std::{iter, path::Path};

use model::{Install, Origin, normalize_folder};

use super::{GameId, Library};

fn relative<'a>(install: &Install, exe: &'a str) -> Option<&'a str> {
    iter::once(&install.location)
        .chain(&install.alternates)
        .filter_map(|dir| exe.strip_prefix(&normalize_folder(dir))?.strip_prefix('\\'))
        .min_by_key(|path| path.len())
}

pub(super) fn member_file<'a>(install: &Install, exe: &'a str) -> Option<&'a str> {
    let file = relative(install, exe)?;
    // A shared launcher can itself be the version file of just one member.
    (!install.exe.as_ref().is_some_and(|start| normalize_folder(Path::new(start)) == file)).then_some(file)
}

pub(super) fn names(record: &model::Game, file: &str) -> bool {
    record.exe.as_ref().is_some_and(|path| normalize_folder(Path::new(path)) == file)
}

impl Library {
    /// Equal candidates are for manual selection, not automatic launch.
    pub fn games_of(&self, exe: &Path) -> Vec<GameId> {
        let path = normalize_folder(exe);
        let mut best = (0, 0);
        let mut games = Vec::new();
        for game in &self.games {
            let Some(found) = &game.install else { continue };
            let install = &found.install;
            let rank = if matches!(&install.origin, Origin::Picked(pick) if normalize_folder(pick) == path) {
                (3, 0)
            } else {
                let Some(file) = relative(install, &path) else { continue };
                let named = member_file(install, &path).is_some_and(|file| {
                    found.matches.iter().any(|m| {
                        let record = game
                            .record
                            .as_deref()
                            .filter(|own| own.id == m.record)
                            .or_else(|| self.catalog.iter().find(|other| other.id == m.record));
                        record.is_some_and(|record| names(record, file))
                    })
                });
                if named { (2, 0) } else { (1, path.len() - file.len()) }
            };
            if rank > best {
                best = rank;
                games.clear();
            }
            if rank == best {
                games.push(game.id.clone());
            }
        }
        games
    }
}
