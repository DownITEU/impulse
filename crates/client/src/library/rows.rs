//! The rows the launchers' installs and the user's picks make with a catalog.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    path::Path,
    sync::Arc,
    time::Instant,
};

use launchers::Found;
use model::{AppKind, Ref, StoreId};

use super::{
    Game, GameId, Library, PickedSnapshot, Release, Stamp, Support, Title, by_name, collection, facts, installs, picked::Pick, store,
    title, trainer_id,
};
use crate::{
    media::{self, Media, Squares},
    storage::Paths,
};

/// The list the last scan's installs make, shown while the launchers are read again; `None` before a first scan
/// (blocking).
pub fn kept(all: &Arc<Vec<model::Game>>, picked: &PickedSnapshot, paths: &Paths) -> Option<Library> {
    let (found, mut members) = installs::kept(paths)?;
    let picks = picked.installs(all);
    (!found.is_empty() || picks.iter().any(|pick| pick.found.is_some())).then(|| list(all, found, picks, Vec::new(), &mut members, paths))
}

/// A scan's installs, kept for the next start only once its list is shown.
pub struct Installs(Vec<Found>, BTreeSet<GameId>);

impl Installs {
    /// Writes `installs.json` (blocking).
    pub fn keep(&self, paths: &Paths) {
        installs::keep(paths, &self.0, &self.1);
    }
}

/// Reads the launchers and the picked executables now (blocking; minutes on a cold disk with hundreds of games). The
/// installs to keep come only with a catalog: kept without one, they would lose the records they match.
pub fn scan(all: &Arc<Vec<model::Game>>, picked: &PickedSnapshot, paths: &Paths) -> (Library, Option<Installs>) {
    let started = Instant::now();
    let found = launchers::scan(all);
    let picks = picked.installs(all);
    let mut per_store = BTreeMap::<Arc<str>, usize>::new();
    for found in &found {
        *per_store.entry(store(&found.install.origin).unwrap_or_default()).or_default() += 1;
        let read: Vec<String> = found
            .matches
            .iter()
            .map(|m| {
                let via = m.via.as_ref().map_or(String::new(), |id| format!(" via {id}"));
                format!("{} v{}{via}", m.record, m.build.map_or("?".into(), |b| b.to_string()))
            })
            .collect();
        log::debug!("[{:?}] {} @ {}", found.install.origin, read.join(", "), found.install.location.display());
    }
    let stores: Vec<String> = per_store.iter().map(|(store, n)| format!("{store} {n}")).collect();
    let picked = picks.iter().filter(|pick| pick.found.is_some()).count();
    log::info!("Library: {} installed, {picked} picked in {:?}: {}", found.len(), started.elapsed(), stores.join(", "));
    // Moves only from a scan with a catalog, the one whose installs are kept.
    let (moves, mut members) = if !all.is_empty()
        && let Some((before, members)) = installs::kept(paths)
    {
        (installs::moved(&before, &found), members)
    } else {
        Default::default()
    };
    for (from, to) in &moves {
        log::debug!("moved: {from} -> {to}");
    }
    let keep = (!all.is_empty()).then(|| found.clone());
    squares(&found, &picks, &Media::Pictures.dir(paths));
    let library = list(all, found, picks, moves, &mut members, paths);
    (library, keep.map(|found| Installs(found, members)))
}

/// Makes the square of each game's local cover or icon not made yet, picks included: `list` only finds them, so the
/// kept list at start never waits on a decode (blocking: a decode each).
pub(super) fn squares(found: &[Found], picks: &[Pick], cache: &Path) {
    let started = Instant::now();
    let picked = picks.iter().filter_map(|pick| pick.found.as_ref());
    let listed = found.iter().chain(picked).filter(|found| listed(found));
    let made = listed.filter_map(|found| media::thumbnail(cache, &found.install.art, Squares::Make)).count();
    log::debug!("squares: {made} in {:?}", started.elapsed());
}

/// Whether `found` makes a row: a game, or what a record names (a tool, runtime or DLC no record names stays out).
fn listed(found: &Found) -> bool {
    found.install.kind == AppKind::Game || !found.matches.is_empty()
}

/// The rows `found` and `picks` make with `all`: a pick goes to the row it is kept by (or that row's install `moves`
/// took elsewhere), one kept by its record (an older key) to that record's launcher row while that has none, else it
/// is a row of its own; art known to be missing is a file per game.
pub(super) fn list(
    all: &Arc<Vec<model::Game>>,
    found: Vec<Found>,
    mut picks: Vec<Pick>,
    mut moves: Vec<(GameId, GameId)>,
    members: &mut BTreeSet<GameId>,
    paths: &Paths,
) -> Library {
    collection::relocate(members, &mut moves);
    let art_cache = &Media::Pictures.dir(paths);
    // Steam art also serves an Epic or GOG install when the title has a Steam release.
    let mut steam_apps = HashMap::<Title, u32>::new();
    let mut with_trainer = HashMap::<Title, Vec<Release>>::new();
    let mut seen_trainers = HashSet::<(Title, &Ref)>::new();
    for game in all.iter() {
        if let Some(offer) = &game.trainer
            && seen_trainers.insert((title(game), &offer.id))
        {
            with_trainer.entry(title(game)).or_default().push(Release::of(game));
        }
        if let Some(app) = game.store_ids.iter().find_map(StoreId::steam_app) {
            steam_apps.entry(title(game)).or_insert(app);
        }
    }
    let by_id: HashMap<&Ref, &model::Game> = all.iter().map(|game| (&game.id, game)).collect();
    let row = |id: GameId, found: Found| {
        let Some(entry) = found.matches.first().and_then(|m| by_id.get(&m.record).copied()) else {
            return listed(&found).then(|| game(id, None, Some(found), None, art_cache));
        };
        let title_app = steam_apps.get(&title(entry)).copied();
        let others = with_trainer
            .get(&title(entry))
            .into_iter()
            .flatten()
            .filter(|release| trainer_id(&release.record) != trainer_id(entry))
            .cloned()
            .collect();
        Some(Game { others, ..game(id, Some(entry.clone()), Some(found), title_app, art_cache) })
    };
    let mut games = Vec::<Game>::new();
    let mut at = HashMap::<GameId, usize>::new();
    for (id, found) in found.into_iter().flat_map(|found| collection::split(found, &by_id, &mut picks, &mut moves, members)) {
        if !at.contains_key(&id)
            && let Some(game) = row(id.clone(), found)
        {
            at.insert(id, games.len());
            games.push(game);
        }
    }
    let mut picks_moved = HashMap::new();
    // A row's own pick holds it even when its file is gone: an older key never takes it.
    let (keyed, older): (Vec<Pick>, Vec<Pick>) = picks.into_iter().partition(|pick| pick.key.as_record().is_none());
    let mut held: HashSet<GameId> = keyed.iter().map(|pick| pick.key.clone()).collect();
    for pick in keyed.into_iter().chain(older) {
        let free = |game: &Game| {
            let launcher = game.install.as_ref().is_some_and(|found| !found.install.origin.is_picked());
            launcher && game.other.is_none() && !held.contains(&game.id)
        };
        let moved = moves.iter().find(|(from, _)| *from == pick.key).map(|(_, to)| to).filter(|id| !held.contains(*id));
        let older = pick.key.as_record();
        let target = match &older {
            None => at.get(&pick.key).or_else(|| at.get(moved?)).copied(),
            Some(record) => bindings(games.iter()).find(|(of, row)| *of == record && free(&games[*row])).map(|(_, row)| row),
        };
        let id = match target {
            Some(row) => {
                let game = &mut games[row];
                held.insert(game.id.clone());
                game.other = pick.found;
                if pick.used && game.other.is_some() {
                    game.switch();
                }
                game.id.clone()
            }
            None => {
                let member = moved.filter(|to| to.collection().is_some());
                let Some(found) = pick.found else {
                    if older.is_some() || member.is_some() {
                        picks_moved.insert(pick.key, super::picked::Relocation { row: member.cloned(), record: pick.record });
                    }
                    continue;
                };
                // Without a catalog an older key stays: its record's row is not known.
                let id = if older.is_some() && !all.is_empty() { GameId::of(&found.install) } else { member.unwrap_or(&pick.key).clone() };
                if at.contains_key(&id) || (older.is_some() && held.contains(&id)) {
                    continue;
                }
                let Some(game) = row(id.clone(), found) else { continue };
                at.insert(id.clone(), games.len());
                games.push(game);
                id
            }
        };
        if pick.key != id {
            picks_moved.insert(pick.key, super::picked::Relocation { row: Some(id), record: pick.record });
        }
    }
    // A proven member move holds even when the member's file is missing this scan.
    moves.retain(|(from, to)| (at.contains_key(to) || from.collection().is_some()) && !at.contains_key(from));
    games.sort_by(|a, b| by_name(&a.search, &b.search));
    let games = games.into_iter().map(Arc::new).collect();
    Library { picks_moved, installs_moved: moves, ..Library::new(games, all.clone()) }
}

/// Each record the rows hold, with its row: the rows showing it first, then those holding it. A record's first is
/// its row.
pub(super) fn bindings<'a>(games: impl Iterator<Item = &'a Game> + Clone) -> impl Iterator<Item = (&'a Ref, usize)> {
    let shown = games.clone().enumerate().filter_map(|(at, game)| Some((game.record_id()?, at)));
    shown.chain(games.enumerate().flat_map(|(at, game)| game.matches().map(move |matched| (&matched.record, at))))
}

/// The catalog record `id` as a game not installed, shown as `shown_as` (its own id, or a starred install's that is
/// gone), with its title's stores (blocking: the art known to be missing is a file per game, the store apps are in the
/// registry); `None` once the record is gone.
pub fn browse(all: &[model::Game], id: &Ref, shown_as: GameId, paths: &Paths) -> Option<Game> {
    let entry = all.iter().find(|record| record.id == *id)?;
    let siblings = || all.iter().filter(|record| title(record) == title(entry));
    let title_app = siblings().flat_map(|record| &record.store_ids).find_map(StoreId::steam_app);
    let mut game = game(shown_as, Some(entry.clone()), None, title_app, &Media::Pictures.dir(paths));
    let uris = siblings().flat_map(|record| record.purchase.iter().map(String::as_str));
    game.stores = launchers::store_links(uris).into_iter().map(|(store, link)| (store.to_owned(), link.to_owned())).collect();
    Some(game)
}

/// `title_app`: the Steam app of the title, whose art serves any of its records.
pub(super) fn game(id: GameId, entry: Option<model::Game>, install: Option<Found>, title_app: Option<u32>, art_cache: &Path) -> Game {
    let local = install.as_ref().map(|found| &found.install);
    let app = local.and_then(|install| install.origin.store_id()).and_then(StoreId::steam_app).or(title_app);
    let facts = facts::of(app, entry.as_ref(), local, art_cache);
    let mut search = facts.name.to_lowercase();
    // A launcher may name a specific edition. A collection's label belongs to the bundle, not each member.
    if entry.is_some()
        && id.collection().is_none()
        && let Some(label) = local.and_then(|install| install.label.as_deref())
        && !label.trim().is_empty()
        && !label.eq_ignore_ascii_case(&facts.name)
    {
        search.push('\n');
        search.push_str(&label.to_lowercase());
    }
    let mut game = Game {
        id,
        name: facts.name.to_uppercase().into(),
        search,
        store: None,
        support: Support::NoTrainer,
        mods: 0,
        stamp: Stamp::default(),
        hero: facts.hero,
        spare: facts.spare,
        thumbnail: facts.thumbnail,
        record: entry.map(Arc::new),
        engine: None,
        tabs: Vec::new(),
        others: Vec::new(),
        install,
        other: None,
        page: None,
        stores: Vec::new(),
    };
    game.judge();
    game
}
