//! Only a selected trainer starts a load. Switching tabs doesn't redirect its replies.

use client::{
    library::{Game, GameId, Stamp},
    trainer::Sheet,
};
use futures::StreamExt;
use gpui_kit::{App, Context};
use model::{EngineId, Snapshot};

use super::{ReleaseReset, TrainerEvent, Trainers, content_locale};

fn engine_of(game: &Game) -> Option<EngineId> {
    game.engine.clone().or_else(|| Some(game.offer()?.engine.clone()))
}

impl Trainers {
    pub(super) fn asked(&self, game: &Game, engine: &EngineId) -> Stamp {
        let mut stamp = game.stamp_for(engine);
        if let Some(id) = &stamp.trainer {
            stamp.version = self.profiles.game(&game.id).releases.get(id).map(|pick| pick.id.clone());
        }
        stamp
    }

    fn listed<'a>(&self, id: &GameId, cx: &'a App) -> Option<&'a Game> {
        let library = self.library.read(cx);
        library.opened().filter(|open| open.id == *id).or_else(|| library.game(id)).map(AsRef::as_ref)
    }

    pub(super) fn dropped(&mut self, cx: &mut Context<Self>) {
        self.loading.clear();
        self.shelf.outdate(None);
        for (id, engine) in self.shelf.drop_unheld() {
            if self.shelf.selected(&id) == Some(&engine) {
                cx.emit(TrainerEvent::Changed(id));
            }
        }
    }

    pub(super) fn reconcile(&mut self, id: &GameId, cx: &mut Context<Self>) {
        let Some(game) = self.listed(id, cx) else { return };
        let mut changed = false;
        for engine in self.shelf.engines_of(id) {
            let offer = game.offer_for(&engine);
            if self.shelf.trainer(id, &engine).is_some_and(|old| Some(old) != offer.map(|offer| &offer.id))
                && self.shelf.forget(id, &engine)
                && self.shelf.selected(id) == Some(&engine)
            {
                changed = true;
            }
        }
        if changed {
            cx.emit(TrainerEvent::Changed(id.clone()));
        }
    }

    pub(super) fn installed(&self, game: GameId, cx: &mut Context<Self>) {
        cx.emit(TrainerEvent::Installed(game));
        cx.notify();
    }

    pub(super) fn open(&mut self, cx: &mut Context<Self>) {
        let Some(game) = self.library.read(cx).opened().cloned() else { return };
        let (id, engine) = (game.id.clone(), engine_of(&game));
        self.reconcile(&id, cx);
        if self.shelf.select(&id, engine.clone()) {
            if self.shelf.sheet(&id).is_some() {
                self.installed(id.clone(), cx);
            } else {
                cx.emit(TrainerEvent::Changed(id.clone()));
                cx.notify();
            }
        }
        let (Some(engine), Some(offer)) = (engine, game.offer()) else { return };
        if self.profiles.game(&id).releases.get(&offer.id).is_some_and(|pick| pick.outdated(offer.revision.as_deref())) {
            self.profiles.edit_game(&id, |profile| profile.releases.remove(&offer.id));
            // The menu's list is as old; the menu may be open.
            if self.releases.remove(&offer.id).is_some() {
                self.load_releases(cx);
            }
            cx.emit(ReleaseReset);
        }
        let stamp = self.asked(&game, &engine);
        let key = (id.clone(), engine.clone());
        if self.shelf.is_current(&id, &engine, &stamp) || self.loading.get(&key).is_some_and(|(asked, _)| asked == &stamp) {
            return;
        }
        let (trainer_id, locale) = (offer.id.clone(), content_locale(cx));
        let mut snapshots = self.registry.trainer(offer, stamp.build, &locale, stamp.version.as_deref());
        let requested = stamp.clone();
        let task = cx.spawn(async move |trainers, cx| {
            while let Some(snapshot) = snapshots.next().await {
                _ = trainers.update(cx, |trainers, cx| {
                    if trainers.listed(&id, cx).is_none_or(|game| trainers.asked(game, &engine) != stamp) {
                        return;
                    }
                    let installed = match snapshot {
                        Snapshot::Cached(Some(trainer)) | Snapshot::Fresh(Ok(trainer)) => {
                            let sheet = Sheet::new(trainer, trainer_id.clone(), stamp.clone(), trainers.profiles.trainer(&trainer_id));
                            trainers.shelf.put(&id, &engine, sheet)
                        }
                        Snapshot::Cached(None) => {
                            trainers.shelf.pending(&id, &engine);
                            false
                        }
                        Snapshot::Fresh(Err(error)) => {
                            trainers.shelf.failed(&id, &engine, error);
                            false
                        }
                    };
                    if trainers.shelf.selected(&id) == Some(&engine) {
                        if installed {
                            trainers.installed(id.clone(), cx);
                        } else {
                            cx.emit(TrainerEvent::Changed(id.clone()));
                            cx.notify();
                        }
                    }
                });
            }
            _ = trainers.update(cx, |trainers, cx| {
                trainers.loading.remove(&(id.clone(), engine.clone()));
                let relocalized = content_locale(cx) != locale;
                if relocalized {
                    trainers.shelf.outdate(Some((&id, &engine)));
                }
                if trainers.shelf.selected(&id) == Some(&engine) {
                    cx.emit(TrainerEvent::Changed(id.clone()));
                    if relocalized && trainers.library.read(cx).open_id() == Some(&id) {
                        trainers.open(cx);
                    }
                    cx.notify();
                }
            });
        });
        self.loading.insert(key, (requested, task));
    }
}
