//! The trainer each game uses (`selection.json`): the engine in use and each engine's choice, kept apart so going back
//! to one restores it, with the ones each replaced kept besides until removed. A release the user chose is the
//! session's, never kept.

use std::collections::BTreeMap;

use model::{EngineId, Ref};
use serde::{Deserialize, Serialize};

use super::{Choice, GameId, Links};
use crate::storage::{Paths, Stored};

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct File {
    games: BTreeMap<GameId, Selection>,
}

/// As text: a choice that does not parse is ignored.
#[derive(Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Selection {
    /// The engine in use; `None`: the one of the game's own trainer.
    #[serde(skip_serializing_if = "Option::is_none")]
    active: Option<String>,
    /// What each engine's choice names (`Choice::names`).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    choices: BTreeMap<String, String>,
    /// Each engine's other choices, newest first.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    kept: BTreeMap<String, Vec<String>>,
    /// An older build's trainer link, named the same way, until a listed trainer says its engine.
    #[serde(skip_serializing_if = "Option::is_none")]
    legacy: Option<String>,
}

impl Selection {
    /// Takes `other`'s engine in use when this one has none chosen, and each engine's choice where it has none; the
    /// rest of `other` is kept, after its own.
    fn absorb(&mut self, other: Selection) {
        if self.active.is_none() && self.legacy.is_none() {
            (self.active, self.legacy) = (other.active, other.legacy);
        }
        for (engine, choice) in other.choices {
            if self.choices.contains_key(&engine) {
                self.keep(&engine, choice, usize::MAX);
            } else {
                self.drop_kept(&engine, &choice);
                self.choices.insert(engine, choice);
            }
        }
        for (engine, kept) in other.kept {
            for choice in kept {
                self.keep(&engine, choice, usize::MAX);
            }
        }
    }

    fn take(&mut self, choice: &Choice) {
        let engine = choice.offer.engine.as_str();
        (self.active, self.legacy) = (Some(engine.into()), None);
        self.set_current(engine, choice.names().to_string());
    }

    /// Uses `names` on `engine`, the one it replaces kept first.
    fn set_current(&mut self, engine: &str, names: String) {
        self.drop_kept(engine, &names);
        if let Some(was) = self.choices.insert(engine.into(), names) {
            self.keep(engine, was, 0);
        }
    }

    /// Keeps `choice` at `at` (or last) among `engine`'s other choices, unless it is in use or kept.
    fn keep(&mut self, engine: &str, choice: String, at: usize) {
        if self.choices.get(engine) == Some(&choice) {
            return;
        }
        let kept = self.kept.entry(engine.into()).or_default();
        if !kept.contains(&choice) {
            kept.insert(at.min(kept.len()), choice);
        }
    }

    /// Where `names` was among `engine`'s kept ones, once dropped.
    fn drop_kept(&mut self, engine: &str, names: &str) -> Option<usize> {
        let kept = self.kept.get_mut(engine)?;
        let at = kept.iter().position(|kept| kept == names);
        kept.retain(|kept| kept != names);
        if kept.is_empty() {
            self.kept.remove(engine);
        }
        at
    }

    /// Drops `names` from `engine`: in use, the newest kept takes its place. Where it was.
    fn remove(&mut self, engine: &str, names: &str) -> Option<Was> {
        if self.choices.get(engine).is_some_and(|choice| choice == names) {
            match self.kept.get(engine).and_then(|kept| kept.first()).cloned() {
                Some(next) => {
                    self.drop_kept(engine, &next);
                    self.choices.insert(engine.into(), next);
                }
                None => {
                    self.choices.remove(engine);
                }
            }
            return Some(Was::InUse);
        }
        self.drop_kept(engine, names).map(Was::Kept)
    }
}

/// Where a removed choice was: in use, or at an index among the kept.
enum Was {
    InUse,
    Kept(usize),
}

/// A game's selection as the list resolves it.
#[derive(Default)]
pub struct Chosen {
    /// The engine in use; `None`: the one of the game's own trainer.
    pub active: Option<EngineId>,
    /// Each engine's choice in use, then its others, newest first.
    pub engines: Vec<(EngineId, Option<Ref>, Vec<Ref>)>,
}

/// A choice taken off a game, for `Selections::restore`.
pub struct Removed {
    game: GameId,
    engine: String,
    names: String,
    was: Was,
}

impl Removed {
    pub fn game(&self) -> &GameId {
        &self.game
    }

    /// The engine it was taken off.
    pub fn engine(&self) -> Option<EngineId> {
        EngineId::new(&self.engine)
    }
}

pub struct Selections(Stored<File>);

impl Selections {
    /// The first load takes `trainer-links.json`'s links as pending; saved with the first change.
    pub fn load(paths: &Paths) -> Self {
        let first = !paths.selection().exists();
        let mut stored = Stored::<File>::load(paths.selection());
        if first {
            // One that does not parse would hold a moved install's own back (`absorb`).
            let valid = Links::older_trainers(paths).into_iter().filter(|(_, link)| Ref::parse(link).is_some());
            let pending = valid.map(|(game, link)| (game, Selection { legacy: Some(link), ..Default::default() }));
            stored.get_mut().games.extend(pending);
        }
        Self(stored)
    }

    pub fn chosen(&self, game: &GameId) -> Chosen {
        let Some(selection) = self.0.games.get(game) else { return Chosen::default() };
        let engines = selection.choices.keys().chain(selection.kept.keys().filter(|engine| !selection.choices.contains_key(*engine)));
        let parse = |list: &[String]| list.iter().filter_map(|names| Ref::parse(names)).collect();
        let engines = engines.filter_map(|engine| {
            let current = selection.choices.get(engine).and_then(|names| Ref::parse(names));
            Some((EngineId::new(engine)?, current, parse(selection.kept.get(engine).map_or(&[], Vec::as_slice))))
        });
        Chosen { active: selection.active.as_deref().and_then(EngineId::new), engines: engines.collect() }
    }

    /// Uses `choice` for `game`, the one it replaces kept. Saved at once.
    pub fn choose(&mut self, game: &GameId, choice: &Choice) {
        self.edit(game, |selection| selection.take(choice));
    }

    /// Uses `game`'s own trainer again: its engine (`engine`, `None` without one) in use, that engine's choice
    /// forgotten; the other engines' stay.
    pub fn own(&mut self, game: &GameId, engine: Option<&EngineId>) {
        self.edit(game, |selection| {
            if let Some(engine) = engine {
                selection.choices.remove(engine.as_str());
            }
            (selection.active, selection.legacy) = (None, None);
        });
    }

    /// Uses `engine`'s choice for `game`, or none when it has none.
    pub fn activate(&mut self, game: &GameId, engine: &EngineId) {
        self.edit(game, |selection| selection.active = Some(engine.as_str().into()));
    }

    /// Takes `trainer` (`Choice::names`) off `game`'s `engine`: in use, its newest other takes its place.
    pub fn remove(&mut self, game: &GameId, engine: &EngineId, trainer: &Ref) -> Option<Removed> {
        let (engine, names) = (engine.as_str().to_owned(), trainer.to_string());
        let mut was = None;
        self.edit(game, |selection| was = selection.remove(&engine, &names));
        Some(Removed { game: game.clone(), engine, names, was: was? })
    }

    /// Puts a removed choice back where it was.
    pub fn restore(&mut self, removed: Removed) {
        let Removed { game, engine, names, was } = removed;
        self.edit(&game, |selection| match was {
            Was::Kept(at) => selection.keep(&engine, names, at),
            Was::InUse => selection.set_current(&engine, names),
        });
    }

    /// Takes `trainer` off every game, pending links too; saved when one held it.
    pub fn purge(&mut self, trainer: &Ref) {
        let names = trainer.to_string();
        let holds = |selection: &Selection| {
            selection.legacy.as_ref() == Some(&names)
                || selection.choices.values().chain(selection.kept.values().flatten()).any(|choice| *choice == names)
        };
        if !self.0.games.values().any(holds) {
            return;
        }
        self.0.edit(|file| {
            for selection in file.games.values_mut() {
                let engines: Vec<String> = selection.choices.keys().chain(selection.kept.keys()).cloned().collect();
                for engine in engines {
                    selection.remove(&engine, &names);
                }
                selection.legacy.take_if(|legacy| *legacy == names);
            }
            file.games.retain(|_, selection| *selection != Selection::default());
        });
    }

    /// An older build's links include games missing from the current scan.
    pub(super) fn resolve(&mut self, catalog: &[model::Game], imports: &[model::Imported]) {
        let pending: Vec<_> =
            self.0.games.iter().filter_map(|(game, selection)| Some((game, Ref::parse(selection.legacy.as_deref()?)?))).collect();
        let listed = super::choice::lookup(catalog, imports, pending.iter().map(|(_, link)| link));
        let found: Vec<(GameId, Choice)> =
            pending.into_iter().filter_map(|(game, link)| Some((game.clone(), listed.get(&link)?))).collect();
        if !found.is_empty() {
            self.0.edit(|file| {
                for (game, choice) in &found {
                    file.games.entry(game.clone()).or_default().take(choice);
                }
            });
        }
    }

    /// Takes each game's selection to the row its key moved to (`Library::moved_to`), merged with the row's own.
    pub fn moved(&mut self, moved_to: impl Fn(&GameId) -> Option<GameId>) {
        let moves: Vec<(GameId, GameId)> = self.0.games.keys().filter_map(|key| Some((key.clone(), moved_to(key)?))).collect();
        if moves.is_empty() {
            return;
        }
        self.0.edit(|file| {
            for (from, to) in moves {
                if let Some(selection) = file.games.remove(&from) {
                    file.games.entry(to).or_default().absorb(selection);
                }
            }
        });
    }

    /// Changes `game`'s selection and saves it; one left empty goes.
    fn edit(&mut self, game: &GameId, change: impl FnOnce(&mut Selection)) {
        self.0.edit(|file| {
            let selection = file.games.entry(game.clone()).or_default();
            change(selection);
            if *selection == Selection::default() {
                file.games.remove(game);
            }
        });
    }

    /// The choice in use, else the pending link.
    pub(super) fn in_use(&self, game: &GameId) -> Option<Ref> {
        let selection = self.0.games.get(game)?;
        let active = selection.active.as_ref().and_then(|engine| selection.choices.get(engine));
        active.or(selection.legacy.as_ref()).and_then(|names| Ref::parse(names))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A record's trainer with `record`, else an import.
    fn choice(id: &str, engine: &str, record: Option<&str>) -> Choice {
        let offer = model::Offer {
            id: Ref::parse(id).unwrap(),
            engine: model::EngineId::new(engine).unwrap(),
            cheats: 1,
            builds: None,
            revision: None,
        };
        Choice { offer, name: "".into(), record: record.and_then(Ref::parse) }
    }

    #[test]
    fn each_engine_keeps_its_choice_and_going_back_to_its_own_forgets_only_the_one_in_use() {
        let dir = std::env::temp_dir().join(format!("impulse-selection-{}", std::process::id()));
        let paths = Paths::new(dir.clone());
        let game = GameId::parse("store:steam:1@c:\\g").unwrap();
        // A record that shares another's trainer is kept as itself.
        let (borrowed, table) = (choice("wand:2", "wand", Some("wand:5")), choice("tables:a", "cheat-engine", None));
        let mut selections = Selections::load(&paths);
        selections.choose(&game, &borrowed);
        selections.choose(&game, &table);
        assert_eq!(Selections::load(&paths).in_use(&game), Ref::parse("tables:a"), "the last engine's, kept");
        selections.choose(&game, &borrowed);
        assert_eq!(selections.in_use(&game), Ref::parse("wand:5"), "back to the other engine's choice");
        selections.own(&game, Some(&model::EngineId::new("wand").unwrap()));
        assert_eq!(selections.in_use(&game), None, "its own");
        let saved = std::fs::read_to_string(paths.selection()).unwrap();
        assert!(saved.contains("tables:a") && !saved.contains("wand:5"), "the one in use went, the table stayed: {saved}");

        // A row whose own has nothing in use takes a moved one's, keeping its other choices.
        let moved = GameId::parse("store:steam:1@c:\\h").unwrap();
        selections.choose(&moved, &borrowed);
        selections.moved(|key| (key == &moved).then(|| game.clone()));
        assert_eq!(selections.in_use(&game), Ref::parse("wand:5"));
        selections.choose(&game, &table);
        assert_eq!(selections.in_use(&game), Ref::parse("tables:a"), "the table kept");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_older_links_file_is_pending_until_its_offer_is_listed_then_kept_with_its_engine() {
        let dir = std::env::temp_dir().join(format!("impulse-selection-old-{}", std::process::id()));
        let paths = Paths::new(dir.clone());
        std::fs::create_dir_all(&dir).unwrap();
        let old = r#"{"version": 2, "links": {"wand:1": "wand:2", "store:steam:3@c:\\g": "tables:a"}}"#;
        std::fs::write(paths.trainer_links(), old).unwrap();
        let (record, row) = (GameId::parse("wand:1").unwrap(), GameId::parse("store:steam:3@c:\\g").unwrap());
        let mut selections = Selections::load(&paths);
        assert_eq!(selections.in_use(&record), Ref::parse("wand:2"), "pending, already in use");
        assert!(!paths.selection().exists(), "nothing saved before a change");
        let mut listed = super::super::tests::record("wand:2", "t", "steam:2", Some(&[1]));
        listed.trainer.as_mut().unwrap().engine = model::EngineId::new("wand").unwrap();
        selections.resolve(&[listed], &[]);
        selections.moved(|key| (key == &record).then(|| GameId::parse("store:steam:9@c:\\h").unwrap()));
        let saved = std::fs::read_to_string(paths.selection()).unwrap();
        assert!(saved.contains(r#""wand": "wand:2""#) && saved.contains(r#""legacy": "tables:a""#), "{saved}");
        let selections = Selections::load(&paths);
        assert_eq!(selections.in_use(&GameId::parse("store:steam:9@c:\\h").unwrap()), Ref::parse("wand:2"), "moved with its row");
        assert_eq!(selections.in_use(&row), Ref::parse("tables:a"), "still pending");
        assert_eq!(std::fs::read_to_string(paths.trainer_links()).unwrap(), old, "the older file left as it is");
        std::fs::write(paths.trainer_links(), r#"{"links": {"wand:5": "wand:6"}}"#).unwrap();
        assert_eq!(Selections::load(&paths).in_use(&GameId::parse("wand:5").unwrap()), None, "read on the first load only");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Each engine's in use, then its kept ones, as names.
    fn listed(selections: &Selections, game: &GameId) -> Vec<(String, Option<String>, Vec<String>)> {
        let names = |id: &Ref| id.to_string();
        let chosen = selections.chosen(game).engines.into_iter();
        chosen
            .map(|(engine, current, kept)| (engine.as_str().to_owned(), current.as_ref().map(names), kept.iter().map(names).collect()))
            .collect()
    }

    #[test]
    fn a_new_table_keeps_the_one_it_replaces_and_removing_the_one_in_use_brings_the_newest_back_until_undone() {
        let dir = std::env::temp_dir().join(format!("impulse-selection-kept-{}", std::process::id()));
        let paths = Paths::new(dir.clone());
        let game = GameId::parse("store:steam:1@c:\\g").unwrap();
        let ce = model::EngineId::new("ce").unwrap();
        let table = |id: &str| choice(id, "ce", None);
        let mut selections = Selections::load(&paths);
        for id in ["tables:a", "tables:b", "tables:c", "tables:a"] {
            selections.choose(&game, &table(id));
        }
        let kept =
            |current: &str, kept: &[&str]| vec![("ce".to_owned(), Some(current.to_owned()), kept.iter().map(|k| k.to_string()).collect())];
        assert_eq!(listed(&selections, &game), kept("tables:a", &["tables:c", "tables:b"]), "newest first, none twice");

        let removed = selections.remove(&game, &ce, &Ref::parse("tables:a").unwrap()).unwrap();
        assert_eq!(listed(&Selections::load(&paths), &game), kept("tables:c", &["tables:b"]), "the newest kept takes its place, saved");
        selections.restore(removed);
        assert_eq!(listed(&selections, &game), kept("tables:a", &["tables:c", "tables:b"]), "undone where it was");
        let removed = selections.remove(&game, &ce, &Ref::parse("tables:b").unwrap()).unwrap();
        selections.restore(removed);
        assert_eq!(listed(&selections, &game), kept("tables:a", &["tables:c", "tables:b"]));
        assert!(selections.remove(&game, &ce, &Ref::parse("tables:z").unwrap()).is_none(), "not held: nothing to undo");

        selections.purge(&Ref::parse("tables:a").unwrap());
        selections.purge(&Ref::parse("tables:c").unwrap());
        assert_eq!(listed(&selections, &game), kept("tables:b", &[]));
        selections.remove(&game, &ce, &Ref::parse("tables:b").unwrap());
        assert_eq!(selections.chosen(&game).active, Some(ce), "the engine stays in use with none");
        assert!(listed(&selections, &game).is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_moved_rows_choices_join_the_rows_own_after_them_and_none_is_lost() {
        let dir = std::env::temp_dir().join(format!("impulse-selection-merge-{}", std::process::id()));
        let paths = Paths::new(dir.clone());
        let (row, moved) = (GameId::parse("store:steam:1@c:\\g").unwrap(), GameId::parse("store:steam:1@d:\\g").unwrap());
        let mut selections = Selections::load(&paths);
        for (game, id) in [(&row, "tables:a"), (&moved, "tables:b"), (&moved, "tables:c"), (&moved, "tables:a")] {
            selections.choose(game, &choice(id, "ce", None));
        }
        selections.moved(|key| (key == &moved).then(|| row.clone()));
        let names = |list: &[&str]| list.iter().map(|k| k.to_string()).collect::<Vec<_>>();
        assert_eq!(listed(&selections, &row), [("ce".to_owned(), Some("tables:a".to_owned()), names(&["tables:c", "tables:b"]))]);

        // The row's own engine in use: it takes the moved one's engine, its own table stays in use, none twice.
        let (row, moved) = (GameId::parse("store:steam:2@c:\\g").unwrap(), GameId::parse("store:steam:2@d:\\g").unwrap());
        let wand = choice("wand:2", "wand", Some("wand:2"));
        for id in ["tables:a", "tables:b"] {
            selections.choose(&row, &choice(id, "ce", None));
        }
        selections.choose(&row, &wand);
        selections.own(&row, Some(&wand.offer.engine));
        selections.choose(&moved, &choice("tables:a", "ce", None));
        selections.moved(|key| (key == &moved).then(|| row.clone()));
        assert_eq!(listed(&selections, &row), [("ce".to_owned(), Some("tables:b".to_owned()), names(&["tables:a"]))]);
        assert_eq!(selections.chosen(&row).active.map(|engine| engine.as_str().to_owned()).as_deref(), Some("ce"));

        // Its own trainer again forgets its engine's choice only.
        selections.choose(&row, &wand);
        selections.activate(&row, &model::EngineId::new("ce").unwrap());
        selections.own(&row, Some(&model::EngineId::new("wand").unwrap()));
        assert_eq!(listed(&selections, &row), [("ce".to_owned(), Some("tables:b".to_owned()), names(&["tables:a"]))]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
