//! The trainer each game uses (`selection.json`): the engine in use and each engine's choice, kept apart so going back
//! to one restores it. A release the user chose is the session's, never kept.

use std::{collections::BTreeMap, mem};

use model::Ref;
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
    /// The engine whose choice is in use; `None`: the game's own trainer.
    #[serde(skip_serializing_if = "Option::is_none")]
    active: Option<String>,
    /// What each engine's choice names (`Choice::names`).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    choices: BTreeMap<String, String>,
    /// An older build's trainer link, named the same way, until a listed trainer says its engine.
    #[serde(skip_serializing_if = "Option::is_none")]
    legacy: Option<String>,
}

impl Selection {
    /// Takes `other`'s when this one has none in use; either way the choices of engines without one.
    fn absorb(&mut self, mut other: Selection) {
        if self.active.is_none() && self.legacy.is_none() {
            mem::swap(self, &mut other);
        }
        for (engine, choice) in other.choices {
            self.choices.entry(engine).or_insert(choice);
        }
    }

    fn take(&mut self, choice: &Choice) {
        let engine = choice.offer.engine.as_str();
        (self.active, self.legacy) = (Some(engine.into()), None);
        self.choices.insert(engine.into(), choice.names().to_string());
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

    /// What `game` uses in place of its own trainer (`Choice::names`): the active engine's, else an older build's link.
    pub fn chosen(&self, game: &GameId) -> Option<Ref> {
        let selection = self.0.games.get(game)?;
        let active = selection.active.as_ref().and_then(|engine| selection.choices.get(engine));
        active.or(selection.legacy.as_ref()).and_then(|offer| Ref::parse(offer))
    }

    /// Uses `choice` for `game`; `None`: its own trainer again, the choice in use forgotten. Saved at once.
    pub fn choose(&mut self, game: &GameId, choice: Option<&Choice>) {
        self.0.edit(|file| {
            let selection = file.games.entry(game.clone()).or_default();
            match choice {
                Some(choice) => selection.take(choice),
                None => {
                    if let Some(active) = selection.active.take() {
                        selection.choices.remove(&active);
                    }
                    selection.legacy = None;
                }
            }
            if *selection == Selection::default() {
                file.games.remove(game);
            }
        });
    }

    /// Gives each older build's link the engine of the trainer `listed` finds for it; saved when one resolves.
    pub fn resolve(&mut self, listed: impl Fn(&Ref) -> Option<Choice>) {
        let pending = self.0.games.iter().filter_map(|(game, selection)| Some((game, Ref::parse(selection.legacy.as_deref()?)?)));
        let found: Vec<(GameId, Choice)> = pending.filter_map(|(game, link)| Some((game.clone(), listed(&link)?))).collect();
        if !found.is_empty() {
            self.0.edit(|file| {
                for (game, choice) in &found {
                    file.games.entry(game.clone()).or_default().take(choice);
                }
            });
        }
    }

    /// Takes each game's selection to the row its key moved to (`Library::moved_to`); the row's own in use stays.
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
        selections.choose(&game, Some(&borrowed));
        selections.choose(&game, Some(&table));
        assert_eq!(Selections::load(&paths).chosen(&game), Ref::parse("tables:a"), "the last engine's, kept");
        selections.choose(&game, Some(&borrowed));
        assert_eq!(selections.chosen(&game), Ref::parse("wand:5"), "back to the other engine's choice");
        selections.choose(&game, None);
        assert_eq!(selections.chosen(&game), None, "its own");
        let saved = std::fs::read_to_string(paths.selection()).unwrap();
        assert!(saved.contains("tables:a") && !saved.contains("wand:5"), "the one in use went, the table stayed: {saved}");

        // A row whose own has nothing in use takes a moved one's, keeping its other choices.
        let moved = GameId::parse("store:steam:1@c:\\h").unwrap();
        selections.choose(&moved, Some(&borrowed));
        selections.moved(|key| (key == &moved).then(|| game.clone()));
        assert_eq!(selections.chosen(&game), Ref::parse("wand:5"));
        selections.choose(&game, Some(&table));
        assert_eq!(selections.chosen(&game), Ref::parse("tables:a"), "the table kept");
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
        assert_eq!(selections.chosen(&record), Ref::parse("wand:2"), "pending, already in use");
        assert!(!paths.selection().exists(), "nothing saved before a change");
        selections.resolve(|link| (link.id() == "2").then(|| choice("wand:2", "wand", Some("wand:2"))));
        selections.moved(|key| (key == &record).then(|| GameId::parse("store:steam:9@c:\\h").unwrap()));
        let saved = std::fs::read_to_string(paths.selection()).unwrap();
        assert!(saved.contains(r#""wand": "wand:2""#) && saved.contains(r#""legacy": "tables:a""#), "{saved}");
        let selections = Selections::load(&paths);
        assert_eq!(selections.chosen(&GameId::parse("store:steam:9@c:\\h").unwrap()), Ref::parse("wand:2"), "moved with its row");
        assert_eq!(selections.chosen(&row), Ref::parse("tables:a"), "still pending");
        assert_eq!(std::fs::read_to_string(paths.trainer_links()).unwrap(), old, "the older file left as it is");
        std::fs::write(paths.trainer_links(), r#"{"links": {"wand:5": "wand:6"}}"#).unwrap();
        assert_eq!(Selections::load(&paths).chosen(&GameId::parse("wand:5").unwrap()), None, "read on the first load only");
        let _ = std::fs::remove_dir_all(dir);
    }
}
