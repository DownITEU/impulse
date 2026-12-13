//! The game source menu offers the launcher's install and an executable the user picked, and another record's trainer.

use std::{collections::HashSet, path::Path};

use model::{Install, Origin, Ref, SourceId, Text};

use super::{Game, Support};

/// What an entry of a game's source menu does.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    /// `true`: the install not in use.
    Use(bool),
    Pick,
    Forget,
    /// Another record's trainer, picked by name.
    Trainer,
    /// Back to its own record's trainer.
    OwnTrainer,
    /// A trainer from a file this source imports, as the game's.
    Import(SourceId),
    /// Takes the import in use off the game.
    Unimport,
    /// A list of the trainer's releases beside it, never picked itself.
    Version,
    /// The game's overlay modes beside it, never picked itself.
    Overlay,
    /// The game's hotkeys switch beside it, never picked itself.
    Hotkeys,
}

/// What an entry of the menu says; the shell words it.
#[derive(Clone, Debug, PartialEq)]
pub enum Label {
    /// A launcher's install, by its store.
    Store(String),
    /// A picked executable, by its file name.
    Exe(String),
    Add,
    Change,
    Remove,
    Trainer,
    OwnTrainer,
    /// The import kind's name.
    Import(Text),
    Unimport,
    Version,
    Overlay,
    Hotkeys,
}

/// The settings that remain available while a run holds the install.
pub const GAME_SETTINGS: [(Entry, Label); 2] = [(Entry::Overlay, Label::Overlay), (Entry::Hotkeys, Label::Hotkeys)];

/// The menu in two groups: the game's (the launcher's install first, then the picked executable, what to do with one,
/// its overlay), then the engine in use's: an importing engine's (`import`: its source and its kind's name) import and
/// removal of the one in use, else the trainer's choice and its release. The entry in use, and where the engine's
/// group starts.
pub fn entries(game: &Game, import: Option<&(SourceId, Text)>) -> (Vec<(Entry, Label)>, usize, usize) {
    let mut sources: Vec<(bool, &Install)> = [(false, game.install.as_ref()), (true, game.other.as_ref())]
        .into_iter()
        .filter_map(|(other, found)| Some((other, &found?.install)))
        .collect();
    sources.sort_by_key(|(_, install)| exe(install).is_some());
    let current = sources.iter().position(|(other, _)| !other).unwrap_or_default();
    let picked = sources.iter().any(|(_, install)| exe(install).is_some());
    let mut entries: Vec<(Entry, Label)> = sources
        .into_iter()
        .map(|(other, install)| {
            let label = match &install.origin {
                Origin::Picked(exe) => Label::Exe(exe.file_name().unwrap_or_default().to_string_lossy().into_owned()),
                Origin::Launcher(id) => Label::Store(launchers::store_name(id.store())),
            };
            (Entry::Use(other), label)
        })
        .collect();
    entries.push((Entry::Pick, if picked { Label::Change } else { Label::Add }));
    if picked {
        entries.push((Entry::Forget, Label::Remove));
    }
    entries.extend(GAME_SETTINGS);
    let engine = entries.len();
    let imported = game.trainer_from.as_ref().is_some_and(|from| from.record.is_none());
    match import {
        Some((source, name)) => {
            entries.push((Entry::Import(source.clone()), Label::Import(name.clone())));
            if imported {
                entries.push((Entry::Unimport, Label::Unimport));
            }
        }
        None => {
            entries.push((Entry::Trainer, Label::Trainer));
            if game.trainer_from.is_some() {
                entries.push((Entry::OwnTrainer, Label::OwnTrainer));
            }
            if game.support != Support::NoTrainer {
                entries.push((Entry::Version, Label::Version));
            }
        }
    }
    (entries, current, engine)
}

pub fn exe(install: &Install) -> Option<&Path> {
    match &install.origin {
        Origin::Picked(exe) => Some(exe),
        Origin::Launcher(_) => None,
    }
}

pub use launchers::{install, shortcut};

/// The name `exe` takes as a game of its own, by the rows' rule (blocking: it reads the folder).
pub fn own_name(exe: &Path) -> String {
    super::facts::name(None, install(None, exe).as_ref().map(|found| &found.install))
}

/// The catalog games that keep their executable where `exe` is, by index (blocking).
pub fn owners(games: &[model::Game], exe: &Path) -> Vec<usize> {
    let owners: HashSet<&Ref> = launchers::owners(games, exe).into_iter().map(|(game, _)| &game.id).collect();
    (0..games.len()).filter(|&at| owners.contains(&games[at].id)).collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use launchers::Found;
    use model::{Origin, Ref, SourceId, StoreId};

    use super::{super::Game, Entry, Label, entries};
    use crate::library::{GameId, Support};

    fn id() -> Ref {
        Ref::parse("s:g").unwrap()
    }

    fn install(origin: Origin) -> Found {
        crate::library::tests::found(origin, "", &[(&id(), None)])
    }

    fn record() -> model::Game {
        model::Game {
            id: id(),
            title_id: String::new(),
            name: "G".into(),
            terms: Vec::new(),
            store_ids: Vec::new(),
            exe: None,
            purchase: Vec::new(),
            standalone: Vec::new(),
            package_apps: Vec::new(),
            cover: None,
            thumbnail: None,
            maps: Vec::new(),
            trainer: None,
        }
    }

    fn game(install: Found, other: Option<Found>) -> Game {
        Game {
            id: GameId::record(&id()),
            name: "G".into(),
            search: "g".into(),
            store: None,
            support: Support::NoTrainer,
            mods: 0,
            stamp: Default::default(),
            hero: None,
            spare: None,
            thumbnail: None,
            record: Some(Arc::new(record())),
            engine: None,
            trainer_from: None,
            tabs: Vec::new(),
            others: Vec::new(),
            install: Some(install),
            other,
            page: None,
            stores: Vec::new(),
        }
    }

    #[test]
    fn the_launcher_comes_first_and_a_picked_exe_can_be_changed_or_removed() {
        let steam = install(Origin::Launcher(StoreId::parse("steam:1").unwrap()));
        let exe = install(Origin::Picked(r"C:\g\game.exe".into()));
        let (only, current, engine) = entries(&game(steam.clone(), None), None);
        let store = (Entry::Use(false), Label::Store("STEAM".into()));
        let (overlay, hotkeys) = ((Entry::Overlay, Label::Overlay), (Entry::Hotkeys, Label::Hotkeys));
        assert_eq!(
            (only, current, engine),
            (vec![store, (Entry::Pick, Label::Add), overlay, hotkeys, (Entry::Trainer, Label::Trainer)], 0, 4)
        );
        let (both, current, _) = entries(&game(exe, Some(steam)), None);
        assert_eq!(current, 1);
        assert_eq!(
            both,
            [
                (Entry::Use(true), Label::Store("STEAM".into())),
                (Entry::Use(false), Label::Exe("game.exe".into())),
                (Entry::Pick, Label::Change),
                (Entry::Forget, Label::Remove),
                (Entry::Overlay, Label::Overlay),
                (Entry::Hotkeys, Label::Hotkeys),
                (Entry::Trainer, Label::Trainer)
            ]
        );
    }

    #[test]
    fn a_game_on_another_records_trainer_can_go_back_to_its_own() {
        let mut linked = game(install(Origin::Launcher(StoreId::parse("gog:1").unwrap())), None);
        let offer = model::Offer {
            id: Ref::parse("t:1").unwrap(),
            engine: model::EngineId::new("e").unwrap(),
            cheats: 1,
            builds: None,
            revision: None,
        };
        linked.trainer_from = Some(crate::library::Choice { offer, name: "T".into(), record: Some(Ref::parse("t:2").unwrap()) });
        assert_eq!(entries(&linked, None).0.last(), Some(&(Entry::OwnTrainer, Label::OwnTrainer)));
    }

    #[test]
    fn an_importing_engine_offers_its_import_and_the_removal_of_the_one_in_use_and_no_releases() {
        let mut imported = game(install(Origin::Launcher(StoreId::parse("gog:1").unwrap())), None);
        let offer = model::Offer {
            id: Ref::parse("t:1").unwrap(),
            engine: model::EngineId::new("e").unwrap(),
            cheats: 1,
            builds: None,
            revision: None,
        };
        imported.trainer_from = Some(crate::library::Choice { offer, name: "T".into(), record: None });
        imported.support = Support::NotChecked;
        let tables = SourceId::new("tables").unwrap();
        let kind = (tables.clone(), model::Text::Plain("Table".into()));
        let (all, _, engine) = entries(&imported, Some(&kind));
        let tail: Vec<Entry> = all.into_iter().skip(engine).map(|(entry, _)| entry).collect();
        assert_eq!(tail, [Entry::Import(tables), Entry::Unimport]);
    }

    #[test]
    fn a_game_with_a_trainer_ends_the_menu_with_its_releases() {
        let mut ready = game(install(Origin::Launcher(StoreId::parse("gog:1").unwrap())), None);
        assert!(entries(&ready, None).0.iter().all(|(entry, _)| *entry != Entry::Version));
        ready.support = Support::Ready;
        assert_eq!(entries(&ready, None).0.last(), Some(&(Entry::Version, Label::Version)));
    }
}
