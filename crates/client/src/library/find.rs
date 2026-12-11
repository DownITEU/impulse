//! The search: a row per listed game and per title with a trainer the list does not hold, ranked as the user types.

use std::collections::{HashMap, HashSet};

use model::Ref;

use super::{Game, GameId, Library, Title, by_name, facts, one_install, sources, store_of, title};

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
        let installs: Vec<_> = self.games.iter().filter_map(|game| Some((game.record.as_deref()?, one_install(game)))).collect();
        // The records each listed game's install stands for, by that game's record: its other games and editions.
        let mut held = HashMap::<&Ref, Vec<&model::Game>>::new();
        let shown: HashMap<&GameId, &Ref> = self.games.iter().filter_map(|game| Some((&game.id, game.record_id()?))).collect();
        for record in self.catalog.iter() {
            let holder = self.row_of(&record.id).and_then(|row| shown.get(row).copied());
            for (source, same) in &installs {
                if holder == Some(&source.id) || same(record) {
                    held.entry(&source.id).or_default().push(record);
                }
            }
        }
        let held_titles = held.values().flatten().map(|record| title(record));
        let listed_titles: HashSet<Title> =
            self.games.iter().filter_map(|game| game.record.as_deref()).map(title).chain(held_titles).collect();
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
            let local = installs().find(|install| sources::exe(install).is_none()).or_else(|| installs().next());
            let name = facts::name(record, local);
            let mut text = record.map_or_else(|| name.to_lowercase(), search);
            // The other titles its install stands for have no row: their names find this one.
            for other in record.and_then(|record| held.get(&record.id)).into_iter().flatten() {
                if record.is_some_and(|record| title(other) != title(record)) {
                    text.push('\n');
                    text.push_str(&search(other));
                }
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

/// The rows `query` finds, by index, best first: a name it starts, a word of a name it starts, a name holding it,
/// another name holding it; listed games first among equals, then by name. None for a blank query. `key`: a row's
/// search text, as `Find::search`, and whether it is listed.
pub fn rank<T>(rows: &[T], query: &str, key: impl Fn(&T) -> (&str, bool)) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    let class = |search: &str| {
        let (name, terms) = search.split_once('\n').unwrap_or((search, ""));
        if name.starts_with(&query) {
            Some(0)
        } else if name.split(|c: char| !c.is_alphanumeric()).any(|word| word.starts_with(&query)) {
            Some(1)
        } else if name.contains(&query) {
            Some(2)
        } else {
            terms.contains(&query).then_some(3)
        }
    };
    let mut ranked: Vec<(u8, bool, usize)> = rows
        .iter()
        .enumerate()
        .filter_map(|(at, row)| {
            let (search, listed) = key(row);
            Some((class(search)?, !listed, at))
        })
        .collect();
    ranked.sort_unstable();
    ranked.into_iter().map(|(.., at)| at).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(search: &str, listed: bool) -> (&str, bool) {
        (search, listed)
    }

    fn rank(finds: &[(&str, bool)], query: &str) -> Vec<usize> {
        super::rank(finds, query, |&(search, listed)| (search, listed))
    }

    #[test]
    fn a_name_it_starts_ranks_over_a_word_a_word_over_a_part_and_another_name_last() {
        let finds = [
            find("gears 5", false),
            find("gears of war 4\ngow4\ngears 4", false),
            find("hogwarts legacy", false),
            find("war gears", false),
            find("alpha\nwar", false),
        ];
        assert_eq!(rank(&finds, "gears"), [0, 1, 3]);
        assert_eq!(rank(&finds, "war"), [3, 1, 2, 4]);
        assert_eq!(rank(&finds, "gow"), [1]);
        assert_eq!(rank(&finds, "  "), Vec::<usize>::new());
    }

    #[test]
    fn a_listed_game_comes_first_among_equals() {
        let finds = [find("doom", false), find("doom eternal", true)];
        assert_eq!(rank(&finds, "DOOM"), [1, 0]);
    }

    #[test]
    fn a_leading_the_does_not_count_in_the_order() {
        let mut names = ["the witcher 3", "theme hospital", "tetris", "the forest", "witcher"];
        names.sort_by(|a, b| by_name(a, b));
        assert_eq!(names, ["the forest", "tetris", "theme hospital", "witcher", "the witcher 3"]);
    }
}
