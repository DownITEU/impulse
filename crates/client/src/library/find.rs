//! The search: a row per listed game and per title with a trainer the list does not hold, ranked as the user types.

use std::collections::{HashMap, HashSet};

use model::Ref;

use super::{Game, GameId, Library, Title, by_name, facts, one_install, store_of, title};

/// A row of the search.
pub struct Find {
    /// The listed game it opens; `None`: the record `at`, not installed.
    pub row: Option<GameId>,
    /// Its record, into `Library::catalog`; `None` for a listed game no catalog names.
    pub at: Option<usize>,
    pub name: String,
    /// The store as printed, or empty.
    pub store: String,
    /// Lower case: the name, then each of the title's other names and those of the titles its install stands for, a line
    /// each.
    pub search: String,
}

impl Find {
    fn name(&self) -> &str {
        self.search.split('\n').next().unwrap_or_default()
    }
}

impl Library {
    /// The search's rows by name: each listed game, then for each other title with a trainer its Steam record, else
    /// its first with a trainer. A title with a record of a listed install is that install's: the game stands for it.
    pub fn finds(&self) -> Vec<Find> {
        let listed: HashSet<&Ref> = self.games.iter().filter_map(|game| game.record_id()).collect();
        let installs: Vec<_> =
            self.games.iter().filter_map(|game| Some((&game.id, title(game.record.as_deref()?), one_install(game)))).collect();
        let mut listed_titles: HashSet<Title> = installs.iter().map(|(_, title, _)| *title).collect();
        let mut held = HashMap::<&GameId, Vec<&model::Game>>::new();
        for record in self.catalog.iter().filter(|record| !listed_titles.contains(&title(record))) {
            if let Some(id) = self.row_of(&record.id) {
                held.entry(id).or_default().push(record);
                continue;
            }
            // Two copies of one title may share an edition's name. Two different titles must not.
            let owners = installs.iter().filter(|(_, _, same)| same(record));
            if let Some((_, first, _)) = owners.clone().next()
                && owners.clone().all(|(_, other, _)| first == other)
            {
                for (id, _, _) in owners {
                    held.entry(id).or_default().push(record);
                }
            }
        }
        listed_titles.extend(held.values().flatten().map(|record| title(record)));
        let steam = |at: usize| self.catalog[at].store_ids.iter().any(|id| id.steam_app().is_some());
        let (mut titles, mut at_of) = (HashMap::<Title, usize>::new(), HashMap::<&Ref, usize>::new());
        for (at, record) in self.catalog.iter().enumerate() {
            if listed.contains(&record.id) {
                at_of.insert(&record.id, at);
            } else if record.trainer.is_some() && !listed_titles.contains(&title(record)) {
                let best = titles.entry(title(record)).or_insert(at);
                if !steam(*best) && steam(at) {
                    *best = at;
                }
            }
        }
        let row = |game: &Game| {
            let record = game.record.as_deref();
            // Its launcher's install names it, as when the row was made; a picked one only when there is none.
            let installs = || [&game.install, &game.other].into_iter().flatten().map(|found| &found.install);
            let local = installs().find(|install| !install.origin.is_picked()).or_else(|| installs().next());
            let name = facts::name(record, local);
            let mut text = record.map_or_else(|| name.to_lowercase(), search);
            for other in held.get(&game.id).into_iter().flatten() {
                text.push('\n');
                text.push_str(&search(other));
            }
            let store = game.store.as_deref().map(str::to_owned).or_else(|| record.map(store_of)).unwrap_or_default();
            Find { row: Some(game.id.clone()), at: record.and_then(|record| at_of.get(&record.id).copied()), name, store, search: text }
        };
        let unlisted = titles.into_values().map(|at| {
            let record = &self.catalog[at];
            Find { row: None, at: Some(at), name: record.name.clone(), store: store_of(record), search: search(record) }
        });
        let mut finds: Vec<Find> = self.games.iter().map(|game| row(game)).chain(unlisted).collect();
        finds.sort_by(|a, b| by_name(a.name(), b.name()).then(a.at.cmp(&b.at)));
        finds
    }
}

fn search(record: &model::Game) -> String {
    let mut search = record.name.to_lowercase();
    for term in &record.terms {
        search.push('\n');
        search.push_str(&term.to_lowercase());
    }
    search
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_leading_the_does_not_count_in_the_order() {
        let mut names = ["the witcher 3", "theme hospital", "tetris", "the forest", "witcher"];
        names.sort_by(|a, b| by_name(a, b));
        assert_eq!(names, ["the forest", "tetris", "theme hospital", "witcher", "the witcher 3"]);
    }
}
