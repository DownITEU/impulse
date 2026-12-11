//! The game list: every installed game with what the app shows about it.

mod facts;
mod find;
mod id;
mod installs;
mod land;
mod links;
mod picked;
mod rows;
mod selection;
pub mod sources;
pub mod titles;

use std::{cmp::Ordering, collections::HashMap, iter, mem, path::Path, sync::Arc};

use launchers::Found;
use model::{Imported, Install, MapOffer, Match, Offer, Origin, Ref, SourceId};

pub use find::{Find, rank};
pub use id::GameId;
pub use land::Landing;
pub use links::Links;
pub use picked::{Picked, PickedSnapshot};
pub use rows::{Installs, browse, kept, scan};
pub use selection::Selections;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, PartialEq)]
pub enum Support {
    Ready,
    /// The installed build is newer than the trainer knows.
    UpdatePending,
    /// There is a trainer, but the game version could not be read.
    Unverified,
    /// The trainer names no builds, so none is checked.
    NotChecked,
    NoTrainer,
}

/// What a trainer copy was asked for: it is asked for again when any of it changes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stamp {
    /// The trainer in use, its own record's or the one the user chose.
    pub trainer: Option<Ref>,
    pub revision: Option<String>,
    /// The installed build.
    pub build: Option<u32>,
    /// The release the user chose, in place of the one that fits the build; set by whoever asks, never by the library.
    pub version: Option<String>,
}

#[derive(Clone)]
pub struct Game {
    pub id: GameId,
    /// Upper case, as the app prints it.
    pub name: Arc<str>,
    /// Lower case, for the filter.
    pub search: String,
    /// The launcher's name in upper case; `None` for a picked executable.
    pub store: Option<Arc<str>>,
    pub support: Support,
    pub mods: u32,
    pub stamp: Stamp,
    pub hero: Option<String>,
    pub thumbnail: Option<String>,
    /// The catalog's record it shows, for asking for the trainer and the maps; `None`: no catalog names the install.
    pub record: Option<Arc<model::Game>>,
    /// The trainer used instead of its own, as the user chose (`Library::relink`).
    pub trainer_from: Option<Choice>,
    /// The title's other releases with a trainer, one per trainer, other than its own's.
    pub others: Vec<Release>,
    /// The install in use, with the records it is: a launcher's, or an executable the user picked; `None` for a
    /// catalog game (`browse`).
    pub install: Option<Found>,
    /// The other one, when the game has both.
    pub other: Option<Found>,
    /// The install's page in its launcher: the launcher's name and the URI.
    pub page: Option<(&'static str, String)>,
    /// Where to get a game not installed: a store as printed and its page, one per store of the title (`browse`).
    pub stores: Vec<(String, String)>,
}

impl Game {
    pub fn installed(&self) -> bool {
        self.install.is_some()
    }

    /// Whether `exe` sits in one of the game's install folders.
    pub fn runs_from(&self, exe: &Path) -> bool {
        let installs = [&self.install, &self.other].into_iter().flatten().map(|found| &found.install);
        installs.flat_map(|install| iter::once(&install.location).chain(&install.alternates)).any(|dir| exe.starts_with(dir))
    }

    pub fn record_id(&self) -> Option<&Ref> {
        self.record.as_ref().map(|record| &record.id)
    }

    /// Its record's maps.
    pub fn maps(&self) -> &[MapOffer] {
        self.record.as_ref().map_or(&[], |record| &record.maps)
    }

    /// The folder of the install in use.
    pub fn location(&self) -> Option<&Path> {
        self.install.as_ref().map(|found| found.install.location.as_path())
    }

    /// What the trainer's record reads of the install in use: the chosen record's when the install is one of its, else
    /// the shown one's.
    pub fn matched(&self) -> Option<&Match> {
        let matches = &self.install.as_ref()?.matches;
        let chosen = self.trainer_from.as_ref().and_then(|from| from.record.as_ref());
        chosen.and_then(|record| matches.iter().find(|matched| matched.record == *record)).or(matches.first())
    }

    /// What a run starts: the install in use and what the trainer's record reads of it.
    pub fn target(&self) -> Option<(Install, Option<Match>)> {
        Some((self.install.as_ref()?.install.clone(), self.matched().cloned()))
    }

    /// The records its installs are.
    fn matches(&self) -> impl Iterator<Item = &Match> {
        [&self.install, &self.other].into_iter().flatten().flat_map(|found| &found.matches)
    }

    /// The trainer in use: the chosen one, else its own.
    pub fn offer(&self) -> Option<&Offer> {
        self.trainer_from.as_ref().map_or_else(|| self.record.as_ref()?.trainer.as_ref(), |from| Some(&from.offer))
    }

    /// What a trainer link names for the trainer in use: its record, else the import's offer; `None` without one.
    pub fn trainer_link(&self) -> Option<&Ref> {
        match &self.trainer_from {
            Some(from) => Some(from.names()),
            None => self.record.as_ref().filter(|record| record.trainer.is_some()).map(|record| &record.id),
        }
    }

    /// Uses `from`'s trainer, or with `None` its own.
    pub fn retrain(&mut self, from: Option<Choice>) {
        self.trainer_from = from;
        self.judge();
    }

    fn switch(&mut self) {
        if let (Some(install), Some(other)) = (&mut self.install, &mut self.other) {
            mem::swap(install, other);
            self.judge();
        }
    }

    /// Uses `picked`, an executable the user picked; the launcher's install stays as the other.
    fn pick(&mut self, picked: Found) {
        let previous = [self.install.replace(picked), self.other.take()];
        self.other = previous.into_iter().flatten().find(|found| sources::exe(&found.install).is_none());
        self.judge();
    }

    /// Forgets the picked executable. `false`: it was the only install.
    fn unpick(&mut self) -> bool {
        if self.install.as_ref().and_then(|found| sources::exe(&found.install)).is_some() {
            let Some(launcher) = self.other.take() else { return false };
            self.install = Some(launcher);
            self.judge();
        }
        self.other = None;
        true
    }

    /// What follows from the install and the trainer in use: the store, the build's support, the mods, the stamp.
    fn judge(&mut self) {
        let build = self.matched().and_then(|matched| matched.build);
        let (offer, borrowed) = (self.offer(), self.trainer_from.is_some());
        let support = match (offer.map(|offer| offer.builds.as_deref()), build) {
            (None, _) => Support::NoTrainer,
            (Some(None), _) => Support::NotChecked,
            (Some(Some(builds)), Some(build)) if builds.contains(&build) => Support::Ready,
            // Another store's builds are not an update of this one.
            (Some(_), Some(_)) if !borrowed => Support::UpdatePending,
            (Some(_), _) => Support::Unverified,
        };
        let mods = offer.map_or(0, |offer| offer.cheats);
        self.stamp = Stamp {
            trainer: offer.map(|offer| offer.id.clone()),
            revision: offer.and_then(|offer| offer.revision.clone()),
            build,
            version: None,
        };
        (self.support, self.mods) = (support, mods);
        let origin = self.install.as_ref().map(|found| &found.install.origin);
        self.store = origin.map_or_else(|| self.record.as_deref().map(|record| store_of(record).into()), store);
        self.page = origin.and_then(Origin::store_id).and_then(launchers::page);
    }
}

pub struct Library {
    /// Shared, so a view holds one while it draws.
    pub games: Vec<Arc<Game>>,
    /// Titles with a trainer among all the source's games.
    pub trainers: usize,
    /// The source's games the list was made of: where a game may take another record's trainer from.
    pub catalog: Arc<Vec<model::Game>>,
    /// Each record its rows hold, to the row it shows in (`row_of`).
    by_record: HashMap<Ref, GameId>,
    /// Picks kept by an older key, with the row each went to: `Picked::moved` follows.
    pub picks_moved: Vec<(GameId, GameId)>,
    /// Installs that moved since the last kept scan, by id (`installs::moved`).
    installs_moved: Vec<(GameId, GameId)>,
}

/// Another record of a game's title, whose trainer the game may use instead of its own.
#[derive(Clone)]
pub struct Release {
    pub record: Arc<model::Game>,
    /// Its store, as the app prints it.
    pub store: Arc<str>,
}

impl Release {
    fn of(record: &model::Game) -> Self {
        Self { store: store_of(record).into(), record: Arc::new(record.clone()) }
    }
}

/// The trainer a game uses instead of its own: another record's, or one the user imported.
#[derive(Clone, PartialEq)]
pub struct Choice {
    pub offer: Offer,
    /// What shows of it: the record's store as printed, or the import's name.
    pub name: Arc<str>,
    /// The catalog record it is from; `None` for an import.
    pub record: Option<Ref>,
}

impl Choice {
    /// `record`'s trainer, when it has one.
    pub fn record(record: &model::Game) -> Option<Self> {
        Some(Self { offer: record.trainer.clone()?, name: store_of(record).into(), record: Some(record.id.clone()) })
    }

    pub fn imported(imported: &Imported) -> Self {
        Self { offer: imported.offer.clone(), name: imported.name.as_str().into(), record: None }
    }

    /// Whether it is another trainer than the one of `own`, the game's record.
    pub fn instead_of(&self, own: Option<&Ref>) -> bool {
        self.record.is_none() || self.record.as_ref() != own
    }

    /// What a choice keeps: its record's id, else the import's offer.
    pub fn names(&self) -> &Ref {
        self.record.as_ref().unwrap_or(&self.offer.id)
    }
}

pub enum Forgotten {
    Missing,
    Switched,
    Removed(Library),
}

impl Library {
    fn new(games: Vec<Arc<Game>>, trainers: usize, catalog: Arc<Vec<model::Game>>) -> Self {
        let mut list = Self { games, trainers, catalog, by_record: HashMap::new(), picks_moved: Vec::new(), installs_moved: Vec::new() };
        list.index();
        list
    }

    /// Indexes each record's row again: a pick may add or take one.
    fn index(&mut self) {
        self.by_record.clear();
        for (record, at) in rows::bindings(self.games.iter().map(Arc::as_ref)) {
            self.by_record.entry(record.clone()).or_insert_with(|| self.games[at].id.clone());
        }
    }

    /// The row the record `record` shows in, else one that holds it, else the one a pick kept by its id went to: where
    /// state kept under its id moves.
    pub fn row_of(&self, record: &Ref) -> Option<&GameId> {
        let picked = || self.picks_moved.iter().find(|(from, _)| from.as_record().as_ref() == Some(record)).map(|(_, to)| to);
        self.by_record.get(record).or_else(picked)
    }

    /// The row state kept under `id` belongs to now: a record's row (`row_of`), or a moved install's.
    pub fn moved_to(&self, id: &GameId) -> Option<&GameId> {
        match id.as_record() {
            Some(record) => self.row_of(&record),
            None => self.installs_moved.iter().find(|(from, _)| from == id).map(|(_, to)| to),
        }
    }

    fn game_mut(&mut self, id: &GameId) -> Option<&mut Game> {
        self.games.iter_mut().find(|game| game.id == *id).map(Arc::make_mut)
    }

    /// Uses the game's other install and keeps the choice in `picked`.
    pub fn switch(&mut self, id: &GameId, picked: &mut Picked) -> bool {
        let Some(game) = self.game_mut(id) else { return false };
        game.switch();
        let used = game.install.as_ref().and_then(|found| sources::exe(&found.install)).is_some();
        picked.set_used(id, used);
        true
    }

    /// Uses `install`, an executable the user picked, as the game's active source and keeps it in `picked`.
    pub fn pick(&mut self, id: &GameId, install: Found, picked: &mut Picked) {
        picked.keep(id, &install);
        if let Some(game) = self.game_mut(id) {
            game.pick(install);
            self.index();
        }
    }

    /// Forgets the game's picked executable in `picked` and updates the list.
    pub fn forget(&mut self, id: &GameId, picked: &mut Picked) -> Forgotten {
        picked.forget(id);
        let Some(game) = self.game_mut(id) else { return Forgotten::Missing };
        if game.unpick() {
            self.index();
            return Forgotten::Switched;
        }
        let games = self.games.iter().filter(|game| game.id != *id).cloned().collect();
        Forgotten::Removed(Self::new(games, self.trainers, self.catalog.clone()))
    }

    /// Gives each game the trainer `selections` chose, an older build's link taking its engine once its trainer is
    /// listed. The games whose trainer copy changed (`Stamp`).
    pub fn select(&mut self, selections: &mut Selections, imports: &[Imported]) -> Vec<GameId> {
        selections.resolve(|link| choice(&self.catalog, imports, link));
        self.relink(|game| selections.chosen(game), imports)
    }

    /// Gives each game the trainer `chosen` names (`choice`). One named by neither, a record without a trainer or its
    /// own means its own.
    fn relink(&mut self, chosen: impl Fn(&GameId) -> Option<Ref>, imports: &[Imported]) -> Vec<GameId> {
        let catalog = &self.catalog;
        let mut changed = Vec::new();
        for game in &mut self.games {
            let from = chosen(&game.id).and_then(|id| choice(catalog, imports, &id));
            let from = from.filter(|from| from.instead_of(game.record_id()));
            if from != game.trainer_from {
                let game = Arc::make_mut(game);
                let was = game.stamp.clone();
                game.retrain(from);
                if game.stamp != was {
                    changed.push(game.id.clone());
                }
            }
        }
        changed
    }

    /// The catalog's records with a trainer, by index, in the trainer picker's order: `game`'s title first, then the
    /// other editions of its install, then the likest to its name.
    pub fn trainer_records(&self, game: &Game) -> Vec<usize> {
        let with: Vec<usize> = (0..self.catalog.len()).filter(|&at| self.catalog[at].trainer.is_some()).collect();
        let mut order: Vec<usize> =
            titles::likeness(&game.name, with.iter().map(|&at| self.catalog[at].name.as_str())).into_iter().map(|at| with[at]).collect();
        let same = one_install(game);
        let group = |record: &model::Game| {
            if game.record.as_deref().is_some_and(|own| title(own) == title(record)) {
                0
            } else if same(record) || game.matches().any(|matched| matched.record == record.id) {
                1
            } else {
                2
            }
        };
        order.sort_by_key(|&at| group(&self.catalog[at]));
        order
    }
}

/// The trainer `id` names (`Choice::names`): a catalog record's, else an import's.
fn choice(catalog: &[model::Game], imports: &[Imported], id: &Ref) -> Option<Choice> {
    let record = catalog.iter().find(|record| record.id == *id && record.trainer.is_some());
    record.map_or_else(|| imports.iter().find(|imported| imported.offer.id == *id).map(Choice::imported), Choice::record)
}

/// Whether a record is one install with `game`'s launcher install: the scan listed `game` for it.
fn one_install(game: &Game) -> impl Fn(&model::Game) -> bool + '_ {
    let store_id = [&game.install, &game.other].into_iter().flatten().find_map(|found| found.install.origin.store_id());
    move |record| game.record.as_deref().zip(store_id).is_some_and(|(own, id)| launchers::same_install(record, own, id))
}

/// A catalog's title: two sources' titles never mix.
type Title<'a> = (&'a SourceId, &'a str);

fn title(record: &model::Game) -> Title<'_> {
    (record.id.source(), &record.title_id)
}

fn trainer_id(record: &model::Game) -> Option<&Ref> {
    record.trainer.as_ref().map(|offer| &offer.id)
}

/// Lower-case names in the list's order: a leading "the" is skipped, as Steam's library does.
pub fn by_name(a: &str, b: &str) -> Ordering {
    let (x, y) = (a.strip_prefix("the ").unwrap_or(a), b.strip_prefix("the ").unwrap_or(b));
    x.cmp(y).then(a.cmp(b))
}

/// A record's first store in upper case, as the app prints it.
pub fn store_of(record: &model::Game) -> String {
    record.store_ids.first().map_or(String::new(), |id| launchers::store_name(id.store()))
}

/// The launcher's name; `None` for a picked executable.
fn store(origin: &Origin) -> Option<Arc<str>> {
    origin.store_id().map(|id| launchers::store_name(id.store()).into())
}
