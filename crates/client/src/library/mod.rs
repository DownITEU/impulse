//! The game list: every installed game with what the app shows about it.

mod choice;
mod collection;
mod executable;
mod facts;
mod find;
mod holds;
mod id;
mod installs;
mod land;
mod links;
mod picked;
mod rows;
mod selection;
pub mod sources;
pub mod titles;

use std::{cmp::Ordering, collections::HashMap, mem, path::Path, sync::Arc};

use launchers::Found;
use model::{EngineId, Image, Imported, Install, MapOffer, Match, Offer, Origin, Ref, SourceId, StoreId};

pub use choice::{Choice, Tab};
pub use find::Find;
pub use holds::{Hold, Holds};
pub use id::GameId;
pub use land::Landing;
pub use links::Links;
pub use picked::{Picked, PickedSnapshot};
pub use rows::{Installs, browse, kept, scan};
pub use selection::{Chosen, Removed, Selections};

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
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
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
    /// Original spelling; the text role controls capitalization.
    pub name: Arc<str>,
    /// Lower-case display name, then the launcher's label if different, one per line.
    pub search: String,
    /// The launcher's name in upper case; `None` for a picked executable.
    pub store: Option<Arc<str>>,
    pub support: Support,
    pub mods: u32,
    pub stamp: Stamp,
    pub hero: Option<Image>,
    /// The banner's when the hero does not load.
    pub spare: Option<Image>,
    pub thumbnail: Option<Image>,
    /// The catalog's record it shows, for asking for the trainer and the maps; `None`: no catalog names the install.
    pub record: Option<Arc<model::Game>>,
    /// The engine in use; `None` until the list resolved it: its own trainer's.
    pub engine: Option<EngineId>,
    /// What it has of each engine.
    pub tabs: Vec<Tab>,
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

    pub fn record_id(&self) -> Option<&Ref> {
        self.record.as_ref().map(|record| &record.id)
    }

    /// What it has of the engine in use.
    pub fn active_tab(&self) -> Option<&Tab> {
        self.tabs.iter().find(|tab| Some(&tab.engine) == self.engine.as_ref())
    }

    /// The trainer used there instead of its own, as the user chose (`Library::relink`).
    pub fn trainer_from(&self) -> Option<&Choice> {
        self.active_tab()?.current.as_ref().filter(|from| from.instead_of(self.record_id()))
    }

    /// Its record's maps.
    pub fn maps(&self) -> &[MapOffer] {
        self.record.as_ref().map_or(&[], |record| &record.maps)
    }

    /// The folder of the install in use.
    pub fn location(&self) -> Option<&Path> {
        self.install.as_ref().map(|found| found.install.location.as_path())
    }

    /// What the trainer's record reads of the install in use.
    pub fn matched(&self) -> Option<&Match> {
        self.matched_in(self.install.as_ref()?)
    }

    /// The chosen record's match when `found` is one of its, else the shown one's.
    fn matched_in<'a>(&self, found: &'a Found) -> Option<&'a Match> {
        let chosen = self.trainer_from().and_then(|from| from.record.as_ref());
        chosen.and_then(|record| found.matches.iter().find(|matched| matched.record == *record)).or(found.matches.first())
    }

    /// The launcher that starts `found` for the trainer's record; `None` for a picked executable.
    fn launcher<'a>(&self, found: &'a Found) -> Option<&'a StoreId> {
        self.matched_in(found).and_then(|matched| matched.via.as_ref()).or(found.install.origin.store_id())
    }

    /// What a run starts: the install in use, through the trainer's record's launcher, and what that record reads of it.
    pub fn target(&self) -> Option<(Install, Option<Match>)> {
        let found = self.install.as_ref()?;
        let mut install = found.install.clone();
        if let Some(id) = self.launcher(found) {
            install.origin = Origin::Launcher(id.clone());
        }
        Some((install, self.matched_in(found).cloned()))
    }

    pub fn install_in_use(&self) -> Option<&Install> {
        Some(&self.install.as_ref()?.install)
    }

    fn launcher_install(&self) -> Option<&Found> {
        [&self.install, &self.other].into_iter().flatten().find(|found| !found.install.origin.is_picked())
    }

    fn launcher_ids(&self) -> impl Iterator<Item = (&model::Game, &StoreId)> + Clone {
        let pair = self.record.as_deref().zip(self.launcher_install());
        pair.into_iter().flat_map(|(record, found)| store_ids(found).map(move |id| (record, id)))
    }

    /// The records its installs are.
    fn matches(&self) -> impl Iterator<Item = &Match> {
        [&self.install, &self.other].into_iter().flatten().flat_map(|found| &found.matches)
    }

    /// The trainer in use: the chosen one, else its own when the engine in use is its own's.
    pub fn offer(&self) -> Option<&Offer> {
        match self.trainer_from() {
            Some(from) => Some(&from.offer),
            None => self.record.as_ref()?.trainer.as_ref().filter(|own| self.engine.as_ref().is_none_or(|engine| *engine == own.engine)),
        }
    }

    /// Whether any engine has a trainer for it, one kept but not in use too.
    pub fn any_trainer(&self) -> bool {
        self.offer().is_some() || !self.tabs.is_empty()
    }

    /// What a trainer link names for the trainer in use: its record, else the import's offer; `None` without one.
    pub fn trainer_link(&self) -> Option<&Ref> {
        match self.trainer_from() {
            Some(from) => Some(from.names()),
            None => self.record.as_ref().filter(|_| self.offer().is_some()).map(|record| &record.id),
        }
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
        self.other = previous.into_iter().flatten().find(|found| !found.install.origin.is_picked());
        self.judge();
    }

    /// Forgets the picked executable. `false`: it was the only install.
    fn unpick(&mut self) -> bool {
        if self.install.as_ref().is_some_and(|found| found.install.origin.is_picked()) {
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
        let (offer, borrowed) = (self.offer(), self.trainer_from().is_some());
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
        let launcher = self.install.as_ref().map(|found| self.launcher(found));
        self.store = launcher.map_or_else(|| self.record.as_deref().map(|record| store_of(record).into()), |id| id.map(store_name));
        self.page = launcher.flatten().and_then(launchers::page);
    }
}

pub struct Library {
    games: Vec<Arc<Game>>,
    /// The source's games the list was made of: where a game may take another record's trainer from.
    pub catalog: Arc<Vec<model::Game>>,
    /// Row order is fixed for the life of a list; removing an install makes a new list.
    by_id: HashMap<GameId, usize>,
    /// Each record its rows hold, to the row it shows in (`row_of`).
    by_record: HashMap<Ref, GameId>,
    /// Picks kept by an older key, with the row each went to: `Picked::moved` follows.
    picks_moved: HashMap<GameId, picked::Relocation>,
    /// Moved installs and old keys of installs split into playable titles.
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

pub enum Forgotten {
    Missing,
    Switched,
    Removed(Library),
}

impl Library {
    fn new(games: Vec<Arc<Game>>, catalog: Arc<Vec<model::Game>>) -> Self {
        let mut by_id = HashMap::with_capacity(games.len());
        for (at, game) in games.iter().enumerate() {
            by_id.entry(game.id.clone()).or_insert(at);
        }
        let mut list = Self { games, catalog, by_id, by_record: HashMap::new(), picks_moved: HashMap::new(), installs_moved: Vec::new() };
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

    /// The row showing the record, else one holding it, else the row that took its pick.
    pub fn row_of(&self, record: &Ref) -> Option<&GameId> {
        self.by_record.get(record).or_else(|| {
            if self.picks_moved.is_empty() {
                return None;
            };
            self.picks_moved.get(&GameId::record(record))?.row.as_ref()
        })
    }

    /// State follows a relocated pick even when another row also shows its record.
    pub fn moved_to(&self, id: &GameId) -> Option<&GameId> {
        if let Some(pick) = self.picks_moved.get(id) {
            return pick.row.as_ref();
        }
        self.installs_moved.iter().find(|(from, _)| from == id).map(|(_, to)| to).or_else(|| self.by_record.get(&id.as_record()?))
    }

    pub fn games(&self) -> &[Arc<Game>] {
        &self.games
    }

    pub fn game(&self, id: &GameId) -> Option<&Arc<Game>> {
        self.games.get(*self.by_id.get(id)?)
    }

    fn game_mut(&mut self, id: &GameId) -> Option<&mut Game> {
        self.games.get_mut(*self.by_id.get(id)?).map(Arc::make_mut)
    }

    /// Uses the game's other install and keeps the choice in `picked`.
    pub fn switch(&mut self, id: &GameId, picked: &mut Picked) -> bool {
        let Some(game) = self.game_mut(id) else { return false };
        game.switch();
        let used = game.install.as_ref().is_some_and(|found| found.install.origin.is_picked());
        picked.set_used(picked.key(id, &self.picks_moved), used);
        true
    }

    /// Uses `install`, an executable the user picked, as the game's active source and keeps it in `picked`.
    pub fn pick(&mut self, id: &GameId, install: Found, picked: &mut Picked) {
        picked.keep(picked.key(id, &self.picks_moved), &install);
        if let Some(game) = self.game_mut(id) {
            game.pick(install);
            self.index();
        }
    }

    /// Forgets the game's picked executable in `picked` and updates the list.
    pub fn forget(&mut self, id: &GameId, picked: &mut Picked) -> Forgotten {
        picked.forget(picked.key(id, &self.picks_moved));
        let Some(game) = self.game_mut(id) else { return Forgotten::Missing };
        if game.unpick() {
            self.index();
            return Forgotten::Switched;
        }
        let games = self.games.iter().filter(|game| game.id != *id).cloned().collect();
        Forgotten::Removed(Self::new(games, self.catalog.clone()))
    }

    /// Gives each game the engine and trainer `selections` chose of the engines `on`, an older build's link taking its
    /// engine once its trainer is listed. The games whose trainer copy changed (`Stamp`).
    pub fn select(&mut self, selections: &mut Selections, imports: &[Imported], on: &[EngineId]) -> Vec<GameId> {
        selections.resolve(&self.catalog, imports);
        self.relink(|game| selections.chosen(game), imports, on)
    }

    /// Gives each game what `chosen` names (`choice::resolve`).
    fn relink(&mut self, chosen: impl Fn(&GameId) -> Chosen, imports: &[Imported], on: &[EngineId]) -> Vec<GameId> {
        let selections: Vec<_> = self.games.iter().map(|game| chosen(&game.id)).collect();
        let ids = selections.iter().flat_map(|selection| &selection.engines).flat_map(|(_, current, kept)| current.iter().chain(kept));
        let find = choice::lookup(&self.catalog, imports, ids);
        let mut changed = Vec::new();
        for (game, selection) in self.games.iter_mut().zip(selections) {
            let (engine, tabs) = choice::resolve(game, selection, on, &find);
            if (&engine, &tabs) != (&game.engine, &game.tabs) {
                let game = Arc::make_mut(game);
                let was = game.stamp.clone();
                (game.engine, game.tabs) = (engine, tabs);
                game.judge();
                if game.stamp != was {
                    changed.push(game.id.clone());
                }
            }
        }
        changed
    }

    /// The games that keep `trainer` (`Choice::names`), in use or not.
    pub fn keeping<'a>(&'a self, trainer: &'a Ref) -> impl Iterator<Item = &'a Arc<Game>> {
        self.games.iter().filter(move |game| game.trainer_ids().any(|id| id == trainer))
    }

    /// `keeping` for many trainers in one pass, in library order.
    pub fn keeping_many<'a>(&'a self, trainers: impl IntoIterator<Item = &'a Ref>) -> HashMap<&'a Ref, Vec<&'a Game>> {
        let mut groups: HashMap<_, Vec<&Game>> = trainers.into_iter().map(|id| (id, Vec::new())).collect();
        for game in &self.games {
            for id in game.trainer_ids() {
                if let Some(group) = groups.get_mut(id)
                    && group.last().is_none_or(|last| !std::ptr::eq(*last, game.as_ref()))
                {
                    group.push(game);
                }
            }
        }
        groups
    }

    /// The catalog's records with a trainer, by index, in the trainer picker's order: `game`'s title first, then the
    /// other editions of its install, then the likest to its name.
    pub fn trainer_records(&self, game: &Game) -> Vec<usize> {
        let with: Vec<usize> = (0..self.catalog.len()).filter(|&at| self.catalog[at].trainer.is_some()).collect();
        let mut order: Vec<usize> =
            titles::likeness(&game.name, with.iter().map(|&at| self.catalog[at].name.as_str())).into_iter().map(|at| with[at]).collect();
        let ids = game.launcher_ids();
        let same = |record: &model::Game| ids.clone().any(|(own, id)| launchers::same_install(record, own, id));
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

/// The launcher ids `found`'s folder is recorded under: its own, its aliases, the other launchers' there.
fn store_ids(found: &Found) -> impl Iterator<Item = &StoreId> + Clone {
    let install = &found.install;
    let others = found.matches.iter().filter_map(|matched| matched.via.as_ref());
    install.origin.store_id().into_iter().chain(&install.aliases).chain(others)
}

/// A catalog's title: two sources' titles never mix.
type Title<'a> = (&'a SourceId, &'a str);

fn title(record: &model::Game) -> Title<'_> {
    (record.id.source(), &record.title_id)
}

fn trainer_id(record: &model::Game) -> Option<&Ref> {
    record.trainer.as_ref().map(|offer| &offer.id)
}

/// Lower-case display names in list order, ignoring search aliases and a leading "the".
pub fn by_name(a: &str, b: &str) -> Ordering {
    let a = a.split('\n').next().unwrap_or_default();
    let b = b.split('\n').next().unwrap_or_default();
    let (x, y) = (a.strip_prefix("the ").unwrap_or(a), b.strip_prefix("the ").unwrap_or(b));
    x.cmp(y).then(a.cmp(b))
}

/// A record's first store in upper case, as the app prints it.
pub fn store_of(record: &model::Game) -> String {
    record.store_ids.first().map_or(String::new(), |id| launchers::store_name(id.store()))
}

/// The launcher's name; `None` for a picked executable.
fn store(origin: &Origin) -> Option<Arc<str>> {
    origin.store_id().map(store_name)
}

fn store_name(id: &StoreId) -> Arc<str> {
    launchers::store_name(id.store()).into()
}
