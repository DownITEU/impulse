//! Installs inferred from executables the user picked.

use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    slice,
};

use anyhow::Result;
use model::{Game, Install, Origin};

use super::{
    Found,
    command::{Command, passed},
    matched, present, settled,
    xbox::{self, Manifest},
};

/// Folders above a picked executable tried as the install or its package: `Binaries\Win64\x.exe` is three down.
const DEPTH: usize = 5;

/// The games whose `exe` is in a folder at or above `exe`, with that folder, closest first (blocking).
pub fn owners<'a>(games: &'a [Game], exe: &Path) -> Vec<(&'a Game, PathBuf)> {
    // A folder's entries pick the few games to look for, by the first part of their `exe`.
    let mut by_head = HashMap::<String, Vec<&Game>>::new();
    for game in games {
        let Some(path) = game.exe.as_deref().filter(|path| !path.is_empty()) else { continue };
        let head = path.split(['\\', '/']).next().unwrap_or_default();
        by_head.entry(head.to_lowercase()).or_default().push(game);
    }
    let (mut found, mut seen) = (Vec::new(), HashSet::new());
    for dir in above(exe) {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let head = entry.file_name().to_string_lossy().to_lowercase();
            for game in by_head.get(&head).into_iter().flatten() {
                let path = game.exe.as_deref().unwrap_or_default();
                if present(&dir.join(path)) && seen.insert(&game.id) {
                    found.push((*game, dir.to_owned()));
                }
            }
        }
    }
    found
}

/// The executable in its own folder, or its store package, which starts no other way (a GDK game's stub exits at once).
pub(crate) fn command(exe: &Path, arguments: Option<&str>) -> Result<Command> {
    if let Some(Manifest { family: Some(family), first_app, .. }) = above(exe).find_map(xbox::package_in) {
        return Ok(xbox::open(&family, first_app.as_deref()));
    }
    let params = arguments.map(passed).transpose()?.map(str::to_owned);
    Ok(Command { target: exe.into(), params, dir: exe.parent().map(Path::to_owned) })
}

/// The folders above a picked executable that may hold its install, closest first.
fn above(exe: &Path) -> impl Iterator<Item = &Path> {
    exe.ancestors().skip(1).take(DEPTH)
}

/// The install `exe` gives `game` (none: no record): the folder that holds the game's `exe`, else the executable's own.
/// `None` once the file is gone; one that refuses reading is there (blocking).
pub fn install(game: Option<&Game>, exe: &Path) -> Option<Found> {
    if !present(exe) {
        return None;
    }
    let owner = game.and_then(|game| owners(slice::from_ref(game), exe).pop());
    let location = owner.map(|(_, dir)| dir).or_else(|| exe.parent().map(Path::to_owned))?;
    let install = settled(
        Install::new(Origin::Picked(exe.to_owned()), location),
        &game.and_then(|game| game.exe.as_deref()).into_iter().collect::<Vec<_>>(),
    );
    Some(Found { matches: game.map(|game| matched(game, &install)).into_iter().collect(), install })
}

#[cfg(test)]
mod tests {
    use std::env;

    use super::*;

    fn game(id: &str, exe: &str) -> Game {
        crate::tests::game(id, Some(exe), &[])
    }

    #[test]
    fn owners_are_found_above_the_executable() {
        let root = env::temp_dir().join(format!("impulse-custom-{}", std::process::id()));
        let bin = root.join("Binaries").join("Win64");
        fs::create_dir_all(&bin).unwrap();
        fs::write(bin.join("Game.exe"), []).unwrap();
        fs::write(root.join("GameAssembly.dll"), []).unwrap();
        let games = [
            game("deep", r"Binaries\Win64\game.exe"),
            game("unity", "GameAssembly.dll"),
            game("other", r"Binaries\Win64\Other.exe"),
            crate::tests::game("none", None, &[]),
        ];
        let found: Vec<_> = owners(&games, &bin.join("Game.exe")).into_iter().map(|(game, dir)| (game.id.id(), dir)).collect();
        assert_eq!(found, [("deep", root.clone()), ("unity", root.clone())]);

        let installed = install(Some(&games[0]), &bin.join("Game.exe")).unwrap();
        assert_eq!(installed.install.location, root);
        assert_eq!(installed.install.origin, Origin::Picked(bin.join("Game.exe")));
        assert_eq!(installed.matches[0].record, games[0].id);
        // Without its `exe` around, the picked file's folder is the install.
        assert_eq!(install(Some(&games[2]), &bin.join("Game.exe")).unwrap().install.location, bin);
        let unnamed = install(None, &bin.join("Game.exe")).unwrap();
        assert!(unnamed.install.location == bin && unnamed.matches.is_empty(), "with no record, the executable's folder");
        assert!(install(Some(&games[0]), &bin.join("Gone.exe")).is_none());
        fs::remove_dir_all(root).unwrap();
    }
}
