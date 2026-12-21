//! The open game's offers: its record's maps, then a linked or matched title's, gathered again as the game, its title,
//! the language or a source changes.

use client::library::titles::matched;
use futures::StreamExt;
use gpui_kit::{Context, Task};
use model::{Locale, MapOffer, Ref, Snapshot, SourceId};

use super::{Maps, MapsEvent};
use crate::ui::text::content_locale;

impl Maps {
    /// Adds linked maps after the record's. Without a usable link or maps of its own, the game uses a title match
    /// or refreshes titles once per game and locale.
    pub(super) fn gather(&mut self, cx: &mut Context<Self>) {
        let game = self.library.read(cx).opened().cloned();
        let id = game.as_ref().map(|game| game.id.clone());
        let moved = self.game != id;
        if moved {
            cx.emit(crate::map::MapChange::Offers);
            let profile = id.as_ref().map(|id| self.trainers.read(cx).game_profile(id));
            let lift = profile.and_then(|profile| profile.teleport_lift).unwrap_or(0.);
            self.owed = profile.and_then(|profile| profile.map());
            self.board.update(cx, |board, cx| board.set_lift(lift, cx));
            self.follow_trainer(id.as_ref(), cx);
            (self.game, self.asked, self._offers) = (id, None, Task::ready(()));
            self.set_watched(false, cx);
            self.discovered.clear();
        }
        self.native = game.as_ref().map_or_else(Vec::new, |game| game.maps().to_vec());
        let locale = content_locale(cx);
        let ready = self.titles.read(cx).ready(&locale);
        if !ready && self.asked.as_ref().is_some_and(|(_, asked)| *asked != locale) {
            // The old locale's answer must not land; its offers stay until the new ones come.
            self._offers = Task::ready(());
        }
        if let Some(game) = game.filter(|_| ready) {
            let titled = self.registry.titled();
            let link = self.library.read(cx).link(&game.id).filter(|title| titled.contains(title.source()));
            let unmapped = self.native.is_empty();
            let title = link.or_else(|| matched(&game, self.titles.read(cx).all()).filter(|_| unmapped).map(|title| title.id.clone()));
            let asked = (title, locale);
            if self.asked.as_ref() != Some(&asked) {
                // Another locale's offers stay until theirs replace them: the chosen map is kept by `Ref`.
                if self.asked.as_ref().is_none_or(|(title, _)| *title != asked.0) {
                    self.discovered.clear();
                }
                self._offers = match &asked.0 {
                    Some(title) => self.discover(title, &asked.1, cx),
                    // A game with maps of its own takes no match: nothing to ask.
                    None if !unmapped => Task::ready(()),
                    None => {
                        self.titles.update(cx, |titles, cx| titles.refresh(cx));
                        Task::ready(())
                    }
                };
                self.asked = Some(asked);
            }
        }
        self.list(!moved, cx);
    }

    fn discover(&self, title: &Ref, locale: &Locale, cx: &mut Context<Self>) -> Task<()> {
        let mut snapshots = self.registry.offers(title, locale);
        cx.spawn(async move |maps, cx| {
            while let Some(snapshot) = snapshots.next().await {
                let (Snapshot::Cached(Some(offers)) | Snapshot::Fresh(Ok(offers))) = snapshot else { continue };
                let listed = maps.update(cx, |maps, cx| {
                    maps.discovered = offers;
                    maps.list(true, cx);
                });
                if listed.is_err() {
                    return;
                }
            }
        })
    }

    /// The map owed is chosen once listed; else the chosen one stays where it moved; gone, or another game's, the first
    /// is. `same`: still the shown game's list, so an open map gone or in a new revision loads again; a closed one does
    /// at its next `open`.
    pub(super) fn list(&mut self, same: bool, cx: &mut Context<Self>) {
        let offers: Vec<MapOffer> = self.native.iter().chain(&self.discovered).cloned().collect();
        if same && offers == self.offers {
            return;
        }
        let old_name = self.offers.get(self.chosen).map(|offer| offer.name.clone());
        let shown = self.offers.get(self.chosen).map(|offer| (offer.id.clone(), offer.revision.clone()));
        self.offers = offers;
        let listed = |id: &Ref| self.offers.iter().position(|offer| offer.id == *id);
        let owed = self.owed.as_ref().and_then(listed);
        let at = owed.or_else(|| shown.as_ref().filter(|_| same).and_then(|(id, _)| listed(id))).unwrap_or(0);
        let stale = shown.is_some_and(|shown| self.offers.get(at).is_none_or(|offer| (&offer.id, &offer.revision) != (&shown.0, &shown.1)));
        self.chosen = at;
        if owed.is_some() {
            self.owed = None;
        }
        // With no offer left, whoever shows the map closes it.
        if !self.mapped() {
            self.set_watched(false, cx);
        } else if same && stale && self.data_wanted(cx) {
            self.choose(at, cx);
        } else if old_name.as_ref() != self.offers.get(at).map(|offer| &offer.name) {
            cx.emit(crate::map::MapChange::Content);
        }
        cx.emit(crate::map::MapChange::Offers);
        cx.notify();
    }

    /// Refreshes offers and the open map on source replacement. Discards map copies that will not reload.
    pub(super) fn sources_changed(&mut self, changed: &[SourceId], cx: &mut Context<Self>) {
        let of = |id: &Ref| changed.contains(id.source());
        if let Some((Some(title), locale)) = self.asked.clone().filter(|(title, _)| title.as_ref().is_some_and(of)) {
            if self.registry.has(title.source()) {
                // Replaced: its offers stay until the new ones come.
                self._offers = self.discover(&title, &locale, cx);
            } else {
                (self.asked, self._offers) = (None, Task::ready(()));
                self.discovered.clear();
            }
        }
        // A titles plugin installed now may know the open game: an unmapped one asks the sources again.
        if self.asked.as_ref().is_some_and(|(title, _)| title.is_none())
            && self.registry.titled().iter().any(|source| changed.contains(source))
        {
            self.asked = None;
        }
        self.live_map.update(cx, |live, cx| live.sources_changed(changed, cx));
        let changed = self.board.read(cx).id().is_some_and(of);
        if changed {
            if self.is_open(cx) {
                self.keep_view(cx);
            }
            self._load = Task::ready(());
            self.board.update(cx, |board, cx| {
                board.save(cx);
                board.forget();
            });
            cx.emit(crate::map::MapChange::Content);
            cx.emit(MapsEvent::Retile);
        }
        self.gather(cx);
        if changed
            && self.data_wanted(cx)
            && self.board.read(cx).id().is_none()
            && self.offers.get(self.chosen).is_some_and(|offer| self.registry.has(offer.id.source()))
        {
            self.choose(self.chosen, cx);
        }
        cx.emit(crate::map::MapChange::Offers);
    }
}
