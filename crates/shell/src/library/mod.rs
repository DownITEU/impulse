//! The game list: the source's catalog joined with the installed games and the executables the user picked,
//! and the game open in the page.

mod imports;
mod picker;
mod sidebar;
mod source_menu;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use blocking::unblock;
use client::{
    Registry,
    library::{self as listing, Forgotten, Game, GameId, Landing, Links, Picked, sources},
    storage::Paths,
};
use futures::StreamExt;
use gpui_kit::{AsyncApp, Context, Entity, EventEmitter, Task, WeakEntity};
use model::{Failure, Imported, Ref, Snapshot};

use crate::settings::Settings;
pub use picker::GamePicker;
pub use sidebar::{Marks, Sidebar, catalog_failed, edge as sidebar_edge, vacant};
pub use source_menu::{import, pick_source, source_options, version_rows};

pub enum LibraryEvent {
    Listed,
    /// Another game is open: the user's pick, or the first when the open one left the list.
    Opened,
    /// A game's install changed, and with it maybe its trainer.
    Switched,
    /// The user linked a game to a title for its maps, or took the link away.
    Linked,
    /// The user chose another record's trainer for the game, or its own again.
    Retrained(GameId),
    /// A file the user imported as a game's trainer: its name, or why not.
    Imported(Result<String, Failure>),
}

/// What `+ ADD` found for an executable.
pub struct Found {
    pub exe: PathBuf,
    /// The catalog: the list is scanned again with it.
    pub games: Arc<Vec<model::Game>>,
    /// Indices into `games` of those that keep their executable where `exe` is.
    pub owners: Vec<usize>,
}

pub struct Library {
    registry: Arc<Registry>,
    settings: Entity<Settings>,
    paths: Paths,
    picked: Picked,
    links: Links,
    trainer_links: Links,
    /// What the sources importing list now: a trainer link may name one.
    imports: Vec<Imported>,
    /// `None` until the first list: a list is made even without a catalog.
    list: Option<listing::Library>,
    /// Why there is no catalog, while there is none: the list holds the launchers' games without their records.
    catalog_failure: Option<Failure>,
    /// The listed game open, kept in the prefs.
    open: Option<GameId>,
    /// A catalog game open in its place, not installed.
    browsed: Option<Arc<Game>>,
    /// The record of the browse under way, until it shows, and whether it opens (else it refreshes the one shown): a
    /// list made meanwhile asks again with its catalog.
    wanted: Option<(Ref, bool)>,
    /// The id the browse shows under: a starred install's that is gone, else the record's.
    shown_as: Option<GameId>,
    // Replaced by the next browse, dropped by an open: a late one never lands.
    _browsing: Option<Task<()>>,
    // Dropped by a reload.
    _listing: Task<()>,
    _imports: Task<()>,
    // A newer scan's list or `installs.json` is never overwritten by an older one.
    scan_seq: u64,
}

impl EventEmitter<LibraryEvent> for Library {}

impl Library {
    pub fn new(registry: Arc<Registry>, paths: &Paths, settings: Entity<Settings>, cx: &mut Context<Self>) -> Self {
        // Opens once the list holds it.
        let open = settings.read(cx).prefs().game.clone();
        Self {
            _listing: listen(&registry, cx),
            _imports: imports::listen(&registry, cx),
            registry,
            settings,
            paths: paths.clone(),
            picked: Picked::load(paths),
            links: Links::maps(paths),
            trainer_links: Links::trainers(paths),
            imports: Vec::new(),
            list: None,
            catalog_failure: None,
            open,
            browsed: None,
            wanted: None,
            shown_as: None,
            _browsing: None,
            scan_seq: 0,
        }
    }

    /// Lists anew after the source's caches were cleared; a browsed game goes with its catalog.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        (self.list, self.catalog_failure) = (None, None);
        self._listing = listen(&self.registry, cx);
        if self.stop_browsing() {
            cx.emit(LibraryEvent::Opened);
        }
        cx.notify();
    }

    /// Drops the browsed game and the browse under way; `true` when one was shown.
    fn stop_browsing(&mut self) -> bool {
        (self.wanted, self.shown_as, self._browsing) = (None, None, None);
        self.browsed.take().is_some()
    }

    pub fn list(&self) -> Option<&listing::Library> {
        self.list.as_ref()
    }

    pub fn catalog_failure(&self) -> Option<&Failure> {
        self.catalog_failure.as_ref()
    }

    pub fn games(&self) -> &[Arc<Game>] {
        self.list.as_ref().map_or(&[], |list| &list.games)
    }

    pub fn game(&self, id: &GameId) -> Option<&Arc<Game>> {
        self.games().iter().find(|game| game.id == *id)
    }

    /// The listed game that `exe` belongs to.
    pub fn game_of(&self, exe: &Path) -> Option<&Arc<Game>> {
        self.games().iter().find(|game| game.runs_from(exe))
    }

    /// The listed game the catalog record `record` shows in, else one that holds it.
    pub fn row_of(&self, record: &Ref) -> Option<&GameId> {
        self.list.as_ref()?.row_of(record)
    }

    /// The open game's id; before the list comes, the one open at the last start.
    pub fn open_id(&self) -> Option<&GameId> {
        self.browsed.as_ref().map(|game| &game.id).or(self.open.as_ref())
    }

    /// The open game: a listed one, or a catalog game the user browses.
    pub fn opened(&self) -> Option<&Arc<Game>> {
        self.browsed.as_ref().or_else(|| self.game(self.open.as_ref()?))
    }

    /// The user opens a listed game: it is open at the next start too.
    pub fn open(&mut self, id: GameId, cx: &mut Context<Self>) {
        self.stop_browsing();
        self.keep_open(id, cx);
        cx.emit(LibraryEvent::Opened);
        cx.notify();
    }

    fn keep_open(&mut self, id: GameId, cx: &mut Context<Self>) {
        self.settings.update(cx, |settings, cx| settings.edit(|prefs| prefs.game = Some(id.clone()), cx));
        self.open = Some(id);
    }

    /// Opens the catalog record `record`, a listed game as it is, else shown as `shown_as` (a starred install that is
    /// gone) or itself. Not kept: the next start opens the last listed game.
    pub fn browse(&mut self, record: Ref, shown_as: Option<GameId>, cx: &mut Context<Self>) {
        let listed = match &shown_as {
            Some(id) => self.game(id).map(|game| game.id.clone()),
            None => self.row_of(&record).cloned(),
        };
        if let Some(id) = listed {
            return self.open(id, cx);
        }
        self.shown_as = shown_as;
        self.load_browsed(record, true, cx);
    }

    /// Makes the catalog game `record` off the UI thread, then shows it: `Opened` when it `opens`, else `Switched` (a
    /// new copy of the one shown); one gone from the catalog gives the listed game back. Only the latest lands: an
    /// open, another browse or a list of a new catalog drops it.
    fn load_browsed(&mut self, record: Ref, opens: bool, cx: &mut Context<Self>) {
        let Some(list) = &self.list else { return };
        let (catalog, paths, asked) = (list.catalog.clone(), self.paths.clone(), record.clone());
        let shown_as = self.shown_as.clone().unwrap_or_else(|| GameId::record(&record));
        self.wanted = Some((record, opens));
        self._browsing = Some(cx.spawn(async move |library, cx| {
            let game = unblock(move || listing::browse(&catalog, &asked, shown_as, &paths)).await;
            library
                .update(cx, |library, cx| {
                    let event = if opens || game.is_none() { LibraryEvent::Opened } else { LibraryEvent::Switched };
                    (library.browsed, library.wanted) = (game.map(Arc::new), None);
                    cx.emit(event);
                    cx.notify();
                })
                .ok();
        }));
    }

    /// Uses the game's other install.
    pub fn switch(&mut self, id: &GameId, cx: &mut Context<Self>) {
        let Some(list) = &mut self.list else { return };
        if list.switch(id, &mut self.picked) {
            switched(cx);
        }
    }

    /// The title the user linked `id` to, whether its source is there or not.
    pub fn link(&self, id: &GameId) -> Option<Ref> {
        self.links.get(id)
    }

    pub fn set_link(&mut self, id: &GameId, title: &Ref, cx: &mut Context<Self>) {
        self.links.set(id, title);
        cx.emit(LibraryEvent::Linked);
        cx.notify();
    }

    /// The user takes the link away: the game's maps are matched by store id again.
    pub fn unlink(&mut self, id: &GameId, cx: &mut Context<Self>) {
        if self.links.clear(id) {
            cx.emit(LibraryEvent::Linked);
            cx.notify();
        }
    }

    /// The user's choice of the trainer `id` uses: a catalog record's or an import's offer; `None` or its own record is
    /// its own.
    pub fn set_trainer(&mut self, id: &GameId, record: Option<Ref>, cx: &mut Context<Self>) {
        // A list replaced meanwhile may have let the game go.
        let Some(own) = self.game(id).map(|game| game.record_id().cloned()) else { return };
        match record.filter(|record| own.as_ref() != Some(record)) {
            Some(record) => self.trainer_links.set(id, &record),
            None => drop(self.trainer_links.clear(id)),
        }
        self.relink(cx);
    }

    /// Makes `exe` the source of a listed game, read as the catalog record `record` (its own when `None`).
    pub fn pick(&mut self, id: GameId, exe: PathBuf, record: Option<&Ref>, cx: &mut Context<Self>) {
        let Some(game) = self.game(&id) else { return };
        let chosen = record.and_then(|record| self.list.as_ref()?.catalog.iter().find(|game| game.id == *record));
        let source = chosen.map_or_else(|| game.record.clone(), |record| Some(Arc::new(record.clone())));
        cx.spawn(async move |library, cx| {
            let Some(install) = unblock(move || sources::install(source.as_deref(), &exe)).await else { return };
            library
                .update(cx, |library, cx| {
                    match &mut library.list {
                        Some(list) => list.pick(&id, install, &mut library.picked),
                        None => library.picked.keep(&id, &install),
                    }
                    switched(cx);
                })
                .ok();
        })
        .detach();
    }

    /// Forgets the game's picked executable; a game the user added leaves the list with it.
    pub fn forget(&mut self, id: &GameId, cx: &mut Context<Self>) {
        let Some(list) = &mut self.list else {
            self.picked.forget(id);
            return;
        };
        match list.forget(id, &mut self.picked) {
            Forgotten::Missing => {}
            Forgotten::Switched => switched(cx),
            Forgotten::Removed(without) => self.set(without, cx),
        }
    }

    /// The catalog and the games `exe` may belong to.
    pub fn find(&self, exe: PathBuf, cx: &mut Context<Self>) -> Task<Option<Found>> {
        let registry = self.registry.clone();
        cx.spawn(async move |_, _| {
            let Some(games) = catalog(registry.as_ref()).await else {
                log::warn!("no catalog to add {} from", exe.display());
                return None;
            };
            let found = unblock(move || {
                let owners = sources::owners(&games, &exe);
                Found { exe, games: Arc::new(games), owners }
            });
            Some(found.await)
        })
    }

    /// Adds `games[at]` with its executable and opens it; a listed game takes it as its source.
    pub fn add(&mut self, exe: PathBuf, games: Arc<Vec<model::Game>>, at: usize, cx: &mut Context<Self>) {
        // A row added from this path keeps it, its executable changed since or not.
        let id = GameId::exe(&exe);
        if self.game(&id).is_some() {
            return self.open(id, cx);
        }
        if let Some(id) = self.row_of(&games[at].id).cloned() {
            self.pick(id.clone(), exe, Some(&games[at].id), cx);
            return self.open(id, cx);
        }
        self.picked.set(&id, exe, Some(&games[at].id));
        cx.spawn(async move |library, cx| {
            rescan(&library, games, cx).await;
            library
                .update(cx, |library, cx| {
                    // Gone if the file went meanwhile.
                    if library.game(&id).is_some() {
                        library.open(id, cx);
                    }
                })
                .ok();
        })
        .detach();
    }

    /// Adds `exe` as the catalog record `record` of the list shown now: a list made meanwhile may hold it elsewhere.
    pub fn add_as(&mut self, exe: PathBuf, record: &Ref, cx: &mut Context<Self>) {
        let Some(list) = &self.list else { return };
        let Some(at) = list.catalog.iter().position(|game| game.id == *record) else { return };
        let games = list.catalog.clone();
        self.add(exe, games, at, cx);
    }

    /// Shows `list` with the trainers chosen now: a scan that ran meanwhile has the old choice. What is kept by a
    /// record's id or a moved install's goes to its row (`moved_to`).
    fn set(&mut self, mut list: listing::Library, cx: &mut Context<Self>) {
        let was = self.open_id().cloned();
        self.picked.moved(&list.picks_moved);
        let moved_to = |id: &GameId| list.moved_to(id).cloned();
        self.links.moved(moved_to);
        self.trainer_links.moved(moved_to);
        // The one kept, not the one open: a list without its row (no catalog yet) may have opened the first meanwhile.
        let saved = self.settings.read(cx).prefs().game.clone();
        if let Some(row) = saved.as_ref().and_then(moved_to) {
            self.keep_open(row, cx);
        }
        // An away favorite shows under its install's id: the install now elsewhere lists it.
        if let Some(row) = self.shown_as.as_ref().and_then(moved_to) {
            self.shown_as = Some(row);
        }
        list.relink(|game| self.trainer_links.get(game), &self.imports);
        // The browse under way, else the game shown.
        let browsed = self.wanted.clone().or_else(|| Some((self.browsed.as_ref()?.record_id()?.clone(), false)));
        let landing = list.land(self.list.as_ref(), self.open.as_ref(), browsed, self.shown_as.as_ref());
        self.list = Some(list);
        let listed = match landing {
            Landing::Listed(id) => {
                self.stop_browsing();
                self.keep_open(id, cx);
                true
            }
            Landing::Kept { open, browse } => {
                self.open = open;
                if let Some((record, opens)) = browse {
                    self.load_browsed(record, opens, cx);
                }
                false
            }
        };
        if listed || self.open_id() != was.as_ref() {
            cx.emit(LibraryEvent::Opened);
        }
        cx.emit(LibraryEvent::Listed);
        cx.notify();
    }
}

fn switched(cx: &mut Context<Library>) {
    cx.emit(LibraryEvent::Switched);
    cx.notify();
}

/// Lists with each copy of the catalog; until there is one, the launchers' games without their records.
fn listen(registry: &Arc<Registry>, cx: &mut Context<Library>) -> Task<()> {
    let mut games = registry.games();
    cx.spawn(async move |library, cx| {
        // The list without a catalog runs beside the stream: a slow scan holds up neither a copy nor its failure.
        let (mut have_copy, mut without) = (false, None::<Task<()>>);
        while let Some(snapshot) = games.next().await {
            let (all, failure) = match snapshot {
                Snapshot::Cached(Some(all)) | Snapshot::Fresh(Ok(all)) => (Some(all), None),
                Snapshot::Fresh(Err(e)) if !have_copy => (None, Some(e)),
                Snapshot::Cached(None) => (None, None),
                Snapshot::Fresh(Err(_)) => continue,
            };
            have_copy |= all.is_some();
            library
                .update(cx, |library, cx| {
                    library.catalog_failure = failure;
                    cx.notify();
                })
                .ok();
            match all {
                Some(all) => {
                    without = None;
                    rescan(&library, Arc::new(all), cx).await;
                }
                None if without.is_none() => {
                    let library = library.clone();
                    without = Some(cx.spawn(async move |cx| rescan(&library, Arc::default(), cx).await));
                }
                None => {}
            }
        }
        // A source may end its stream after a failure: the list without a catalog still lands.
        if let Some(without) = without {
            without.await;
        }
    })
}

/// Lists the installed games of `games` anew, with the executables the user picked. A first list shows the last
/// scan's installs at once: reading the launchers takes minutes on a cold disk with hundreds of games.
async fn rescan(library: &WeakEntity<Library>, mut games: Arc<Vec<model::Game>>, cx: &mut AsyncApp) {
    loop {
        let Ok((picked, version, seq, paths, registry, first)) = library.update(cx, |library, _| {
            library.scan_seq += 1;
            let first = library.list.is_none();
            (library.picked.snapshot(), library.picked.version(), library.scan_seq, library.paths.clone(), library.registry.clone(), first)
        }) else {
            return;
        };
        if first {
            let (all, picked, paths) = (games.clone(), picked.clone(), paths.clone());
            if let Some(list) = unblock(move || listing::kept(&all, &picked, &paths)).await {
                library
                    .update(cx, |library, cx| {
                        // Another scan's list may have come meanwhile: it is newer.
                        if library.scan_seq == seq && library.picked.version() == version {
                            library.set(list, cx);
                        }
                    })
                    .ok();
            }
        }
        let (all, scan_paths) = (games.clone(), paths.clone());
        let (list, installs) = unblock(move || listing::scan(&all, &picked, &scan_paths)).await;
        // `Some(true)`: shown; `Some(false)`: the picked executables changed meanwhile; `None`: a newer scan runs.
        let shown = library.update(cx, |library, cx| {
            if library.scan_seq != seq {
                return None;
            }
            let current = library.picked.version() == version;
            if current {
                library.set(list, cx);
            }
            Some(current)
        });
        match shown {
            // Kept once shown: a list dropped for a newer one never reaches the next start.
            Ok(Some(true)) => {
                if let Some(installs) = installs {
                    unblock(move || installs.keep(&paths)).await;
                }
                return;
            }
            Ok(Some(false)) => {}
            _ => return,
        }
        // Again, with the catalog as it is now.
        if let Some(all) = catalog(registry.as_ref()).await {
            games = Arc::new(all);
        }
    }
}

/// The source's games, the disk copy when there is one.
async fn catalog(registry: &Registry) -> Option<Vec<model::Game>> {
    let mut snapshots = registry.games();
    while let Some(snapshot) = snapshots.next().await {
        match snapshot {
            Snapshot::Cached(Some(all)) | Snapshot::Fresh(Ok(all)) => return Some(all),
            Snapshot::Fresh(Err(_)) => return None,
            Snapshot::Cached(None) => {}
        }
    }
    None
}
