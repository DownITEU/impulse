//! Retained controls can deliver input before the next render.

use client::{library::GameId, trainer::Sheet};
use gpui_kit::{App, Context, Window};
use tweak_ui::widgets::Item;

use super::CheatList;
use crate::{
    run::{RunId, Runs},
    trainer::Trainers,
};

#[derive(Clone)]
pub(super) struct Owner(gpui_kit::WeakEntity<CheatList>, usize);

impl Owner {
    pub fn update(&self, cx: &mut App, act: impl FnOnce(&mut CheatList, &mut Context<CheatList>)) {
        _ = self.0.update(cx, |list, cx| {
            if list.owns(self.1, cx) {
                act(list, cx);
            }
        });
    }

    /// `item`, whose pick is `act` while the rows it came from are shown.
    pub fn picks(&self, item: Item, act: impl Fn(&mut CheatList, &mut Window, &mut Context<CheatList>) + 'static) -> Item {
        let owner = self.clone();
        item.on_pick(move |window, cx| owner.update(cx, |list, cx| act(list, window, cx)))
    }

    pub fn current(&self, cx: &App) -> Option<gpui_kit::Entity<CheatList>> {
        self.0.upgrade().filter(|list| list.read(cx).owns(self.1, cx))
    }
}

impl CheatList {
    pub(super) fn owner(&self, cx: &Context<Self>) -> Owner {
        Owner(cx.weak_entity(), self.edition)
    }

    pub(super) fn owns(&self, edition: usize, cx: &App) -> bool {
        let Some(printed) = &self.printed else { return false };
        self.edition == edition
            && self.library.read(cx).open_id() == Some(&printed.game)
            && self.sheet(cx).is_some()
            && self.runs.read(cx).live_id(&printed.game, cx) == printed.run
    }

    pub(super) fn attempt(&self, cx: &App) -> Option<RunId> {
        if !self.owns(self.edition, cx) {
            return None;
        }
        self.printed.as_ref()?.run
    }

    /// The copy its rows were printed from, while the game shows it.
    pub(super) fn sheet<'a>(&self, cx: &'a App) -> Option<&'a Sheet> {
        let printed = self.printed.as_ref()?;
        self.trainers.read(cx).sheet(&printed.game).filter(|sheet| sheet.id == printed.sheet)
    }

    /// A command to the run its rows were printed under.
    pub(super) fn to_run(&self, cx: &mut Context<Self>, act: impl FnOnce(&mut Runs, RunId, &mut Context<Runs>)) {
        let Some(run) = self.attempt(cx) else { return };
        self.runs.update(cx, |runs, cx| act(runs, run, cx));
    }

    /// A change to what is kept for the open game's trainer.
    pub(super) fn to_trainer(&self, cx: &mut Context<Self>, act: impl FnOnce(&mut Trainers, &GameId, &mut Context<Trainers>)) {
        let Some(game) = self.selected(cx) else { return };
        self.trainers.update(cx, |trainers, cx| act(trainers, &game, cx));
    }

    pub(super) fn action<E: ?Sized + 'static, F>(
        &self,
        cx: &Context<Self>,
        act: F,
    ) -> impl Fn(&E, &mut Window, &mut App) + 'static + use<E, F>
    where
        F: Fn(&mut Self, &E, &mut Window, &mut Context<Self>) + 'static,
    {
        let owner = self.owner(cx);
        move |event, window, cx| owner.update(cx, |list, cx| act(list, event, window, cx))
    }
}
