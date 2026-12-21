//! The trainers of the games opened in this run: the open game's loading, which copy shows while a run holds it,
//! and what the user keeps about a game (`games.json`).

mod game;
mod load;
mod runs;
mod shape;
mod title;

use std::{collections::HashMap, sync::Arc};

use client::{
    Load, Registry,
    library::{Game, GameId, Stamp},
    profile::{Collection, GameProfile, Profiles, TrainerProfile},
    storage::Paths,
    trainer::{Keys, Sheet, SheetId, Shelf},
};
use futures::channel::oneshot;
use gpui_kit::{App, Context, Entity, EventEmitter};
use model::{EngineId, Locale, Ref, TrainerVersion};

use crate::{
    account::{Account, SignedIn},
    library::{Library, LibraryEvent},
    sources::{Sources, SourcesChanged},
    ui::text::{Texts, content_locale},
};
pub use title::title;

pub enum TrainerEvent {
    /// The copy the game shows is another: the first, a newer one, the one that waited, or its engine's again.
    Installed(GameId),
    Rebound(GameId),
    /// The game's own hotkeys switch changed (`set_hotkeys`).
    HotkeysSwitched(GameId),
    /// A value of `sheet`, which may not be the one the game shows.
    Set {
        game: GameId,
        sheet: SheetId,
        index: usize,
        value: f64,
    },
    /// The live run's session took a one-time write of `value` (`Sheet::sent`): the game owns it now.
    Sent {
        game: GameId,
        sheet: SheetId,
        index: usize,
        value: f64,
    },
    /// Anything else of the game's trainer that shows: its load, pins, collections, star, values at rest.
    Changed(GameId),
}

/// While it lives the sheet stays shown in its engine's slot; dropping it shows the newer one that waited.
pub struct Hold {
    _release: oneshot::Sender<()>,
}

pub struct Trainers {
    registry: Arc<Registry>,
    library: Entity<Library>,
    profiles: Profiles,
    shelf: Shelf,
    /// The loads under way, by slot and what each asks for: independent of the engine shown.
    loading: HashMap<(GameId, EngineId), (Stamp, gpui_kit::Task<()>)>,
    /// The release the user chose, by game, engine and trainer: another game's copy of it keeps its own.
    chosen: HashMap<(GameId, EngineId, Ref), String>,
    /// A trainer's releases, asked when the hero's menu opens; again after a failure.
    releases: HashMap<Ref, Load<Vec<TrainerVersion>>>,
    // What the copies were asked in: a new `Texts` in the same language (a source's catalogs) reloads nothing.
    locale: Locale,
}

impl EventEmitter<TrainerEvent> for Trainers {}

/// Stars or play history changed outside a run, including a moved install.
pub struct GameMarksChanged;
impl EventEmitter<GameMarksChanged> for Trainers {}

impl Trainers {
    pub fn new(
        registry: Arc<Registry>,
        paths: &Paths,
        library: Entity<Library>,
        account: &Entity<Account>,
        sources: &Entity<Sources>,
        cx: &mut Context<Self>,
    ) -> Self {
        // A gone source's copies and releases go; the open game's loads again with the library's next list.
        cx.subscribe(sources, |trainers, _, changed: &SourcesChanged, cx| {
            if changed.plays {
                trainers.releases.clear();
                trainers.dropped(cx);
                cx.notify();
            }
        })
        .detach();
        cx.subscribe(&library, |trainers, _, event: &LibraryEvent, cx| match event {
            // A map link is not the trainer's; an import's trainer comes as `Retrained`.
            LibraryEvent::Linked | LibraryEvent::Importing | LibraryEvent::ImportChanged => {}
            LibraryEvent::Deleted(trainer) => trainers.profiles.forget_trainer(trainer),
            LibraryEvent::Retrained(game) => {
                trainers.reconcile(game, cx);
                trainers.open(cx);
                cx.notify();
            }
            LibraryEvent::Listed => {
                // What a record's id or a moved install's kept is its row's now.
                let library = trainers.library.read(cx);
                let moved = library.scanned().is_some_and(|list| trainers.profiles.moved(|id| list.moved_to(id).cloned()));
                if moved {
                    if let Some(open) = library.open_id() {
                        cx.emit(TrainerEvent::Changed(open.clone()));
                    }
                    cx.emit(GameMarksChanged);
                }
                for game in trainers.shelf.games() {
                    trainers.reconcile(&game, cx);
                }
                trainers.open(cx);
            }
            _ => trainers.open(cx),
        })
        .detach();
        // The session is back: the open game's trainer that failed for want of it asks again.
        cx.subscribe(account, |trainers, _, _: &SignedIn, cx| trainers.open(cx)).detach();
        // Copies in the old language show until their next open asks again; the open game's asks now.
        cx.observe_global::<Texts>(|trainers, cx| {
            let locale = content_locale(cx);
            if locale != trainers.locale {
                trainers.locale = locale;
                trainers.shelf.outdate(None);
                trainers.open(cx);
            }
        })
        .detach();
        let (profiles, locale) = (Profiles::load(paths), content_locale(cx));
        Self {
            registry,
            library,
            profiles,
            shelf: Shelf::default(),
            loading: HashMap::new(),
            chosen: HashMap::new(),
            releases: HashMap::new(),
            locale,
        }
    }

    /// The releases asked for the trainer `game` uses, if any.
    pub fn releases(&self, game: &Game) -> Option<&Load<Vec<TrainerVersion>>> {
        self.releases.get(&game.offer()?.id)
    }

    /// Asks for the open game's trainer's releases, once per session (again after a failure).
    pub fn load_releases(&mut self, cx: &mut Context<Self>) {
        let Some(game) = self.library.read(cx).opened().cloned() else { return };
        let Some(offer) = game.offer() else { return };
        if matches!(self.releases.get(&offer.id), Some(Load::Pending | Load::Ready(_))) {
            return;
        }
        self.releases.insert(offer.id.clone(), Load::Pending);
        let (trainer, versions) = (offer.id.clone(), self.registry.versions(offer, &content_locale(cx)));
        cx.spawn(async move |trainers, cx| {
            let answer = versions.await;
            trainers
                .update(cx, |trainers, cx| {
                    trainers.releases.insert(trainer, answer.map_or_else(Load::Failed, Load::Ready));
                    cx.notify();
                })
                .ok();
        })
        .detach();
        cx.notify();
    }

    /// An open menu's release index belongs to the trainer it was drawn for; the release is the open game's in its
    /// engine in use.
    pub fn choose_release(&mut self, id: &GameId, trainer: &Ref, at: usize, cx: &mut Context<Self>) {
        let library = self.library.read(cx);
        if library.open_id() != Some(id)
            || library.held(id)
            || library.opened().and_then(|game| game.offer()).map(|offer| &offer.id) != Some(trainer)
        {
            return;
        }
        let Some(engine) = library.opened().and_then(|game| load::engine_of(game)) else { return };
        let Some(Load::Ready(releases)) = self.releases.get(trainer) else { return };
        let Some(release) = releases.get(at).map(|release| release.id.clone()) else { return };
        self.chosen.insert((id.clone(), engine, trainer.clone()), release);
        self.open(cx);
        cx.notify();
    }

    pub fn get(&self, game: &GameId) -> Option<&Load<Sheet>> {
        self.shelf.get(game)
    }

    pub fn sheet(&self, game: &GameId) -> Option<&Sheet> {
        self.shelf.sheet(game)
    }

    /// The sheets in play: each game's shown one, and the others a run holds.
    pub fn sheets(&self) -> impl Iterator<Item = &Sheet> {
        self.shelf.sheets()
    }

    /// The sheet `id` names, whichever copy the game shows now.
    pub fn exact(&self, id: SheetId) -> Option<&Sheet> {
        self.shelf.exact(id)
    }

    /// Whether the engine `game` shows is loading its trainer.
    pub fn is_loading(&self, game: &GameId) -> bool {
        let shown = self.shelf.selected(game);
        self.loading.keys().any(|(loading, engine)| loading == game && Some(engine) == shown)
    }

    pub fn game_profile(&self, game: &GameId) -> &GameProfile {
        self.profiles.game(game)
    }

    /// What the user keeps about every game: the starred ones, those Impulse ran.
    pub fn profiles(&self) -> &Profiles {
        &self.profiles
    }

    /// The shown copy's trainer profile; a blank one without a copy.
    pub fn trainer_profile(&self, game: &GameId) -> &TrainerProfile {
        self.shelf.sheet(game).map_or(TrainerProfile::blank(), |sheet| self.profiles.trainer(&sheet.trainer))
    }

    /// Changes the shown copy's trainer profile; nothing without a copy.
    fn edit_trainer(&mut self, game: &GameId, change: impl FnOnce(&mut TrainerProfile), cx: &mut Context<Self>) {
        let Some(trainer) = self.shelf.sheet(game).map(|sheet| sheet.trainer.clone()) else { return };
        self.profiles.edit_trainer(&trainer, change);
        cx.emit(TrainerEvent::Changed(game.clone()));
        cx.notify();
    }

    /// The caches were cleared: the copies go but a run's, and the open game's loads with the next list.
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.dropped(cx);
        cx.notify();
    }

    /// The hotkeys in effect, by cheat: the user's choices over the source's, laid on the game's shown sheet.
    pub fn bind(&mut self, game: &GameId, keys: Keys, cx: &mut Context<Self>) {
        let Some(sheet) = self.shelf.sheet_mut(game) else { return };
        sheet.lay(keys);
        cx.emit(TrainerEvent::Rebound(game.clone()));
        cx.notify();
    }

    /// Updates hotkeys on every cached or waiting sheet of `trainer`.
    pub fn rebind(&mut self, trainer: &Ref, keys: impl Fn(&Sheet, &App) -> Keys, cx: &mut Context<Self>) {
        let rebound = self.shelf.rebind(trainer, |sheet| keys(sheet, cx));
        if !rebound.is_empty() {
            for game in rebound {
                cx.emit(TrainerEvent::Rebound(game));
            }
            cx.notify();
        }
    }

    /// Whether a run's mods come back at the next one; what was kept goes either way.
    pub fn set_save_mods(&mut self, game: &GameId, on: bool, cx: &mut Context<Self>) {
        self.edit_trainer(
            game,
            |profile| {
                profile.save_mods = on;
                profile.values.clear();
            },
            cx,
        );
    }

    pub fn forget_kept(&mut self, game: &GameId, cx: &mut Context<Self>) {
        self.edit_trainer(game, |profile| profile.values.clear(), cx);
    }

    /// Renames `was` and changes its icon, or adds `collection`. Found by value: a device may have deleted one meanwhile.
    pub fn keep_collection(&mut self, game: &GameId, was: Option<&Collection>, collection: Collection, cx: &mut Context<Self>) -> bool {
        let mut kept = false;
        self.edit_trainer(game, |profile| kept = profile.keep_collection(was, collection), cx);
        kept
    }

    pub fn delete_collection(&mut self, game: &GameId, at: usize, cx: &mut Context<Self>) {
        let change = |profile: &mut TrainerProfile| {
            if at < profile.collections.len() {
                profile.collections.remove(at);
            }
        };
        self.edit_trainer(game, change, cx);
    }
}
